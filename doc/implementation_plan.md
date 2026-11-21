# PaceSpirit（芯灵）第一阶段工程规划与技术评审

> **目标环境**：Windows 10/11 + Godot `v4.7.2`（本地路径：`e:\tools\Godot_v4.7.2\`）  
> **状态标注约定**：文中明确区分 **[已验证]**（基于 Godot 4.x 引擎特性与调研）、**[未验证]**（需在本地 Godot 4.7.2 实测确认）、**[建议/假设]**（基于工程经验的替代方案）。

---

## 0. 对 `doc/design.md` 的技术评审与修正建议

在正式编码前，梳理出原文档中 **6 处技术冲突、隐含风险或不一致点**，已确认按以下修正方案执行：

| # | 原文档内容 | 发现的问题 | 修正建议 |
|---|---|---|---|
| **1** | 帧格式优先 **APNG**，GIF 作为兼容 fallback，运行时从外部目录热加载（B1/B2/P4） | **[已验证]** Godot 4.x 核心引擎**不原生支持多帧 APNG/GIF 解码**；`Image.load_from_file()` 对 APNG 只读第 1 帧，且无内置 GIF 解码器。在第一阶段手写二进制解码器或引第三方 GDExtension 违背轻量验证原则。 | 第一阶段运行时资产格式改为 **PNG 序列帧（单帧透明 PNG）** 或 **SpriteSheet**（Godot 原生零依赖支持，且天然契合“槽位模板”与内存预加载）。APNG/GIF 支持延后到后续阶段做成“导入时自动拆帧为 PNG”的辅助工具。 |
| **2** | 定位“极低资源占用、默认常驻系统托盘”，同时选用 Godot 4.x（产品定义/A3） | **[建议/假设]** 游戏引擎常驻有天然内存底噪（通常 40–100 MB）与渲染循环开销。仅测 CPU 增量不足以证明“极低资源占用”。 | P1/P3 实测除 CPU/GPU 增量外，必须纳入 **Private Working Set 内存** 与 **GDI/Handle 泄漏** 监控；默认采用 `gl_compatibility` 渲染器，并实测隐藏主窗口 + `low_processor_usage_mode` + 停用主视口渲染的可行性。若纯 Godot 托盘底噪超标，需提前记录“原生轻量托盘 + 按需拉起 Godot 悬浮窗”作为备选架构。 |
| **3** | 仅准备 **16px / 32px** 两档，认为 125%/150% 允许“轻微模糊”（A2/P2） | **[已验证]** Windows 笔记本最常见缩放是 125%（托盘 20px）和 150%（托盘 24px）。像素画做非整数倍缩放（16→20 或 32→20）容易出现线条粗细不均、1px 细节丢失，往往不只是“轻微模糊”。 | P2 增加 A/B 对比实测：① 32px 缩小到 20/24px；② 16px 居中留白到 20/24px（1:1 像素无畸变）；③ 评估是否需要引入 **24px 中间档**。 |
| **4** | 槽位模板为 `4状态×4帧×2尺寸`（32张图），同时要求“1主+1次”并行表达（B3/C1） | **[建议/假设]** 若把主状态与次道具直接画死在同一张帧图里，`4主 × 3道具 × 4帧 × 2尺寸 = 96 张图`，会引发组合爆炸，用户自制成本过高。 | 采用 **图层预合成模型**：主状态帧（`base`）与次状态几何道具（`props`）分开存放，**在加载角色包时于内存中用 `Image.blend_rect()` 一次性预合成并缓存为 `ImageTexture`**。既保留运行时零开销（A6），又把单角色素材量控制在 ~24–36 张，且天然保证轮播时底图连续性。 |
| **5** | 关注 `StatusIndicator` 设置 `menu` 后 `pressed` 失效，计划“左键暂停动画 / 右键弹菜单”（A4） | **[已验证]** Godot 4.x 在 Windows 下为 `StatusIndicator` 绑定 `menu` 后，原生菜单弹出路径可能抑制 `pressed` 信号（4.7.2 具体行为 **[未验证]**）。且 Windows 用户习惯左键打开主窗/交互、右键弹菜单，左键直接暂停动画略反直觉。 | 第一阶段所有操作收口到右键菜单，P1/A4 同步探测 `StatusIndicator` 在 4.7.2 下 `menu` 与 `pressed` 的真实行为，以及“不设 `menu` 改为 `pressed` 手动弹出 `PopupMenu`”的焦点表现，再决定是否评估 Native Tray。 |
| **6** | 第 4 行写 `中文：待定`，第 127 行写 `统一使用：中文“芯灵”` | 文档内部命名状态不一致。 | 统一采用中文 **“芯灵”**、英文 **“PaceSpirit”**（UI/tooltip/菜单统一显示 `PaceSpirit`，不带空格、不使用其他变体）。 |

---

## 1. 第一阶段项目目录结构

```text
PaceSpirit/
├── doc/
│   ├── design.md                      # 原始需求与约束
│   ├── implementation_plan.md         # 第一阶段工程规划与技术评审（本文档）
│   └── reports/                       # 第一阶段实测记录（P1-P8 数据与结论）
│       ├── p1_p2_checklist.md         # P1 托盘稳定性与 P2 多 DPI 清晰度实测记录
│       ├── p1_p3_benchmark.md         # 低功耗资源实测报告
│       └── p7_p8_readability.md       # 1主+1次并行 vs 轮播最终选型结论
├── tools/
│   ├── generate_placeholder_pack.py   # 自动生成像素测试角色包（16/24/32px PNG + 道具层）
│   └── measure_process.ps1            # Windows 资源采样脚本（CPU/内存/句柄/GPU，输出 CSV）
├── packs/                             # 外部角色资产包目录（用于 P4 热加载验证，不打进 pck）
│   ├── spirit_default/                # 示例角色包 A（默认剪影 IP）
│   └── spirit_alt/                    # 示例角色包 B（用于热切换验证）
└── app/                               # Godot 4.7.2 工程根目录
    ├── project.godot                  # 配置 gl_compatibility、低功耗、窗口参数
    ├── scenes/
    │   ├── main.tscn                  # 极简常驻主场景（承载 TrayController + DebugPanel）
    │   └── debug_window.tscn          # 可选隐藏/唤出的第一阶段测试控制台（模拟滑块/开关/热重载）
    ├── scripts/
    │   ├── app_main.gd                # 入口：低功耗模式初始化、窗口隐藏、生命周期管理
    │   ├── core/
    │   │   ├── telemetry_schema.gd    # 统一硬件数据 Schema（与渲染彻底解耦）
    │   │   ├── mock_telemetry.gd      # 模拟数据源（CPU 曲线、hot/fan 异常开关、抖动注入）
    │   │   ├── state_resolver.gd      # 状态映射 + 滞回（2进5出）+ 异常抢占 + 轮播状态机
    │   │   └── app_config.gd          # 配置持久化（帧率、当前角色包、轮播/固定模式开关）
    │   ├── assets/
    │   │   ├── pack_manifest.gd       # 角色包清单解析与校验
    │   │   ├── pack_loader.gd         # 外部文件夹热加载 + 内存预合成（base + prop）
    │   │   └── icon_cache.gd          # ImageTexture 内存池（切帧仅换引用，零每帧解码）
    │   └── tray/
    │       ├── tray_controller.gd     # 原生 StatusIndicator 封装、双时钟（帧时钟/轮播时钟）、菜单
    │       └── dpi_helper.gd          # 按 Windows 当前缩放比选择 16/32（或留白/24）档位
    └── assets/
        └── fallback_icon.png          # 外部包损坏时的内置兜底图标
