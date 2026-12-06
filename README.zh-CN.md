**简体中文** | [English](README.md)

<p align="center">
  <img src="assets/brand/app-icon.svg" width="128" height="128" alt="PulseSprite 图标">
</p>

<h1 align="center">PulseSprite</h1>

跨平台（Windows / macOS）桌面系统状态小精灵，基于 Rust/Tauri。它把硬件状态变成角色：外观与特效由你定义，再绑定到任意指标——CPU、内存、温度、风扇等。桌面端以系统托盘或透明置顶桌宠呈现；**PulseSprite Studio** 是可视化的角色包与绑定编辑器。

## 动态演示

以下使用内置 `sprite_aqua_star` 角色包与特效库。所有动画都可以在 Studio 中重新绑定到其他硬件指标。

**桌面角色**

![PulseSprite 桌面角色响应模拟系统负载](doc/media/pet-demo.gif)

| 动画 | 对应硬件状态 | 内置绑定 |
| :--- | :--- | :--- |
| 水箱水位 | 内存占用 | `mem.usage`，0–100% |
| 星核转速 | CPU 负载 | `cpu.usage`，0.5–4 fps |
| 星核本体颜色 | CPU 温度 | `temp.cpu`，40°C 青 → 85°C 红 |
| 风车 | 风扇转速 | `fan.cpu`，2.8–10 fps |

**叠加特效** — 8 类 × 5 级，作为桌面角色的场景图层使用（16–32 px 托盘图标不支持）；每类都可绑定到不同硬件状态：出汗 → CPU/内存负载，蒸汽 → 温度，火焰 → CPU/GPU 负载或温度，打盹 → 低负载，晕眩 → 内存/过载，电流 → GPU/网络/磁盘，压力 → CPU/高温，开心 → 电量/恢复。

![叠加特效库](doc/media/overlay-effects.gif)

**托盘图标状态**

单个托盘图标在模拟负载下的表现；图标背后的蓝色水位 = 内存占用（0–8 档，可重绑）。

![托盘图标状态动画](doc/media/tray-states.gif)

| 动画 | 对应硬件状态 | 内置行为 |
| :--- | :--- | :--- |
| 托盘本体 | CPU 负载 | 托盘图层播放与桌面小灵相同的 12 帧星核动画（`cpu.usage`，2.8–10 fps；同动画 + 同指标 = 同一帧）。图层及其指标在设置的「托盘图层」中配置 |
| 背景水位条 | 内存占用 | 0–8 档，绘制在图标背后 |
| 高温配色 | CPU 温度 | 65–80°C 暖色染色（托盘本体染色绑定） |

## 与其他工具的区别

桌宠播放固定脚本，监控工具只显示数字。PulseSprite 让你定义任意视觉表现，再绑定到任意指标——在托盘或桌面上运行。

| | 传统桌宠 | 桌面监控组件 | PulseSprite |
| :--- | :--- | :--- | :--- |
| 实时数据驱动画面 | 否 | 多为图表与仪表 | **帧、速度、染色与填充** |
| 自定义角色与特效 | 手改脚本 | 皮肤/插件 | **可视化 Studio + `.zip` 角色包** |
| 运行位置 | 仅桌面 | 桌面组件 | **托盘优先，桌宠可选** |
| 占用与平台 | 不一 | 不一 | **Rust/Tauri，Windows + macOS** |

- **任意绑定** —— CPU 控制动画速度、内存控制填充、温度控制染色、风扇控制道具，支持线性/分段映射。
- **托盘优先、轻量** —— 16–32 px 动画图标，带 tooltip 与右键菜单；桌宠为主动开启的增强层。
- **离线自包含** —— 无账号、无云端、无内置游戏引擎。

## 目录结构

| 目录 | 用途 |
| :--- | :--- |
| `crates/` | 与 UI/宿主框架解耦的 Rust 共享核心库：`pulsesprite-core`（Manifest v2 解析、ZIP/目录资源包加载、多图层场景合成引擎）与 `pulsesprite-telemetry`（无提权系统指标采集；Windows 与 macOS 原生采集） |
| `app/` | Tauri 桌面端宿主应用（跨平台系统托盘、悬浮透明桌宠窗口、设置界面与 `.zip` 皮肤包热加载；Windows 下使用 Win32 窗口层，macOS 下使用 `NSPanel`） |
| `studio/` | 独立的 PulseSprite Studio 前端工程（`npm --prefix studio run build` 构建至 `studio/dist/`，支持透明画布编排、8 类 5 级特效、自定义渐变及完整配置 `.zip` 保存/加载） |
| `assets/` | 项目视觉资产：`assets/packs/` 存放内置成品角色包（默认 `sprite_aqua_star`），`assets/overlay_effects/` 存放 8 类 × 5 级纯透明叠加特效库，`assets/brand/` 存放应用图标的 SVG 源文件（用 `node tools/generators/generate_app_icons.mjs` 生成各平台图标） |
| `tools/` | 开发与发布辅助工具：`tools/open_studio.bat`（Windows 一键启动 Studio）、`tools/build/`（Windows / macOS 打包，Windows 校验）、`tools/generators/`（资源生成脚本）、`tools/bench/`（性能与内存基准脚本）、`tools/sensor-helper/`（基于 LibreHardwareMonitor 的 Windows 风扇/温度桥接助手） |
| `doc/` | 设计文档、开发总结与基准测试报告（`doc/reports/`） |
| `dist/` | 生成的发行产物（`dist/windows/` 便携客户端与 Studio 离线包） |

