# PulseSpritePhase 2A 底层止险与技术栈实测门禁报告

> **实测日期**：`2026-11-21`  
> **测试环境**：Windows 11 (`10.0.26300.0` x86_64) | GPU：`Intel(R) Graphics` (`ControlLib.dll` 存在，`nvml.dll`/`atiadlxx.dll` 不存在) | Rust `1.100.0` (`stable-x86_64-pc-windows-msvc`) + Tauri `v2.12.7` + WebView2 Runtime `157.0.4341.46`  
> **关联产物与脚本**：
> - 采集核心库：[crates/pulsesprite-telemetry](../../crates/pulsesprite-telemetry)（产物 `target/release/telemetry_probe.exe`，`245,248` bytes / `0.23 MiB`）
> - 原生托盘客户端：[app/src-tauri](../../app/src-tauri)（产物 `target/release/PulseSprite.exe`，`3,529,216` bytes / **`3.37 MiB`**）
> - 实测脚本：[run_phase2a_benchmark.ps1](../../tools/run_phase2a_benchmark.ps1)、[measure_process.ps1](../../tools/measure_process.ps1)
> - 原始数据：[phase2a_telemetry_probe.json](./phase2a_telemetry_probe.json)、[phase2a_bench_meta.json](./phase2a_bench_meta.json)、`T0/T1/T2` CSV

---

## 一、 Step 2A-1：Windows 11 无管理员提权硬件采集实测矩阵

运行命令：`.\target\release\telemetry_probe.exe --samples 5 --interval-ms 1000 --json-out doc/reports/phase2a_telemetry_probe.json`（普通标准用户令牌运行，`capabilities.elevated == false`；首次因 Windows Smart App Control / 冷缓存耗时较长，热态 2 样本总耗时 `1,171 ms`）。

| 标准信号 (`metrics` 键) | 后端 API | `available` | 本机实测示例读数 | 诊断详情与无提权边界说明 |
| :--- | :--- | :---: | :--- | :--- |
| `cpu.usage` | Win32 `GetSystemTimes` 差值 | **True** | `6.80%` ~ `14.0%` | 零提权、毫秒级延迟，稳定可用 |
| `mem.usage` | Win32 `GlobalMemoryStatusEx` | **True** | `83.16%` (`13096 / 15749 MB`) | 零提权、稳定可用 |
| `gpu.usage` | PDH `\GPU Engine(*)\Utilization Percentage`（`PdhAddEnglishCounterW`） | **True** | `7.20%` ~ `59.0%` | 实测枚举 `489` 个实例、`7` 个引擎组，取各组求和最大值（`max=3D`），与任务管理器一致 |
| `disk.usage` | PDH `\PhysicalDisk(_Total)\% Disk Time` + Read/Write Bytes/sec | **True** | `2.57%` (`R 8.68 / W 0.50 MB/s`) | 英文计数器路径在中文 Windows 11 下稳定可用 |
| `net.speed` | `IpHelper` `GetIfTable2`（过滤 `HardwareInterface` + `IfOperStatusUp` + 非环回） | **True** | `0.47 Mbps` (`↓428.2 / ↑39.1 kbps`) | 检测到 `1` 个活动物理网卡，避免 WFP/QoS 虚拟筛选器重复计费 |
| `temp.cpu` | PDH `\Thermal Zone Information(*)\High Precision Temperature` | **True** *(粗粒度)* | `27.85°C` (`\_TZ.TZ00`, raw `3010.0`) | WMI `MSAcpi_ThermalZoneTemperature` 与 `Win32_TemperatureProbe` 均返回 `0` 行；PDH `_TZ.TZ00` 在本机可无提权读取，但属于固件 ACPI 热区（数值粗粒度/偏静态）。**逐核 CPU Package 精确温度**需可选提权桥（如 LibreHardwareMonitor） |
| `temp.gpu` | `nvml.dll` / Intel IGCL `ControlLib.dll` / `atiadlxx.dll` | **False** | `N/A` (`ratio=0.0`) | `nvml.dll` 与 `atiadlxx.dll` 不存在 (`0x8007007E`)；Intel `ControlLib.dll` 存在且 `ctlInit` 导出存在，待后续可选厂商探针或 LHM 桥接入 |
| `fan.rpm` | WMI `root\CIMV2` `Win32_Fan` | **False** | `N/A` (`ratio=0.0`) | 无提权 WMI 返回 `0` 行；主板 EC 风扇转速需可选独立提权助手（LHM 桥） |
| `battery.level` | Win32 `GetSystemPowerStatus` | **False** | `N/A` (`BatteryFlag=128`) | 本机为无电池台式机（`BatteryLifePercent=255`），诚实标记为不可用 |