```

---

## 2. 角色资产包规范（v0.1，适配图层预合成）

### 2.1 文件夹结构

每个角色一个独立文件夹，置于外部目录（开发期 `PaceSpirit/packs/<pack_id>/`，运行期支持 `user://packs/<pack_id>/`）：

```text
spirit_default/
├── manifest.json
├── 16/
│   ├── base/                  # 主状态（表情/姿态/抖动），透明背景 16x16 PNG
│   │   ├── idle_01.png
│   │   ├── idle_02.png
│   │   ├── busy_01.png
│   │   ├── busy_02.png
│   │   ├── busy_03.png
│   │   ├── busy_04.png
│   │   ├── hot_01.png         # 高温用表情表达（眯眼/皱眉/蚊香眼），禁止汗滴道具
│   │   ├── hot_02.png
│   │   ├── fan_01.png
│   │   └── fan_02.png
│   └── props/                 # 次状态几何道具覆盖层（透明背景 16x16，仅在安全区绘制）
│       ├── prop_fan_01.png    # 小风车帧 1
│       ├── prop_fan_02.png    # 小风车帧 2
│       ├── prop_temp_01.png   # 小温度计
│       └── prop_mem_01.png    # 小内存条
├── 24/                        # （P2 对比用中间档）
└── 32/
    ├── base/                  # 32x32 同名结构
    └── props/                 # 32x32 同名结构
```