## 常用命令

以下命令使用 Windows Shell 语法；`npm` 与 `cargo` 命令在 macOS 上同样适用（路径改用正斜杠）；macOS 说明见下文 [macOS](#macos)。

```powershell
# 启动 PulseSprite Studio（本地静态服务）
.\tools\open_studio.bat

# 运行 Studio 单元测试与生产构建
npm --prefix studio test
npm --prefix studio run build

# 运行 Rust 工作区单元测试与 Release 编译
cargo test --workspace --offline
cargo build --release --workspace --offline

# 重新生成内置「星核水境 (sprite_aqua_star)」角色包
node tools\generators\generate_star_aqua_pack.mjs

# 打包两个 Windows 便携客户端（with-runtime 版 + without-runtime 版）与离线 Studio
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build\build_windows_release.ps1
```

## Windows

从 [GitHub Releases](https://github.com/ryanzll/PulseSprite/releases/latest) 下载 Windows 便携包。发布两个版本，客户端、角色包和传感器助手完全相同，差别只在助手所需的 .NET 运行时如何提供：

| 包 | 下载大小 | 是否需要 .NET | 适用场景 |
| :--- | ---: | :--- | :--- |
| `PulseSprite-v0.2.0-win64-portable-with-runtime.zip` | 约 36 MB | 否，运行时已打包 | 推荐默认；任意 Windows 10/11 x64 解压即用 |
| `PulseSprite-v0.2.0-win64-portable-without-runtime.zip` | 约 4 MB | **是，需 .NET 10 Runtime** | 已安装（或愿意安装）[.NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0) |

两个版本都是完整的独立包：解压后运行 `PulseSprite.exe` 即可。without-runtime 版会在启动时检查一次 `Microsoft.NETCore.App` 10.x；缺失时弹出带下载地址的对话框，并在启动托盘/悬浮窗之前退出。.NET 8/9 不满足要求。软件其他位置不再做运行时检查。

本次暂不发布 Studio：当前 Studio 导出器仍写入旧版角色包 manifest，因此 Studio 导出的角色包暂时无法被当前客户端加载（客户端只接受 `animations` + `tray.layers` 新格式）。Studio 迁移完成后会重新发布。

## macOS

从 [GitHub Releases](https://github.com/ryanzll/PulseSprite/releases/latest) 下载 `PulseSprite-v0.2.0-macos-arm64.dmg`（约 3 MB，Apple Silicon，macOS 11+），打开后将 PulseSprite 拖入“应用程序”。应用仅做了 ad-hoc 签名（未公证），首次启动会被 Gatekeeper 拦截：右键点击应用选择“打开”，或运行 `xattr -dr com.apple.quarantine /Applications/PulseSprite.app`。SHA-256：`5f8ec679bea0c991cf415533fb2e1ec606ac11ae78f2b5d0971ff2a23cea601d`。本构建不支持 Intel Mac，请使用下方方式从源码构建。

### 从源码构建

需要 Xcode 命令行工具、Rust（`rustup`）与 Node.js。

```bash
# 运行托盘应用 + 悬浮桌宠（debug 构建）
cargo run -p pulsesprite

# 在终端探测遥测数据
cargo run -p pulsesprite-telemetry --bin telemetry_probe

# 测试整个工作区
cargo test --workspace

# 构建 dist/macos/PulseSprite.app 与 .dmg（ad-hoc 签名；可加 --skip-tests / --no-dmg）
tools/build/build_macos_release.sh
```

PulseSprite 在 macOS 上以菜单栏应用运行（无 Dock 图标）。托盘菜单包含设置、桌宠显示/锁定、暂停与退出。桌宠是跨所有桌面空间的透明置顶面板：拖动移动，双击或右键打开菜单，“锁定”后鼠标穿透。开机自启会写入 `~/Library/LaunchAgents/com.pulsesprite.app.plist`。托盘图标为彩色（非 template 图标），在浅色/深色菜单栏下都保持原色。

macOS 上的遥测均为无提权采集：

| 指标 | 来源 | 说明 |
| :--- | :--- | :--- |
| `cpu.usage` | Mach `host_statistics` | 全部核心合计 |
| `mem.usage` | `sysinfo`（Mach VM 统计） | 已用 / 总量 |
| `disk.usage` | IOKit `IOBlockStorageDriver` | 磁盘忙碌时间百分比，另有读写 MB/s |
| `net.speed` | `sysinfo`，`enN` 接口 | 排除回环/隧道/虚拟接口 |
| `battery.level` | IOKit 电源信息 | 台式 Mac 不可用 |
| `temp.cpu` / `temp.gpu` | IOHID 传感器（Apple Silicon）、SMC（Intel） | 取最热的 SoC die 传感器；仅当存在 GPU 命名传感器时提供 GPU 温度 |
| `fan.cpu` / `fan.sys` | AppleSMC | 风扇 0 / 风扇 1；无风扇机型（如 MacBook Air）不可用 |
| `gpu.usage` | 不可用 | 无免提权数据源，报告为不可用 |

不可用的指标会如实标记为不可用（不伪造数值），原因见传感器诊断信息。Windows 专用的传感器桥接（PawnIO / HWiNFO / LibreHardwareMonitor）不适用于 macOS。
