# PulseSprite第一阶段总结与新 Session 交接文档

> **更新日期**：2026-11-20  
> **适用用途**：新开 Session 时直接阅读本文档即可无缝接续第二阶段开发，无需翻查历史对话。

---

## 1. 项目定位与本地开发环境

- **产品名称**：统一使用英文 `PulseSprite`（暂不使用中文名；禁止带空格或变体）。
- **目标平台**：Windows / macOS 双平台（第一阶段仅验证 Windows；不做 Linux）。
- **核心形态**：极低资源占用、默认常驻系统托盘的硬件监控工具；桌面悬浮角色为后续可选增强层。
- **本地工具链（已验证可用）**：
  - **Godot 引擎**：`v4.7.2.stable`
    - 图形版：`e:\tools\Godot_v4.7.2\Godot_v4.7.2-stable_win64.exe`
    - 控制台/无头版：`e:\tools\Godot_v4.7.2\Godot_v4.7.2-stable_win64_console.exe`
  - **Python（用于占位资产生成）**：`E:\tools\blender-5.0.1-windows-x64\5.0\python\bin\python.exe`（脚本仅用标准库，无第三方依赖）
  - **启动命令**：
    ```powershell
    cd f:\work\PersonalProject\PulseSprite
    e:\tools\Godot_v4.7.2\Godot_v4.7.2-stable_win64.exe --path app
    ```
- **协作模式约定**：主 Agent 负责架构、接口契约、代码审查与实测决策；具体编码与脚本任务派发给低成本子 Agent（`flash` / `flash_lite`），每轮只推一个小目标。

---

## 2. 第一阶段（P1–P8）最终验收结论

第一阶段需回答的 3 个核心问题（A / B / C）均已基于 **Windows 11 + Godot 4.7.2 实测数据与截图** 得出明确结论：

### A. Godot 在 Windows 系统托盘的能力边界（P1 / P2 / P3 / P5）
- **[已验证] 原生 `StatusIndicator` 稳定可靠**：`0.5 / 1.0 / 2.0 / 4.0 fps` 定时换图流畅无闪烁、无崩溃；窗口关闭通过 `NOTIFICATION_WM_CLOSE_REQUEST` 隐藏到托盘，右键菜单 4 项及“设置”唤回正常。
- **[已验证] A4 信号与菜单行为**：在 Godot 4.7.2 + Windows 11 下，`StatusIndicator.menu`（`NodePath`）绑定 `PopupMenu` 后会抑制 `pressed` 信号；解绑后左键可正常触发 `pressed(mouse_button, mouse_position)`。第一阶段所有交互收口于原生右键菜单，**无需引入 Native Tray（P5 免做）**。
- **[已验证] P3 低功耗实测数据（隐藏主窗，独立进程运行 60 秒）**：

| 场景 | 帧率 | CPU 均值 / P95 / Max | Private Memory 起止差值 | GDI Objects 起止（差值） | 结论 |
|---|---:|---:|---:|---:|---|
| `M0_static` | 0 fps（暂停） | `0.11% / 0.26% / 0.30%` | `453.61 → 456.75 MB (+3.14)` | `27 → 28 (+1)` | Pass（`WorkingSet ≈ 244 MB`） |
| `M3_2fps` | 2.0 fps | `0.11% / 0.22% / 0.22%` | `457.16 → 456.42 MB (-0.74)` | `28 → 28 (0)` | **CPU 增量 0%，GDI 零泄漏** |
| `M4_4fps` | 4.0 fps | `0.09% / 0.22% / 0.22%` | `459.17 → 459.14 MB (-0.03)` | `28 → 28 (0)` | **240 次换图零泄漏、零增量** |

- **[已验证] Release 导出包常驻内存复测（2026-11-21，详见 [release_memory_benchmark.md](./reports/release_memory_benchmark.md)）**：
  - 导出 `dist/release/PulseSprite.exe`（`104.28 MiB`，已启用 `Dummy` 音频/物理），120 秒 `2.0 fps` 实测 `CPU = 0.07%`、`GDI = 27 → 27 (0)` 零泄漏；但常驻内存仍偏高：默认 `opengl3` 稳态 `WorkingSet ≈ 217.4 MB / Private ≈ 436.8 MB`（启动期 `~600 MB`），切换 `opengl3_angle` 后 Private 降至 `149.2 MB` 但 WorkingSet 仍达 `211.5 MB`，即使 `--rendering-driver dummy` 纯引擎下界也占 `118.1 MB WorkingSet / 70.7 MB Private`。
  - **额外工程限制**：Godot 4.7.2 主根窗口禁止 `visible = false`（会报 `Can't change visibility of main window`，已改为 `WINDOW_FLAG_NO_FOCUS + MODE_MINIMIZED`）；且未签名官方模板导出物在 Windows Smart App Control 下会被拦截。
  - **架构定论**：仅靠裁剪 3D/物理模块无法把纯 Godot 常驻压低到十 MB 级，建议后续产品形态采用 **“Rust 原生轻量托盘常驻 + 按需拉起 Godot 悬浮角色/设置窗口”** 混合架构。