> **2A-1 结论**：纯无提权 Rust 采集库可稳定实时采集 **CPU / 内存 / GPU 占用 / 磁盘吞吐与活动率 / 网络速率**（以及笔记本电池），`TelemetrySchema v2` 对不可用传感器严格输出 `available: false, ratio: 0.0` 并附带诊断信息，为 Phase 2B 自由绑定与 `fallback` 降级提供了真实数据底座。

---

## 二、 Step 2A-2：Tauri v2 常驻托盘 vs Godot 4.7.2 Release 硬指标对比

所有 Tauri 场景均加载外部目录 [packs/sprite_default](../../packs/sprite_default)，经 `--bench-info-out` 确认 `pack_id = "sprite_default"`、`is_fallback = false`、`tray_px = 16`、`loaded_raw_frames = 14`、`precomposited_count = 40`、`window_open = false`（启动期零 WebView 窗口）。

| 场景 / 方案 | 包体积 (EXE) | 图形 / WebView DLL | CPU 均值 / P95 | Working Set 起 / 均 / 终 (MB) | Private Memory 起 / 均 / 终 (MB) | 句柄起→终 | GDI 起→终 (差值) | 原始 CSV |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **Godot `R1_rel_opengl3_2fps`** *(v1 基线)* | `104.28 MiB` | `10+` 个 GL/D3D12/Shader DLL | `0.07% / 0.17%` | `264.21 / 217.38* / 217.66` | `600.38 / 436.79* / 437.07` | `519 → 509` | `27 → 27 (0)` | [CSV](./p3_R1_rel_opengl3_2fps_20261121_093940.csv) |
| **Godot `R3_rel_angle_2fps`** *(v1 最优)* | `104.28 MiB` | `9` 个 D3D11/ANGLE/Shader DLL | `0.07% / 0.26%` | `210.13 / 211.50 / 212.41` | `147.70 / 149.17 / 150.10` | `517 → 516` | `23 → 23 (0)` | [CSV](./p3_R3_rel_angle_2fps_20261121_094225.csv) |
| **`T0_tauri_tray_static`** *(Tauri 30s 暂停)* | **`3.37 MiB`** | **`0` 个** (`42` 模块) | `0.01% / 0.04%` | `22.31 / 22.34 / 22.25` | `7.34 / 7.34 / 7.30` | `283 → 282` | **`7 → 7 (0)`** | [CSV](./p3_T0_tauri_tray_static_20261121_165930.csv) |
| **`T1_tauri_tray_2fps_120s`** *(Tauri 120s 2fps+采集)* | **`3.37 MiB`** | **`0` 个** (`41` 模块) | **`0.01% / 0.04%`** *(Max `0.09%`)* | **`19.74 / 19.68 / 19.64`** | **`6.69 / 6.52 / 6.40`** | `277 → 270` | **`7 → 7 (0)`** | [CSV](./p3_T1_tauri_tray_2fps_120s_20261121_170005.csv) |

*\* 注：Godot `R1` 均值为 `t >= 10s` 稳态值。*

**相对 Godot 4.7.2 Release 的实测降幅（`T1` vs `R1` / `R3`）**：
- **二进制体积**：`104.28 MiB` → **`3.37 MiB`**（**`-96.8%`**）；
- **Working Set 稳态**：`217.38 MB` (`opengl3`) / `211.50 MB` (`ANGLE`) → **`19.68 MB`**（**`-90.9%` / `-90.7%`**）；
- **Private Memory 稳态**：`436.79 MB` (`opengl3`) / `149.17 MB` (`ANGLE`) → **`6.52 MB`**（**`-98.5%` / `-95.6%`**）；
- **CPU 与泄漏**：120 秒 `2.0 fps`（约 240 次托盘图标切换）+ 1s 真实硬件采集下，CPU 均值 **`0.01%`**，GDI 对象恒定 **`7 → 7 (Diff: 0)`**，无 `HICON` 与内存泄漏；
- **隐藏根窗口问题**：原生托盘模式不建立主窗口（`app.windows = []`），**彻底消除 Godot 4.7.2 禁止主窗 `visible=false` 的任务栏占位隐患**。

---

## 三、 按需 WebView2 设置窗口开启 → 销毁回收实测（`T2_tauri_webview_reclaim`）

