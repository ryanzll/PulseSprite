**English** | [简体中文](README.zh-CN.md)

<p align="center">
  <img src="assets/brand/app-icon.svg" width="128" height="128" alt="PulseSprite icon">
</p>

<h1 align="center">PulseSprite</h1>

A cross-platform (Windows / macOS) desktop system-status sprite built with Rust/Tauri. It turns hardware state into a character: you decide how it looks and what effects it plays, then bind them to any metric — CPU, memory, temperature, fan, and more. The desktop client shows it in the tray or as a transparent, always-on-top sprite; **PulseSprite Studio** is the visual editor for packs and bindings.

## Demo

The demos below use the built-in `sprite_aqua_star` pack and effect library. Every animation can be re-bound to a different hardware metric in Studio.

**Desktop sprite**

![PulseSprite desktop sprite reacting to simulated system load](doc/media/pet-demo.gif)

| Animation | Hardware state | Built-in binding |
| :--- | :--- | :--- |
| Water fill | Memory usage | `mem.usage`, 0–100% |
| Star spin speed | CPU load | `cpu.usage`, 0.5–4 fps |
| Star body color | CPU temperature | `temp.cpu`, 40 °C cyan → 85 °C red |
| Pinwheel | Fan speed | `fan.cpu`, 2.8–10 fps |

**Overlay effects** — 8 categories × 5 levels, used as layers in the desktop sprite's scene (not available in the 16–32 px tray icon); each can be bound to a hardware state: sweat → CPU/memory load, steam → temperature, fire aura → CPU/GPU load or temperature, sleep → low load, dizzy → memory/overload, electric spark → GPU/network/disk, stress → CPU/high temp, happy sparkle → battery/recovery.

![Overlay effects library](doc/media/overlay-effects.gif)

**Tray icon states**

One tray icon over a simulated workload; the blue waterline behind it is memory usage (0–8 levels, rebindable).

![Animated tray icon states](doc/media/tray-states.gif)

| Animation | Hardware state | Built-in behavior |
| :--- | :--- | :--- |
| Tray body | CPU load | tray layer playing the same 12-frame star animation as the desktop sprite (`cpu.usage`, 2.8–10 fps; same animation + same metric = same frame). Layers and their metrics are set under "Tray layers" in Settings |
| Background waterline | Memory usage | 0–8 fill levels drawn behind the icon |
| Hot coloring | CPU temperature | warm tint at 65–80 °C (tray mood tint binding) |

## Why PulseSprite

Desktop pets play fixed scripts; system monitors show numbers. PulseSprite lets you define any visual and bind it to any metric — then run it in the tray or on the desktop.

| | Scripted pets | Monitoring widgets | PulseSprite |
| :--- | :--- | :--- | :--- |
| Live data drives the visuals | No | Mostly graphs and gauges | **Frames, speed, tint and fill** |
| Custom character and effects | Edit scripts by hand | Skins/plugins | **Visual Studio + `.zip` packs** |
| Where it runs | Desktop only | Desktop widgets | **Tray first; desktop sprite optional** |
| Footprint and platform | Varies | Varies | **Rust/Tauri, Windows + macOS** |

- **Bind anything** — CPU to animation speed, memory to fill level, temperature to tint, fan to a prop, with linear or step mappings.
- **Tray-first and light** — a 16–32 px animated icon with tooltip and right-click menu; the desktop sprite is opt-in.
- **Offline and self-contained** — no account, no cloud, no bundled game engine.

## Project layout

| Directory | Purpose |
| :--- | :--- |
| `crates/` | Rust shared core libraries decoupled from the UI and host frameworks: `pulsesprite-core` (Manifest v2 parsing, ZIP/directory asset-pack loading, multi-layer scene compositing) and `pulsesprite-telemetry` (unprivileged system-metric collection; native on Windows and macOS) |
| `app/` | Tauri desktop host app (cross-platform system tray, floating transparent sprite window, settings UI, hot-reloadable `.zip` skin packs; Win32 window layer on Windows, `NSPanel` on macOS) |
| `studio/` | Standalone PulseSprite Studio frontend (`npm --prefix studio run build` outputs to `studio/dist/`; supports transparent-canvas composition, 8 categories × 5 levels of effects, custom gradients, and full `.zip` config save/load) |
| `assets/` | Visual assets: `assets/packs/` holds built-in character packs (default: `sprite_aqua_star`); `assets/overlay_effects/` holds the 8 × 5 fully transparent overlay effect library; `assets/brand/` holds the app icon SVG sources (render them with `node tools/generators/generate_app_icons.mjs`) |
| `tools/` | Development and release helpers: `tools/open_studio.bat` (Windows one-click Studio launch), `tools/build/` (Windows and macOS packaging; Windows verification), `tools/generators/` (asset generation scripts), `tools/bench/` (performance and memory benchmark scripts), `tools/sensor-helper/` (Windows fan/temperature bridge built on LibreHardwareMonitor) |
| `doc/` | Design docs, development notes, and benchmark reports (`doc/reports/`) |
| `dist/` | Generated release output (`dist/windows/` portable client and offline Studio bundle; `dist/macos/` `.app` and `.dmg`) |

