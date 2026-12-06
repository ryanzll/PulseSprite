# PulseSprite v0.2.0

First public release: a cross-platform desktop system-status sprite for Windows and macOS, with a tray animation, a transparent floating sprite, and optional fan/temperature sensors.

## Downloads

| File | Size | .NET required | Notes |
| :--- | ---: | :--- | :--- |
| `PulseSprite-v0.2.0-win64-portable-with-runtime.zip` | 36.09 MB | No — bundled | Recommended default. The sensor helper carries the .NET runtime inside its exe. |
| `PulseSprite-v0.2.0-win64-portable-without-runtime.zip` | 4.10 MB | **Yes — .NET 10 Runtime** | Smaller download. Requires [.NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0) (x64). The app checks once at startup and shows a download prompt if it is missing. |
| `SHA256SUMS.txt` | 341 B | — | Checksums for all three downloads above. |
| `PulseSprite-v0.2.0-macos-arm64.dmg` | 2.88 MB | — | macOS 11+, Apple Silicon (arm64). Ad-hoc signed, not notarized. |

Studio is not included in this release; see the known issue below.

Both Windows clients are complete and standalone: unzip and run `PulseSprite.exe`. No installer is used.

## Install

### Windows

1. Download the Windows package that matches your machine.
2. Unzip it to any folder.
3. Run `PulseSprite.exe`. It starts in the system tray and shows the floating sprite.
4. Right-click the tray icon for Settings, pause/resume, autostart, skin pack import and Quit.

For the without-runtime package, install .NET 10 Runtime first. .NET 8/9 does not satisfy the requirement. If it is missing, PulseSprite shows a top-most dialog with the download page and exits without starting the tray or sprite.

### macOS

1. Download `PulseSprite-v0.2.0-macos-arm64.dmg` (Apple Silicon, macOS 11+).
2. Open it and drag PulseSprite to Applications.
3. First launch: right-click the app and choose Open (the build is not notarized), or run `xattr -dr com.apple.quarantine /Applications/PulseSprite.app`.
4. PulseSprite runs as a menu-bar app (no Dock icon). The menu-bar icon has Settings, pet show/lock, pause and Quit.

## Verification

- Rust workspace tests, without-runtime build tests (`require-dotnet-runtime` feature) and Studio unit tests all pass.
- Both Windows packages load the bundled `sprite_aqua_star` pack (65 frames, scene enabled, 24 px tray icon at 150% DPI).
- Single-instance mutex, settings WebView2 open/close, and unprivileged telemetry probe verified on Windows 11.
- Without-runtime package, missing-runtime path verified: dialog contains the download URL, dismissing it exits with code 2 and no UI is created.
- macOS (arm64): Rust workspace tests pass and the ad-hoc signature passes `codesign --verify --deep --strict`.
- 4 fps animated run (Windows): ~16 MB working set, 0.06% average CPU, no handle/GDI growth.

## Known issues

- **Studio is not included in this release.** Studio still writes the legacy `tray.states` manifest; the client now only loads the `animations` + `tray.layers` schema. Packs exported from Studio therefore load with 0 frames. Studio will be published again after its migration.
- The Windows binaries are unsigned. Windows 11 Smart App Control may show a warning for unsigned executables. Verify the SHA-256 values above before running.
- The macOS build is ad-hoc signed and not notarized, so Gatekeeper blocks the first launch (see the macOS install steps above). Only an arm64 build is provided; Intel Macs need to build from source.

## Checksums

```
D460EE4D70F8FC28EC4D21E2066E70AB0D58703056C2CC805AD0C8CE6C03B501  PulseSprite-v0.2.0-win64-portable-with-runtime.zip
CC83BBC883677435279B1D96D96B0301C8738206D778F4E94512E558218FFF8F  PulseSprite-v0.2.0-win64-portable-without-runtime.zip
5F8EC679BEA0C991CF415533FB2E1EC606AC11AE78F2B5D0971FF2A23CEA601D  PulseSprite-v0.2.0-macos-arm64.dmg
```

---

## 简体中文

# PulseSprite v0.2.0

首个公开版本：Windows / macOS 桌面系统状态小精灵，支持托盘动画、透明悬浮桌宠，以及可选的风扇/温度传感器。

## 下载

| 文件 | 大小 | 是否需要 .NET | 说明 |
| :--- | ---: | :--- | :--- |
| `PulseSprite-v0.2.0-win64-portable-with-runtime.zip` | 36.09 MB | 否，已打包 | 推荐默认版；传感器助手内嵌 .NET 运行时。 |
| `PulseSprite-v0.2.0-win64-portable-without-runtime.zip` | 4.10 MB | **是，需 .NET 10 Runtime** | 体积更小；需安装 [.NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0)（x64）。启动时检测，缺失会弹窗给下载地址并退出。 |
| `SHA256SUMS.txt` | 341 B | — | 上述三个下载文件的校验值。 |
| `PulseSprite-v0.2.0-macos-arm64.dmg` | 2.88 MB | — | macOS 11+，Apple Silicon (arm64)；ad-hoc 签名，未公证。 |

本次不包含 Studio，原因见下方已知问题。

两个 Windows 客户端都是完整独立包：解压后直接运行 `PulseSprite.exe`，无需安装程序。

## 安装

### Windows

1. 按机器选择下载 with-runtime 版或 without-runtime 版。
2. 解压到任意目录。
3. 运行 `PulseSprite.exe`：托盘图标与悬浮桌宠会启动。
4. 右键托盘图标可打开设置、暂停/恢复、开机自启、导入皮肤包和退出。

without-runtime 版请先安装 .NET 10 Runtime；.NET 8/9 不满足要求。若缺失，PulseSprite 会在启动时弹出置顶对话框（含下载地址），关闭后直接退出，不会创建托盘或悬浮窗。

### macOS

1. 下载 `PulseSprite-v0.2.0-macos-arm64.dmg`（Apple Silicon，macOS 11+）。
2. 打开后将 PulseSprite 拖入“应用程序”。
3. 首次启动：右键点击应用选择“打开”（本构建未公证），或运行 `xattr -dr com.apple.quarantine /Applications/PulseSprite.app`。
4. 以菜单栏应用运行（无 Dock 图标），菜单栏图标提供设置、桌宠显示/锁定、暂停和退出。

## 已知问题

- **本次不发布 Studio。** Studio 仍写入旧版 `tray.states` manifest，客户端只接受 `animations` + `tray.layers` 新格式，因此 Studio 导出的角色包加载后帧数为 0。Studio 迁移完成后会重新发布。
- Windows 二进制未签名，Windows 11 智能应用控制可能提示风险；请先核对上方 SHA-256。
- macOS 构建仅 ad-hoc 签名、未公证，首次启动会被 Gatekeeper 拦截（见上方 macOS 安装步骤）。仅提供 arm64 构建，Intel Mac 请从源码构建。
