use pulsesprite_telemetry::TelemetryCollector;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

fn main() {
    let mut samples: usize = 3;
    let mut interval_ms: u64 = 1000;
    let mut json_out: Option<PathBuf> = None;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--samples" {
            if let Some(v) = args.next() {
                samples = v.parse().unwrap_or(3).max(1);
            }
        } else if let Some(v) = arg.strip_prefix("--samples=") {
            samples = v.parse().unwrap_or(3).max(1);
        } else if arg == "--interval-ms" {
            if let Some(v) = args.next() {
                interval_ms = v.parse().unwrap_or(1000).max(100);
            }
        } else if let Some(v) = arg.strip_prefix("--interval-ms=") {
            interval_ms = v.parse().unwrap_or(1000).max(100);
        } else if arg == "--json-out" {
            if let Some(v) = args.next() {
                json_out = Some(PathBuf::from(v));
            }
        } else if let Some(v) = arg.strip_prefix("--json-out=") {
            json_out = Some(PathBuf::from(v));
        }
    }

    let mut collector = TelemetryCollector::new();
    let mut last_snapshot = None;

    for idx in 1..=samples {
        thread::sleep(Duration::from_millis(interval_ms));
        let snap = collector.sample();
        println!("[Sample {idx}/{samples}] {}", snap.format_metrics_summary());
        last_snapshot = Some(snap);
    }

    if let Some(snap) = last_snapshot {
        println!("\n=== Capabilities ===");
        println!("{}", serde_json::to_string_pretty(&snap.capabilities).unwrap());

        println!("\n=== Sensor Diagnostics ===");
        for d in &snap.diagnostics {
            println!(
                "- [{}] {} (available={}): {}",
                d.sensor, d.backend, d.available, d.detail
            );
        }

        let pretty = serde_json::to_string_pretty(&snap).unwrap();
        println!("\n=== TelemetrySchema v2 JSON ===");
        println!("{pretty}");

        if let Some(path) = json_out {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            fs::write(&path, pretty).expect("failed to write --json-out");
            println!("\n[OK] Wrote telemetry probe JSON to {}", path.display());
        }
    }
}
