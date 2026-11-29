use crate::schema::{current_unix_timestamp, RawTelemetrySample, SensorDiagnostic, TelemetrySnapshot};

pub struct FallbackTelemetryCollector;

impl FallbackTelemetryCollector {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self) -> TelemetrySnapshot {
        TelemetrySnapshot::from_raw(RawTelemetrySample {
            timestamp: current_unix_timestamp(),
            platform: std::env::consts::OS.to_string(),
            diagnostics: vec![SensorDiagnostic {
                sensor: "all".to_string(),
                backend: "fallback".to_string(),
                available: false,
                detail: format!("Platform '{}' telemetry collector not implemented in Phase 2A", std::env::consts::OS),
            }],
            ..Default::default()
        })
    }
}
