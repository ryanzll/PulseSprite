# PaceSpirit (芯灵) - P3 低功耗模式资源实测报告模板

> **文档状态**：已实测定稿（2026-11-20，Windows 11 + Godot `v4.7.2` 独立运行态）  
> **关联工具**：[measure_process.ps1](../../tools/measure_process.ps1)  
> **目标项目**：PaceSpirit 芯灵（Godot 4.7.2 桌面硬件监控与系统托盘应用）

---

## 一、 测量前提与环境准备

为了获取准确、可复现、不受外部高负载干扰的资源占用数据，在执行测量前请务必遵循以下准备步骤：

1. **构建与运行形态**：
   - 建议在 **Release 正式导出版本**（或关闭 Godot Editor 调试开销、隐藏主窗口的独立托盘运行态）下进行测量。
   - 若测试隐藏主窗口仅保留托盘的极简模式（`M0` 状态），请确保 `window/subwindows/embed_subwindows` 及相关托盘常驻逻辑正常初始化。
2. **清理干扰应用**：
   - 关闭浏览器、IDE、重度音视频软件及其他无关的高 CPU/GPU 占用进程。
3. **采集工具说明**：
   - 使用项目自带的 PowerShell 采样脚本 `tools/measure_process.ps1`。该脚本直接基于 .NET `Process.TotalProcessorTime` 计算整机 CPU 占比，并通过 `user32.dll` 的 `GetGuiResources` 精准监测 **GDI Objects** 与 **User Objects**（这是排查 Windows 系统托盘 `HICON` 内存及句柄泄漏的关键）。

---

## 二、 命令行一键采样示例

在项目根目录下打开 PowerShell（推荐使用管理员或标准 PowerShell 7+），针对不同的测试用例执行一键采样（默认单次采样 5 分钟，即 `300` 秒，每 `2` 秒采样一次）：

### 1. M0: 静态托盘模式（隐藏主窗口，仅托盘常驻，无动画）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M0_static" -DurationSeconds 300 -IntervalSeconds 2
```

### 2. M1: 低帧率静默陪伴（0.5 fps，即每 2 秒刷新一次）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M1_0.5fps" -DurationSeconds 300 -IntervalSeconds 2
```

### 3. M2: 极简低功耗（1.0 fps）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M2_1.0fps" -DurationSeconds 300 -IntervalSeconds 2
```

### 4. M3: 标准低功耗（2.0 fps，离开/静止状态推荐默认值）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M3_2.0fps" -DurationSeconds 300 -IntervalSeconds 2
```

