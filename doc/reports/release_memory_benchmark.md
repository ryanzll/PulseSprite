# PaceSpirit（芯灵）Release 导出与常驻内存底噪实测报告

> **实测日期**：`2026-11-21`  
> **测试环境**：Windows 11 x86_64 | GPU: `Intel(R) Graphics` (Driver `32.0.101.8860`) | Godot `v4.7.2.stable.official.ed1daf0bf`  
> **关联工具**：[run_release_benchmark.ps1](../../tools/run_release_benchmark.ps1)、[measure_process.ps1](../../tools/measure_process.ps1)、[release_bench_meta.json](./release_bench_meta.json)

---

## 一、 构建配置与测试前提

1. **导出包产物与体积**：
   - 目标产物：`dist/release/PaceSpirit.exe`
   - 文件大小：**`109,340,296` bytes（`104.28 MiB`）**
   - 导出模板：Godot `4.7.2.stable` 官方标准 Windows Release 模板（`windows_release_x86_64.exe`，未裁剪引擎模块），`binary_format/embed_pck=true`，`x86_64`，未签名（`NotSigned`）。
   - 外部角色包：`dist/release/packs/spirit_default/` 置于 `.exe` 同级外部目录；所有场景经 `--bench-info-out` 确认 `pack_id = "spirit_default"`、`is_fallback = false`（未回退内置兜底图标）。
2. **已启用的引擎轻量化设置**（[archive/poc_godot_v1/project.godot](../../archive/poc_godot_v1/project.godot)）：
   - `renderer/rendering_method = "gl_compatibility"`
   - `application/run/low_processor_mode = true`
   - `audio/driver/driver = "Dummy"`
   - `physics/2d/physics_engine = "Dummy"` / `physics/3d/physics_engine = "Dummy"`
3. **测试方法**：
   - 使用 [run_release_benchmark.ps1](../../tools/run_release_benchmark.ps1) 启动独立 Release 进程，轮询等待 `--bench-info-out` 确认初始化与最小化就绪（`window_mode = 1`）后再静置 2 秒，随后快照进程加载的 DLL 并调用 [measure_process.ps1](../../tools/measure_process.ps1) 以 `2` 秒间隔采样。
   - **前置工程阻塞记录**：Godot 官方 `windows_release_x86_64.exe` 模板无 Authenticode 数字签名，重新导出后的未签名 `PaceSpirit.exe` 在启用 **Windows Smart App Control** 的宿主机上会触发 `An Application Control policy has blocked this file`；本次实测在用户关闭 Smart App Control 放行后完成。

---

## 二、 Release (`R0`–`R5`) vs Editor 基线 (`M0`/`M3`) 实测对比表

> 说明：编辑器基线 `M0`/`M3` 取自 [p1_p3_benchmark.md](./p1_p3_benchmark.md)（2026-11-20 实测 60s）；`R0`–`R5` 均为 2026-11-21 Release 导出包实测。对于在启动后 ~10s 出现驱动临时内存回落的 `opengl3` 场景（`R1`/`R2`/`R5`），同时列出**全时段均值**与 **`t >= 10s` 稳态值**。

