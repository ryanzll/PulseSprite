use crate::schema::{
    classify_motherboard_fans, current_unix_timestamp, FanReading, RawTelemetrySample,
    SensorDiagnostic, TelemetrySnapshot, TemperatureReading,
};
use crate::SensorBridgeConfig;
use std::collections::BTreeMap;
use std::ffi::{c_void, CStr};
use std::io::{Read, Write};
use std::mem::size_of;
use std::net::{SocketAddr, TcpStream};
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows::core::{s, BSTR, PCWSTR, VARIANT};
use windows::Win32::Foundation::{
    CloseHandle, FreeLibrary, ERROR_SUCCESS, FILETIME, HMODULE, MAX_PATH, RPC_E_CHANGED_MODE,
};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetSystemTimes, OpenProcessToken};
use windows::Win32::System::Variant::{VariantChangeType, VariantClear, VAR_CHANGE_FLAGS, VT_BSTR, VT_R8};
use windows::Win32::System::Wmi::{
    IWbemLocator, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
    WBEM_INFINITE,
};

type PdhQueryHandle = isize;
type PdhCounterHandle = isize;

const RPC_C_AUTHN_WINNT: u32 = 10;
const PDH_MORE_DATA_STATUS: u32 = 0x800007D2;
const PDH_INVALID_DATA_STATUS: u32 = 0xC0000BC6;
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_sys_times() -> Option<(u64, u64, u64)> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) };
    if ok.is_ok() {
        Some((
            filetime_to_u64(idle),
            filetime_to_u64(kernel),
            filetime_to_u64(user),
        ))
    } else {
        None
    }
}

fn is_process_elevated() -> bool {
    unsafe {
        let mut token = windows::Win32::Foundation::HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elevation as *mut _ as *mut c_void),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        let _ = CloseHandle(token);
        ok.is_ok() && elevation.TokenIsElevated != 0
    }
}

fn read_net_octets() -> Result<(u64, u64, usize), String> {
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = null_mut();
        let err = GetIfTable2(&mut table_ptr);
        if err != ERROR_SUCCESS || table_ptr.is_null() {
            return Err(format!("GetIfTable2 failed: {:?}", err));
        }

        let rows = std::slice::from_raw_parts(
            (*table_ptr).Table.as_ptr(),
            (*table_ptr).NumEntries as usize,
        );

        let mut in_octets = 0u64;
        let mut out_octets = 0u64;
        let mut active_hw_ifaces = 0usize;

        for row in rows {
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            if row.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            // Bit 0 of InterfaceAndOperStatusFlags._bitfield is HardwareInterface.
            // Filtering on HardwareInterface avoids double-counting WFP/QoS miniports.
            let is_hardware = (row.InterfaceAndOperStatusFlags._bitfield & 0x01) != 0;
            if !is_hardware {
                continue;
            }
            in_octets = in_octets.saturating_add(row.InOctets);
            out_octets = out_octets.saturating_add(row.OutOctets);
            active_hw_ifaces += 1;
        }

        FreeMibTable(table_ptr as *const c_void);
        Ok((in_octets, out_octets, active_hw_ifaces))
    }
}

struct PdhState {
    query: PdhQueryHandle,
    disk_time_counter: Option<PdhCounterHandle>,
    disk_read_counter: Option<PdhCounterHandle>,
    disk_write_counter: Option<PdhCounterHandle>,
    gpu_engine_counter: Option<PdhCounterHandle>,
    thermal_hp_counter: Option<PdhCounterHandle>,
    thermal_std_counter: Option<PdhCounterHandle>,
    init_diagnostics: Vec<SensorDiagnostic>,
}

impl PdhState {
    fn new() -> Self {
        let mut init_diagnostics = Vec::new();
        let mut query: PdhQueryHandle = 0;
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        if status != 0 {
            init_diagnostics.push(SensorDiagnostic {
                sensor: "pdh".to_string(),
                backend: "PdhOpenQueryW".to_string(),
                available: false,
                detail: format!("PdhOpenQueryW failed: 0x{status:08X}"),
            });
            return Self {
                query: 0,
                disk_time_counter: None,
                disk_read_counter: None,
                disk_write_counter: None,
                gpu_engine_counter: None,
                thermal_hp_counter: None,
                thermal_std_counter: None,
                init_diagnostics,
            };
        }

        let add_counter = |path: &str| -> Result<PdhCounterHandle, u32> {
            let wide = to_wide(path);
            let mut counter: PdhCounterHandle = 0;
            let st = unsafe { PdhAddEnglishCounterW(query, PCWSTR(wide.as_ptr()), 0, &mut counter) };
            if st == 0 {
                Ok(counter)
            } else {
                Err(st)
            }
        };

        let disk_time_counter = match add_counter(r"\PhysicalDisk(_Total)\% Disk Time") {
            Ok(c) => Some(c),
            Err(e) => {
                init_diagnostics.push(SensorDiagnostic {
                    sensor: "disk.usage".to_string(),
                    backend: r"PDH \PhysicalDisk(_Total)\% Disk Time".to_string(),
                    available: false,
                    detail: format!("PdhAddEnglishCounterW failed: 0x{e:08X}"),
                });
                None
            }
        };
        let disk_read_counter = add_counter(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec").ok();
        let disk_write_counter = add_counter(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec").ok();

        let gpu_engine_counter = match add_counter(r"\GPU Engine(*)\Utilization Percentage") {
            Ok(c) => Some(c),
            Err(e) => {
                init_diagnostics.push(SensorDiagnostic {
                    sensor: "gpu.usage".to_string(),
                    backend: r"PDH \GPU Engine(*)\Utilization Percentage".to_string(),
                    available: false,
                    detail: format!("PdhAddEnglishCounterW failed: 0x{e:08X}"),
                });
                None
            }
        };

        let thermal_hp_counter =
            match add_counter(r"\Thermal Zone Information(*)\High Precision Temperature") {
                Ok(c) => Some(c),
                Err(e) => {
                    init_diagnostics.push(SensorDiagnostic {
                        sensor: "temp.cpu".to_string(),
                        backend: r"PDH \Thermal Zone Information(*)\High Precision Temperature"
                            .to_string(),
                        available: false,
                        detail: format!("PdhAddEnglishCounterW failed: 0x{e:08X}"),
                    });
                    None
                }
            };

        let thermal_std_counter = match add_counter(r"\Thermal Zone Information(*)\Temperature") {
            Ok(c) => Some(c),
            Err(e) => {
                init_diagnostics.push(SensorDiagnostic {
                    sensor: "temp.cpu".to_string(),
                    backend: r"PDH \Thermal Zone Information(*)\Temperature".to_string(),
                    available: false,
                    detail: format!("PdhAddEnglishCounterW failed: 0x{e:08X}"),
                });
                None
            }
        };

        // Prime rate-based PDH counters once.
        let collect_status = unsafe { PdhCollectQueryData(query) };
        if collect_status != 0 {
            init_diagnostics.push(SensorDiagnostic {
                sensor: "pdh".to_string(),
                backend: "PdhCollectQueryData (prime)".to_string(),
                available: false,
                detail: format!("Prime PdhCollectQueryData status: 0x{collect_status:08X}"),
            });
        }

        Self {
            query,
            disk_time_counter,
            disk_read_counter,
            disk_write_counter,
            gpu_engine_counter,
            thermal_hp_counter,
            thermal_std_counter,
            init_diagnostics,
        }
    }

    fn collect(&self) -> Result<(), u32> {
        if self.query == 0 {
            return Err(0xFFFFFFFF);
        }
        let st = unsafe { PdhCollectQueryData(self.query) };
        if st == 0 {
            Ok(())
        } else {
            Err(st)
        }
    }

    fn read_double(counter: PdhCounterHandle) -> Result<f64, u32> {
        let mut val = PDH_FMT_COUNTERVALUE::default();
        let st = unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut val) };
        if st != 0 {
            return Err(st);
        }
        if val.CStatus != 0 && val.CStatus != 1 {
            // PDH_CSTATUS_VALID_DATA (0) / PDH_CSTATUS_NEW_DATA (1)
            return Err(val.CStatus);
        }
        let v = unsafe { val.Anonymous.doubleValue };
        if v.is_finite() {
            Ok(v)
        } else {
            Err(PDH_INVALID_DATA_STATUS)
        }
    }

    fn read_double_array(counter: PdhCounterHandle) -> Result<Vec<(String, f64)>, u32> {
        let mut buf_size = 0u32;
        let mut item_count = 0u32;
        let st = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                None,
            )
        };
        if st == 0 || item_count == 0 || buf_size == 0 {
            if st == 0 {
                return Ok(Vec::new());
            }
            return Err(st);
        }
        if st != PDH_MORE_DATA_STATUS {
            return Err(st);
        }

        let elem_size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let cap = (buf_size as usize).div_ceil(elem_size);
        let mut buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W> = vec![Default::default(); cap];
        let st2 = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut buf_size,
                &mut item_count,
                Some(buffer.as_mut_ptr()),
            )
        };
        if st2 != 0 {
            return Err(st2);
        }

        let count = (item_count as usize).min(buffer.len());
        let mut out = Vec::with_capacity(count);
        for item in &buffer[..count] {
            let cstatus = item.FmtValue.CStatus;
            if cstatus != 0 && cstatus != 1 {
                continue;
            }
            let val = unsafe { item.FmtValue.Anonymous.doubleValue };
            if !val.is_finite() {
                continue;
            }
            let name = if item.szName.is_null() {
                String::new()
            } else {
                unsafe { item.szName.to_string().unwrap_or_default() }
            };
            out.push((name, val));
        }
        Ok(out)
    }
}