### 2.2 `manifest.json` 规范

```json
{
  "schema_version": 1,
  "id": "spirit_default",
  "name": "PaceSpirit Default",
  "author": "PaceSpirit Team",
  "sizes": [16, 24, 32],
  "states": {
    "idle": { "frames": ["idle_01.png", "idle_02.png"], "default_fps": 1.0 },
    "busy": { "frames": ["busy_01.png", "busy_02.png", "busy_03.png", "busy_04.png"], "default_fps": 2.0, "high_load_fps": 4.0 },
    "hot":  { "frames": ["hot_01.png", "hot_02.png"], "default_fps": 2.0 },
    "fan":  { "frames": ["fan_01.png", "fan_02.png"], "default_fps": 3.0 }
  },
  "props": {
    "none": { "frames": [] },
    "fan":  { "frames": ["prop_fan_01.png", "prop_fan_02.png"] },
    "temp": { "frames": ["prop_temp_01.png"] },
    "mem":  { "frames": ["prop_mem_01.png"] }
  }
}
```

### 2.3 槽位模板与帧布局约定（主状态 + 次道具）

- **槽位模板（面向用户）**：
  - 最小可用角色包：**4 个主状态 × 2 帧 × 2 尺寸 = 16 张图**（不带次道具即可跑通）；
  - 完整标准角色包：**4 主状态（每状态 2–4 帧）+ 3 个次道具（1–2 帧）× 2 尺寸 ≈ 32–40 张图**。
- **主状态与次道具的空间分区约定（防止互相遮挡）**：
  - **16×16 画布**：角色本体剪影固定占左上/中部 `12×13` 区域（`x: 0..11, y: 1..13`）；次状态道具严格限制在右下角 `6×6` 安全区（`x: 10..15, y: 10..15`），留 1px 描边/反差间隙。
  - **32×32 画布**：角色本体占 `24×26` 区域；次状态道具严格限制在右下角 `12×12` 安全区（`x: 20..31, y: 20..31`）。
- **硬性视觉规范**：
  - 所有主状态帧必须共享**同一角色剪影轮廓底图**，仅改变表情/轻微姿态，保证轮播时不“换人”。
  - 禁止粒子、多颗汗滴、多动作骨骼；禁止同一时刻叠加 2 个及以上道具；高温仅用表情表达。
- **关于 APNG/GIF（兼容路线）**：
  - 第一阶段采用 PNG 序列帧验证管线；APNG/GIF 支持延后为“导入时自动拆帧为 PNG 序列”的辅助工具。

---

## 3. 托盘 PoC 的最小 Godot 场景与脚本结构

### 3.1 场景树（`scenes/main.tscn`）

```text
Main (Node) [app_main.gd]
├── MockTelemetry (Node) [mock_telemetry.gd]
├── StateResolver (Node) [state_resolver.gd]
├── PackLoader (Node) [pack_loader.gd]
├── TrayController (Node) [tray_controller.gd]
│   ├── StatusIndicator (StatusIndicator)
│   ├── TrayMenu (PopupMenu)
│   ├── FrameTimer (Timer)         # 独立帧动画时钟（0.5–4 fps）
│   └── RotationTimer (Timer)      # 独立轮播时钟（4–6 秒）
└── DebugWindow (Window)           # 默认隐藏或按需唤出的第一阶段测试控制台
```

