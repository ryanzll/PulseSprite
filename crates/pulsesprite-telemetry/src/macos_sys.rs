//! Thin, unprivileged FFI wrappers around macOS system APIs (Mach, IOKit, IOHID, SMC).
//!
//! Everything here is read-only and works for a normal user process. Pure decoding helpers are
//! kept separate from the `unsafe` calls so they can be unit tested.

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_foundation_sys::array::CFArrayRef;
use core_foundation_sys::base::{CFAllocatorRef, CFRelease, CFTypeRef};
use core_foundation_sys::dictionary::{CFDictionaryRef, CFMutableDictionaryRef};
use std::ffi::{c_char, c_void, CString};

type MachPort = u32;
type KernReturn = i32;
type IoObject = u32;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
    fn IOServiceGetMatchingServices(
        main_port: MachPort,
        matching: CFDictionaryRef,
        existing: *mut IoObject,
    ) -> KernReturn;
    fn IOServiceGetMatchingService(main_port: MachPort, matching: CFDictionaryRef) -> IoObject;
    fn IOIteratorNext(iterator: IoObject) -> IoObject;
    fn IOObjectRelease(object: IoObject) -> KernReturn;
    fn IORegistryEntryCreateCFProperties(
        entry: IoObject,
        properties: *mut CFMutableDictionaryRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> KernReturn;
    fn IOServiceOpen(
        service: IoObject,
        owning_task: MachPort,
        kind: u32,
        connect: *mut IoObject,
    ) -> KernReturn;
    fn IOServiceClose(connect: IoObject) -> KernReturn;
    fn IOConnectCallStructMethod(
        connection: IoObject,
        selector: u32,
        input: *const c_void,
        input_size: usize,
        output: *mut c_void,
        output_size: *mut usize,
    ) -> KernReturn;

    // IOPowerSources
    fn IOPSCopyPowerSourcesInfo() -> CFTypeRef;
    fn IOPSCopyPowerSourcesList(blob: CFTypeRef) -> CFArrayRef;
    fn IOPSGetPowerSourceDescription(blob: CFTypeRef, ps: CFTypeRef) -> CFDictionaryRef;

    // IOHIDEventSystemClient (private but stable, unprivileged)
    fn IOHIDEventSystemClientCreate(allocator: CFAllocatorRef) -> *mut c_void;
    fn IOHIDEventSystemClientSetMatching(client: *mut c_void, matching: CFDictionaryRef) -> i32;
    fn IOHIDEventSystemClientCopyServices(client: *mut c_void) -> CFArrayRef;
    fn IOHIDServiceClientCopyProperty(service: *mut c_void, key: *const c_void) -> CFTypeRef;
    fn IOHIDServiceClientCopyEvent(
        service: *mut c_void,
        event_type: i64,
        options: i32,
        timestamp: i64,
    ) -> *mut c_void;
    fn IOHIDEventGetFloatValue(event: *mut c_void, field: i32) -> f64;
}

extern "C" {
    fn mach_host_self() -> MachPort;
    fn mach_task_self() -> MachPort;
    fn host_statistics(
        host: MachPort,
        flavor: i32,
        info: *mut i32,
        count: *mut u32,
    ) -> KernReturn;
}

// ---------------------------------------------------------------------------------------------
// CPU ticks (host_statistics HOST_CPU_LOAD_INFO)
// ---------------------------------------------------------------------------------------------

/// Cumulative CPU ticks `[user, system, idle, nice]` across all cores.
pub type CpuTicks = [u32; 4];

pub fn read_cpu_ticks() -> Option<CpuTicks> {
    const HOST_CPU_LOAD_INFO: i32 = 3;
    let mut info = [0i32; 4];
    let mut count: u32 = 4;
    let kr = unsafe { host_statistics(mach_host_self(), HOST_CPU_LOAD_INFO, info.as_mut_ptr(), &mut count) };
    if kr != 0 {
        return None;
    }
    Some([info[0] as u32, info[1] as u32, info[2] as u32, info[3] as u32])
}

// ---------------------------------------------------------------------------------------------
// CF helpers
// ---------------------------------------------------------------------------------------------

fn dict_get(dict: &CFDictionary<CFString, CFType>, key: &str) -> Option<CFType> {
    dict.find(CFString::new(key)).map(|v| (*v).clone())
}

