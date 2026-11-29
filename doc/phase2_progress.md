# PulseSprite第二阶段工程进度与新 Session 交接文档

> **更新日期**：`2026-11-22`  
> **适用用途**：新开 Session 时直接阅读本文档，即可无缝从当前断点（**Windows 交付闭环与多图层透明动画场景协议已完成；后续可选 macOS 适配与生产代码签名证书**）继续推进，无需翻查历史对话。  
> **关联规划与报告**：[implementation_plan_v2.md](./implementation_plan_v2.md)、[phase2a_gate_report.md](./reports/phase2a_gate_report.md)、[windows_release_readiness.md](./reports/windows_release_readiness.md)、[phase1_summary.md](./phase1_summary.md)

---

## 1. 当前阶段总览与范围调整

- **架构演进确认**：已完成 Windows 桌面常驻“原生托盘 + Win32 原生分层悬浮小灵（`WS_EX_LAYERED` + `UpdateLayeredWindow`，零 WebView2 常驻）+ 客户端精简状态/颜色绑定设置 + 独立 Web 创作台 Studio 多图层场景编辑器”全链路闭环（macOS 适配暂缓）。
- **各子阶段状态**：

| 阶段 | 状态 | 说明 |
| :--- | :--- | :--- |
| **Phase 2A** | **`[已完成并过门禁]`** | Rust 真实硬件采集核心库 + Tauri v2 托盘常驻与 WebView2 销毁回收 120s 实测全通过 |
| **Phase 2B** | **`[已完成并通过单测与桌面回归]`** | `pulsesprite-core` 自由绑定引擎、`v2/v1` 与 `.zip` 角色包加载器、设置面板全上线 |
| **Phase 2C** | **`[Windows 已上线 ✅ / macOS 待适配]`** | 共享纯 Rust RGBA 渲染层（[pet_renderer.rs](../crates/pulsesprite-core/src/pet_renderer.rs) + [scene.rs](../crates/pulsesprite-core/src/scene.rs)）+ Win32 原生分层窗壳（[pet_window.rs](../app/src-tauri/src/pet_window.rs)）；支持自定义多图层透明场景（含如 `160×64` 多灵并排画布与无状态背景/前景层）、独立调速/按值换帧/**分档按 FPS 播放动画 (`stage_anim`)**/条件显隐/保描边着色/**随指标透明渐变 (`opacity_metric`)**、`composite_rules` 综合条件与 2×2 多指标实时胶囊；实测 WS `16.64 MB`、GDI `9→9 (0)` |
| **Phase 2D** | **`[已完成并过 E2E 验收]`** | Studio 精简双栏创作台：默认进入「场景创作」并弹出新建/模板入口，右栏固定顺序整合图层名称 + 驱动/试玩 + 原位动画帧区（分档采用单行手风琴 + FPS + 一键复制、新档默认留空）+ 按需效果开关，内置 **Godot 式雪碧图 FPS 网格切帧器**；核心 TS 单测（8/8）、`studio/dist/` 构建及 `Studio Scene .zip → PulseSprite.exe` 跨语言联调全通过 |
| **Phase 2E (Windows)** | **`[Windows 交付闭环已完成 ✅]`** | 多分辨率品牌图标、单实例互斥、HKCU 自启动、客户端基本绑定覆盖（`save_scene_override` / `reset_scene_override`）、解耦双包与验证流水线全通过 |
| **Phase 2E (macOS / 商用证书)** | **`[暂缓 / 待办]`** | macOS `NSStatusItem` / `NSPanel + CALayer(CGImage)` 实机适配、Apple Silicon 采集、正式生产 Authenticode/Notarization 证书采购 |

---

## 2. 本地开发环境与直接可用命令

- **已就绪工具链**：
  - **Rust / Cargo**：`rustc 1.100.0` / `cargo 1.100.0`（位于 `%USERPROFILE%\.cargo\bin`）
  - **VS / MSVC / Windows SDK**：VS 18 Professional（`MSVC 14.51.36231`）、Windows SDK `10.0.26100.0`
  - **Web / Studio**：Node `v26.13.1`、npm `11.20.0`
  - **WebView2 Runtime**：`157.0.4341.46`
  - **Cargo 网络与离线配置**：项目根目录已配置 [.cargo/config.toml](../.cargo/config.toml)（关闭 `http.multiplexing` 并启用 `rsproxy-sparse` 镜像，规避直连 `crates.io` 的 HTTP/2 流重置），全部 Rust 依赖已锁定并缓存于 [Cargo.lock](../Cargo.lock)。
- **常用验证与运行命令（PowerShell，支持 `--offline`）**：
  ```powershell
  cd f:\work\PersonalProject\PulseSprite
  $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

  # 1. 运行全工作区 Rust 单元测试（29 项）
  cargo test --workspace --offline

  # 2. 构建 Release 二进制（target/release/PulseSprite.exe 与 telemetry_probe.exe）
  cargo build --release --workspace --offline

  # 3. 直接运行桌面常驻托盘客户端（右键托盘打开 3 标签页设置面板或切换预设）
  .\target\release\PulseSprite.exe

  # 4. 复测真实非提权硬件采集探针
  .\target\release\telemetry_probe.exe --samples 5 --interval-ms 1000
  ```

---

## 3. 已验证成果与真机实测硬数据

### 3.1 Phase 2A：底层硬件采集与技术栈拍板（[phase2a_gate_report.md](./reports/phase2a_gate_report.md)）
1. **`crates/pulsesprite-telemetry`（`[已验证]` 3/3 单元测试通过，非提权实测完成）**：
   - 运行结果见 [phase2a_telemetry_probe.json](./reports/phase2a_telemetry_probe.json)（`elevated: false`，热态 2 样本总耗时 `1,171 ms`）：
     - **稳定实时可用**：`cpu.usage`（`GetSystemTimes`）、`mem.usage`（`GlobalMemoryStatusEx`）、`gpu.usage`（`PdhAddEnglishCounterW` 读 `\GPU Engine(*)\Utilization Percentage`，本机枚举 `489` 个实例 / `7` 个引擎组）、`disk.usage`（PDH `PhysicalDisk(_Total)`）、`net.speed`（`GetIfTable2` 过滤 `HardwareInterface`）。
     - **粗粒度可用**：`temp.cpu`（PDH `\Thermal Zone Information(*)\High Precision Temperature` `\_TZ.TZ00`，实测 `27.85°C`，属于固件 ACPI 热区而非逐核 CPU Package 精温）。
     - **诚实标记不可用（`available: false, ratio: 0.0`）**：`temp.gpu`（本机无 `nvml.dll`/`atiadlxx.dll`，`ControlLib.dll` 存在待后续可选探针）、`fan.rpm`（无提权 WMI `Win32_Fan` 返回 `0` 行）、`battery.level`（台式机无电池）。
2. **Tauri v2 准入实测门（vs Godot 4.7.2 Release）**：
   - 二进制体积从 `104.28 MiB` 降至 `3.37 MiB`（Phase 2B 扩展功能后为 `3.60 MiB`）；
   - `T1_tauri_tray_2fps_120s`（120 秒 `2.0 fps` + 1s 采集）：Working Set **`19.68 MB`**（门禁 `< 25 MB` ✅）、Private **`6.52 MB`**、CPU **`0.01%`**（门禁 `< 0.2%` ✅）、GDI **`7 → 7 (Diff: 0)`**、零 GPU/WebView2 驱动 DLL；
   - `T2_tauri_webview_reclaim`：开启设置窗口时 `msedgewebview2.exe` 拉起 6 进程（`383.98 MB WS`），调用 `win.destroy()` 后 2 秒内全部退出归零（`x0 / 0 MB` ✅），主进程回落至 `37.66 MB WS / 11.67 MB Priv`（`< 40 MB` 增量门禁 ✅）。

### 3.2 Phase 2B：自由绑定引擎、Pack v2 运行时与设置面板（`[已验证]`）
1. **`crates/pulsesprite-core`（13/13 单元测试通过，全程离线 `Cargo.lock` 依赖）**：
   - [builtin_props.rs](../crates/pulsesprite-core/src/builtin_props.rs)：实现并校验 8 个 P7 黄金构图内置道具（`builtin:none`、`mem_bar`、`windmill`、`thermometer`、`battery`、`bolt`、`disk`、`alert`），全部像素严格落在 `16×16` 安全区 `x: 4..15, y: 3..15`；
   - [bindings.rs](../crates/pulsesprite-core/src/bindings.rs)：`Metric → Visual Slot` 自由绑定模型、`fallback` 降级链、3 套一键预设（`daily_balanced` 日常综合 / `gaming_ai` 游戏与 AI / `quiet_office` 静音办公）；
   - [manifest.rs](../crates/pulsesprite-core/src/manifest.rs)：解析 `Pack Manifest v2`（含帧级 `duration_ms` 与 `default_bindings`）并自动兼容升级现有 `v1` 角色包（`packs/sprite_default`、`packs/sprite_alt`），拦截路径穿越；
   - [resolver.rs](../crates/pulsesprite-core/src/resolver.rs)：2 进 5 出滞回状态机、告警优先级抢占、双时钟轮播（`4–6s`）及“纯调速不重置帧序”；
   - [compositor.rs](../crates/pulsesprite-core/src/compositor.rs)：`LazyTrayCache` 按需懒合成、保黑色外描边冷暖着色、`FrameScheduler`（严格锁定均速 `<= 4.0 fps` 防闪烁上限）；
   - [loader.rs](../crates/pulsesprite-core/src/loader.rs)：目录包 + 纯 Rust Stored/Deflate `.zip`（含 CRC32 校验与单层顶目录剥离）扫描与原子加载。
2. **`app/` 客户端与 3 标签页按需设置面板（[lib.rs](../app/src-tauri/src/lib.rs)、[tray.rs](../app/src-tauri/src/tray.rs)、[config.rs](../app/src-tauri/src/config.rs)、[app/ui/](../app/ui/index.html)）**：
   - 支持配置持久化（`%APPDATA%\PulseSprite\config.json`）、托盘右键菜单（设置 / 3 套预设 / 暂停恢复 / 重扫热加载 / 退出）；
   - 设置窗口 3 个标签页：**实时监控与模拟**（9 指标卡片 + 1:1/4× 深浅色托盘实时预览 + 9 指标模拟滑块与 `available` 开关）、**情景预设与自由连线**（预设卡片 + 槽位绑定 + 告警表 + 轮播槽位编辑）、**角色包与热加载**（目录/`.zip` 包切换 + 一键打开 `packs` 目录 + 采集诊断）；
   - 修复 `WindowEvent::Destroyed` 事件回调，基准测试中 `WindowOpen` 状态可准确从 `True` 切回 `False`。
3. **Phase 2B 编译与真机桌面回归结果（最终编辑后实测）**：
   - `cargo test --workspace --offline`：**16/16 通过**（`pulsesprite-core` 13 + `pulsesprite-telemetry` 3），0 警告；
   - `cargo build --release --workspace --offline`：0 警告，`target/release/PulseSprite.exe` 体积 **`3,770,368` bytes（`3.60 MiB`）**；
   - `run_phase2a_benchmark.ps1` 回归（`T1` + `T2`）：
     - `T1_tauri_tray_2fps_120s`（120s，60 样本，[CSV](./reports/p3_T1_tauri_tray_2fps_120s_20261121_171703.csv)）：`is_fallback=False`，`43` 模块，零 GPU/WebView2 DLL，CPU 均值 **`0.02%`**（P95 `0.04%`），Working Set **`21.10 MB`**（结束 `21.03 MB < 25 MB`），Private **`7.07 MB`**，GDI **`7 → 7 (Diff: 0)`**；
     - `T2_tauri_webview_reclaim`（60.8s，[CSV](./reports/p3_T2_tauri_webview_reclaim_20261121_171909.csv)）：开窗 `Win=True`（`WV2 x6`，`395.03 MB WS / 184.12 MB Priv`）→ `win.destroy()` 后 `t=20.6s..60.8s` **`Win=False`** 且 **`WV2 x0 (0 MB)`**，主进程回落 **`38.46 MB WS / 11.80 MB Priv`**。

### 3.3 Phase 2D：独立 Web 版 PulseSprite Studio（`[已验证]`）
已完成零运行时依赖开发依赖安装（仅 `typescript` 与 `vite`）、核心层边界修复、三栏式前端工作台、单元测试、生产构建与跨语言 E2E 联调：
- 工程配置与构建产物：[studio/package.json](../studio/package.json)、[studio/tsconfig.json](../studio/tsconfig.json)、[studio/vite.config.ts](../studio/vite.config.ts)、`studio/dist/`
- 核心模块（位于 [studio/src/core/](../studio/src/core/types.ts)）：
  - `types.ts`：与 `pulsesprite-core` 100% 对齐的 `PackManifestV2` / `BindingProfile` / 3 套预设及 9 标准指标定义；
  - `builtinProps.ts`：8 个 P7 内置道具 + 3 个 Lv 0 零作图模板（`water_drop` / `cat_sprite` / `cyber_orb`）+ 保描边着色与合帧；
  - `singleImageRevival.ts`：第 5.3 节纯本地“单图复活”管线（边缘泛洪去背 / 圆形与圆角徽章裁切 / 脚底 `(0.5, 1.0)` 锚点紧裁切 / `1px` 外描边 / 可读性预警 + 5 状态 16px 整像素离线烘焙器）；已修复透明底 PNG 在 `floodfill` 模式下误将透明角点视作黑色背景而啃掉深色外描边的边界问题；
  - `animDecoder.ts`：纯 TS GIF87a/89a LZW 解码器、APNG 拆帧器、雪碧图网格切分、多帧联合包围盒 `cropTightUnion` 裁切与 2–4 帧防闪烁智能抽帧；
  - `previewCompositor.ts`：对齐 Rust `LazyTrayCache` 的预览合帧器，支持 16/20/24/32px（20px 自动居中补白）、LCM 合帧及防 `hot+hot` 双重变红；
  - `resolverPreview.ts`：与 Rust 一致的自由绑定预演状态机与 `<= 4.0 fps` 帧时钟调度器；
  - `pngEncoder.ts` & `zipExporter.ts`：纯 TS RGBA8 PNG 编码器、Stored `.zip` 打包导出器及 File System Access API 文件夹直写导出。
- 三栏式前端工作台（[studio/index.html](../studio/index.html)、[studio/src/styles.css](../studio/src/styles.css)、[studio/src/main.ts](../studio/src/main.ts)）：
  - **左栏**：Lv 0 模板选用 / Lv 1 单图拖放与内置示例图复活（含 5 状态 16px 烘焙条）/ Lv 2 GIF·APNG·雪碧图拆帧抽帧 / Lv 3 帧级 `duration_ms` 精调与批量导入替换；
  - **中栏**：Windows 11 深色/浅色任务栏 `1:1`（16/20/24/32px）双实景对比 + 6× 像素网格检视 + 9 指标硬件模拟台（含一键异常/缺传感器场景与 `+1s` 滞回步进）；
  - **右栏**：Pack 元信息、3 套情景预设、全槽位自由连线与 `alerts[]` / `tray_rotation_slots[]` 编辑、`.zip` / 文件夹导出与 `manifest.json` 实时预览。
- **Phase 2D 单测、构建与跨语言端到端联调实测结果**：
  - `npm --prefix studio test`：**5/5 通过**（[studio_pipeline.test.ts](../studio/src/tests/studio_pipeline.test.ts)）；
  - `npm --prefix studio run build`：`tsc --noEmit` 零错误，`vite build` 产出 `studio/dist/`（`index.html` `22.41 kB` / `css` `11.63 kB` / `js` `58.61 kB`）；
  - `Studio .zip → PulseSprite.exe` 联调：用 Studio 单图复活导出 `studio_e2e_revival.zip`（43 条目、`121,124` bytes），执行 `.\target\release\PulseSprite.exe --pack-dir=<zip> --bench-paused --disable-telemetry --bench-info-out=<json>`，实测输出 `is_fallback: false`、`pack_id: "studio_e2e_revival"`、`loaded_raw_frames: 14`、`tray_px: 16`；
  - `cargo test --workspace --offline`：**16/16 通过**（`pulsesprite-core` 13 + `pulsesprite-telemetry` 3）。

### 3.4 Phase 2E (Windows) 与多图层透明场景协议：客户端精简绑定、双包构建与全链路验收（`[已验证]`）
完整实测细节见 [windows_release_readiness.md](./reports/windows_release_readiness.md)：
1. **品牌图标、Windows 原生闭环与统一 `scene` 协议**：
   - [generate_app_icons.mjs](../tools/generate_app_icons.mjs)：生成 7 尺寸 `icon.ico`（`16/24/32/48/64/128/256px`，`364,638` bytes）及 `32×32` / `128×128` PNG；
   - [win_platform.rs](../app/src-tauri/src/win_platform.rs)：实现 `SingleInstanceGuard`（`Local\PulseSprite_SingleInstance_v2` 互斥锁）与 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 零提权开机自启（含 3 项单元测试）；
   - **跨端多图层透明动画场景协议（[scene.rs](../crates/pulsesprite-core/src/scene.rs) ↔ [sceneTypes.ts](../studio/src/core/sceneTypes.ts) + [sceneCompositor.ts](../studio/src/core/sceneCompositor.ts)）**：支持自定义矩形场景画布（如 `160×64` 多灵并排）、透明图层 `(x, y, scale, z_index, opacity)` 叠加、纯静态/循环无状态背景与前景图层、单图层 `loop/speed/level_frame/stage_anim`（按数值分档切换不同循环动画）、阈值显隐、保描边调色板着色、随指标动态透明渐变（`opacity_metric`）及全局 `composite_rules` 综合条件（Rust 与 TS 运行逻辑 1:1 对齐）；
   - **Studio 精简双栏场景工作台（[sceneEditor.ts](../studio/src/sceneEditor.ts)）**：顶栏默认进入「场景创作」并自动弹出“新建空白画布或模板”入口弹窗，左侧专注透明舞台（支持穿透透明区的像素级点击命中与拖拽摆位），右侧固定顺序整合图层栈 + 图层名 + 硬件驱动/试玩 + 原位动画帧区（切至 `stage_anim` 时原地切换为单行摘要手风琴、支持每档设 `FPS` 与一键复制、新档默认 0 帧留空）+ 按需展开的“随指标变色 / 随指标变透明”；支持 **Godot 式雪碧图网格 FPS 切帧器（`#modal-spritesheet`）** 与默认不绑状态的背景/前景/装饰按画布宽高自适应上传；
   - **客户端精简设置边界（[lib.rs](../app/src-tauri/src/lib.rs) / [tray.rs](../app/src-tauri/src/tray.rs) / [config.rs](../app/src-tauri/src/config.rs) / [app/ui/](../app/ui/index.html)）**：客户端严守“仅基本状态/颜色绑定设置、不做动画或坐标编辑”，经典模式提供“颜色变化跟随”开关（`#simple-mood-metric`），多图层场景提供按包保存的 `#scene-bindings-card` 图层开关/指标/阈值/染色方案/综合规则覆写（`save_scene_override` / `reset_scene_override`）；悬浮窗独立以 ~`8 fps` 驱动矩形透明场景渲染（[pet_renderer.rs](../crates/pulsesprite-core/src/pet_renderer.rs) + [pet_window.rs](../app/src-tauri/src/pet_window.rs)），托盘严格保持 `<= 4.0 fps`。
2. **双包打包、验证流水线与端到端实测**：
   - [build_windows_release.ps1](../tools/build_windows_release.ps1)：一键跑全量单测、构建并产出彻底解耦的 `dist/windows/PulseSprite-v0.2.0-win64-portable.zip`（`1,627,984` bytes）与 `dist/windows/PulseSprite-Studio-v0.2.0-web.zip`（`57,475` bytes）及 `SHA256SUMS.txt`（主程序 `PulseSprite.exe` `4,400,640` bytes / `4.20 MiB`）；
   - 全链路实测全部 PASS：`cargo test --workspace --offline` **29/29 通过**、`npm --prefix studio test` **8/8 通过**、`studio` 生产构建零错误（`index.html 44.41 kB` / `css 20.25 kB` / `js 136.52 kB`）、portable 启动 WS **`16.98 MB`**、Studio `three_sprites_e2e.zip`（`160×64` 5 图层）跨语言热加载实测 `has_scene = true`、`hwnd = 2427258 (visible = True, physical = 264×172 @ 3840×2160)`、6s 采样 CPU **`0.06%`** / WS 均值 **`16.64 MB`**（峰值 `16.71 MB < 25 MB`）/ Private **`3.77 MB`** / Handles `196→196 (0)` / GDI **`9 → 9 (Diff: 0)`**、Studio 14 帧 `.zip` 热加载与 `--bench-test-prop-switch`（`prop = "builtin:windmill"`, `deadlock_free = true`）全部通过。
3. **第 11 节商标/域名/重名初查**：
   - `PulseSprite` 在软件/GitHub/Microsoft Store 及 `.com/.app/.io` 未检出活跃软件撞车（低风险）；原中文名“芯灵”已检出华秋智联“芯灵 AI”、多家“芯灵科技”及第 9 类在先商标线索（中高风险，此为暂不使用中文名的原因之一；如日后启用中文副名，商用前须官方查重）。

---

## 4. 当前代码库结构地图

```text
PulseSprite/
├── Cargo.toml                           # Rust 工作区（pulsesprite-telemetry / pulsesprite-core / app/src-tauri）
├── Cargo.lock                           # 452 个 crate 锁定版本（可全程 --offline 构建）
├── .cargo/config.toml                   # 本地 Cargo 镜像与禁用 HTTP/2 多路复用配置
├── crates/
│   ├── pulsesprite-telemetry/            # Phase 2A-1 跨平台非提权硬件采集核心库 + telemetry_probe
│   └── pulsesprite-core/                 # Phase 2B/2C 自由绑定引擎、P7 内置道具、scene 协议/渲染与加载器
├── app/                                 # Tauri v2 轻量常驻托盘 + Win32 原生分层悬浮小灵
│   ├── ui/                              # 简洁/高级设置面板（含颜色/场景基础绑定与自启/直导 .zip）
│   └── src-tauri/                       # Rust 主逻辑、Win32 单实例/自启（win_platform.rs）、原生悬浮窗（pet_window.rs）与 IPC
├── studio/                              # Phase 2D 独立 Web 创作工具（场景地图编辑器 + Lv0–Lv3 托盘工作台 + 单测 + dist/）
├── dist/windows/                        # Windows 解耦双包发布产物（已 gitignore）与 SHA256SUMS.txt
├── packs/                               # 外部热加载角色包（sprite_default / sprite_alt）
├── tools/
│   ├── generate_app_icons.mjs           # 多分辨率 icon.ico 与 PNG 应用图标生成器
│   ├── build_windows_release.ps1        # Windows 一键测试、签名与解耦双包打包脚本
│   ├── verify_windows_release.ps1       # Windows 6 项全链路端到端自动验收脚本
│   ├── open_studio.bat                  # 双击离线启动 PulseSprite Studio 脚本
│   ├── generate_placeholder_pack.py     # v1 测试包生成器
│   ├── measure_process.ps1              # 进程 CPU/内存/GDI 采样工具
│   ├── run_release_benchmark.ps1        # v1 Godot 基准脚本
│   └── run_phase2a_benchmark.ps1        # v2 Tauri T0/T1/T2 门禁与 WebView2 回收基准脚本
├── archive/poc_godot_v1/                # 第一阶段 Godot 4.7.2 PoC 工程归档
└── doc/
    ├── implementation_plan_v2.md        # v2 正式架构基线文档（含第九节 scene 协议补充）
    ├── phase1_summary.md                # 第一阶段交接文档
    ├── phase2_progress.md               # 本文档（第二阶段断点交接）
    └── reports/                         # windows_release_readiness.md、phase2a_gate_report.md 等
```

---

## 5. 本机直接免安装体验与后续待办

1. **本机直接双击免安装验证**：
   - 双击 `target\release\PulseSprite.exe`（或解压 `dist\windows\PulseSprite-v0.2.0-win64-portable.zip`）体验系统托盘、桌面角落原生悬浮小灵（含场景基本绑定）、自启动与直导 `.zip`；
   - 双击 `tools\open_studio.bat`（或解压 `dist\windows\PulseSprite-Studio-v0.2.0-web.zip` 后双击 `Open_PulseSprite_Studio.bat`）启动 Studio 场景编辑器与角色创作台。
2. **重新打包 / 接入生产代码签名证书（Smart App Control 放行）**：
   ```powershell
   cd f:\work\PersonalProject\PulseSprite
   powershell -ExecutionPolicy Bypass -File tools/build_windows_release.ps1 -Version 0.2.0 -SignPfxPath "<cert.pfx>" -SignPfxPassword "<pwd>"
   powershell -ExecutionPolicy Bypass -File tools/verify_windows_release.ps1 -Version 0.2.0 -TestSelfSign
   ```
3. **后续跨平台与扩展项（按需开启）**：
   - macOS `NSStatusItem` `isTemplate` 菜单栏与 `NSPanel + CALayer(CGImage)` 悬浮小灵实机适配、Apple Silicon 硬件采集与公证；
   - 中国商标局第 9/42 类与 USPTO `PulseSprite` 官方查注确认（暂不使用中文名，中文商标查重暂缓）。