| 场景编号 | 运行形态 / 渲染驱动 | 时长 (样本数) | CPU 均值 / P95 | Working Set 起始 / 均值 / 结束 (MB) | Private Memory 起始 / 均值 / 结束 (MB) | Private 差值 (MB) | 句柄数起→终 | GDI 起→终 (差值) | User 起→终 | 原始 CSV |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **`M0_static`** *(Editor 对照)* | 编辑器 `--path app`，0 fps | 60s (30) | `0.11% / 0.26%` | `244.66 / 277.64 / 250.28` | `453.61 / 492.05 / 456.75` | `+3.14` | `596 → 589` | `27 → 28 (+1)` | `125 → 127` | [CSV](./p3_M0_static_20261120_220615.csv) |
| **`M3_2fps`** *(Editor 对照)* | 编辑器 `--path app`，2.0 fps | 60s (30) | `0.11% / 0.22%` | `250.74 / 249.90 / 250.07` | `457.16 / 456.22 / 456.42` | `-0.74` | `589 → 580` | `28 → 28 (0)` | `30 → 30` | [CSV](./p3_M3_2fps_20261120_220747.csv) |
| **`R0_rel_opengl3_static`** | Release `opengl3`，`MODE_MINIMIZED`，0 fps | 30s (15) | `0.03% / 0.17%` | `263.85 / 263.78 / 263.77` | `600.77 / 600.59 / 600.55` | `-0.22` | `519 → 518` | `27 → 27 (0)` | `30 → 29` | [CSV](./p3_R0_rel_opengl3_static_20261121_093905.csv) |
| **`R1_rel_opengl3_2fps`** | Release `opengl3`，`MODE_MINIMIZED`，2.0 fps | 120s (60) | `0.07% / 0.17%` | `264.21 / 220.50 / 217.66`<br>*(t≥10s 均值 `217.38`)* | `600.38 / 447.68 / 437.07`<br>*(t≥10s 均值 `436.79`)* | `-163.31` | `519 → 509` | `27 → 27 (0)` | `30 → 29` | [CSV](./p3_R1_rel_opengl3_2fps_20261121_093940.csv) |
| **`R2_rel_opengl3_after_ui`** | Release `opengl3`，亮屏 4s 后自动最小化，2.0 fps | 30s (15) | `0.06% / 0.13%` | `270.28 / 231.11 / 223.59`<br>*(t≥10s 均值 `223.48`)* | `602.09 / 467.14 / 440.17`<br>*(t≥10s 均值 `440.08`)* | `-161.92` | `525 → 524` | `27 → 27 (0)` | `30 → 29` | [CSV](./p3_R2_rel_opengl3_after_ui_20261121_094146.csv) |
| **`R3_rel_angle_2fps`** | Release `opengl3_angle` (D3D11)，`MODE_MINIMIZED`，2.0 fps | 30s (15) | `0.07% / 0.26%` | `210.13 / 211.50 / 212.41` | `147.70 / 149.17 / 150.10` | `+2.40` | `517 → 516` | `23 → 23 (0)` | `29 → 28` | [CSV](./p3_R3_rel_angle_2fps_20261121_094225.csv) |
| **`R4_rel_dummy_2fps`** *(底噪下界)* | Release `--rendering-driver dummy`，2.0 fps | 30s (15) | `0.06% / 0.13%` | `118.14 / 118.14 / 118.15` | `70.70 / 70.69 / 70.66` | `-0.04` | `416 → 415` | `23 → 23 (0)` | `24 → 23` | [CSV](./p3_R4_rel_dummy_2fps_20261121_094302.csv) |
| **`R5_rel_opengl3_noloop_2fps`** | Release `opengl3` + `render_loop_enabled=false`，2.0 fps | 30s (15) | `0.09% / 0.17%` | `264.37 / 230.01 / 217.54`<br>*(t≥10s 均值 `217.54`)* | `600.91 / 481.74 / 438.43`<br>*(t≥10s 均值 `438.45`)* | `-162.48` | `519 → 518` | `27 → 27 (0)` | `30 → 29` | [CSV](./p3_R5_rel_opengl3_noloop_2fps_20261121_094337.csv) |

---

## 三、 内存构成拆解与关键实验发现

### 1. Editor → Release 内存降幅有限（`M3` vs `R1`）
- 仅关闭编辑器二进制、切为官方未裁剪 Release 导出并启用 `Dummy` 音频/物理后，2.0 fps 稳态内存仅小幅下降：
  - **Working Set**：`249.90 MB`（`M3`）→ **`217.38 MB`**（`R1` `t>=10s` 均值，**仅减少 `32.52 MB` / `-13.0%`**）
  - **Private Memory**：`456.22 MB`（`M3`）→ **`436.79 MB`**（`R1` `t>=10s` 均值，**仅减少 `19.43 MB` / `-4.3%`**）
  - **句柄数**：`580` → `509`（减少 ~71 个）