### B. 自定义角色资产管线（P4 / P6）
- **[已修正原 `design.md` 方案]**：Godot 4.x 核心引擎不原生支持多帧 APNG/GIF 解码，已确认第一阶段运行时统一采用 **透明 RGBA PNG 序列帧 + 内存图层预合成**（APNG/GIF 留作后续“导入拆帧工具”支持）。
- **[已验证] 外部目录热加载与安全回退**：`PackLoader` 扫描外部 `packs/` 目录（已内置 `sprite_default` 水滴精灵与 `sprite_alt` 猫耳精灵），加载期通过 `Image.blend_rect()` 将 `base + props` 一次性预合成为内存 `ImageTexture` 池（切帧零磁盘解码）；支持不重启热切换与热重载，缺帧或 JSON 损坏时保留旧缓存不崩溃。
- **[已验证] 统一数据 Schema 与动态帧频联动**：渲染层彻底解耦，仅消费 `TelemetrySchema` 统一字典；CPU（`0–100%`）、内存（`0–100%`）、风扇（`0–5000 rpm`）、温度（`30–100°C`）均已实现滑块实时联动动态帧频（`0.5–4.0 fps`），且纯帧频变化时不重置帧序、无卡顿。

### C. 托盘“1 主 + 1 次”并行 vs 轮播最终选型（P7 / P8）
- **[已验证突破] P7“1 主 + 1 次”并行表达正式通过**：
  - 经 3 轮 Windows 11 任务栏截图实测，否定“左上缩微主体 + 6×6 角落裸道具”与“7×7 方形徽章角标”，确立 **PulseSprite 托盘视觉黄金规范**：
    1. **主角满画布居中**（`16×16` 中占 `14×15`~`14×16`，视觉大小对齐系统原生图标）；
    2. **次道具采用去边框大号独立轮廓**（`10×10` 旋转大风车、`7×13` 竖向大温度计、`12×8` 横向绿板金手指内存条，带 `1px` 深黑外描边），**允许适度叠盖主角右半身**——因为用户已熟悉主角，只要露出头顶与左眼表情，**主状态表情 + 手持大道具 100% 同时一眼可读**；
    3. 所有主状态帧共享同一角色剪影轮廓，`hot` 仅用暖红 + `×_×` 表情表达，严禁汗滴道具。
- **[已验证] P8 轮播降级状态机已就绪**：
  - 实现异常抢占（`HOT_ALERT > FAN_ALERT > CPU_HIGH_ALERT`）、**2 进 5 出滞回防抖**（免疫阈值抖动）、4–6s 慢速轮播、双时钟分离（`FrameTimer` 与 `RotationTimer` 独立，切态硬切换并归零帧序）、以及 5 种运行模式开关（`AUTO_ROTATE` / `AUTO_PARALLEL` / `PRIORITY_ONLY` / `PINNED` / `MANUAL`）。
- **最终策略**：常规双状态优先走 **`AUTO_PARALLEL`（大号手持道具并行）**；需表达 ≥3 个状态时启用 **`AUTO_ROTATE`（5s 慢速轮播 + 异常抢占）**。

---

## 3. 当前代码库结构地图