impl Drop for PdhState {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new_multithreaded() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self { should_uninit: true })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(format!("CoInitializeEx failed: 0x{:08X}", hr.0 as u32))
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[derive(Debug, Clone)]
struct WmiRow {
    fields: BTreeMap<String, WmiValue>,
}

#[derive(Debug, Clone)]
enum WmiValue {
    Number(f64),
    Text(String),
}

fn variant_to_wmi_value(var: &VARIANT) -> Option<WmiValue> {
    if let Ok(val) = f64::try_from(var) {
        if val.is_finite() {
            return Some(WmiValue::Number(val));
        }
    }
    if let Ok(val) = u64::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(val) = i64::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(val) = u32::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(val) = i32::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(val) = u16::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(val) = i16::try_from(var) {
        return Some(WmiValue::Number(val as f64));
    }
    if let Ok(bstr) = BSTR::try_from(var) {
        return Some(WmiValue::Text(bstr.to_string()));
    }
    unsafe {
        let mut num_var = VARIANT::default();
        if VariantChangeType(&mut num_var, var, VAR_CHANGE_FLAGS(0), VT_R8).is_ok() {
            let parsed = f64::try_from(&num_var).ok();
            let _ = VariantClear(&mut num_var);
            if let Some(val) = parsed {
                if val.is_finite() {
                    return Some(WmiValue::Number(val));
                }
            }
        }
        let mut str_var = VARIANT::default();
        if VariantChangeType(&mut str_var, var, VAR_CHANGE_FLAGS(0), VT_BSTR).is_ok() {
            let parsed = BSTR::try_from(&str_var).ok().map(|b| b.to_string());
            let _ = VariantClear(&mut str_var);
            if let Some(s) = parsed {
                return Some(WmiValue::Text(s));
            }
        }
    }
    None
}

fn query_wmi(namespace: &str, wql: &str, props: &[&str]) -> Result<Vec<WmiRow>, String> {
    let _com = ComGuard::new_multithreaded()?;
    unsafe {
        let locator: IWbemLocator =
            CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).map_err(|e| {
                format!("CoCreateInstance(WbemLocator) failed: 0x{:08X}", e.code().0 as u32)
            })?;

        let ns_bstr = BSTR::from(namespace);
        let services = locator
            .ConnectServer(&ns_bstr, &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)
            .map_err(|e| format!("ConnectServer({namespace}) failed: 0x{:08X}", e.code().0 as u32))?;

        let _ = CoSetProxyBlanket(
            &services,
            RPC_C_AUTHN_WINNT,
            0,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        );

        let wql_lang = BSTR::from("WQL");
        let query_bstr = BSTR::from(wql);
        let enumerator = services
            .ExecQuery(
                &wql_lang,
                &query_bstr,
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )
            .map_err(|e| format!("ExecQuery({wql}) failed: 0x{:08X}", e.code().0 as u32))?;

        let mut rows = Vec::new();
        loop {
            let mut objs = [None; 1];
            let mut returned = 0u32;
            let hr = enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned);
            if let Some(obj) = objs[0].take() {
                let mut fields = BTreeMap::new();
                for prop in props {
                    let prop_wide = to_wide(prop);
                    let mut val = VARIANT::default();
                    if obj
                        .Get(PCWSTR(prop_wide.as_ptr()), 0, &mut val, None, None)
                        .is_ok()
                    {
                        if let Some(parsed) = variant_to_wmi_value(&val) {
                            fields.insert((*prop).to_string(), parsed);
                        }
                        let _ = VariantClear(&mut val);
                    }
                }
                rows.push(WmiRow { fields });
            }
            if hr.is_err() || returned == 0 {
                break;
            }
        }
        Ok(rows)
    }
}

struct NvmlProbe {
    module: HMODULE,
    init_fn: unsafe extern "C" fn() -> i32,
    shutdown_fn: unsafe extern "C" fn() -> i32,
    get_count_fn: unsafe extern "C" fn(*mut u32) -> i32,
    get_handle_fn: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32,
    get_temp_fn: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    get_fan_fn: Option<unsafe extern "C" fn(*mut c_void, *mut u32) -> i32>,
    get_name_fn: Option<unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32>,
}

unsafe impl Send for NvmlProbe {}
unsafe impl Sync for NvmlProbe {}

impl NvmlProbe {
    fn try_load() -> Result<Self, String> {
        let wide = to_wide("nvml.dll");
        let module = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }
            .map_err(|e| format!("LoadLibraryW(nvml.dll) unavailable: 0x{:08X}", e.code().0 as u32))?;

        unsafe {
            let init_sym = GetProcAddress(module, s!("nvmlInit_v2"))
                .or_else(|| GetProcAddress(module, s!("nvmlInit")));
            let shutdown_sym = GetProcAddress(module, s!("nvmlShutdown"));
            let count_sym = GetProcAddress(module, s!("nvmlDeviceGetCount_v2"))
                .or_else(|| GetProcAddress(module, s!("nvmlDeviceGetCount")));
            let handle_sym = GetProcAddress(module, s!("nvmlDeviceGetHandleByIndex_v2"))
                .or_else(|| GetProcAddress(module, s!("nvmlDeviceGetHandleByIndex")));
            let temp_sym = GetProcAddress(module, s!("nvmlDeviceGetTemperature"));
            let fan_sym = GetProcAddress(module, s!("nvmlDeviceGetFanSpeed"));
            let name_sym = GetProcAddress(module, s!("nvmlDeviceGetName"));

            match (init_sym, shutdown_sym, count_sym, handle_sym, temp_sym) {
                (Some(i), Some(s_fn), Some(c), Some(h), Some(t)) => {
                    let init_fn: unsafe extern "C" fn() -> i32 = std::mem::transmute(i);
                    let shutdown_fn: unsafe extern "C" fn() -> i32 = std::mem::transmute(s_fn);
                    let rc = init_fn();
                    if rc != 0 {
                        let _ = FreeLibrary(module);
                        return Err(format!("nvmlInit_v2 returned error code {rc}"));
                    }
                    Ok(Self {
                        module,
                        init_fn,
                        shutdown_fn,
                        get_count_fn: std::mem::transmute(c),
                        get_handle_fn: std::mem::transmute(h),
                        get_temp_fn: std::mem::transmute(t),
                        get_fan_fn: fan_sym.map(|f| std::mem::transmute(f)),
                        get_name_fn: name_sym.map(|f| std::mem::transmute(f)),
                    })
                }
                _ => {
                    let _ = FreeLibrary(module);
                    Err("nvml.dll missing required exports".to_string())
                }
            }
        }
    }

    fn read(&self) -> Vec<(String, Option<f64>, Option<u32>)> {
        let mut results = Vec::new();
        let mut count = 0u32;
        if unsafe { (self.get_count_fn)(&mut count) } != 0 || count == 0 {
            return results;
        }
        for idx in 0..count {
            let mut dev: *mut c_void = null_mut();
            if unsafe { (self.get_handle_fn)(idx, &mut dev) } != 0 || dev.is_null() {
                continue;
            }
            let mut label = format!("NVIDIA GPU {idx}");
            if let Some(get_name) = self.get_name_fn {
                let mut buf = [0u8; 96];
                if unsafe { get_name(dev, buf.as_mut_ptr(), buf.len() as u32) } == 0 {
                    if let Ok(cstr) = CStr::from_bytes_until_nul(&buf) {
                        if let Ok(s) = cstr.to_str() {
                            if !s.trim().is_empty() {
                                label = s.to_string();
                            }
                        }
                    }
                }
            }
            let mut temp = 0u32;
            let temp_c = if unsafe { (self.get_temp_fn)(dev, 0, &mut temp) } == 0 {
                Some(temp as f64)
            } else {
                None
            };
            let fan_pct = self.get_fan_fn.and_then(|get_fan| {
                let mut pct = 0u32;
                if unsafe { get_fan(dev, &mut pct) } == 0 {
                    Some(pct)
                } else {
                    None
                }
            });
            results.push((label, temp_c, fan_pct));
        }
        let _ = self.init_fn;
        results
    }
}

impl Drop for NvmlProbe {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown_fn)();
            let _ = FreeLibrary(self.module);
        }
    }
}

fn check_dll_export(dll_name: &str, symbol: Option<&'static std::ffi::CStr>) -> (bool, String) {
    let wide = to_wide(dll_name);
    match unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) } {
        Ok(hmod) => {
            let export_ok = if let Some(sym) = symbol {
                unsafe {
                    GetProcAddress(hmod, windows::core::PCSTR(sym.as_ptr() as *const u8)).is_some()
                }
            } else {
                true
            };
            unsafe {
                let _ = FreeLibrary(hmod);
            }
            (
                true,
                format!("loaded ok; primary export present={export_ok}"),
            )
        }
        Err(e) => (false, format!("not present (0x{:08X})", e.code().0 as u32)),
    }
}