### 2. GPU 驱动 DLL 是最大内存大户（`R1` / `R3` vs `R4 dummy`）
通过对比加载的进程模块（[release_bench_meta.json](./release_bench_meta.json)）与 `dummy` 诊断下界，可以精确拆分出内存来源：

| 渲染模式 | 模块总数 | 关键图形 / 驱动 DLL | 稳态 Working Set | 稳态 Private Memory | 相比 `dummy` 增量 |
| :--- | :---: | :--- | :---: | :---: | :--- |
| **`R4 (dummy)`** | `57` | 仅 `dxgi.dll` | `118.14 MB` | `70.69 MB` | 基线（Godot 运行时 + UI 节点 + `IconCache`） |
| **`R3 (opengl3_angle)`** | `77` | `d3d11.dll`, `d3dcompiler_47.dll`, `dxgi.dll`, `igd10iumd64.dll`, `igd10umt64xe.DLL`, `igc64.dll`, `igc-default64.dll`, `igdgmm*.dll`, `igdml64.dll` | `211.50 MB` | `149.17 MB` | **Working Set `+93.36 MB`<br>Private `+78.48 MB`** |
| **`R1 (opengl3)`** | `71` | `opengl32.dll`, `d3d12.dll`, `dxgi.dll`, `igxelpgicd64.dll`, `igc64.dll`, `igc-default64.dll`, `igdgmm*.dll`, `igdml64.dll` | `217.38 MB` *(t≥10s)* | `436.79 MB` *(t≥10s)*<br>*(启动/前 8s 达 `~600 MB`)* | **Working Set `+99.24 MB`<br>Private `+366.10 MB`** |

- **[已验证] 核心归因**：
  1. **Godot 运行时纯底噪（无图形驱动）**：即使把渲染驱动设为 `dummy`（此时无法绘制任何 UI 或桌面悬浮窗），Godot 4.7.2 Release 进程自身仍占用 **`118.14 MB` Working Set / `70.69 MB` Private Memory**。
  2. **Intel OpenGL (`opengl3`) 触发约 366–530 MB 私有提交**：`opengl3` 会拉起 Intel OpenGL ICD 与 D3D12/Shader 编译栈（`igxelpgicd64.dll` + `igc64.dll` + `d3d12.dll`），启动期 Private Commit 高达 `~600 MB`（且 `R0` 静态暂停 30s 内未回落；`R1`/`R2`/`R5` 在 `t≈10s` 回落 ~162 MB 后仍常驻 `~437–440 MB`）。
  3. **ANGLE (`opengl3_angle`) 大幅降低 Private Commit**：改走 Direct3D 11 后，Private Memory 从 `436.79 MB` 直降至 **`149.17 MB`**（**`-287.62 MB / -65.8%`**），但 Working Set 仍为 **`211.50 MB`**（因为 D3D11/ANGLE 驱动共享页仍占 ~93 MB）。
  4. **为什么“仅裁剪 Godot 3D/物理模块”无法解决问题**：3D/物理裁剪只能缩减部分可执行体积与引擎静态内存，**无法消除 `~93–99 MB` 图形驱动 Working Set，也无法把 Godot 引擎底噪降到十 MB 级**——只要常驻进程保留 Godot 窗口渲染上下文，就会拉起完整的 GPU 驱动栈。