fn cf_i64(v: &CFType) -> Option<i64> {
    v.downcast::<CFNumber>().and_then(|n| n.to_i64())
}

fn cf_bool(v: &CFType) -> Option<bool> {
    v.downcast::<core_foundation::boolean::CFBoolean>().map(bool::from)
}

fn cf_string(v: &CFType) -> Option<String> {
    v.downcast::<CFString>().map(|s| s.to_string())
}

/// Copies the registry properties of an IOKit entry as a CF dictionary.
fn registry_properties(entry: IoObject) -> Option<CFDictionary<CFString, CFType>> {
    let mut props: CFMutableDictionaryRef = std::ptr::null_mut();
    let kr = unsafe { IORegistryEntryCreateCFProperties(entry, &mut props, std::ptr::null(), 0) };
    if kr != 0 || props.is_null() {
        return None;
    }
    Some(unsafe { CFDictionary::wrap_under_create_rule(props as CFDictionaryRef) })
}

// ---------------------------------------------------------------------------------------------
// Battery (IOPowerSources)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct BatteryInfo {
    pub percent: f64,
    pub charging: bool,
}

/// Pure conversion from IOPS description fields into a percent/charging pair.
pub fn battery_from_parts(
    current: i64,
    max: i64,
    is_charging: bool,
    on_ac: bool,
) -> Option<BatteryInfo> {
    if max <= 0 || current < 0 {
        return None;
    }
    let percent = (current as f64 / max as f64 * 100.0).clamp(0.0, 100.0);
    Some(BatteryInfo {
        percent,
        charging: is_charging || on_ac,
    })
}

pub enum BatteryRead {
    Present(BatteryInfo),
    /// Reading worked but there is no internal battery (desktop Mac).
    NoBattery,
    Failed(String),
}

pub fn read_battery() -> BatteryRead {
    unsafe {
        let blob = IOPSCopyPowerSourcesInfo();
        if blob.is_null() {
            return BatteryRead::Failed("IOPSCopyPowerSourcesInfo returned null".into());
        }
        let blob_owned = CFType::wrap_under_create_rule(blob);
        let list = IOPSCopyPowerSourcesList(blob);
        if list.is_null() {
            return BatteryRead::NoBattery;
        }
        let list: CFArray<CFType> = CFArray::wrap_under_create_rule(list);
        let mut result = BatteryRead::NoBattery;
        for item in list.iter() {
            let desc = IOPSGetPowerSourceDescription(blob_owned.as_CFTypeRef(), item.as_CFTypeRef());
            if desc.is_null() {
                continue;
            }
            // Get rule: do not release.
            let desc: CFDictionary<CFString, CFType> = CFDictionary::wrap_under_get_rule(desc);
            let ty = dict_get(&desc, "Type").and_then(|v| cf_string(&v));
            if ty.as_deref() != Some("InternalBattery") {
                continue;
            }
            let cur = dict_get(&desc, "Current Capacity").and_then(|v| cf_i64(&v));
            let max = dict_get(&desc, "Max Capacity").and_then(|v| cf_i64(&v));
            let charging = dict_get(&desc, "Is Charging").and_then(|v| cf_bool(&v)).unwrap_or(false);
            let on_ac = dict_get(&desc, "Power Source State")
                .and_then(|v| cf_string(&v))
                .is_some_and(|s| s == "AC Power");
            result = match (cur, max) {
                (Some(c), Some(m)) => match battery_from_parts(c, m, charging, on_ac) {
                    Some(b) => BatteryRead::Present(b),
                    None => BatteryRead::Failed(format!("invalid capacity values ({c}/{m})")),
                },
                _ => BatteryRead::Failed("battery description lacks capacity keys".into()),
            };
            break;
        }
        result
    }
}

// ---------------------------------------------------------------------------------------------
// Block storage statistics (IOBlockStorageDriver)
// ---------------------------------------------------------------------------------------------

/// Cumulative storage counters summed across all block storage drivers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DiskCounters {
    pub bytes_read: u64,
    pub bytes_written: u64,
    /// Cumulative time spent servicing reads+writes, in nanoseconds.
    pub busy_ns: u64,
}

