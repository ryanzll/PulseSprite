use crate::schema::{
    current_unix_timestamp, FanReading, RawTelemetrySample, SensorDiagnostic, TelemetrySnapshot,
    TemperatureReading,
};
use std::collections::BTreeMap;
use std::ffi::{c_void, CStr};
use std::mem::size_of;
use std::ptr::null_mut;
use std::time::Instant;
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

pub struct WindowsTelemetryCollector {
    elevated: bool,
    prev_sys_times: Option<(u64, u64, u64)>,
    prev_net: Option<(u64, u64, Instant)>,
    pdh: PdhState,
    wmi_acpi_thermal_supported: bool,
    wmi_acpi_probe_detail: String,
    wmi_cimv2_probe_diagnostics: Vec<SensorDiagnostic>,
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
        match query_wmi(
            r"root\CIMV2",
            "SELECT Name, DesiredSpeed FROM Win32_Fan",
            &["Name", "DesiredSpeed"],
        ) {
            Ok(rows) => wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                sensor: "fan.rpm".to_string(),
                backend: r"WMI root\CIMV2 Win32_Fan".to_string(),
                available: !rows.is_empty(),
                detail: format!("returned {} row(s)", rows.len()),
            }),
            Err(err) => wmi_cimv2_probe_diagnostics.push(SensorDiagnostic {
                sensor: "fan.rpm".to_string(),
                backend: r"WMI root\CIMV2 Win32_Fan".to_string(),
                available: false,
                detail: err,
            }),
        }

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
            wmi_cimv2_probe_diagnostics,
            nvml,
            vendor_diagnostics,
        }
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
        let fans: Vec<FanReading> = Vec::new();
        let fan_rpm: Option<(u32, String)> = None;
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
            fan_rpm,
            diagnostics,
        })
    }
}