#[derive(Debug, Clone, Default)]
struct ExternalSensors {
    fans: Vec<(String, String, u32, &'static str)>,
    temps: Vec<(String, String, f64, &'static str)>,
}

fn read_cstr_slice(slice: &[u8]) -> String {
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let bytes: [u8; 4] = buf.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn read_f64_le(buf: &[u8], off: usize) -> Option<f64> {
    let bytes: [u8; 8] = buf.get(off..off + 8)?.try_into().ok()?;
    Some(f64::from_le_bytes(bytes))
}

fn hwinfo_shm_total_bytes(header: &[u8]) -> Option<usize> {
    if header.len() < 44 || &header[0..4] != b"HWiS" {
        return None;
    }
    let sensor_off = read_u32_le(header, 20)? as usize;
    let sensor_size = read_u32_le(header, 24)? as usize;
    let sensor_count = read_u32_le(header, 28)? as usize;
    let reading_off = read_u32_le(header, 32)? as usize;
    let reading_size = read_u32_le(header, 36)? as usize;
    let reading_count = read_u32_le(header, 40)? as usize;

    let end_sensors = sensor_off.checked_add(sensor_size.checked_mul(sensor_count)?)?;
    let end_readings = reading_off.checked_add(reading_size.checked_mul(reading_count)?)?;
    let total = end_sensors.max(end_readings).max(44);
    const MAX_SHM_BYTES: usize = 16 * 1024 * 1024;
    if total > MAX_SHM_BYTES {
        return None;
    }
    Some(total)
}

fn parse_hwinfo_shm_bytes(buf: &[u8]) -> Option<ExternalSensors> {
    if buf.len() < 44 || &buf[0..4] != b"HWiS" {
        return None;
    }
    let sensor_off = read_u32_le(buf, 20)? as usize;
    let sensor_size = read_u32_le(buf, 24)? as usize;
    let sensor_count = read_u32_le(buf, 28)? as usize;
    let reading_off = read_u32_le(buf, 32)? as usize;
    let reading_size = read_u32_le(buf, 36)? as usize;
    let reading_count = read_u32_le(buf, 40)? as usize;

    let mut sensor_names = Vec::with_capacity(sensor_count);
    if sensor_size >= 264 {
        for i in 0..sensor_count {
            let base = sensor_off.saturating_add(i.saturating_mul(sensor_size));
            if base + 264 > buf.len() {
                break;
            }
            let user = read_cstr_slice(&buf[base + 136..base + 264]);
            let name = if user.is_empty() {
                read_cstr_slice(&buf[base + 8..base + 136])
            } else {
                user
            };
            sensor_names.push(name);
        }
    }

    let mut out = ExternalSensors::default();
    if reading_size >= 292 {
        for i in 0..reading_count {
            let base = reading_off.saturating_add(i.saturating_mul(reading_size));
            if base + 292 > buf.len() {
                break;
            }
            let r_type = read_u32_le(buf, base)?;
            let sensor_idx = read_u32_le(buf, base + 4)? as usize;
            let user_lbl = read_cstr_slice(&buf[base + 140..base + 268]);
            let label = if user_lbl.is_empty() {
                read_cstr_slice(&buf[base + 12..base + 140])
            } else {
                user_lbl
            };
            let value = read_f64_le(buf, base + 284)?;
            if !value.is_finite() {
                continue;
            }
            let sensor_name = sensor_names
                .get(sensor_idx)
                .cloned()
                .unwrap_or_default();

            if r_type == 3 && (0.0..=20_000.0).contains(&value) {
                out.fans
                    .push((sensor_name, label, value.round() as u32, "HWiNFO64"));
            } else if r_type == 1 && (5.0..=125.0).contains(&value) {
                out.temps.push((sensor_name, label, value, "HWiNFO64"));
            }
        }
    }
    Some(out)
}

fn read_hwinfo_shm() -> Result<ExternalSensors, String> {
    const MAP_NAMES: [&str; 2] = [r"Global\HWiNFO_SENS_SM2", r"Local\HWiNFO_SENS_SM2"];
    let mut last_err = String::new();
    for map_name in MAP_NAMES {
        let wide = to_wide(map_name);
        let h_map = match unsafe { OpenFileMappingW(FILE_MAP_READ.0, false, PCWSTR(wide.as_ptr())) } {
            Ok(h) => h,
            Err(e) => {
                last_err = format!("{map_name} unavailable (0x{:08X})", e.code().0 as u32);
                continue;
            }
        };

        let hdr_view = unsafe { MapViewOfFile(h_map, FILE_MAP_READ, 0, 0, 44) };
        if hdr_view.Value.is_null() {
            unsafe {
                let _ = CloseHandle(h_map);
            }
            return Err(format!("MapViewOfFile({map_name}, 44) returned null"));
        }
        let hdr_slice = unsafe { std::slice::from_raw_parts(hdr_view.Value as *const u8, 44) };
        let total_opt = hwinfo_shm_total_bytes(hdr_slice);
        unsafe {
            let _ = UnmapViewOfFile(hdr_view);
        }

        let Some(total) = total_opt else {
            unsafe {
                let _ = CloseHandle(h_map);
            }
            return Err(format!("{map_name} invalid header or unsupported size"));
        };

        let full_view = unsafe { MapViewOfFile(h_map, FILE_MAP_READ, 0, 0, total) };
        if full_view.Value.is_null() {
            unsafe {
                let _ = CloseHandle(h_map);
            }
            return Err(format!("MapViewOfFile({map_name}, {total}) returned null"));
        }
        let full_slice = unsafe { std::slice::from_raw_parts(full_view.Value as *const u8, total) };
        let parsed = parse_hwinfo_shm_bytes(full_slice);
        unsafe {
            let _ = UnmapViewOfFile(full_view);
            let _ = CloseHandle(h_map);
        }

        return parsed.ok_or_else(|| format!("{map_name} parse failed"));
    }
    Err(last_err)
}

fn read_ohm_lhm_wmi(namespace: &str, source_label: &'static str) -> Result<ExternalSensors, String> {
    let rows = query_wmi(
        namespace,
        "SELECT Name, Parent, SensorType, Value FROM Sensor WHERE SensorType = 'Fan' OR SensorType = 'Temperature'",
        &["Name", "Parent", "SensorType", "Value"],
    )?;
    let mut out = ExternalSensors::default();
    for row in rows {
        let Some(WmiValue::Text(st)) = row.fields.get("SensorType") else {
            continue;
        };
        let Some(WmiValue::Number(val)) = row.fields.get("Value") else {
            continue;
        };
        if !val.is_finite() {
            continue;
        }
        let name = match row.fields.get("Name") {
            Some(WmiValue::Text(s)) => s.clone(),
            _ => "Sensor".to_string(),
        };
        let parent = match row.fields.get("Parent") {
            Some(WmiValue::Text(s)) => s.clone(),
            _ => String::new(),
        };
        if st.eq_ignore_ascii_case("Fan") && (0.0..=20_000.0).contains(val) {
            out.fans.push((parent, name, val.round() as u32, source_label));
        } else if st.eq_ignore_ascii_case("Temperature") && (5.0..=125.0).contains(val) {
            out.temps.push((parent, name, *val, source_label));
        }
    }
    Ok(out)
}

fn pick_external_cpu_temp(temps: &[(String, String, f64, &'static str)]) -> Option<(f64, String)> {
    const PRIORITY_PATTERNS: [&[&str]; 3] = [
        &["cpu package", "tctl/tdie", "core max", "cpu (tctl"],
        &["cpu", "package", "tdie", "tctl", "core"],
        &[],
    ];
    for pats in PRIORITY_PATTERNS {
        for (parent, label, val, src) in temps {
            let pl = parent.to_ascii_lowercase();
            let ll = label.to_ascii_lowercase();
            if pl.contains("gpu")
                || ll.contains("gpu")
                || pl.contains("nvme")
                || ll.contains("drive")
                || ll.contains("ssd")
            {
                continue;
            }
            if pats.is_empty() || pats.iter().any(|p| ll.contains(p) || pl.contains(p)) {
                return Some((*val, format!("{src} ({label})")));
            }
        }
    }
    None
}

fn pick_external_gpu_temp(temps: &[(String, String, f64, &'static str)]) -> Option<(f64, String)> {
    for (parent, label, val, src) in temps {
        let pl = parent.to_ascii_lowercase();
        let ll = label.to_ascii_lowercase();
        if (pl.contains("gpu")
            || ll.contains("gpu")
            || pl.contains("nvidia")
            || pl.contains("radeon")
            || pl.contains("geforce"))
            && !ll.contains("hot spot")
        {
            return Some((*val, format!("{src} ({label})")));
        }
    }
    for (parent, label, val, src) in temps {
        let pl = parent.to_ascii_lowercase();
        let ll = label.to_ascii_lowercase();
        if pl.contains("gpu") || ll.contains("gpu") {
            return Some((*val, format!("{src} ({label})")));
        }
    }
    None
}

fn decode_http_body(raw: &[u8]) -> Option<Vec<u8>> {
    let hdr_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let header_str = std::str::from_utf8(&raw[..hdr_end]).ok()?;
    let status_line = header_str.lines().next()?;
    if !status_line.contains("200") {
        return None;
    }
    let body = &raw[hdr_end + 4..];
    let is_chunked = header_str.lines().any(|l| {
        let low = l.to_ascii_lowercase();
        low.starts_with("transfer-encoding:") && low.contains("chunked")
    });
    if !is_chunked {
        return Some(body.to_vec());
    }

    let mut decoded = Vec::new();
    let mut pos = 0usize;
    while pos < body.len() {
        let rel_crlf = body[pos..].windows(2).position(|w| w == b"\r\n")?;
        let line_bytes = &body[pos..pos + rel_crlf];
        let line_str = std::str::from_utf8(line_bytes).ok()?.trim();
        let hex_part = line_str.split(';').next()?.trim();
        let chunk_len = usize::from_str_radix(hex_part, 16).ok()?;
        pos += rel_crlf + 2;
        if chunk_len == 0 {
            break;
        }
        let chunk_end = pos.checked_add(chunk_len)?;
        if chunk_end > body.len() {
            break;
        }
        decoded.extend_from_slice(&body[pos..chunk_end]);
        pos = chunk_end;
        if body.get(pos..pos + 2) == Some(b"\r\n") {
            pos += 2;
        }
    }
    Some(decoded)
}

fn parse_leading_f64(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let mut token = String::new();
    let mut seen_digit = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            token.push(ch);
            seen_digit = true;
        } else if (ch == '.' || ch == ',') && seen_digit && !token.contains('.') {
            token.push('.');
        } else if (ch == '-' || ch == '+') && token.is_empty() {
            token.push(ch);
        } else if seen_digit {
            break;
        }
    }
    if !seen_digit {
        return None;
    }
    let val = token.parse::<f64>().ok()?;
    if val.is_finite() {
        Some(val)
    } else {
        None
    }
}

fn collect_lhm_http_node(
    node: &serde_json::Value,
    hardware_name: &str,
    group_name: &str,
    out: &mut ExternalSensors,
) {
    let text = node.get("Text").and_then(|v| v.as_str()).unwrap_or("").trim();
    let children = node
        .get("Children")
        .and_then(|v| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if children.is_empty() {
        let val_str = node.get("Value").and_then(|v| v.as_str()).unwrap_or("");
        let Some(val) = parse_leading_f64(val_str) else {
            return;
        };
        let sensor_id = node
            .get("SensorId")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let sensor_type = node.get("Type").and_then(|v| v.as_str()).unwrap_or("");
        let id_low = sensor_id.to_ascii_lowercase();
        let val_low = val_str.to_ascii_lowercase();

        let is_fan = sensor_type.eq_ignore_ascii_case("Fan")
            || id_low.contains("/fan/")
            || val_low.contains("rpm")
            || group_name.eq_ignore_ascii_case("Fans");
        let is_temp = sensor_type.eq_ignore_ascii_case("Temperature")
            || id_low.contains("/temperature/")
            || val_str.contains("°C")
            || val_low.ends_with(" c")
            || group_name.eq_ignore_ascii_case("Temperatures");

        let parent = if sensor_id.is_empty() {
            hardware_name.to_string()
        } else {
            format!("{sensor_id} {hardware_name}")
        };
        let label = if text.is_empty() { "Sensor" } else { text }.to_string();

        if is_fan && (0.0..=20_000.0).contains(&val) {
            out.fans
                .push((parent, label, val.round() as u32, "LibreHardwareMonitor HTTP"));
        } else if is_temp && (5.0..=125.0).contains(&val) {
            out.temps
                .push((parent, label, val, "LibreHardwareMonitor HTTP"));
        }
        return;
    }

    let is_group = matches!(
        text.to_ascii_lowercase().as_str(),
        "temperatures"
            | "fans"
            | "controls"
            | "voltages"
            | "clocks"
            | "load"
            | "powers"
            | "data"
            | "factors"
            | "levels"
            | "throughput"
    );
    let next_group = if is_group { text } else { group_name };
    let next_hw = if !is_group
        && !text.is_empty()
        && node.get("SensorId").and_then(|v| v.as_str()).unwrap_or("").is_empty()
    {
        text
    } else {
        hardware_name
    };

    for child in children {
        collect_lhm_http_node(child, next_hw, next_group, out);
    }
}

fn parse_lhm_http_json(json_bytes: &[u8]) -> Result<ExternalSensors, String> {
    let root: serde_json::Value =
        serde_json::from_slice(json_bytes).map_err(|e| format!("LHM JSON parse error: {e}"))?;
    let mut out = ExternalSensors::default();
    collect_lhm_http_node(&root, "", "", &mut out);
    Ok(out)
}

fn http_get_loopback(port: u16, path: &str, label: &str) -> Result<Vec<u8>, String> {
    let addr: SocketAddr = format!("127.0.0.1:{port}")
        .parse()
        .map_err(|e| format!("invalid {label} socket addr: {e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(120))
        .map_err(|e| format!("127.0.0.1:{port} unreachable ({e})"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("{label} HTTP write failed: {e}"))?;

    let mut raw = Vec::with_capacity(64 * 1024);
    let mut chunk = [0u8; 8192];
    const MAX_HTTP_BYTES: usize = 4 * 1024 * 1024;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if raw.len() + n > MAX_HTTP_BYTES {
                    return Err(format!("{label} HTTP response exceeded 4 MiB"));
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) && !raw.is_empty() =>
            {
                break;
            }
            Err(e) => return Err(format!("{label} HTTP read failed: {e}")),
        }
    }
    decode_http_body(&raw)
        .ok_or_else(|| format!("{label} HTTP response missing 200 status or body"))
}

fn read_lhm_http(port: u16) -> Result<ExternalSensors, String> {
    let body = http_get_loopback(port, "/data.json", "LHM")?;
    parse_lhm_http_json(&body)
}

fn parse_helper_http_json(json_bytes: &[u8]) -> Result<ExternalSensors, String> {
    let root: serde_json::Value =
        serde_json::from_slice(json_bytes).map_err(|e| format!("Helper JSON parse error: {e}"))?;
    let mut out = ExternalSensors::default();
    if let Some(fans) = root.get("fans").and_then(|v| v.as_array()) {
        for item in fans {
            let parent = item
                .get("parent")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let label = item
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("Fan")
                .to_string();
            if let Some(rpm) = item.get("rpm").and_then(|v| v.as_u64()) {
                if rpm <= 20_000 {
                    out.fans
                        .push((parent, label, rpm as u32, "PulseSpriteSensorHelper (PawnIO)"));
                }
            }
        }
    }
    if let Some(temps) = root.get("temps").and_then(|v| v.as_array()) {
        for item in temps {
            let parent = item
                .get("parent")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let label = item
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("Temperature")
                .to_string();
            if let Some(val) = item.get("value_c").and_then(|v| v.as_f64()) {
                if val.is_finite() && (5.0..=125.0).contains(&val) {
                    out.temps
                        .push((parent, label, val, "PulseSpriteSensorHelper (PawnIO)"));
                }
            }
        }
    }
    Ok(out)
}

fn read_helper_http(port: u16) -> Result<ExternalSensors, String> {
    let body = http_get_loopback(port, "/sensors.json", "Helper")?;
    parse_helper_http_json(&body)
}

/// Probes whether any external sensor server is currently online on Windows.
pub fn probe_external_sensor_server(http_port: u16) -> Option<String> {
    if let Ok(hw) = read_hwinfo_shm() {
        if !hw.fans.is_empty() || !hw.temps.is_empty() {
            return Some("HWiNFO64 Shared Memory".to_string());
        }
    }
    if let Ok(s) = read_lhm_http(http_port) {
        if !s.fans.is_empty() || !s.temps.is_empty() {
            return Some(format!("LibreHardwareMonitor HTTP (127.0.0.1:{http_port})"));
        }
    }
    if let Ok(s) = read_ohm_lhm_wmi(r"root\LibreHardwareMonitor", "LibreHardwareMonitor") {
        if !s.fans.is_empty() || !s.temps.is_empty() {
            return Some("LibreHardwareMonitor WMI".to_string());
        }
    }
    if let Ok(s) = read_ohm_lhm_wmi(r"root\OpenHardwareMonitor", "OpenHardwareMonitor") {
        if !s.fans.is_empty() || !s.temps.is_empty() {
            return Some("OpenHardwareMonitor WMI".to_string());
        }
    }
    None
}

pub struct WindowsTelemetryCollector {
    elevated: bool,
    prev_sys_times: Option<(u64, u64, u64)>,
    prev_net: Option<(u64, u64, Instant)>,
    pdh: PdhState,
    wmi_acpi_thermal_supported: bool,
    wmi_acpi_probe_detail: String,
    wmi_win32_fan_supported: bool,
    wmi_cimv2_probe_diagnostics: Vec<SensorDiagnostic>,
    bridge_config: SensorBridgeConfig,
    lhm_http_available: bool,
    last_lhm_http_probe: Instant,
    lhm_wmi_available: bool,
    ohm_wmi_available: bool,
    last_ext_wmi_probe: Instant,
    helper_http_available: bool,
    last_helper_http_probe: Instant,
    nvml: Option<NvmlProbe>,
    vendor_diagnostics: Vec<SensorDiagnostic>,
}

impl WindowsTelemetryCollector {
    pub fn new() -> Self {
        let elevated = is_process_elevated();
        let prev_sys_times = read_sys_times();
        let prev_net = read_net_octets()
            .ok()
            .map(|(rx, tx, _)| (rx, tx, Instant::now()));
        let pdh = PdhState::new();

        // One-time WMI unprivileged probes
        let (wmi_acpi_thermal_supported, wmi_acpi_probe_detail) = match query_wmi(
            r"root\WMI",
            "SELECT InstanceName, CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
            &["InstanceName", "CurrentTemperature"],
        ) {
            Ok(rows) if !rows.is_empty() => {
                (true, format!("{} thermal zone row(s) readable unprivileged", rows.len()))
            }
            Ok(_) => (false, "query returned 0 rows".to_string()),
            Err(err) => (false, err),
        };

        let mut wmi_cimv2_probe_diagnostics = Vec::new();
        let wmi_win32_fan_supported = match query_wmi(
            r"root\CIMV2",
            "SELECT Name, DesiredSpeed FROM Win32_Fan",
            &["Name", "DesiredSpeed"],
        ) {
            Ok(rows) => {
                let has_rows = !rows.is_empty();
                wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                    sensor: "fan.cpu".to_string(),
                    backend: r"WMI root\CIMV2 Win32_Fan".to_string(),
                    available: has_rows,
                    detail: format!("returned {} row(s)", rows.len()),
                });
                has_rows
            }
            Err(err) => {
                wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                    sensor: "fan.cpu".to_string(),
                    backend: r"WMI root\CIMV2 Win32_Fan".to_string(),
                    available: false,
                    detail: err,
                });
                false
            }
        };

        match query_wmi(
            r"root\CIMV2",
            "SELECT Name, CurrentReading FROM Win32_TemperatureProbe",
            &["Name", "CurrentReading"],
        ) {
            Ok(rows) => wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                sensor: "temp.cpu".to_string(),
                backend: r"WMI root\CIMV2 Win32_TemperatureProbe".to_string(),
                available: !rows.is_empty(),
                detail: format!("returned {} row(s)", rows.len()),
            }),
            Err(err) => wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                sensor: "temp.cpu".to_string(),
                backend: r"WMI root\CIMV2 Win32_TemperatureProbe".to_string(),
                available: false,
                detail: err,
            }),
        }