### 3. 设置窗口打开后隐藏、停用 `render_loop_enabled` 与 2 分钟稳定性
- **打开 UI 后隐藏的残留（`R2` vs `R1`）**：`R2` 前 4 秒显示测试控制台时占 `270.28 MB Working Set / 602.09 MB Private`，自动隐藏至托盘并在 `t≥10s` 稳定后回落至 **`223.48 MB Working Set / 440.08 MB Private`**，相比直接隐藏启动的 `R1` 仅多出约 `+6.1 MB Working Set / +3.3 MB Private`，UI 残留极小。
- **隐藏后关闭 `render_loop_enabled`（`R5` vs `R1`）**：`R5`（`217.54 MB WS / 438.45 MB Priv`，CPU `0.09%`）与 `R1`（`217.38 MB WS / 436.79 MB Priv`，CPU `0.07%`）几乎完全一致。原因是 `low_processor_usage_mode = true` + `MODE_MINIMIZED` 本身已停止空闲重绘，而已经建立的 OpenGL 上下文与驱动内存并不会因关闭 `render_loop_enabled` 被释放。
- **2 分钟连续切换与句柄泄漏判定（`R1`，60 样本，约 240 次托盘换图）**：
  - `t=10s → 120.6s` 稳态区间内，`Private Memory` 为 `436.85 → 437.07 MB`（`+0.22 MB`），`Working Set` 为 `217.38 → 217.66 MB`（`+0.28 MB`），`GDI Objects` 恒定 `27 → 27 (Diff: 0)`，`Handles` 为 `519 → 509 (-10)`，`CPU` 均值仅 `0.07%`（P95 `0.17%`）。**零 GDI/HICON 泄漏，零内存泄漏，CPU 占用极低。**

### 4. Godot 4.7.2 主窗口隐藏机制实测修正
- **[已验证]** Godot 4.7.2 明确禁止隐藏主根窗口：在 `app_main.gd` 中调用 `get_window().visible = false` 或 `hide()` 会直接报错 `ERROR: Can't change visibility of main window. at: set_visible (scene/main/window.cpp:1017)`，窗口仍保持可见态。
- 已修改 [app_main.gd](../../archive/poc_godot_v1/scripts/app_main.gd) 为 `DisplayServer.window_set_flag(DisplayServer.WINDOW_FLAG_NO_FOCUS, true)` + `Window.MODE_MINIMIZED`（实测 `window_mode = 1`）。**[未验证]** 该组合在真实 Windows 11 任务栏与 `Alt+Tab` 中是否完全不可见，仍需人工桌面目视复核。

---

## 四、 架构结论与后续建议

1. **[已验证] 纯 Godot 4.7.2 常驻托盘方案的资源代价**：
   - CPU 与 GDI 句柄表现优秀（`0.07%` CPU、零 HICON 泄漏），**但内存与体积明显偏离“极低资源占用常驻托盘工具”的产品定位**：
     - 即使使用未裁剪 Release 导出 + `Dummy` 音频/物理，常规 `opengl3` 常驻约 **`217 MB Working Set / 437 MB Private`**；切用 `opengl3_angle` 后仍需 **`212 MB Working Set / 150 MB Private`**；单 EXE 体积 **`104.28 MiB`**；且未签名导出包在开启 Windows Smart App Control 的机器上会被拦截。
2. **明确建议的演进路线（区分已验证与后续规划）**：
   - **短期（第二阶段硬件采集验证期）**：可继续在现有 Godot 工程中推进 Rust 硬件采集 PoC（验证无提权传感器字段与 `TelemetrySchema` 对接）；若临时运行纯 Godot 版本，建议强制使用 `--rendering-driver opengl3_angle`（可立刻节省约 `287 MB` Private Commit）。
   - **产品化架构（强烈建议采用 [implementation_plan.md](../implementation_plan.md) 第 0 节预留的混合方案）**：
     - **24h 常驻托盘层**：由 **Rust 原生 Win32/macOS 轻量常驻进程** 承担“硬件采集 + 状态机 + 原生托盘图标动画/菜单”（零游戏引擎与 GPU 驱动 DLL，预计常驻内存可控制在数 MB–十余 MB `[未验证/架构估算]`，分发体积也大幅缩小且更易于原生签名）。
     - **按需增强层**：**Godot 仅在用户主动打开“桌面悬浮角色”或“可视化设置/皮肤面板”时按需拉起**，通过同一份 `TelemetrySchema` JSON 与常驻采集进程通信；关闭悬浮窗/设置时退出 Godot 子进程，即可彻底释放 `200+ MB` 引擎与驱动内存。