pub fn read_disk_counters() -> Option<DiskCounters> {
    unsafe {
        let name = CString::new("IOBlockStorageDriver").ok()?;
        let matching = IOServiceMatching(name.as_ptr());
        if matching.is_null() {
            return None;
        }
        let mut iter: IoObject = 0;
        // Consumes `matching`.
        if IOServiceGetMatchingServices(0, matching as CFDictionaryRef, &mut iter) != 0 {
            return None;
        }
        let mut total = DiskCounters::default();
        let mut found = false;
        loop {
            let obj = IOIteratorNext(iter);
            if obj == 0 {
                break;
            }
            if let Some(props) = registry_properties(obj) {
                if let Some(stats) = dict_get(&props, "Statistics") {
                    if let Some(stats) = stats.downcast::<CFDictionary>() {
                        let stats: CFDictionary<CFString, CFType> =
                            CFDictionary::wrap_under_get_rule(stats.as_concrete_TypeRef());
                        let get = |k: &str| {
                            dict_get(&stats, k)
                                .and_then(|v| cf_i64(&v))
                                .map(|v| v.max(0) as u64)
                                .unwrap_or(0)
                        };
                        total.bytes_read = total.bytes_read.saturating_add(get("Bytes (Read)"));
                        total.bytes_written = total.bytes_written.saturating_add(get("Bytes (Write)"));
                        total.busy_ns = total
                            .busy_ns
                            .saturating_add(get("Total Time (Read)"))
                            .saturating_add(get("Total Time (Write)"));
                        found = true;
                    }
                }
            }
            IOObjectRelease(obj);
        }
        IOObjectRelease(iter);
        found.then_some(total)
    }
}

// ---------------------------------------------------------------------------------------------
// IOHID temperature sensors (Apple Silicon)
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct HidTemp {
    pub name: String,
    pub celsius: f64,
}

pub fn read_hid_temperatures() -> Vec<HidTemp> {
    const PAGE_APPLE_VENDOR: i64 = 0xff00;
    const USAGE_TEMPERATURE_SENSOR: i64 = 5;
    const EVENT_TYPE_TEMPERATURE: i64 = 15;
    const FIELD_TEMPERATURE_LEVEL: i32 = 15 << 16;

    let mut out = Vec::new();
    unsafe {
        let client = IOHIDEventSystemClientCreate(std::ptr::null());
        if client.is_null() {
            return out;
        }
        let matching = CFDictionary::from_CFType_pairs(&[
            (CFString::new("PrimaryUsagePage"), CFNumber::from(PAGE_APPLE_VENDOR).as_CFType()),
            (CFString::new("PrimaryUsage"), CFNumber::from(USAGE_TEMPERATURE_SENSOR).as_CFType()),
        ]);
        IOHIDEventSystemClientSetMatching(client, matching.as_concrete_TypeRef());
        let services = IOHIDEventSystemClientCopyServices(client);
        if !services.is_null() {
            let services: CFArray<CFType> = CFArray::wrap_under_create_rule(services);
            let product_key = CFString::new("Product");
            for svc in services.iter() {
                let svc_ptr = svc.as_CFTypeRef() as *mut c_void;
                let name_ref =
                    IOHIDServiceClientCopyProperty(svc_ptr, product_key.as_concrete_TypeRef() as *const c_void);
                let name = if name_ref.is_null() {
                    String::from("unknown")
                } else {
                    let t = CFType::wrap_under_create_rule(name_ref);
                    cf_string(&t).unwrap_or_else(|| "unknown".into())
                };
                let event = IOHIDServiceClientCopyEvent(svc_ptr, EVENT_TYPE_TEMPERATURE, 0, 0);
                if event.is_null() {
                    continue;
                }
                let celsius = IOHIDEventGetFloatValue(event, FIELD_TEMPERATURE_LEVEL);
                CFRelease(event as CFTypeRef);
                out.push(HidTemp { name, celsius });
            }
        }
        CFRelease(client as CFTypeRef);
    }
    out
}

/// Picks a representative CPU/SoC die temperature from named HID sensors, ignoring
/// implausible readings (disconnected sensors report sentinel values).
pub fn pick_cpu_temp(temps: &[HidTemp]) -> Option<(f64, String)> {
    let plausible = |t: &&HidTemp| t.celsius.is_finite() && t.celsius > 5.0 && t.celsius < 130.0;
    let die: Vec<&HidTemp> = temps
        .iter()
        .filter(plausible)
        .filter(|t| {
            let n = t.name.to_ascii_lowercase();
            n.contains("tdie") || n.contains("soc mtr") || n.contains("acc mtr") || n.contains("cpu")
        })
        .collect();
    let best = die
        .iter()
        .max_by(|a, b| a.celsius.partial_cmp(&b.celsius).unwrap_or(std::cmp::Ordering::Equal))?;
    Some((best.celsius, format!("IOHID {}", best.name)))
}