在 `60.7s`（30 样本，2s 间隔）内自动于应用生命周期 `t=10s`（采样约 `t=8.1s`）创建设置窗口，并于 `t=22s`（采样约 `t=20.3s` 前）调用 `win.destroy()` 销毁窗口，追踪主进程 `PulseSprite.exe` 与所有后代 `msedgewebview2.exe` 进程（数据见 [p3_T2_tauri_webview_reclaim_20261121_170210.csv](./p3_T2_tauri_webview_reclaim_20261121_170210.csv)）：

| 阶段 | 采样时间 | 主进程 WS / Priv (MB) | 主进程 GDI / 句柄 | `msedgewebview2.exe` 进程数 | WebView2 总 WS / Priv (MB) | 说明 |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **1. 开窗前（纯托盘）** | `2.0s` ~ `6.1s` | `19.77 / 6.58~7.09` | `7 / 280` | **`0`** | **`0 / 0`** | 纯 Rust 常驻状态 |
| **2. 拉起设置窗口** | `8.1s` | `29.62 / 9.24` | `38 / 420` | `2` | `26.30 / 5.46` | WebView2 启动中 |
| **3. 设置窗口打开稳态** | `10.1s` ~ `18.3s` | `43.83~44.01 / 12.80~12.96` | `49~51 / 619` | **`6`** | **`364.82~383.98 / 164.38~169.12`** | 完整 Chromium/WebView2 渲染进程树运行中 |
| **4. 销毁后即刻（`+0s`）** | `20.3s` | `38.74 / 12.19` | `25 / 472` | **`0`** | **`0.00 / 0.00`** | **6 个 WebView2 子进程全部退出，~384 MB WS 立即归还** |
| **5. 销毁后 40s 稳态** | `40.5s` ~ `60.7s` | **`37.66 / 11.67`** | `25 / 458` | **`0`** | **`0.00 / 0.00`** | 主进程残留 `+17.89 MB` WS / `+5.09 MB` Priv |

> **关键观察与诚实标注**：
> 1. 关闭设置窗口后，全部 `6` 个 `msedgewebview2.exe` 子进程在 `< 2s` 内彻底退出（`383.98 MB WS / 169.12 MB Priv → 0 MB`），未出现 `100+ MB` 挂留；
> 2. 主进程 `PulseSprite.exe` 在首次打开 WebView2 后会常驻保留 `EmbeddedBrowserWebView.dll`（进程模块数 `41 → 65`），导致关窗后主进程静态内存由 `19.77 MB WS / 6.58 MB Priv` 上浮至 `37.66 MB WS / 11.67 MB Priv`（增量 `+17.89 MB WS / +5.09 MB Priv`）；若未来需要连这 `+17.89 MB` 也做到“关设置窗零残留”，仍可随时把设置窗拆为按需子进程，但在当前阶段（日常不打开设置窗即维持 `19.68 MB`；打开过一次并关闭后约 `37.7 MB WS / 11.7 MB Priv`）完全可控；
> 3. `T2` CSV 中 `WindowOpen` 列在 `20.3s` 后仍显示 `True`，是因为测试代码在 `win.destroy()` 后同步写入 `--bench-info-out` 时事件循环尚未派发 `Destroyed` 通知（而实际子进程 `WV2 x6 -> x0`、句柄 `619 -> 458`、GDI `49 -> 25` 已明确证实窗口销毁成功）；后续 Phase 2B 将改为监听 `WindowEvent::Destroyed` 更新状态文件。

---

## 四、 Phase 2A 准入实测门禁最终裁定

| 门禁条目 | 门禁指标（plan_v2 6.2 节 & 方案门禁） | 实测结果 | 裁定 |
| :--- | :--- | :--- | :---: |
| **Gate 1：常驻托盘资源** | `T1` 120s `2.0 fps` 常驻：`WS < 25 MB`、`CPU < 0.2%`、`GDI Diff == 0` | `WS = 19.68 MB`、`Priv = 6.52 MB`、`CPU = 0.01%`、`GDI = 7 → 7 (Diff 0)` | **PASS** |
| **Gate 2：WebView2 销毁回收** | 关窗后 `msedgewebview2.exe` 退出，不挂留 `100+ MB`，主进程额外 WS 增幅 `< 40 MB` | `msedgewebview2.exe = 0 (0 MB)`；主进程额外 WS `+17.89 MB`（总 `37.66 MB` / Priv `11.67 MB`） | **PASS** |

**架构拍板**：正式确立 **`Tauri v2`（Rust 原生常驻托盘与硬件采集 + 按需创建/销毁 WebView2 设置面板）+ 独立 Web 版 `PulseSprite Studio`** 作为 v2 主体架构（当前按用户要求跳过桌面悬浮窗），直接进入 **Phase 2B** 与 **Phase 2D**。