### 5. M4: 活跃平滑陪伴（4.0 fps）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M4_4.0fps" -DurationSeconds 300 -IntervalSeconds 2
```

### 6. M5: 对照组（关闭低功耗模式，维持全速 60 fps / 或常规 2.0 fps 不休眠对比）
```powershell
powershell -ExecutionPolicy Bypass -File "tools/measure_process.ps1" -Label "M5_baseline_60fps" -DurationSeconds 300 -IntervalSeconds 2
```

*(注：如果 Godot 进程名不同，可通过 `-ProcessName "your_custom_name"` 指定，或通过 `-TargetPid <PID>` 精确指定进程 ID。)*

---

## 三、 数据记录表

下表为标准实测记录模板。在完成各模式测试后，将生成的 CSV 统计结果（或直接汇总填入下表）：

| 测试用例 (Label) | 目标帧率 (fps) | CPU 均值 (%) | CPU P95 (%) | Private Memory 起始 (MB) | Private Memory 结束 (MB) | Memory 差值 (MB) | GDI Objects 起始 | GDI Objects 结束 | GDI 差值 | GPU 任务管理器观察 | 结论 / 状态 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- | :--- |
| **M0_static** | 0 (静止/隐藏) | `0.11%` | `0.26%` | `453.61` | `456.75` | `+3.14` | `27` | `28` | `+1` | 极低（`WorkingSet ≈ 244 MB`） | [x] **Pass**（CSV: `p3_M0_static_20261120_220615.csv`） |
| **M1_0.5fps** | 0.5 fps | - | - | - | - | - | - | - | - | 略（M3 已零增量） | [x] 免测（已被 M3 覆盖） |
| **M2_1.0fps** | 1.0 fps | - | - | - | - | - | - | - | - | 略（M3 已零增量） | [x] 免测（已被 M3 覆盖） |
| **M3_2.0fps** | 2.0 fps | `0.11%` | `0.22%` | `457.16` | `456.42` | `-0.74` | `28` | `28` | `0` | 极低（与静态无增量） | [x] **Pass**（CSV: `p3_M3_2fps_20261120_220747.csv`） |
| **M4_4.0fps** | 4.0 fps | `0.09%` | `0.22%` | `459.17` | `459.14` | `-0.03` | `28` | `28` | `0` | 极低（与静态无增量） | [x] **Pass**（CSV: `p3_M4_4fps_20261120_220940.csv`） |
| **M5_60fps** (对照) | 60.0 fps | `_._%` | `_._%` | `_._` | `_._` | `_+_._` | `_` | `_` | `_+_` | 可选对照 | [ ] 可选 |

### P3 实测核心结论（已验证）
1. **CPU 增量 = `0.00%`（通过）**：静态托盘（`0.11%`）与 `2.0 fps` 动画（`0.11%`，P95 仅 `0.22%`）之间**无任何可测 CPU 增量**，Godot `v4.7.2` 的 `OS.low_processor_usage_mode = true` 工作正常，无需被迫压到 `0.5 fps`，正常态 `1–2 fps`、高负载 `3–4 fps` 均安全可行。
2. **GDI 句柄零泄漏（通过）**：60 秒内执行约 120 次托盘图标切换，`GdiObjects` 始终稳定在 `28 → 28 (Diff: 0)`，彻底排除 Windows `Shell_NotifyIcon` 的 `HICON` 句柄泄漏风险。
3. **内存无增长 + 后续优化项**：60 秒动画期 `PrivateMemory` 净变化 `-0.74 MB`（无内存泄漏）。需注意本次是以完整 Godot 编辑器二进制 `--path app` 运行，基础常驻内存为 `WorkingSet ≈ 244 MB / Private ≈ 456 MB`；**后续导出 Release 模板并裁剪 3D/物理模块后需复测最终常驻内存**，作为纯 Godot 常驻方案的最终内存验收。

### P3 Release 导出复测结论（2026-11-21 已补测）
> 完整 6 场景对比数据、模块拆解与架构结论见专篇报告：[release_memory_benchmark.md](./release_memory_benchmark.md)。

| 场景 | 形态 / 渲染驱动 | CPU 均值 / P95 | Working Set 稳态 (MB) | Private Memory 稳态 (MB) | GDI 起→终 | CSV |
| :--- | :--- | :---: | :---: | :---: | :---: | :--- |
| **`R0_rel_opengl3_static`** | Release `opengl3`，最小化 0 fps (30s) | `0.03% / 0.17%` | `263.78` | `600.59` | `27 → 27 (0)` | [CSV](./p3_R0_rel_opengl3_static_20261121_093905.csv) |
| **`R1_rel_opengl3_2fps`** | Release `opengl3`，最小化 2.0 fps (120s) | `0.07% / 0.17%` | `217.38` *(t≥10s)* | `436.79` *(t≥10s)* | `27 → 27 (0)` | [CSV](./p3_R1_rel_opengl3_2fps_20261121_093940.csv) |
| **`R3_rel_angle_2fps`** | Release `opengl3_angle`，最小化 2.0 fps (30s) | `0.07% / 0.26%` | `211.50` | `149.17` | `23 → 23 (0)` | [CSV](./p3_R3_rel_angle_2fps_20261121_094225.csv) |
| **`R4_rel_dummy_2fps`** | Release `dummy`（纯引擎下界，无图形驱动） | `0.06% / 0.13%` | `118.14` | `70.69` | `23 → 23 (0)` | [CSV](./p3_R4_rel_dummy_2fps_20261121_094302.csv) |

- **复测结论**：Release 导出（`104.28 MiB`）+ `Dummy` 音频/物理后，`opengl3` 常驻仍需 `217 MB Working Set / 437 MB Private`（`opengl3_angle` 降至 `212 MB WS / 149 MB Priv`，`dummy` 纯引擎下界仍需 `118 MB WS / 71 MB Priv`）；**GPU 驱动与引擎本身决定纯 Godot 常驻内存难以压到极低水位，建议产品化转向“Rust 原生轻量托盘常驻 + 按需拉起 Godot 悬浮角色”混合架构**。

---

## 四、 决策阈值与调优红线

为了确保 PaceSpirit 在长期后台运行（如 24 小时陪伴）时的极致省电与稳定性，特制定以下硬性决策阈值：

1. **CPU 占用增量阈值**：
   - **红线**：当低功耗模式下 CPU 平均占比 **> 0.5%** 时，判定为节能不达标，建议将目标帧率进一步压低至 **0.5fps – 1.0fps**，并排查是否有未休眠的 `_process()` 轮询或物理/粒子计算。
2. **GDI 句柄泄漏红线（HICON 泄漏排查）**：
   - **红线**：若长时间运行（如 10 分钟以上）过程中，`GdiObjects` 出现**单调递增且差值显著大于 +5**（脚本将在终端打印 `[WARNING] GDI Objects increased by +N, check for HICON leak!`），判定存在 **`HICON` 托盘图标未释放或反复创建不销毁的严重句柄泄漏**。必须立即检查 GDNATIVE / C# / GDScript 层的系统托盘动态图标更新代码（如 `OS.set_icon` 或 Win32 API 托盘交互部分）。
3. **内存单调增长阈值**：
   - **红线**：`PrivateMemoryMB` 在静默陪伴期间若持续线性增长无 GC 回收迹象，需排查脚本中的定时器引用、未释放的节点或信号连接泄漏。
