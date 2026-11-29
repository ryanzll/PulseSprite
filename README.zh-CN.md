**简体中文** | [English](README.md)

# PulseSprite

轻量级跨平台（Windows / macOS）桌面系统状态监控小精灵：由 **Rust/Tauri 桌面客户端**（原生系统托盘 + 分层透明桌宠）与独立静态 Web **PulseSprite Studio** 角色动画工坊组成。

## 目录结构

| 目录 | 用途 |
| :--- | :--- |
| `crates/` | 与 UI/宿主框架解耦的 Rust 共享核心库：`pulsesprite-core`（Manifest v2 解析、ZIP/目录资源包加载、多图层场景合成引擎）与 `pulsesprite-telemetry`（无提权系统指标采集；Windows 原生采集，macOS 提供回退方案） |
| `app/` | Tauri 桌面端宿主应用（跨平台系统托盘、悬浮透明桌宠窗口、设置界面与 `.zip` 皮肤包热加载；Windows 下使用 Win32 窗口层） |
| `studio/` | 独立的 PulseSprite Studio 前端工程（`npm --prefix studio run build` 构建至 `studio/dist/`，支持透明画布编排、8 类 5 级特效、自定义渐变及完整配置 `.zip` 保存/加载） |
| `assets/` | 项目视觉资产：`assets/packs/` 存放内置成品角色包（默认 `sprite_aqua_star`），`assets/overlay_effects/` 存放 8 类 × 5 级纯透明叠加特效库 |
| `tools/` | 开发与发布辅助工具：`tools/open_studio.bat`（一键启动 Studio）、`tools/build/`（Windows 打包与校验）、`tools/generators/`（资源生成脚本）、`tools/bench/`（性能与内存基准脚本） |
| `doc/` | 设计文档、开发总结与基准测试报告（`doc/reports/`） |
| `dist/` | 发行打包输出产物（`dist/windows/` 便携客户端与 Studio 离线包） |

## 常用命令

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

# 打包 Windows 便携客户端 + 离线 Studio
powershell -NoProfile -ExecutionPolicy Bypass -File tools\build\build_windows_release.ps1
```
