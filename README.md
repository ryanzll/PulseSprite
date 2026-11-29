**English** | [简体中文](README.zh-CN.md)

# PulseSprite

A lightweight cross-platform desktop system-status sprite for Windows and macOS, built from a **Rust/Tauri desktop client** (native system tray + layered transparent desktop pet) and **PulseSprite Studio**, a standalone static web workshop for character animation.

## Project layout

| Directory | Purpose |
| :--- | :--- |
| `crates/` | Rust shared core libraries decoupled from the UI and host frameworks: `pulsesprite-core` (Manifest v2 parsing, ZIP/directory asset-pack loading, multi-layer scene compositing) and `pulsesprite-telemetry` (unprivileged system-metric collection; native on Windows, with a macOS fallback) |
| `app/` | Tauri desktop host app (cross-platform system tray, floating transparent sprite window, settings UI, hot-reloadable `.zip` skin packs; Win32 window layer on Windows) |
| `studio/` | Standalone PulseSprite Studio frontend (`npm --prefix studio run build` outputs to `studio/dist/`; supports transparent-canvas composition, 8 categories × 5 levels of effects, custom gradients, and full `.zip` config save/load) |
| `assets/` | Visual assets: `assets/packs/` holds built-in character packs (default: `sprite_aqua_star`); `assets/overlay_effects/` holds the 8 × 5 fully transparent overlay effect library |
| `tools/` | Development and release helpers: `tools/open_studio.bat` (one-click Studio launch), `tools/build/` (Windows packaging and verification), `tools/generators/` (asset generation scripts), `tools/bench/` (performance and memory benchmark scripts) |
| `doc/` | Design docs, development notes, and benchmark reports (`doc/reports/`) |
| `dist/` | Release artifacts (`dist/windows/` portable client and offline Studio bundle) |

## Common commands

```powershell
# Launch PulseSprite Studio (local static server)
.\tools\open_studio.bat

# Run Studio unit tests and production build
npm --prefix studio test
npm --prefix studio run build

# Run Rust workspace unit tests and release build
cargo test --workspace --offline
cargo build --release --workspace --offline

# Regenerate the built-in `sprite_aqua_star` character pack
node tools\generators\generate_star_aqua_pack.mjs

# Package the portable Windows client + offline Studio
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build\build_windows_release.ps1
```