## Common commands

The commands below use Windows shell syntax. The `npm` and `cargo` commands work unchanged on macOS (use forward slashes for paths); see [macOS](#macos) below.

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

# Package both portable Windows clients (with-runtime + without-runtime) and the offline Studio
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build\build_windows_release.ps1
```

## Windows

Download the portable Windows packages from [GitHub Releases](https://github.com/ryanzll/PulseSprite/releases/latest). Two variants are published; they contain the same client, character pack and sensor helper, and differ only in how the helper's .NET runtime is shipped:

| Package | Download size | .NET required | Use when |
| :--- | ---: | :--- | :--- |
| `PulseSprite-v0.2.0-win64-portable-with-runtime.zip` | ~36 MB | No — runtime is bundled | Recommended default; works on any Windows 10/11 x64 machine |
| `PulseSprite-v0.2.0-win64-portable-without-runtime.zip` | ~4 MB | **Yes — .NET 10 Runtime** | You already have (or want to install) [.NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0) |

Both builds are complete and standalone: unzip and run `PulseSprite.exe`. The without-runtime build checks for `Microsoft.NETCore.App` 10.x once at startup; if it is missing, PulseSprite shows a dialog with the download page and exits without starting the tray or floating sprite. .NET 8/9 does not satisfy the requirement. No other part of the app checks the runtime again.

Studio is not included in this release yet: its exporter still writes the legacy pack manifest, so packs exported from it do not load in the current client (which only accepts the `animations` + `tray.layers` schema). Studio will be published again after that migration.

## macOS

Download `PulseSprite-v0.2.0-macos-arm64.dmg` (~3 MB, Apple Silicon, macOS 11+) from [GitHub Releases](https://github.com/ryanzll/PulseSprite/releases/latest), open it and drag PulseSprite to Applications. The app is only ad-hoc signed (not notarized), so the first launch is blocked by Gatekeeper: right-click the app and choose Open, or run `xattr -dr com.apple.quarantine /Applications/PulseSprite.app`. SHA-256: `5f8ec679bea0c991cf415533fb2e1ec606ac11ae78f2b5d0971ff2a23cea601d`. Intel Macs are not covered by this build; build from source below.

### Build from source

Requires Xcode command-line tools, Rust (`rustup`) and Node.js.

```bash
# Run the tray app + floating sprite (debug build)
cargo run -p pulsesprite

# Probe telemetry from the terminal
cargo run -p pulsesprite-telemetry --bin telemetry_probe

# Test the workspace
cargo test --workspace

# Build dist/macos/PulseSprite.app and a .dmg (ad-hoc signed; add --skip-tests / --no-dmg as needed)
tools/build/build_macos_release.sh
```

PulseSprite runs as a menu-bar app (no Dock icon). The tray icon menu has Settings, pet show/lock, pause and Quit. The sprite is a transparent, always-on-top panel on all Spaces: drag to move, double-click or right-click for the menu, and "lock" makes it click-through. Launch-at-login writes `~/Library/LaunchAgents/com.pulsesprite.app.plist`. The tray icon is colored (not a template image), so it keeps its colors in light and dark menu bars.

Telemetry on macOS is collected without privileges:

| Metric | Source | Notes |
| :--- | :--- | :--- |
| `cpu.usage` | Mach `host_statistics` | Total across cores |
| `mem.usage` | `sysinfo` (Mach VM statistics) | Used / total |
| `disk.usage` | IOKit `IOBlockStorageDriver` | Busy-time percent, plus read/write MB/s |
| `net.speed` | `sysinfo`, `enN` interfaces | Loopback/tunnel/virtual interfaces excluded |
| `battery.level` | IOKit power sources | Unavailable on desktop Macs |
| `temp.cpu` / `temp.gpu` | IOHID sensors (Apple Silicon), SMC (Intel) | Hottest SoC die sensor; GPU only if a GPU-named sensor exists |
| `fan.cpu` / `fan.sys` | AppleSMC | Fan 0 / Fan 1; unavailable on fanless Macs (e.g. MacBook Air) |
| `gpu.usage` | not available | No unprivileged source; reported as unavailable |

Metrics that are not available are reported as such (never faked), with the reason in the sensor diagnostics. The Windows-only sensor bridge (PawnIO / HWiNFO / LibreHardwareMonitor) does not apply on macOS.