### 3.2 统一数据 Schema（`telemetry_schema.gd`）

严格遵循 `design.md`，GDScript 渲染层只消费此结构体，不触碰任何系统 API：

```gdscript
# 统一 Dictionary / RefCounted 结构
{
    "timestamp": 1732000000,
    "platform": "windows",
    "cpu_usage": 24.5,             # 0.0 - 100.0
    "memory_used": 8192,           # MB
    "memory_total": 16384,         # MB
    "disk_usage": 12.0,            # 0.0 - 100.0
    "temperatures": [
        { "label": "CPU Package", "value_c": 52.0, "available": true }
    ],
    "fans": [
        { "label": "CPU Fan", "rpm": 1400, "available": true }
    ],
    "capabilities": {
        "temperature": true,
        "fan": true
    }
}
```

### 3.3 托盘交互与主窗口隐藏

- 启动后调用 `OS.low_processor_usage_mode = true`，并支持隐藏主窗口（`get_window().visible = false`，**[未验证]** 需在 4.7.2 实测 Windows 下不占任务栏且不阻塞 `Timer`）。
- 右键菜单项：
  1. `显示/隐藏桌面角色（后续阶段）`（置灰）
  2. `暂停动画 / 恢复动画`
  3. `设置（测试面板）`
  4. `退出`
- Tooltip 实时刷新（限制在状态或数值变化时更新）：
  `PaceSpirit | CPU 24% | MEM 50% | TEMP 52°C`

---

## 4. 多 DPI 图标准备策略（P2）

- **缩放档位映射**：读取 `DisplayServer.screen_get_scale()`（Windows 返回 `1.0 / 1.25 / 1.5 / 2.0`）：
  - `100% (1.0)` → 目标 16×16（使用 `16/` 资产）
  - `200% (2.0)` → 目标 32×32（使用 `32/` 资产）
  - `125% (1.25)` → 系统托盘实际槽位约 20×20
  - `150% (1.5)` → 系统托盘实际槽位约 24×24
- **125% / 150% A/B 实测方案**：
  - 方案 A：直接传 32px 纹理交给 Windows 缩放到 20/24px；
  - 方案 B：在内存把 16px 居中贴到 20×20 / 24×24 透明画布（无缩放畸变，略小但锐利）；
  - 方案 C（对比项）：额外提供 24px 档位。
- **验收标准**：
  - 100% / 200% 必须像素锐利、无重影；
  - 125% / 150% 记录截屏放大图与糊化程度评级（清晰 / 轻微模糊可辨识 / 糊化不可接受），并选定默认策略。

---

## 5. 低功耗模式资源测量方案（P3）

### 5.1 测量矩阵（全部在导出后的 Release 可执行文件上测，禁止用编辑器运行态数据）

| 场景编号 | 状态配置 | 持续时长 |
|---|---|---|
| **M0** | 静态托盘图标（`FrameTimer` 停止，`low_processor_usage_mode = true`） | 5 分钟 |
| **M1** | 0.5 fps 动画 | 5 分钟 |
| **M2** | 1.0 fps 动画 | 5 分钟 |
| **M3** | 2.0 fps 动画 | 5 分钟 |
| **M4** | 4.0 fps 动画 | 5 分钟 |
| **M5（可选对照）** | 关闭 `low_processor_usage_mode` 下的 2.0 fps | 2 分钟 |

### 5.2 采集指标与工具

- 使用 `tools/measure_process.ps1` 每 2 秒采样一次，输出 CSV：
  - `CPU %`（换算为整机 CPU 占比，记录均值与 P95）
  - `Private Working Set (MB)`（常驻私有内存，检查 5 分钟内是否单调上涨）
  - `Handle Count` & `GDI Objects`（重点盯防 Windows 托盘换图导致的 `HICON` 句柄泄漏）
  - `GPU 3D/Copy %`（任务管理器/性能计数器目视 + 记录）
