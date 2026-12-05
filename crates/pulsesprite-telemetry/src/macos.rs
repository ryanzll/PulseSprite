//! macOS telemetry collector. Unprivileged only: Mach `host_statistics` (CPU), `sysinfo`
//! (memory, network), IOKit (disk, battery, SMC fans) and IOHID (Apple Silicon temperatures).
//!
//! Semantics mirror the Windows collector: percentages are 0-100, network is reported as kbps
//! per direction plus a total in Mbps, disk usage is "busy time" percent (not capacity), and
//! rate metrics need two samples (the first sample reports a "baseline" diagnostic).

use crate::macos_sys::{self, BatteryRead, CpuTicks, DiskCounters, Smc};
use crate::schema::{
    current_unix_timestamp, FanReading, RawTelemetrySample, SensorDiagnostic, TelemetrySnapshot,
    TemperatureReading,
};
use std::time::Instant;
use sysinfo::{Networks, System};

const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// CPU busy percent between two cumulative tick snapshots `[user, system, idle, nice]`.
/// Tick counters are 32-bit and wrap, so deltas use wrapping subtraction.
pub fn cpu_usage_from_ticks(prev: CpuTicks, now: CpuTicks) -> f64 {
    let d: Vec<u64> = (0..4).map(|i| now[i].wrapping_sub(prev[i]) as u64).collect();
    let total: u64 = d.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let idle = d[2];
    ((total - idle.min(total)) as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
}

/// Converts a byte delta over `dt_secs` into kilobits per second. Returns `None` for an
/// implausibly small interval (mirrors the Windows `dt > 0.01` guard).
pub fn rate_kbps(delta_bytes: u64, dt_secs: f64) -> Option<f64> {
    if dt_secs > 0.01 {
        Some(delta_bytes as f64 * 8.0 / (dt_secs * 1000.0))
    } else {
        None
    }
}

/// Converts a byte delta over `dt_secs` into MiB/s.
pub fn rate_mbps_bytes(delta_bytes: u64, dt_secs: f64) -> Option<f64> {
    if dt_secs > 0.01 {
        Some(delta_bytes as f64 / BYTES_PER_MB / dt_secs)
    } else {
        None
    }
}

/// Percent of wall time the storage stack was busy, clamped to 0-100.
pub fn busy_percent(delta_busy_ns: u64, dt_secs: f64) -> Option<f64> {
    if dt_secs > 0.01 {
        Some((delta_busy_ns as f64 / (dt_secs * 1e9) * 100.0).clamp(0.0, 100.0))
    } else {
        None
    }
}

/// True for physical-style interfaces (`en0`, `en1`, ...). Excludes loopback, tunnels, AWDL,
/// bridges and other virtual interfaces so traffic is not double counted.
pub fn is_hardware_interface(name: &str) -> bool {
    name.strip_prefix("en")
        .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

pub struct MacTelemetryCollector {
    sys: System,
    networks: Networks,
    smc: Result<Smc, String>,
    prev_cpu: Option<CpuTicks>,
    prev_net: Option<(u64, u64, Instant)>,
    prev_disk: Option<(DiskCounters, Instant)>,
}

impl MacTelemetryCollector {
    pub fn new() -> Self {
        Self {
            sys: System::new(),
            networks: Networks::new_with_refreshed_list(),
            smc: Smc::open(),
            prev_cpu: macos_sys::read_cpu_ticks(),
            prev_net: None,
            prev_disk: None,
        }
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        let mut diagnostics: Vec<SensorDiagnostic> = Vec::new();
        let diag = |sensor: &str, backend: &str, available: bool, detail: String| SensorDiagnostic {
            sensor: sensor.to_string(),
            backend: backend.to_string(),
            available,
            detail,
        };

        // 1. CPU
        let cpu_usage = match (self.prev_cpu, macos_sys::read_cpu_ticks()) {
            (Some(prev), Some(now)) => {
                self.prev_cpu = Some(now);
                Some((cpu_usage_from_ticks(prev, now), "host_statistics".to_string()))
            }
            (_, now) => {
                self.prev_cpu = now;
                diagnostics.push(diag(
                    "cpu.usage",
                    "host_statistics",
                    false,
                    if now.is_some() {
                        "initial delta baseline".into()
                    } else {
                        "host_statistics(HOST_CPU_LOAD_INFO) failed".into()
                    },
                ));
                None
            }
        };

        // 2. Memory
        self.sys.refresh_memory();
        let total = self.sys.total_memory() as f64;
        let memory = if total > 0.0 {
            let used = (self.sys.used_memory() as f64).min(total);
            Some((
                used / BYTES_PER_MB,
                total / BYTES_PER_MB,
                (used / total * 100.0).clamp(0.0, 100.0),
                "sysinfo (mach vm_statistics)".to_string(),
            ))
        } else {
            diagnostics.push(diag("mem.usage", "sysinfo", false, "total memory reported as 0".into()));
            None
        };

        // 3. Battery
        let battery = match macos_sys::read_battery() {
            BatteryRead::Present(b) => Some((b.percent, b.charging, "IOPowerSources".to_string())),
            BatteryRead::NoBattery => {
                diagnostics.push(diag("battery.level", "IOPowerSources", false, "no internal battery".into()));
                None
            }
            BatteryRead::Failed(e) => {
                diagnostics.push(diag("battery.level", "IOPowerSources", false, e));
                None
            }
        };

        // 4. Network (hardware interfaces only)
        self.networks.refresh(true);
        let (mut rx, mut tx, mut hw_count) = (0u64, 0u64, 0usize);
        for (name, data) in self.networks.iter() {
            if is_hardware_interface(name) {
                rx = rx.saturating_add(data.total_received());
                tx = tx.saturating_add(data.total_transmitted());
                hw_count += 1;
            }
        }
        let now = Instant::now();
        let (net_rx_kbps, net_tx_kbps, net_total_mbps) = if hw_count == 0 {
            diagnostics.push(diag("net.speed", "sysinfo", false, "no hardware network interface (enN) found".into()));
            self.prev_net = None;
            (None, None, None)
        } else if let Some((prev_rx, prev_tx, prev_t)) = self.prev_net.replace((rx, tx, now)) {
            let dt = now.duration_since(prev_t).as_secs_f64();
            match (
                rate_kbps(rx.saturating_sub(prev_rx), dt),
                rate_kbps(tx.saturating_sub(prev_tx), dt),
            ) {
                (Some(r), Some(t)) => {
                    diagnostics.push(diag(
                        "net.speed",
                        "sysinfo (en* interfaces)",
                        true,
                        format!("{hw_count} active hardware interface(s)"),
                    ));
                    (Some(r), Some(t), Some(((r + t) / 1000.0, "sysinfo".to_string())))
                }
                _ => (None, None, None),
            }
        } else {
            (None, None, None)
        };

        // 5. Disk (IOBlockStorageDriver statistics)
        let (mut disk_usage, mut disk_read_mbps, mut disk_write_mbps) = (None, None, None);
        match macos_sys::read_disk_counters() {
            Some(cur) => {
                let t = Instant::now();
                if let Some((prev, prev_t)) = self.prev_disk.replace((cur, t)) {
                    let dt = t.duration_since(prev_t).as_secs_f64();
                    if let Some(b) = busy_percent(cur.busy_ns.saturating_sub(prev.busy_ns), dt) {
                        disk_usage = Some((b, "IOBlockStorageDriver busy time".to_string()));
                    }
                    disk_read_mbps = rate_mbps_bytes(cur.bytes_read.saturating_sub(prev.bytes_read), dt);
                    disk_write_mbps = rate_mbps_bytes(cur.bytes_written.saturating_sub(prev.bytes_written), dt);
                }
            }
            None => diagnostics.push(diag(
                "disk.usage",
                "IOBlockStorageDriver",
                false,
                "no IOBlockStorageDriver statistics available".into(),
            )),
        }

        // 6. Temperatures: IOHID on Apple Silicon, AppleSMC keys on Intel.
        let mut temperatures: Vec<TemperatureReading> = Vec::new();
        let mut temp_cpu_c = None;
        let mut temp_gpu_c = None;
        let hid = macos_sys::read_hid_temperatures();
        for t in &hid {
            if t.celsius.is_finite() && t.celsius > 5.0 && t.celsius < 130.0 {
                temperatures.push(TemperatureReading {
                    label: t.name.clone(),
                    value_c: t.celsius,
                    available: true,
                    source: "IOHID".to_string(),
                });
            }
        }
        temp_cpu_c = temp_cpu_c.or_else(|| macos_sys::pick_cpu_temp(&hid));
        temp_gpu_c = temp_gpu_c.or_else(|| macos_sys::pick_gpu_temp(&hid));
        if temp_cpu_c.is_none() {
            if let Ok(smc) = &self.smc {
                temp_cpu_c = smc.read_cpu_temp();
            }
        }
        if temp_cpu_c.is_some() {
            diagnostics.push(diag(
                "temp.cpu",
                "IOHID / AppleSMC",
                true,
                temp_cpu_c.as_ref().map(|(_, s)| s.clone()).unwrap_or_default(),
            ));
        } else {
            diagnostics.push(diag(
                "temp.cpu",
                "IOHID / AppleSMC",
                false,
                format!(
                    "no CPU temperature sensor readable without privileges ({} IOHID sensors, SMC: {})",
                    hid.len(),
                    match &self.smc {
                        Ok(_) => "no TC0x key".to_string(),
                        Err(e) => e.clone(),
                    }
                ),
            ));
        }

        // 7. Fans via AppleSMC
        let mut fans: Vec<FanReading> = Vec::new();
        let (mut fan_cpu_rpm, mut fan_sys_rpm) = (None, None);
        match &self.smc {
            Ok(smc) => {
                let readings = smc.read_fans();
                if readings.is_empty() {
                    diagnostics.push(diag("fan.cpu", "AppleSMC", false, "no fans reported (fanless Mac or SMC key unreadable)".into()));
                }
                for (i, (label, rpm)) in readings.iter().enumerate() {
                    let rpm_u = rpm.round().clamp(0.0, 20_000.0) as u32;
                    fans.push(FanReading {
                        label: label.clone(),
                        rpm: rpm_u,
                        available: true,
                        source: "AppleSMC".to_string(),
                    });
                    match i {
                        0 => fan_cpu_rpm = Some((rpm_u, format!("AppleSMC {label}"))),
                        1 => fan_sys_rpm = Some((rpm_u, format!("AppleSMC {label}"))),
                        _ => {}
                    }
                }
            }
            Err(e) => diagnostics.push(diag("fan.cpu", "AppleSMC", false, e.clone())),
        }

        diagnostics.push(diag(
            "gpu.usage",
            "none",
            false,
            "GPU utilization is not exposed without privileges on macOS".into(),
        ));

        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: current_unix_timestamp(),
            platform: "macos".to_string(),
            elevated: false,
            cpu_usage,
            gpu_usage: None,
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

impl Default for MacTelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_usage_is_busy_share_of_delta() {
        // 30 busy ticks (20 user + 10 system), 70 idle.
        assert_eq!(cpu_usage_from_ticks([0, 0, 0, 0], [20, 10, 70, 0]), 30.0);
        // Nice counts as busy.
        assert_eq!(cpu_usage_from_ticks([10, 10, 10, 10], [10, 10, 10, 20]), 100.0);
        // No elapsed ticks.
        assert_eq!(cpu_usage_from_ticks([5, 5, 5, 5], [5, 5, 5, 5]), 0.0);
    }

    #[test]
    fn cpu_usage_handles_32bit_wraparound() {
        let prev = [u32::MAX - 4, 0, u32::MAX - 4, 0];
        let now = [5, 0, 5, 0];
        // delta user = 10, idle = 10 -> 50%
        assert_eq!(cpu_usage_from_ticks(prev, now), 50.0);
    }

    #[test]
    fn network_rate_matches_windows_formula() {
        // 125_000 bytes in 1s = 1_000_000 bits = 1000 kbps
        assert_eq!(rate_kbps(125_000, 1.0), Some(1000.0));
        assert_eq!(rate_kbps(250_000, 2.0), Some(1000.0));
        assert_eq!(rate_kbps(1, 0.005), None);
    }

    #[test]
    fn disk_rates_and_busy_percent() {
        assert_eq!(rate_mbps_bytes(2 * 1024 * 1024, 2.0), Some(1.0));
        assert_eq!(rate_mbps_bytes(1, 0.0), None);
        assert_eq!(busy_percent(500_000_000, 1.0), Some(50.0));
        // Parallel queues can accumulate more than wall time; clamp.
        assert_eq!(busy_percent(5_000_000_000, 1.0), Some(100.0));
    }

    #[test]
    fn interface_filter_keeps_only_hardware() {
        for ok in ["en0", "en1", "en12"] {
            assert!(is_hardware_interface(ok), "{ok}");
        }
        for bad in ["lo0", "utun3", "awdl0", "bridge0", "llw0", "en", "enx", "gif0", "ap1"] {
            assert!(!is_hardware_interface(bad), "{bad}");
        }
    }

    #[test]
    fn smoke_sample_reports_cpu_and_memory() {
        let mut c = MacTelemetryCollector::new();
        let _baseline = c.sample();
        std::thread::sleep(std::time::Duration::from_millis(400));
        let snap = c.sample();
        assert_eq!(snap.platform, "macos");
        assert!(snap.capabilities.cpu, "cpu unavailable: {:?}", snap.diagnostics);
        assert!(snap.capabilities.memory, "memory unavailable: {:?}", snap.diagnostics);
        assert!((0.0..=100.0).contains(&snap.cpu_usage));
        assert!(snap.memory_total_mb > 512.0);
        assert!(snap.memory_percent > 0.0 && snap.memory_percent <= 100.0);
        assert!(snap.metrics["cpu.usage"].available);
        assert!(snap.metrics["mem.usage"].available);
    }
}