```text
PulseSprite/
├── doc/
│   ├── design.md                      # 原始产品需求与约束
│   ├── implementation_plan.md         # 第一阶段工程规划与技术评审
│   ├── phase1_summary.md              # 本文档（第一阶段总结与交接）
│   └── reports/
│       ├── p1_p2_checklist.md         # P1 验收通过 + A4 实测结论（P2 125%/150% 可按需补测）
│       ├── p1_p3_benchmark.md         # P3 实测数据（M0/M3/M4 全通过）+ CSV 原始文件
│       └── p7_p8_readability.md       # P4/P6/P7/P8 验收与 3 轮视觉迭代定稿记录
├── tools/
│   ├── generate_placeholder_pack.py   # 纯标准库像素测试包生成器（满画布主角 + 大号手持道具，87 文件）
│   └── measure_process.ps1            # 纯 ASCII PowerShell 5.1/7 资源采样工具（含 Win32 GDI 泄漏检测）
├── packs/                             # 外部热加载角色包（不打进 pck）
│   ├── sprite_default/                # 默认青色水滴精灵（16/24/32px base + props + manifest.json）
│   └── sprite_alt/                    # 备选青紫猫耳精灵（用于热切换验证）
└── archive/poc_godot_v1/              # 第一阶段 Godot 4.7.2 工程（原 app/，已归档供 v2 逻辑对照）
    ├── project.godot
    ├── scenes/main.tscn               # 双 Tab 调试面板（Tab1 模拟与状态机 / Tab2 托盘与资产）
    ├── assets/fallback_icon.png       # 32x32 兜底图标
    └── scripts/
        ├── app_main.gd                # 入口、隐藏到托盘、双 Tab 交互绑定
        ├── core/
        │   ├── telemetry_schema.gd    # 统一硬件数据 Schema（与渲染彻底解耦）
        │   ├── mock_telemetry.gd      # 模拟传感器（CPU/内存/风扇/温度滑块 + 异常/抖动开关）
        │   └── state_resolver.gd      # 状态映射、滞回（2进5出）、异常抢占、双时钟轮播状态机
        ├── assets/
        │   ├── pack_manifest.gd       # manifest.json 解析与强校验
        │   ├── icon_cache.gd          # 内存预合成（base + prop）与多 DPI 纹理池
        │   └── pack_loader.gd         # 外部包扫描、原子热加载、安全回退
        └── tray/
            ├── dpi_helper.gd          # Windows DPI 缩放映射与居中留白工具
            └── tray_controller.gd     # 原生 StatusIndicator、右键菜单、帧时钟、Tooltip
```

---

## 4. 遗留小项与第二阶段建议入口

### 遗留小项（非阻塞，可随时补齐）
1. **[已完成 2026-11-21] Release 导出包常驻内存复测**：已完成 `PulseSprite.exe`（`104.28 MiB`）6 场景实测（`opengl3` / `opengl3_angle` / `dummy` / `render_loop=false`），确认纯 Godot 常驻即使在 Release + ANGLE 下仍占 `~211.5 MB WorkingSet / ~149.2 MB Private`（`opengl3` 为 `~217.4 MB / ~436.8 MB`），结论与混合架构建议详见 [release_memory_benchmark.md](./reports/release_memory_benchmark.md)。
2. **命名与商标合规核查**（见 `doc/implementation_plan.md` 第 11 节）：`PulseSprite` 的商标、域名、GitHub 与商店重名检查。
3. **125% / 150% DPI 多屏补测**：当前主屏实测清晰，后续可在 125%/150% 缩放显示器补填 `p1_p2_checklist.md` 第 3 节（可顺便确认 `WINDOW_FLAG_NO_FOCUS + MODE_MINIMIZED` 在任务栏的视觉隐藏表现）。

### 第二阶段推荐切入方向（已演进为 v2 正式路线，详见 [implementation_plan_v2.md](./implementation_plan_v2.md)）
1. **Phase 2A-1（推荐立即开工）：Windows 真实硬件采集核心库 PoC（Rust）**
   - 保持 `TelemetrySchema` 接口不变，以独立 Rust crate（`pulsesprite-telemetry`）实现硬件采集；
   - 重点验证**无管理员提权**下可读取的字段（CPU / 内存 / 磁盘 / 网络 / GPU / 温度 / 风扇），并通过 `capabilities` 优雅降级不可用字段。
2. **Phase 2A-2：轻量原生托盘常驻与内存对撞 PoC（Tauri v2 / Rust）**
   - 加载现有外部 `packs/sprite_default`，用 `measure_process.ps1` 实测常驻内存（对比 Godot Release 的 `211.5–217.4 MB WorkingSet`）及按需悬浮窗销毁后的内存回收情况，敲定主体技术栈后按 [implementation_plan_v2.md](./implementation_plan_v2.md) 推进 Phase 2B–2E（自由绑定引擎、A+B 悬浮窗、独立 Web 版 Studio 与“单图复活”）。