- **决策阈值**：
  - 若 2–4 fps 相比静态图标 CPU 增量 `> 0.5%` 或 GPU 频繁唤醒，默认频率压到 **0.5–1 fps**；
  - 若 GDI 对象持续增长，判定为引擎/驱动级风险，评估 Native Tray 替代。

---

## 6. 自定义角色热加载最小实现方案（P4）

1. **目录扫描**：`PackLoader` 扫描外部 `packs/` 目录，列出含有效 `manifest.json` 的子目录。
2. **原子加载流程**：
   - 解析 `manifest.json` 并校验必填状态（`idle`, `busy`, `hot`, `fan`）与对应 PNG 文件存在性；
   - 使用 `Image.load_from_file(abs_path)` 加载所有 `base` 和 `props` 帧，确认格式为 `RGBA8`；
   - **内存预合成**：用 `base_img.duplicate()` + `blend_rect(prop_img, ...)` 生成合成 `Image`，再调用 `ImageTexture.create_from_image(img)` 存入新的 `IconCache` 字典；
   - 校验全部成功后，**原子替换** `TrayController` 引用的 `IconCache`，并将帧索引归零。
3. **错误处理**：若新角色包缺帧或 JSON 语法错误，保留当前正在运行的 `IconCache`，在调试面板弹出具体缺失文件路径。

---

## 7. 托盘“1 主 + 1 次”并行表达 PoC 设计（P7）

- **测试组合**：在 16px（100%）、20px（125%）、24px（150%）、32px（200%）四个缩放下，组合展示：
  - `busy + prop_fan`
  - `busy + prop_mem`
  - `idle + prop_temp`
  - `hot + prop_fan`
- **可读性判定标准（盲测/目视）**：
  - 正常坐姿距屏幕 50–60cm，观察任务栏托盘 1–2 秒：
    1. 能否一眼分辨主状态（表情/节奏）？
    2. 能否分辨右下角几何道具是什么类别？
    3. 两者视觉上是否糊成一团或互相干扰？
- **输出结论**：记录清晰边界表。**只有实测不可读，或需要同时表达 ≥3 个状态时，才启用 P8 轮播方案。**

---

## 8. 轮播降级方案的最小状态机设计（P8，按需执行）

### 8.1 优先级与状态定义

- **异常态（最高优先级，抢占并暂停轮播）**：
  - `HOT_ALERT`（`>= 80°C`） > `FAN_ALERT`（`>= 90%`） > `CPU_HIGH_ALERT`（`>= 85%`）。
- **正常态（参与慢速轮播）**：
  - `NORMAL_CPU`（0–30% 为 `idle`，30–70% 为 `busy` 常规帧频，70–85% 为 `busy` 快帧频）
  - `NORMAL_MEM`（`idle` 底图 + `prop_mem` 道具）
  - `NORMAL_DISK`（`idle` 底图 + 磁盘道具，仅 ≥3 状态时加入）

### 8.2 核心机制

1. **滞回（Hysteresis）防抖**：连续 `2` 次采样超阈值进入异常抢占；连续 `5` 次采样回到正常才退出异常恢复轮播。
2. **双时钟分离**：`FrameTimer`（0.5–4 fps）与 `RotationTimer`（4–6 秒）完全独立；每次状态切换硬切换并重置 `current_frame_idx = 0`，不做淡入淡出。
3. **用户模式开关**：`AUTO`、`PRIORITY_ONLY`、`PINNED:<state>`。

---

## 9. P1–P8 验收清单、风险清单与阶段边界

### 9.1 阶段验收清单

