pub mod fallback;
pub mod schema;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "macos")]
mod macos_sys;
#[cfg(windows)]
pub mod windows;

pub use schema::{
    FanReading, MetricReading, RawTelemetrySample, SensorDiagnostic, TelemetryCapabilities,
    TelemetrySnapshot, TemperatureReading, STANDARD_METRIC_KEYS,
};

/// Configures how the telemetry collector discovers and prioritizes fan/temperature bridges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensorBridgeConfig {
    pub read_external: bool,
    pub external_http_port: u16,
    pub read_helper: bool,
    pub helper_http_port: u16,
    pub prefer_helper_over_external: bool,
}

impl Default for SensorBridgeConfig {
    fn default() -> Self {
        Self {
            read_external: true,
            external_http_port: 8085,
            read_helper: false,
            helper_http_port: 28985,
            prefer_helper_over_external: false,
        }
    }
}

pub struct TelemetryCollector {
    #[cfg(windows)]
    inner: windows::WindowsTelemetryCollector,
    #[cfg(target_os = "macos")]
    inner: macos::MacTelemetryCollector,
    #[cfg(not(any(windows, target_os = "macos")))]
    inner: fallback::FallbackTelemetryCollector,
}

impl TelemetryCollector {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            inner: windows::WindowsTelemetryCollector::new(),
            #[cfg(target_os = "macos")]
            inner: macos::MacTelemetryCollector::new(),
            #[cfg(not(any(windows, target_os = "macos")))]
            inner: fallback::FallbackTelemetryCollector::new(),
        }
    }

    pub fn set_bridge_config(&mut self, cfg: SensorBridgeConfig) {
        #[cfg(windows)]
        self.inner.set_bridge_config(cfg);
        #[cfg(not(windows))]
        let _ = cfg;
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        self.inner.sample()
    }
}

/// Probes whether an external hardware sensor server (HWiNFO64 SHM, LibreHardwareMonitor HTTP/WMI,
/// or OpenHardwareMonitor WMI) is currently online on this host.
pub fn probe_external_sensor_server(http_port: u16) -> Option<String> {
    #[cfg(windows)]
    {
        windows::probe_external_sensor_server(http_port)
    }
    #[cfg(not(windows))]
    {
        let _ = http_port;
        None
    }
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}