        let bridge_config = SensorBridgeConfig::default();
        let lhm_http_available = read_lhm_http(bridge_config.external_http_port)
            .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
        let lhm_wmi_available = read_ohm_lhm_wmi(r"root\LibreHardwareMonitor", "LibreHardwareMonitor")
            .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
        let ohm_wmi_available = read_ohm_lhm_wmi(r"root\OpenHardwareMonitor", "OpenHardwareMonitor")
            .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());

        let mut vendor_diagnostics = Vec::new();
        let nvml = match NvmlProbe::try_load() {
            Ok(probe) => {
                vendor_diagnostics.push(SensorDiagnostic {
                    sensor: "temp.gpu".to_string(),
                    backend: "NVML (nvml.dll)".to_string(),
                    available: true,
                    detail: "nvmlInit_v2 succeeded".to_string(),
                });
                Some(probe)
            }
            Err(err) => {
                vendor_diagnostics.push(SensorDiagnostic {
                    sensor: "temp.gpu".to_string(),
                    backend: "NVML (nvml.dll)".to_string(),
                    available: false,
                    detail: err,
                });
                None
            }
        };

        let (igcl_loaded, igcl_detail) = check_dll_export("ControlLib.dll", Some(c"ctlInit"));
        vendor_diagnostics.push(SensorDiagnostic {
            sensor: "temp.gpu".to_string(),
            backend: "Intel IGCL (ControlLib.dll)".to_string(),
            available: false,
            detail: format!(
                "{igcl_detail}; requires typed IGCL C-ABI struct probe (deferred to optional vendor helper)"
            ),
        });
        let _ = igcl_loaded;

        let (adl_loaded, adl_detail) =
            check_dll_export("atiadlxx.dll", Some(c"ADL2_Main_Control_Create"));
        vendor_diagnostics.push(SensorDiagnostic {
            sensor: "temp.gpu".to_string(),
            backend: "AMD ADL (atiadlxx.dll)".to_string(),
            available: false,
            detail: format!("{adl_detail}; loaded={adl_loaded}"),
        });

        Self {
            elevated,
            prev_sys_times,
            prev_net,
            pdh,
            wmi_acpi_thermal_supported,
            wmi_acpi_probe_detail,
            wmi_win32_fan_supported,
            wmi_cimv2_probe_diagnostics,
            bridge_config,
            lhm_http_available,
            last_lhm_http_probe: Instant::now(),
            lhm_wmi_available,
            ohm_wmi_available,
            last_ext_wmi_probe: Instant::now(),
            helper_http_available: false,
            last_helper_http_probe: Instant::now() - Duration::from_secs(10),
            nvml,
            vendor_diagnostics,
        }
    }

    pub fn set_bridge_config(&mut self, cfg: SensorBridgeConfig) {
        if self.bridge_config.external_http_port != cfg.external_http_port {
            self.lhm_http_available = false;
            self.last_lhm_http_probe = Instant::now() - Duration::from_secs(10);
        }
        if self.bridge_config.helper_http_port != cfg.helper_http_port || !cfg.read_helper {
            self.helper_http_available = false;
            self.last_helper_http_probe = Instant::now() - Duration::from_secs(10);
        }
        self.bridge_config = cfg;
    }

    fn sample_external_bridges(&mut self, diagnostics: &mut Vec<SensorDiagnostic>) -> ExternalSensors {
        let mut ext_sensors = ExternalSensors::default();
        match read_hwinfo_shm() {
            Ok(hw) if !hw.fans.is_empty() || !hw.temps.is_empty() => {
                diagnostics.push(SensorDiagnostic {
                    sensor: "fan.cpu".to_string(),
                    backend: r"HWiNFO64 Shared Memory (HWiNFO_SENS_SM2)".to_string(),
                    available: !hw.fans.is_empty(),
                    detail: format!("{} fan(s), {} temp(s)", hw.fans.len(), hw.temps.len()),
                });
                ext_sensors = hw;
            }
            Ok(_) => diagnostics.push(SensorDiagnostic {
                sensor: "fan.cpu".to_string(),
                backend: r"HWiNFO64 Shared Memory (HWiNFO_SENS_SM2)".to_string(),
                available: false,
                detail: "connected with 0 fan/temp readings".to_string(),
            }),
            Err(err) => diagnostics.push(SensorDiagnostic {
                sensor: "fan.cpu".to_string(),
                backend: r"HWiNFO64 Shared Memory (HWiNFO_SENS_SM2)".to_string(),
                available: false,
                detail: err,
            }),
        }

        let ext_port = self.bridge_config.external_http_port;
        if ext_sensors.fans.is_empty() && ext_sensors.temps.is_empty() {
            if !self.lhm_http_available && self.last_lhm_http_probe.elapsed() >= Duration::from_secs(5)
            {
                self.last_lhm_http_probe = Instant::now();
                self.lhm_http_available = read_lhm_http(ext_port)
                    .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
            }
            if self.lhm_http_available {
                match read_lhm_http(ext_port) {
                    Ok(s) if !s.fans.is_empty() || !s.temps.is_empty() => {
                        diagnostics.push(SensorDiagnostic {
                            sensor: "fan.cpu".to_string(),
                            backend: format!(
                                "LibreHardwareMonitor HTTP (http://127.0.0.1:{ext_port}/data.json)"
                            ),
                            available: !s.fans.is_empty(),
                            detail: format!("{} fan(s), {} temp(s)", s.fans.len(), s.temps.len()),
                        });
                        ext_sensors = s;
                    }
                    Ok(_) | Err(_) => {
                        self.lhm_http_available = false;
                        self.last_lhm_http_probe = Instant::now();
                    }
                }
            }
            if !self.lhm_http_available && ext_sensors.fans.is_empty() && ext_sensors.temps.is_empty()
            {
                diagnostics.push(SensorDiagnostic {
                    sensor: "fan.cpu".to_string(),
                    backend: format!(
                        "LibreHardwareMonitor HTTP (http://127.0.0.1:{ext_port}/data.json)"
                    ),
                    available: false,
                    detail: format!(
                        "127.0.0.1:{ext_port} unreachable (in LibreHardwareMonitor: Options -> Remote Web Server -> Run)"
                    ),
                });
            }
        }

        if ext_sensors.fans.is_empty() && ext_sensors.temps.is_empty() {
            let should_reprobe = self.last_ext_wmi_probe.elapsed() >= Duration::from_secs(15);
            if should_reprobe {
                self.last_ext_wmi_probe = Instant::now();
                if !self.lhm_wmi_available {
                    self.lhm_wmi_available =
                        read_ohm_lhm_wmi(r"root\LibreHardwareMonitor", "LibreHardwareMonitor")
                            .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
                }
                if !self.ohm_wmi_available {
                    self.ohm_wmi_available =
                        read_ohm_lhm_wmi(r"root\OpenHardwareMonitor", "OpenHardwareMonitor")
                            .is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
                }
            }

            if self.lhm_wmi_available {
                match read_ohm_lhm_wmi(r"root\LibreHardwareMonitor", "LibreHardwareMonitor") {
                    Ok(s) if !s.fans.is_empty() || !s.temps.is_empty() => {
                        diagnostics.push(SensorDiagnostic {
                            sensor: "fan.cpu".to_string(),
                            backend: r"WMI root\LibreHardwareMonitor".to_string(),
                            available: !s.fans.is_empty(),
                            detail: format!("{} fan(s), {} temp(s)", s.fans.len(), s.temps.len()),
                        });
                        ext_sensors = s;
                    }
                    Ok(_) | Err(_) => {
                        self.lhm_wmi_available = false;
                    }
                }
            } else {
                diagnostics.push(SensorDiagnostic {
                    sensor: "fan.cpu".to_string(),
                    backend: r"WMI root\LibreHardwareMonitor".to_string(),
                    available: false,
                    detail: "namespace unavailable (start LibreHardwareMonitor or FanControl with WMI)"
                        .to_string(),
                });
            }

            if ext_sensors.fans.is_empty() && ext_sensors.temps.is_empty() {
                if self.ohm_wmi_available {
                    match read_ohm_lhm_wmi(r"root\OpenHardwareMonitor", "OpenHardwareMonitor") {
                        Ok(s) if !s.fans.is_empty() || !s.temps.is_empty() => {
                            diagnostics.push(SensorDiagnostic {
                                sensor: "fan.cpu".to_string(),
                                backend: r"WMI root\OpenHardwareMonitor".to_string(),
                                available: !s.fans.is_empty(),
                                detail: format!(
                                    "{} fan(s), {} temp(s)",
                                    s.fans.len(),
                                    s.temps.len()
                                ),
                            });
                            ext_sensors = s;
                        }
                        Ok(_) | Err(_) => {
                            self.ohm_wmi_available = false;
                        }
                    }
                } else {
                    diagnostics.push(SensorDiagnostic {
                        sensor: "fan.cpu".to_string(),
                        backend: r"WMI root\OpenHardwareMonitor".to_string(),
                        available: false,
                        detail: "namespace unavailable".to_string(),
                    });
                }
            }
        }
        ext_sensors
    }

    fn sample_helper_bridge(&mut self, diagnostics: &mut Vec<SensorDiagnostic>) -> ExternalSensors {
        let port = self.bridge_config.helper_http_port;
        if !self.helper_http_available
            && self.last_helper_http_probe.elapsed() >= Duration::from_secs(2)
        {
            self.last_helper_http_probe = Instant::now();
            self.helper_http_available =
                read_helper_http(port).is_ok_and(|s| !s.fans.is_empty() || !s.temps.is_empty());
        }
        if self.helper_http_available {
            match read_helper_http(port) {
                Ok(s) if !s.fans.is_empty() || !s.temps.is_empty() => {
                    diagnostics.push(SensorDiagnostic {
                        sensor: "fan.cpu".to_string(),
                        backend: format!(
                            "PulseSpriteSensorHelper (http://127.0.0.1:{port}/sensors.json)"
                        ),
                        available: !s.fans.is_empty(),
                        detail: format!("{} fan(s), {} temp(s)", s.fans.len(), s.temps.len()),
                    });
                    return s;
                }
                Ok(_) | Err(_) => {
                    self.helper_http_available = false;
                    self.last_helper_http_probe = Instant::now();
                }
            }
        }
        diagnostics.push(SensorDiagnostic {
            sensor: "fan.cpu".to_string(),
            backend: format!("PulseSpriteSensorHelper (http://127.0.0.1:{port}/sensors.json)"),
            available: false,
            detail: format!("127.0.0.1:{port} unreachable or 0 fan/temp readings"),
        });
        ExternalSensors::default()
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        let mut diagnostics = self.pdh.init_diagnostics.clone();
        diagnostics.extend(self.wmi_cimv2_probe_diagnostics.clone());
        diagnostics.extend(self.vendor_diagnostics.clone());
        diagnostics.push(SensorDiagnostic {
            sensor: "temp.cpu".to_string(),
            backend: r"WMI root\WMI MSAcpi_ThermalZoneTemperature".to_string(),
            available: self.wmi_acpi_thermal_supported,
            detail: self.wmi_acpi_probe_detail.clone(),
        });

        // 1. CPU Usage via GetSystemTimes
        let cpu_usage = match (self.prev_sys_times, read_sys_times()) {
            (Some((pi, pk, pu)), Some((ni, nk, nu))) => {
                self.prev_sys_times = Some((ni, nk, nu));
                let d_idle = ni.saturating_sub(pi);
                let d_kernel = nk.saturating_sub(pk);
                let d_user = nu.saturating_sub(pu);
                let d_total = d_kernel.saturating_add(d_user);
                if d_total > 0 {
                    let busy = d_total.saturating_sub(d_idle);
                    let pct = (busy as f64 / d_total as f64) * 100.0;
                    Some((pct.clamp(0.0, 100.0), "GetSystemTimes".to_string()))
                } else {
                    Some((0.0, "GetSystemTimes".to_string()))
                }
            }
            (_, new_times) => {
                self.prev_sys_times = new_times;
                diagnostics.push(SensorDiagnostic {
                    sensor: "cpu.usage".to_string(),
                    backend: "GetSystemTimes".to_string(),
                    available: false,
                    detail: "initial delta baseline".to_string(),
                });
                None
            }
        };

        // 2. Memory via GlobalMemoryStatusEx
        let memory = unsafe {
            let mut ms = MEMORYSTATUSEX {
                dwLength: size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.ullTotalPhys > 0 {
                let total_mb = ms.ullTotalPhys as f64 / (1024.0 * 1024.0);
                let avail_mb = ms.ullAvailPhys as f64 / (1024.0 * 1024.0);
                let used_mb = (total_mb - avail_mb).max(0.0);
                let pct = ((used_mb / total_mb) * 100.0).clamp(0.0, 100.0);
                Some((used_mb, total_mb, pct, "GlobalMemoryStatusEx".to_string()))
            } else {
                diagnostics.push(SensorDiagnostic {
                    sensor: "mem.usage".to_string(),
                    backend: "GlobalMemoryStatusEx".to_string(),
                    available: false,
                    detail: "GlobalMemoryStatusEx failed".to_string(),
                });
                None
            }
        };

        // 3. Battery via GetSystemPowerStatus
        let battery = unsafe {
            let mut sps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut sps).is_ok() {
                let no_battery = (sps.BatteryFlag & 128) != 0 || sps.BatteryFlag == 255;
                if no_battery || sps.BatteryLifePercent == 255 {
                    diagnostics.push(SensorDiagnostic {
                        sensor: "battery.level".to_string(),
                        backend: "GetSystemPowerStatus".to_string(),
                        available: false,
                        detail: format!(
                            "no system battery (BatteryFlag={}, BatteryLifePercent={})",
                            sps.BatteryFlag, sps.BatteryLifePercent
                        ),
                    });
                    None
                } else {
                    let charging = sps.ACLineStatus == 1 || (sps.BatteryFlag & 8) != 0;
                    Some((
                        sps.BatteryLifePercent as f64,
                        charging,
                        "GetSystemPowerStatus".to_string(),
                    ))
                }
            } else {
                diagnostics.push(SensorDiagnostic {
                    sensor: "battery.level".to_string(),
                    backend: "GetSystemPowerStatus".to_string(),
                    available: false,
                    detail: "GetSystemPowerStatus call failed".to_string(),
                });
                None
            }
        };

        // 4. Network via GetIfTable2 (HardwareInterface filter)
        let (net_rx_kbps, net_tx_kbps, net_total_mbps) = match read_net_octets() {
            Ok((rx, tx, hw_count)) => {
                let now = Instant::now();
                if let Some((prev_rx, prev_tx, prev_t)) = self.prev_net.replace((rx, tx, now)) {
                    let dt = now.duration_since(prev_t).as_secs_f64();
                    if dt > 0.01 {
                        let d_rx = rx.saturating_sub(prev_rx) as f64;
                        let d_tx = tx.saturating_sub(prev_tx) as f64;
                        let rx_kbps = (d_rx * 8.0) / (dt * 1000.0);
                        let tx_kbps = (d_tx * 8.0) / (dt * 1000.0);
                        let total_mbps = (rx_kbps + tx_kbps) / 1000.0;
                        diagnostics.push(SensorDiagnostic {
                            sensor: "net.speed".to_string(),
                            backend: "GetIfTable2 (HardwareInterface)".to_string(),
                            available: true,
                            detail: format!("{hw_count} active hardware interface(s)"),
                        });
                        (
                            Some(rx_kbps),
                            Some(tx_kbps),
                            Some((total_mbps, "GetIfTable2".to_string())),
                        )
                    } else {
                        (None, None, None)
                    }
                } else {
                    (None, None, None)
                }
            }
            Err(err) => {
                diagnostics.push(SensorDiagnostic {
                    sensor: "net.speed".to_string(),
                    backend: "GetIfTable2".to_string(),
                    available: false,
                    detail: err,
                });
                (None, None, None)
            }
        };

        // 5. PDH counters (Disk, GPU Engine, Thermal Zones)
        let mut disk_usage = None;
        let mut disk_read_mbps = None;
        let mut disk_write_mbps = None;
        let mut gpu_usage = None;
        let mut temperatures = Vec::new();
        let mut temp_cpu_c: Option<(f64, String)> = None;
        let mut temp_gpu_c: Option<(f64, String)> = None;

        if let Err(st) = self.pdh.collect() {
            diagnostics.push(SensorDiagnostic {
                sensor: "pdh".to_string(),
                backend: "PdhCollectQueryData".to_string(),
                available: false,
                detail: format!("PdhCollectQueryData failed: 0x{st:08X}"),
            });
        } else {
            if let Some(c) = self.pdh.disk_time_counter {
                match PdhState::read_double(c) {
                    Ok(v) => {
                        disk_usage = Some((v.clamp(0.0, 100.0), "PDH PhysicalDisk".to_string()));
                    }
                    Err(st) => diagnostics.push(SensorDiagnostic {
                        sensor: "disk.usage".to_string(),
                        backend: r"PDH \PhysicalDisk(_Total)\% Disk Time".to_string(),
                        available: false,
                        detail: format!("PdhGetFormattedCounterValue failed: 0x{st:08X}"),
                    }),
                }
            }
            if let Some(c) = self.pdh.disk_read_counter {
                if let Ok(bps) = PdhState::read_double(c) {
                    disk_read_mbps = Some((bps / (1024.0 * 1024.0)).max(0.0));
                }
            }
            if let Some(c) = self.pdh.disk_write_counter {
                if let Ok(bps) = PdhState::read_double(c) {
                    disk_write_mbps = Some((bps / (1024.0 * 1024.0)).max(0.0));
                }
            }

            if let Some(c) = self.pdh.gpu_engine_counter {
                match PdhState::read_double_array(c) {
                    Ok(items) => {
                        let mut by_engtype: BTreeMap<String, f64> = BTreeMap::new();
                        for (name, val) in &items {
                            let eng = if let Some(pos) = name.find("engtype_") {
                                name[pos + "engtype_".len()..].to_string()
                            } else {
                                "unknown".to_string()
                            };
                            *by_engtype.entry(eng).or_insert(0.0) += *val;
                        }
                        if let Some((top_eng, top_val)) = by_engtype
                            .iter()
                            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                        {
                            let pct = top_val.clamp(0.0, 100.0);
                            gpu_usage = Some((pct, format!("PDH GPU Engine ({top_eng})")));
                            diagnostics.push(SensorDiagnostic {
                                sensor: "gpu.usage".to_string(),
                                backend: r"PDH \GPU Engine(*)\Utilization Percentage".to_string(),
                                available: true,
                                detail: format!(
                                    "{} counter item(s), {} engine group(s), max={} ({pct:.2}%)",
                                    items.len(),
                                    by_engtype.len(),
                                    top_eng
                                ),
                            });
                        } else {
                            diagnostics.push(SensorDiagnostic {
                                sensor: "gpu.usage".to_string(),
                                backend: r"PDH \GPU Engine(*)\Utilization Percentage".to_string(),
                                available: false,
                                detail: format!("{} item(s), 0 valid engine groups", items.len()),
                            });
                        }
                    }
                    Err(st) => diagnostics.push(SensorDiagnostic {
                        sensor: "gpu.usage".to_string(),
                        backend: r"PDH \GPU Engine(*)\Utilization Percentage".to_string(),
                        available: false,
                        detail: format!("PdhGetFormattedCounterArrayW failed: 0x{st:08X}"),
                    }),
                }
            }

            // PDH Thermal Zone probes
            let mut pdh_thermal_instances = Vec::new();
            if let Some(c) = self.pdh.thermal_hp_counter {
                match PdhState::read_double_array(c) {
                    Ok(items) => {
                        for (name, raw_tenths_k) in items {
                            let celsius = (raw_tenths_k / 10.0) - 273.15;
                            pdh_thermal_instances.push(format!("{name}={celsius:.1}C (raw={raw_tenths_k:.1})"));
                            if (5.0..=125.0).contains(&celsius) {
                                temperatures.push(TemperatureReading {
                                    label: format!("ThermalZone ({name})"),
                                    value_c: celsius,
                                    available: true,
                                    source: "PDH Thermal Zone (High Precision)".to_string(),
                                });
                                if temp_cpu_c.is_none() {
                                    temp_cpu_c = Some((
                                        celsius,
                                        format!("PDH Thermal Zone ({name})"),
                                    ));
                                }
                            }
                        }
                    }
                    Err(st) => pdh_thermal_instances.push(format!("hp err=0x{st:08X}")),
                }
            }
            if temp_cpu_c.is_none() {
                if let Some(c) = self.pdh.thermal_std_counter {
                    match PdhState::read_double_array(c) {
                        Ok(items) => {
                            for (name, raw_k) in items {
                                let celsius = raw_k - 273.15;
                                pdh_thermal_instances.push(format!("{name}={celsius:.1}C (std raw={raw_k:.1})"));
                                if (5.0..=125.0).contains(&celsius) {
                                    temperatures.push(TemperatureReading {
                                        label: format!("ThermalZone ({name})"),
                                        value_c: celsius,
                                        available: true,
                                        source: "PDH Thermal Zone".to_string(),
                                    });
                                    if temp_cpu_c.is_none() {
                                        temp_cpu_c =
                                            Some((celsius, format!("PDH Thermal Zone ({name})")));
                                    }
                                }
                            }
                        }
                        Err(st) => pdh_thermal_instances.push(format!("std err=0x{st:08X}")),
                    }
                }
            }
            diagnostics.push(SensorDiagnostic {
                sensor: "temp.cpu".to_string(),
                backend: "PDH Thermal Zone Information".to_string(),
                available: temp_cpu_c.is_some(),
                detail: if pdh_thermal_instances.is_empty() {
                    "0 valid thermal zone instances".to_string()
                } else {
                    pdh_thermal_instances.join("; ")
                },
            });
        }

        // 6. WMI ACPI thermal fallback only if initial unprivileged probe succeeded
        if temp_cpu_c.is_none() && self.wmi_acpi_thermal_supported {
            if let Ok(rows) = query_wmi(
                r"root\WMI",
                "SELECT InstanceName, CurrentTemperature FROM MSAcpi_ThermalZoneTemperature",
                &["InstanceName", "CurrentTemperature"],
            ) {
                for row in rows {
                    if let Some(WmiValue::Number(tenths_k)) = row.fields.get("CurrentTemperature") {
                        let celsius = (tenths_k / 10.0) - 273.15;
                        if (5.0..=125.0).contains(&celsius) {
                            let label = match row.fields.get("InstanceName") {
                                Some(WmiValue::Text(s)) => s.clone(),
                                _ => "ACPI Thermal Zone".to_string(),
                            };
                            temperatures.push(TemperatureReading {
                                label: label.clone(),
                                value_c: celsius,
                                available: true,
                                source: "WMI MSAcpi_ThermalZoneTemperature".to_string(),
                            });
                            if temp_cpu_c.is_none() {
                                temp_cpu_c =
                                    Some((celsius, format!("WMI MSAcpi ({label})")));
                            }
                        }
                    }
                }
            }
        }

        // 7. NVML GPU temp if present
        if let Some(nvml) = &self.nvml {
            for (label, maybe_temp, maybe_fan_pct) in nvml.read() {
                if let Some(tc) = maybe_temp {
                    temperatures.push(TemperatureReading {
                        label: label.clone(),
                        value_c: tc,
                        available: true,
                        source: "NVML".to_string(),
                    });
                    if temp_gpu_c.is_none() {
                        temp_gpu_c = Some((tc, "NVML".to_string()));
                    }
                }
                let _ = maybe_fan_pct; // NVML reports %, not RPM.
            }
        }

        // 8. Fan & Temperature Bridges (External HWiNFO64/LHM/OHM and/or built-in PulseSpriteSensorHelper -> Win32_Fan)
        let mut ext_sensors = ExternalSensors::default();
        if self.bridge_config.prefer_helper_over_external {
            if self.bridge_config.read_helper {
                ext_sensors = self.sample_helper_bridge(&mut diagnostics);
            }
            if ext_sensors.fans.is_empty()
                && ext_sensors.temps.is_empty()
                && self.bridge_config.read_external
            {
                ext_sensors = self.sample_external_bridges(&mut diagnostics);
            }
        } else {
            if self.bridge_config.read_external {
                ext_sensors = self.sample_external_bridges(&mut diagnostics);
            }
            if ext_sensors.fans.is_empty()
                && ext_sensors.temps.is_empty()
                && self.bridge_config.read_helper
            {
                ext_sensors = self.sample_helper_bridge(&mut diagnostics);
            }
        }

        if ext_sensors.fans.is_empty() && self.wmi_win32_fan_supported {
            if let Ok(rows) = query_wmi(
                r"root\CIMV2",
                "SELECT Name, DesiredSpeed FROM Win32_Fan",
                &["Name", "DesiredSpeed"],
            ) {
                for (idx, row) in rows.into_iter().enumerate() {
                    if let Some(WmiValue::Number(rpm)) = row.fields.get("DesiredSpeed") {
                        if rpm.is_finite() && (0.0..=20_000.0).contains(rpm) {
                            let label = match row.fields.get("Name") {
                                Some(WmiValue::Text(s)) if !s.trim().is_empty() => s.clone(),
                                _ => format!("Win32_Fan #{idx}"),
                            };
                            ext_sensors.fans.push((
                                "Win32_Fan".to_string(),
                                label,
                                rpm.round() as u32,
                                "Win32_Fan",
                            ));
                        }
                    }
                }
            }
        }

        let mut fans: Vec<FanReading> = Vec::with_capacity(ext_sensors.fans.len());
        for (_, label, rpm, src) in &ext_sensors.fans {
            fans.push(FanReading {
                label: label.clone(),
                rpm: *rpm,
                available: true,
                source: (*src).to_string(),
            });
        }

        let fan_refs: Vec<(&str, &str, u32, &str)> = ext_sensors
            .fans
            .iter()
            .map(|(p, l, r, s)| (p.as_str(), l.as_str(), *r, *s))
            .collect();
        let (fan_cpu_rpm, fan_sys_rpm) = classify_motherboard_fans(&fan_refs);

        if !ext_sensors.temps.is_empty() {
            for (_, label, val, src) in &ext_sensors.temps {
                temperatures.push(TemperatureReading {
                    label: label.clone(),
                    value_c: *val,
                    available: true,
                    source: (*src).to_string(),
                });
            }
            let is_generic_thermal_zone = temp_cpu_c
                .as_ref()
                .is_some_and(|(_, src)| src.starts_with("PDH Thermal Zone"));
            if temp_cpu_c.is_none() || is_generic_thermal_zone {
                if let Some(ext_cpu) = pick_external_cpu_temp(&ext_sensors.temps) {
                    temp_cpu_c = Some(ext_cpu);
                }
            }
            if temp_gpu_c.is_none() {
                temp_gpu_c = pick_external_gpu_temp(&ext_sensors.temps);
            }
        }

        // Keep MAX_PATH referenced or clean up unused imports cleanly
        let _ = MAX_PATH;

        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: current_unix_timestamp(),
            platform: "windows".to_string(),
            elevated: self.elevated,
            cpu_usage,
            gpu_usage,
            memory,
            disk_usage,
            disk_read_mbps,
            disk_write_mbps,
            net_rx_kbps,
            net_tx_kbps,
            net_total_mbps,
            battery,
            temperatures,
            temp_cpu_c,
            temp_gpu_c,
            fans,
            fan_cpu_rpm,
            fan_sys_rpm,
            diagnostics,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_cstr_field(dst: &mut [u8], s: &str) {
        let bytes = s.as_bytes();
        let n = bytes.len().min(dst.len().saturating_sub(1));
        dst[..n].copy_from_slice(&bytes[..n]);
    }

    #[test]
    fn parses_synthetic_hwinfo_shm_v2_fans_and_temps() {
        const SENSOR_OFF: usize = 44;
        const SENSOR_SIZE: usize = 264;
        const SENSOR_COUNT: usize = 2;
        const READING_OFF: usize = SENSOR_OFF + SENSOR_SIZE * SENSOR_COUNT;
        const READING_SIZE: usize = 292;
        const READING_COUNT: usize = 4;

        let mut buf = vec![0u8; READING_OFF + READING_SIZE * READING_COUNT];
        buf[0..4].copy_from_slice(b"HWiS");
        buf[20..24].copy_from_slice(&(SENSOR_OFF as u32).to_le_bytes());
        buf[24..28].copy_from_slice(&(SENSOR_SIZE as u32).to_le_bytes());
        buf[28..32].copy_from_slice(&(SENSOR_COUNT as u32).to_le_bytes());
        buf[32..36].copy_from_slice(&(READING_OFF as u32).to_le_bytes());
        buf[36..40].copy_from_slice(&(READING_SIZE as u32).to_le_bytes());
        buf[40..44].copy_from_slice(&(READING_COUNT as u32).to_le_bytes());

        write_cstr_field(&mut buf[SENSOR_OFF + 8..SENSOR_OFF + 136], "ASUS EC / SuperIO");
        write_cstr_field(
            &mut buf[SENSOR_OFF + SENSOR_SIZE + 8..SENSOR_OFF + SENSOR_SIZE + 136],
            "NVIDIA GeForce RTX 4070",
        );

        let write_reading = |buf: &mut [u8], idx: usize, rtype: u32, sidx: u32, lbl: &str, val: f64| {
            let b = READING_OFF + idx * READING_SIZE;
            buf[b..b + 4].copy_from_slice(&rtype.to_le_bytes());
            buf[b + 4..b + 8].copy_from_slice(&sidx.to_le_bytes());
            write_cstr_field(&mut buf[b + 12..b + 140], lbl);
            buf[b + 284..b + 292].copy_from_slice(&val.to_le_bytes());
        };

        write_reading(&mut buf, 0, 3, 0, "CPU Fan", 1420.0);
        write_reading(&mut buf, 1, 3, 0, "Chassis Fan 1", 980.0);
        write_reading(&mut buf, 2, 3, 1, "GPU Fan", 1900.0);
        write_reading(&mut buf, 3, 1, 0, "CPU Package", 61.5);

        let parsed = parse_hwinfo_shm_bytes(&buf).expect("valid HWiS buffer");
        assert_eq!(parsed.fans.len(), 3);
        assert_eq!(parsed.temps.len(), 1);

        let refs: Vec<(&str, &str, u32, &str)> = parsed
            .fans
            .iter()
            .map(|(p, l, r, s)| (p.as_str(), l.as_str(), *r, *s))
            .collect();
        let (cpu, sys) = classify_motherboard_fans(&refs);
        assert_eq!(cpu, Some((1420, "HWiNFO64".to_string())));
        assert_eq!(sys, Some((980, "HWiNFO64".to_string())));
        assert_eq!(
            pick_external_cpu_temp(&parsed.temps),
            Some((61.5, "HWiNFO64 (CPU Package)".to_string()))
        );
    }

    #[test]
    fn parses_lhm_http_data_json_fans_and_temps() {
        let json_body = r#"{
          "id": 0,
          "Text": "DESKTOP-TEST",
          "Children": [
            {
              "id": 1,
              "Text": "ASUS ROG STRIX",
              "Children": [
                {
                  "id": 2,
                  "Text": "Nuvoton NCT6798D",
                  "Children": [
                    {
                      "id": 3,
                      "Text": "Fans",
                      "Children": [
                        { "id": 4, "Text": "CPU Fan", "SensorId": "/lpc/nct6798d/fan/0", "Type": "Fan", "Value": "1380 RPM" },
                        { "id": 5, "Text": "Chassis Fan #1", "SensorId": "/lpc/nct6798d/fan/1", "Type": "Fan", "Value": "940 RPM" }
                      ]
                    }
                  ]
                }
              ]
            },
            {
              "id": 6,
              "Text": "AMD Ryzen 7",
              "Children": [
                {
                  "id": 7,
                  "Text": "Temperatures",
                  "Children": [
                    { "id": 8, "Text": "Core (Tctl/Tdie)", "SensorId": "/amdcpu/0/temperature/2", "Type": "Temperature", "Value": "58.4 °C" }
                  ]
                }
              ]
            },
            {
              "id": 9,
              "Text": "NVIDIA GeForce RTX 4070",
              "Children": [
                {
                  "id": 10,
                  "Text": "Fans",
                  "Children": [
                    { "id": 11, "Text": "GPU Fan 1", "SensorId": "/gpu-nvidia/0/fan/0", "Type": "Fan", "Value": "1750 RPM" }
                  ]
                },
                {
                  "id": 12,
                  "Text": "Temperatures",
                  "Children": [
                    { "id": 13, "Text": "GPU Core", "SensorId": "/gpu-nvidia/0/temperature/0", "Type": "Temperature", "Value": "46.0 °C" }
                  ]
                }
              ]
            }
          ]
        }"#;

        let plain_resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{json_body}"
        );
        let decoded_plain = decode_http_body(plain_resp.as_bytes()).unwrap();
        assert_eq!(decoded_plain, json_body.as_bytes());

        let chunked_resp = format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{json_body}\r\n0\r\n\r\n",
            json_body.len()
        );
        let decoded_chunked = decode_http_body(chunked_resp.as_bytes()).unwrap();
        let parsed = parse_lhm_http_json(&decoded_chunked).unwrap();
        assert_eq!(parsed.fans.len(), 3);
        assert_eq!(parsed.temps.len(), 2);

        let refs: Vec<(&str, &str, u32, &str)> = parsed
            .fans
            .iter()
            .map(|(p, l, r, s)| (p.as_str(), l.as_str(), *r, *s))
            .collect();
        let (cpu, sys) = classify_motherboard_fans(&refs);
        assert_eq!(cpu, Some((1380, "LibreHardwareMonitor HTTP".to_string())));
        assert_eq!(sys, Some((940, "LibreHardwareMonitor HTTP".to_string())));
        assert_eq!(
            pick_external_cpu_temp(&parsed.temps),
            Some((58.4, "LibreHardwareMonitor HTTP (Core (Tctl/Tdie))".to_string()))
        );
        assert_eq!(
            pick_external_gpu_temp(&parsed.temps),
            Some((46.0, "LibreHardwareMonitor HTTP (GPU Core)".to_string()))
        );
    }

    #[test]
    fn parses_sensor_helper_json_fans_and_temps() {
        let json_body = br#"{
          "version": 1,
          "backend": "PulseSpriteSensorHelper (PawnIO)",
          "elevated": true,
          "fans": [
            { "parent": "Nuvoton NCT6798D", "label": "CPU Fan", "rpm": 1410 },
            { "parent": "Nuvoton NCT6798D", "label": "Chassis Fan #1", "rpm": 980 },
            { "parent": "NVIDIA RTX 4070", "label": "GPU Fan", "rpm": 1800 }
          ],
          "temps": [
            { "parent": "AMD Ryzen 7", "label": "Core (Tctl/Tdie)", "value_c": 61.5 },
            { "parent": "NVIDIA RTX 4070", "label": "GPU Core", "value_c": 45.0 }
          ]
        }"#;
        let parsed = parse_helper_http_json(json_body).unwrap();
        let refs: Vec<(&str, &str, u32, &str)> = parsed
            .fans
            .iter()
            .map(|(p, l, r, s)| (p.as_str(), l.as_str(), *r, *s))
            .collect();
        let (cpu, sys) = classify_motherboard_fans(&refs);
        assert_eq!(
            cpu,
            Some((1410, "PulseSpriteSensorHelper (PawnIO)".to_string()))
        );
        assert_eq!(
            sys,
            Some((980, "PulseSpriteSensorHelper (PawnIO)".to_string()))
        );
        assert_eq!(
            pick_external_cpu_temp(&parsed.temps),
            Some((
                61.5,
                "PulseSpriteSensorHelper (PawnIO) (Core (Tctl/Tdie))".to_string()
            ))
        );
    }
}