| 步骤 | 目标 | 通过标准 | 产出物 |
|---|---|---|---|
| **P1** | 原生 `StatusIndicator` + `Timer` 2fps 换图 & 菜单/点击探测 | 图标稳定切换无闪烁/崩溃；记录 4.7.2 下 `menu` 与 `pressed` 互斥实测结果 | 最小可运行工程 + A4 结论 |
| **P2** | 16px/32px 多 DPI 目视检查（100/125/150/200%） | 100%/200% 锐利；125%/150% 完成 A/B 对比并记录糊化评级 | `doc/reports/p1_p2_checklist.md` |
| **P3** | 低功耗模式 + 0.5/1/2/4 fps 资源增量实测 | 给出静态 vs 动画的 CPU/GPU/内存/GDI 句柄对比表与默认帧率建议 | `doc/reports/p1_p3_benchmark.md` |
| **P4** | 外部目录热加载角色帧序列 | 不重启即可切换角色包 A/B；透明通道与帧序正确；异常包安全回退 | `pack_loader.gd` + 2 套示例包 |
| **P5** | （可选）Native Tray 评估或集成 | 仅当 P1 发现原生 `StatusIndicator` 有不可接受缺陷时触发 | 评估结论记录 |
| **P6** | 模拟 CPU/温度/风扇数据驱动状态与帧频 | 滑块/开关驱动 `idle`/`busy`/高帧频/`hot`/`fan`，无卡顿，配置可调 | `mock_telemetry.gd` + 调试面板 |
| **P7** | 托盘“1 主 + 1 次”并行表达 PoC | 给出 16/32px 各缩放下能否同时读出的明确结论、截屏证据与可读边界 | `doc/reports/p7_p8_readability.md` |
| **P8** | 轮播降级状态机 PoC（按需） | 异常抢占、5s 轮播、底图连续性、双时钟、2进5出滞回、用户开关全通过 | `state_resolver.gd` + 最终结论 |

### 9.2 第一阶段明确不做

- 不接真实硬件传感器，不写 Rust/C++ GDExtension 采集层；
- 不验证 macOS；
- 不做桌面悬浮角色层；
- 不做零代码皮肤可视化编辑器；
- 不做骨骼动画、粒子特效、多动作混合；
- 不做轮播淡入淡出过渡效果（仅硬切换）；
- 不做运行时 APNG/GIF 二进制解码器。

---

## 10. 低成本子 Agent 编码分工方案

| 迭代批次 | 对应步骤 | 子 Agent 模型建议 | 子 Agent 职责 | 主 Agent 验收动作 |
|---|---|---|---|---|
| **Batch 1** | P1 + P2 准备 | `flash` | 初始化 `app/` Godot 4.7.2 工程、`app_main.gd`、`tray_controller.gd`、`tools/generate_placeholder_pack.py` | 检查 Godot 4.7.2 API 正确性，指导本地运行 P1 与多 DPI 目视检查 |
| **Batch 2** | P3 | `flash_lite` | 编写 `tools/measure_process.ps1` 与报告模板 | 汇总导出包实测数据，给出帧率上限与低功耗结论 |
| **Batch 3** | P4 | `flash` | 实现 `pack_manifest.gd`、`pack_loader.gd`、`icon_cache.gd` 及两套外部测试包 | 审查内存泄漏与热切换原子性，验证不重启换皮肤 |
| **Batch 4** | P6 + P7 | `flash` | 实现 `telemetry_schema.gd`、`mock_telemetry.gd`、`debug_window.tscn` 与“1主+1次”测试组合素材 | 验证数据/渲染解耦，协助完成 P7 可读性判定 |
| **Batch 5** | P8（按需） | `flash` | 实现 `state_resolver.gd` 完整轮播降级状态机 | 边界条件审查与最终选型定稿 |

---

## 11. 命名落地检查清单（与 PoC 并行，不阻塞编码）

| 检查项 | 检查目标 | 状态 |
|---|---|---|
| **中国商标** | “芯灵” / “PaceSpirit” 第 9 类与第 42 类 | [ ] 待查 |
| **美国商标 (USPTO)** | “PaceSpirit” Class 9 / Class 42 | [ ] 待查 |
| **域名可用性** | `pacespirit.com` / `pacespirit.app` / `pacespirit.io` | [ ] 待查 |
| **代码与开源平台** | GitHub Org/Repo `PaceSpirit` / `pacespirit` 重名检查 | [ ] 待查 |
| **应用商店与分发** | Microsoft Store / Mac App Store 重名检查 | [ ] 待查 |
| **社交账号** | X / Bilibili / 小红书 / Discord 占位检查 | [ ] 待查 |
