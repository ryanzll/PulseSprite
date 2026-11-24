pub mod fallback;
pub mod schema;
#[cfg(windows)]
pub mod windows;

pub use schema::{
    FanReading, MetricReading, RawTelemetrySample, SensorDiagnostic, TelemetryCapabilities,
    TelemetrySnapshot, TemperatureReading, STANDARD_METRIC_KEYS,
};

pub struct TelemetryCollector {
    #[cfg(windows)]
    inner: windows::WindowsTelemetryCollector,
    #[cfg(not(windows))]
    inner: fallback::FallbackTelemetryCollector,
}

impl TelemetryCollector {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            inner: windows::WindowsTelemetryCollector::new(),
            #[cfg(not(windows))]
            inner: fallback::FallbackTelemetryCollector::new(),
        }
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        self.inner.sample()
    }
}

impl Default for TelemetryCollector {
    fn default() -> Self {
        Self::new()
    }
}