/// Picks a GPU temperature if the SoC exposes a clearly GPU-named sensor.
pub fn pick_gpu_temp(temps: &[HidTemp]) -> Option<(f64, String)> {
    temps
        .iter()
        .filter(|t| t.celsius.is_finite() && t.celsius > 5.0 && t.celsius < 130.0)
        .filter(|t| t.name.to_ascii_lowercase().contains("gpu"))
        .max_by(|a, b| a.celsius.partial_cmp(&b.celsius).unwrap_or(std::cmp::Ordering::Equal))
        .map(|t| (t.celsius, format!("IOHID {}", t.name)))
}

// ---------------------------------------------------------------------------------------------
// AppleSMC (fans everywhere, temperatures on Intel)
// ---------------------------------------------------------------------------------------------

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SmcVers {
    major: u8,
    minor: u8,
    build: u8,
    reserved: u8,
    release: u16,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SmcPLimit {
    version: u16,
    length: u16,
    cpu: u32,
    gpu: u32,
    mem: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SmcKeyInfo {
    data_size: u32,
    data_type: u32,
    data_attributes: u8,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct SmcKeyData {
    key: u32,
    vers: SmcVers,
    p_limit: SmcPLimit,
    key_info: SmcKeyInfo,
    result: u8,
    status: u8,
    data8: u8,
    data32: u32,
    bytes: [u8; 32],
}

pub fn fourcc(s: &str) -> u32 {
    let b = s.as_bytes();
    let mut v = 0u32;
    for i in 0..4 {
        v = (v << 8) | *b.get(i).unwrap_or(&b' ') as u32;
    }
    v
}

/// Decodes an SMC value into a float based on its four-char type. Returns `None` for unknown types.
pub fn decode_smc_value(data_type: &str, bytes: &[u8]) -> Option<f64> {
    match data_type {
        "flt " if bytes.len() >= 4 => {
            // Apple Silicon SMC floats are little endian.
            Some(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64)
        }
        "sp78" if bytes.len() >= 2 => Some(i16::from_be_bytes([bytes[0], bytes[1]]) as f64 / 256.0),
        "fpe2" if bytes.len() >= 2 => Some(u16::from_be_bytes([bytes[0], bytes[1]]) as f64 / 4.0),
        "ui8 " if !bytes.is_empty() => Some(bytes[0] as f64),
        "ui16" if bytes.len() >= 2 => Some(u16::from_be_bytes([bytes[0], bytes[1]]) as f64),
        "ui32" if bytes.len() >= 4 => {
            Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64)
        }
        _ => None,
    }
}

pub struct Smc {
    conn: IoObject,
}

impl Smc {
    pub fn open() -> Result<Self, String> {
        unsafe {
            let name = CString::new("AppleSMC").map_err(|e| e.to_string())?;
            let matching = IOServiceMatching(name.as_ptr());
            if matching.is_null() {
                return Err("IOServiceMatching(AppleSMC) failed".into());
            }
            // Consumes `matching`.
            let svc = IOServiceGetMatchingService(0, matching as CFDictionaryRef);
            if svc == 0 {
                return Err("AppleSMC service not found".into());
            }
            let mut conn: IoObject = 0;
            let kr = IOServiceOpen(svc, mach_task_self(), 0, &mut conn);
            IOObjectRelease(svc);
            if kr != 0 {
                return Err(format!("IOServiceOpen(AppleSMC) failed: 0x{kr:08x}"));
            }
            Ok(Self { conn })
        }
    }

    fn call(&self, input: &SmcKeyData) -> Option<SmcKeyData> {
        let mut out = SmcKeyData::default();
        let mut out_size = std::mem::size_of::<SmcKeyData>();
        let kr = unsafe {
            IOConnectCallStructMethod(
                self.conn,
                2, // kSMCHandleYPCEvent
                input as *const _ as *const c_void,
                std::mem::size_of::<SmcKeyData>(),
                &mut out as *mut _ as *mut c_void,
                &mut out_size,
            )
        };
        (kr == 0 && out.result == 0).then_some(out)
    }

    /// Reads a key and decodes it to a float, if the key exists and has a known type.
    pub fn read_f64(&self, key: &str) -> Option<f64> {
        let mut input = SmcKeyData {
            key: fourcc(key),
            data8: 9, // kSMCGetKeyInfo
            ..Default::default()
        };
        let info = self.call(&input)?.key_info;
        if info.data_size == 0 || info.data_size > 32 {
            return None;
        }
        input.key_info.data_size = info.data_size;
        input.data8 = 5; // kSMCReadKey
        let out = self.call(&input)?;
        let ty = String::from_utf8_lossy(&info.data_type.to_be_bytes()).to_string();
        decode_smc_value(&ty, &out.bytes[..info.data_size as usize])
    }

    /// Fan speeds in RPM for each present fan (index order).
    pub fn read_fans(&self) -> Vec<(String, f64)> {
        let count = self.read_f64("FNum").unwrap_or(0.0) as usize;
        (0..count.min(8))
            .filter_map(|i| {
                self.read_f64(&format!("F{i}Ac"))
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .map(|v| (format!("Fan {i}"), v))
            })
            .collect()
    }

    /// Intel-era CPU temperature keys, first plausible one wins.
    pub fn read_cpu_temp(&self) -> Option<(f64, String)> {
        for key in ["TC0P", "TC0D", "TC0E", "TC0F", "TCXC", "TC0C"] {
            if let Some(v) = self.read_f64(key) {
                if v > 5.0 && v < 130.0 {
                    return Some((v, format!("AppleSMC {key}")));
                }
            }
        }
        None
    }
}

impl Drop for Smc {
    fn drop(&mut self) {
        unsafe {
            IOServiceClose(self.conn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smc_struct_matches_kernel_layout() {
        assert_eq!(std::mem::size_of::<SmcKeyData>(), 80);
    }

    #[test]
    fn fourcc_packs_big_endian() {
        assert_eq!(fourcc("TC0P"), 0x5443_3050);
        assert_eq!(fourcc("FNum"), 0x464E_756D);
    }

    #[test]
    fn decodes_smc_types() {
        assert_eq!(decode_smc_value("sp78", &[0x2D, 0x80]), Some(45.5));
        assert_eq!(decode_smc_value("fpe2", &[0x1F, 0x40]), Some(2000.0));
        assert_eq!(decode_smc_value("ui8 ", &[2]), Some(2.0));
        assert_eq!(decode_smc_value("ui32", &[0, 0, 1, 0]), Some(256.0));
        let f = 1234.5f32.to_le_bytes();
        assert_eq!(decode_smc_value("flt ", &f), Some(1234.5));
        assert_eq!(decode_smc_value("zzzz", &[0, 0]), None);
        assert_eq!(decode_smc_value("flt ", &[0, 0]), None);
    }

    #[test]
    fn battery_parts_convert_to_percent() {
        assert_eq!(
            battery_from_parts(50, 100, false, false),
            Some(BatteryInfo { percent: 50.0, charging: false })
        );
        // Plugged in but not actively charging still counts as charging (matches Windows).
        assert_eq!(
            battery_from_parts(4000, 5000, false, true),
            Some(BatteryInfo { percent: 80.0, charging: true })
        );
        assert_eq!(battery_from_parts(10, 0, false, false), None);
        assert_eq!(battery_from_parts(-1, 100, false, false), None);
        assert_eq!(battery_from_parts(150, 100, true, false).unwrap().percent, 100.0);
    }

    #[test]
    fn cpu_temp_picker_ignores_sentinels_and_takes_hottest_die() {
        let temps = vec![
            HidTemp { name: "PMU tdie1".into(), celsius: 41.0 },
            HidTemp { name: "PMU tdie2".into(), celsius: 47.5 },
            HidTemp { name: "PMU tdie3".into(), celsius: -274.0 },
            HidTemp { name: "gas gauge battery".into(), celsius: 30.0 },
            HidTemp { name: "NAND CH0 temp".into(), celsius: 36.0 },
        ];
        let (v, src) = pick_cpu_temp(&temps).unwrap();
        assert_eq!(v, 47.5);
        assert!(src.contains("tdie2"));
        assert!(pick_cpu_temp(&temps[3..]).is_none());
    }
}
