# PulseSprite版本 2 工程规划与架构方案

> **文档状态**：v2 正式基线规划（`2026-11-21` 定稿）  
> **产品名称**：统一使用英文 **PulseSprite**（暂不使用中文名；禁止带空格或变体）  
> **目标平台**：Windows 10/11、macOS（不做 Linux）  
> **前置基线文档**：[design.md](./design.md)、[implementation_plan.md](./implementation_plan.md)、[phase1_summary.md](./phase1_summary.md)、[release_memory_benchmark.md](./reports/release_memory_benchmark.md)  
> **当前工程进度与实测交付**：[phase2_progress.md](./phase2_progress.md)、[phase2a_gate_report.md](./reports/phase2a_gate_report.md)  
> **状态标注约定**：文中严格区分 **`[已验证]`**（已在本机 Windows 11 实测确认）、**`[未验证]`**（已设计但尚待实测/人工桌面确认）、**`[估算/待实测]`**（基于行业经验或官方机制推导，进入正式开发前须由 PoC 门禁实测验证）。

---

## 一、 版本演进背景与第一阶段实测基线

### 1.1 第一阶段已验证核心资产与规范（v1 → v2 全量继承）
1. **`[已验证]` 托盘视觉黄金规范（P7）**：
   - 经 3 轮 Windows 11 任务栏实测（见 [p7_p8_readability.md](./reports/p7_p8_readability.md)），确立托盘 **“1 主 + 1 次”** 可读布局：主角**满画布居中**（`16×16` 中占 `14×15`）+ **去边框大号手持独立轮廓道具**（带 `1px` 外描边，允许适度叠盖主角右半身，保留头顶与左眼表情）。禁止使用 `6×6` 或 `7×7` 角落微型徽章。
   - 所有主状态帧共享同一角色剪影轮廓底图；高温用表情/着色表达，严禁汗滴道具。
2. **`[已验证]` 托盘多状态轮播与防抖规则（P8）**：
   - 需要同时表达 ≥3 个指标时启用慢速轮播（`4–6s`，默认 `5.0s` 硬切换，无淡入淡出）+ 异常抢占 + **2 进 5 出滞回防抖** + **双时钟分离**（`FrameTimer` 与 `RotationTimer` 独立，切槽位时重置帧索引从头播放）。
3. **`[已验证]` 资产预合成与数据解耦原则（P4 / P6）**：
   - 运行时采用**透明 RGBA PNG 序列 + 加载期内存预合成**，切帧零磁盘解码；`TelemetrySchema` 将采集层与渲染/状态机彻底隔离。

### 1.2 Godot 4.7.2 Release 实测暴露的客观瓶颈（驱动 v2 架构演进）
在 `2026-11-21` 完成官方 Windows Release 导出与 6 场景对照实测（详见 [release_memory_benchmark.md](./reports/release_memory_benchmark.md) 与 [p1_p3_benchmark.md](./reports/p1_p3_benchmark.md)），得到以下硬数据：

| 场景 / 指标 | CPU 均值 / P95 | Working Set 稳态 | Private Memory 稳态 | GDI 起→终 | 关键发现 |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **`M3_2fps` (Editor 60s)** | `0.11% / 0.22%` | `249.90 MB` | `456.22 MB` | `28 → 28 (0)` | 第一阶段基线 |
| **`R1_rel_opengl3_2fps` (Release 120s)** | `0.07% / 0.17%` | `217.38 MB` *(t≥10s)* | `436.79 MB` *(t≥10s，启动 ~600 MB)* | `27 → 27 (0)` | CPU/GDI 优秀，但仅比 Editor 少 `~32.5 MB` WS |
| **`R3_rel_angle_2fps` (ANGLE D3D11)** | `0.07% / 0.26%` | `211.50 MB` | `149.17 MB` | `23 → 23 (0)` | ANGLE 将 Private 砍掉 `287.6 MB`，但 WS 仍超 `210 MB` |
| **`R4_rel_dummy_2fps` (Dummy 诊断下界)** | `0.06% / 0.13%` | `118.14 MB` | `70.69 MB` | `23 → 23 (0)` | **无图形驱动、无法绘界面**下，引擎本身仍占 `118 MB` WS |
| **`R5_rel_opengl3_noloop_2fps`** | `0.09% / 0.17%` | `217.54 MB` *(t≥10s)* | `438.45 MB` *(t≥10s)* | `27 → 27 (0)` | 关闭渲染循环不释放已占用的驱动内存 |

- **`[已验证]` 内存归因结论**：`PulseSprite.exe` 体积 `104.28 MiB`（压缩约 `36.14 MiB`）。一旦开启图形渲染窗口，Windows 会加载 10–11 个 Intel OpenGL/D3D11/Shader 编译 DLL，固定增加 **`+93~99 MB Working Set`**；加上 Godot 运行时自身的 `118 MB`，单纯“在 Godot 里裁剪 3D/物理模块”虽可把压缩包压至 `~6–12 MiB`、`dummy` 底噪降至 `~40–65 MB` `[推导/未实编]`，但**只要常驻进程保留游戏引擎窗口上下文，带图形渲染时的 Working Set 物理下界仍在 `~130–160 MB` `[估算]`**。
- **`[已验证]` 平台工程限制**：
  1. Godot 4.7.2 底层禁止隐藏主根窗口（`get_window().visible = false` 直接报错 `Can't change visibility of main window. at: set_visible (scene/main/window.cpp:1017)`），只能退而使用 `WINDOW_FLAG_NO_FOCUS + MODE_MINIMIZED`（任务栏实际隐藏效果 `[未验证]`）。
  2. 官方未签名导出模板在开启 **Windows Smart App Control** 的环境下会被拦截（`An Application Control policy has blocked this file`）。

---

## 二、 v2 总体产品拆分与双软件解耦架构

为同时兼顾 **“24 小时常驻极低资源占用”** 与 **“零门槛、强表现力的自定义动画创作体验”**，v2 将产品拆分为 **两个独立分发的软件 + 一套版本化共享协议**：

1. **PulseSprite 本体（常驻监控客户端）**：
   - 默认只以极轻量原生常驻托盘形态运行（无重型游戏引擎与常驻 GPU 驱动栈），负责真实硬件采集、自由绑定状态机、原生托盘动画与右键菜单。
   - 当用户主动开启“桌面悬浮角色”或“设置面板”时，按需创建/销毁窗口界面；关闭窗口即释放界面内存。
2. **PulseSprite Studio（独立自定义动画与皮肤创作工具）**：
   - 与常驻客户端完全解耦，**首选以独立免安装 Web 应用（TypeScript + HTML5 Canvas）形式提供**（后期可按需封装离线桌面版）。
   - 负责素材导入（静态图/GIF/APNG/雪碧图/多帧序列）、**单图复活**预处理与动效预览、托盘 **整像素离线烘焙**、自由绑定规则可视化连线、深浅色任务栏 `1:1` 实景预览，最终导出标准角色包（文件夹 / `.zip`）。
   - 安装包彻底不含 Studio 与大型引擎运行时，不拖累常驻用户体积与内存。
3. **共享握手契约**：
   - `TelemetrySchema v2`（采集层与渲染层彻底解耦的数据结构）
   - `Pack Manifest v2`（托盘 + 悬浮窗双 LOD 资产与自由绑定规则协议）

```mermaid
flowchart LR
    subgraph Studio["PulseSprite Studio (独立 Web 创作工具)"]
        S1["4档素材输入: 0图 / 1图 / GIF / 多帧"] --> S2["单图复活 & 动效编排"]
        S2 --> S3["托盘整像素烘焙 (16/24/32px)"]
        S3 --> S4["自由连线规则编辑器"]
        S4 --> Pack["导出标准角色包 (Pack v2)"]
    end

    subgraph Core["PulseSprite 本体 (轻量常驻客户端)"]
        HW["硬件采集核心 (TelemetrySchema v2)"] --> Binder["自由绑定引擎 & 滞回状态机"]
        Pack --> Loader["热加载 & 懒缓存预合成池"]
        Loader --> Tray["常驻原生托盘 (0 GPU 驱动常驻)"]
        Loader -.->|"按需拉起 / 关闭释放"| Pet["桌面悬浮角色 + Hover 毛玻璃 HUD"]
        Binder --> Tray
        Binder -.-> Pet
    end
```

---

## 三、 核心设计一：托盘与悬浮窗统一动画方案（A+B 混合模型）

结合“同源双 LOD”与“低创作门槛”原则，弃用 Rive（普通用户创作难）与 Live2D/骨骼蒙皮（重渲染器、绑骨门槛高且有商业授权束缚），确立 **路线 A（帧序列为底）+ 路线 B（轻量 4 层正交微动效为进阶）** 的混合动画模型：

### 3.1 托盘层动画方案（16–32px，运行时零重计算）
- **核心模型**：`分层预合成位图帧序列（base + 可选 face + prop）` + **`帧级独立时长（duration_ms）`** + 数据驱动倍速/状态映射（上限 `<= 4 fps` 防闪烁）。
- **帧级时长升级**：不再强制所有帧等间隔，支持如“睁眼停 `1600ms` → 眨眼 `150ms`”的非均匀节奏，再按绑定指标动态乘以倍速系数。
- **双平台格式**：
  - Windows：`16 / 24 / 32px` 彩色透明 RGBA PNG（P7 满画布主角 + 去边框大号手持道具）。
  - macOS：单色透明 Template PNG（支持系统深浅菜单栏自动反色）。
- **离线烘焙兜底**：无论用户用静态图还是分层动效做创作，均由 Studio 在导出期离线烘焙为标准 PNG 序列，**托盘运行期永远只切位图句柄**。

### 3.2 悬浮窗层动画方案（64–256px，向下兼容 + 60fps 丝滑演化）
- **路线 A（兼容底线）**：支持直接播放多帧 PNG 序列 / SpriteSheet / 拆帧 GIF（6–12 fps），像素风与表情包二创零损失。若某个简易角色包未提供 `pet/` 高清资源，悬浮窗自动以最近邻/平滑缩放复用 `tray/` 序列兜底。
- **路线 B（核心增强，轻量 4 层正交部件 + 参数微动效）**：
  角色可拆为最多 4 个互不打架的正交层，无需骨骼蒙皮即可跑出 30–60 fps 丝滑反馈：
  1. `body`（身体姿态帧）：负责动作形态与连续呼吸缩放/弹性跳跃/微颤；
  2. `face`（表情贴片，可选）：根据温度/告警切换平静、专注、眯眼/蚊香眼、吹风等表情；
  3. `prop`（挂件/道具，可选）：旁侧或手持风车、液位条、温度计等，支持连续角速度旋转或液位高度映射；
  4. `effect / tint`（程序化效果层，0 图片成本）：温度连续暖红着色、异常脉冲光晕、风吹错切（`skewX`）、点击/悬停阻尼弹簧 Q 弹。

### 3.3 悬浮窗三层渐进交互与展示形态
1. **日常陪伴态（默认置顶 + 鼠标穿透）**：
   - 主角占视觉焦点（约 70% 权重，表达主绑定姿态与情绪），身旁配置 `1–3` 个极简几何微缩挂件（约 30% 权重，如细长内存液位胶囊、按真实 RPM 旋转的小风车），不堆大段文字。
2. **鼠标悬停展开态（Hover `~300ms` 浮现毛玻璃 HUD）**：
   - 平时鼠标穿透不遮挡底层工作窗口；停留在角色安全热区后轻柔展开毛玻璃卡片，展示全部可用传感器精确读数、细进度条及快捷操作（换肤、切换绑定预设、隐藏到托盘）。
3. **异常告警升级态**：
   - 触发滞回告警时，角色切入高辨识度异常演出（如高温暖红脉动光晕 + 蚊香眼），同时对应微缩挂件变红脉冲并**自动浮出 1 个极简数值胶囊（如 `86°C` / `MEM 92%`）**，无需悬停即可立即定位异常来源；恢复后自动退回安静态。

---

## 四、 核心设计二：全指标 × 全视觉槽位自由连线模型

为彻底打破“CPU 只能绑主角、风扇只能转风车”的写死耦合，v2 将**硬件信号源（Metrics）**与**视觉表现槽位（Visual Slots）**完全解耦，实现任意自由搭配。

### 4.1 标准化信号源（Metrics）
所有传感器统一抽象为标准信号字典（含原始值 `value`、归一化比率 `ratio: 0.0~1.0`、单位与可用性 `available`）：
- `cpu.usage`、`gpu.usage`、`mem.usage`、`disk.usage`、`net.speed`、`temp.cpu`、`temp.gpu`、`fan.rpm`、`battery.level`（后续扩展新传感器时渲染与状态机零改动）。

### 4.2 通用视觉槽位与驱动方式

| 所属层 | 视觉槽位 | 视觉能力说明 | 支持驱动类型 | 自由搭配示例 |
| :--- | :--- | :--- | :---: | :--- |
| **托盘** | `body_anim` | 切换 `calm / active / intense` 动作集并调节播放倍速 (`0.5–4 fps`) | `rate` + `level` | 默认绑 `cpu.usage`；游戏/AI 玩家改绑 `gpu.usage`；下载党改绑 `net.speed` |
| **托盘** | `mood_tint` | 切换 `face` 表情贴片（若拆层）或整体程序化冷暖着色 | `level` | 默认绑 `temp.cpu`；无温度传感器自动降级至 `fallback` 指标（如 `mem.usage`） |
| **托盘** | `held_prop` | 叠盖在主角右半身的大号独立轮廓道具（风车/温度计/内存条/闪电等） | `rate` 或 `level` | 自由绑 `mem.usage` / `fan.rpm` / `temp.gpu` / `disk.usage` |
| **托盘** | `alerts[]` | 超阈值抢占表（含自定义优先级与 `enter/exit` 滞回次数） | 阈值规则 | 可新增 `mem.usage >= 92%` 抢占，或调整温/风优先级与开关 |
| **托盘** | `tray_rotation_slots[]` | 需看 ≥3 项时启用 5s 慢速轮播，每格均可独立指定 `body + prop` 绑定 | 槽位数组 | 格 0：CPU+内存；格 1：GPU+温度；格 2：风扇+网络 |
| **悬浮窗** | `body_motion` / `face_mood` / `pet_props[]` / `hud_widgets[]` | 复用同套绑定规则，且支持挂多个实时挂件与自定义 HUD 显示顺序 | 连续 `ratio` | 主角看 CPU+温度，左侧挂内存液位、右侧挂 GPU 温度与风扇转速 |

### 4.3 防失控与防组合爆炸的 4 道护栏
1. **驱动类型约束**：每个道具声明支持的驱动模式（`rate` 转速/频次 或 `level` 档位/液位），保证任何合理连线都能平滑映射。
2. **托盘物理可读性上限锁定**：单帧托盘输出依然硬性锁定 P7 验证上限——**最多 `1 主体（姿态+表情/色调）+ 1 大号道具`**。
3. **按需懒缓存预合成（Lazy Pre-Compositing）**：不再穷举笛卡尔积，只在加载角色包或用户修改绑定规则时，按实际使用到的 `(body_state, mood, prop)` 组合在内存中合成为托盘缓存，避免内存膨胀。
4. **缺传感器降级链路（`fallback`）与双层上手体验**：
   - 每个绑定可配置 `"fallback": "mem.usage"`，在无提权导致某传感器 `available=false` 时自动无缝切换，绝不卡死在空状态；
   - UI 提供 **“一键情景预设”**（日常综合 / 游戏与 AI / 静音办公）+ **“高级自由连线面板”**，兼顾小白与极客。

### 4.4 `Pack Manifest v2` 与绑定配置协议草案

```json
{
  "schema_version": 2,
  "id": "sprite_default_v2",
  "name": "PulseSprite 默认水滴 (v2)",
  "author": "PulseSprite Team",
  "capabilities": {
    "has_tray": true,
    "has_pet": true,
    "pet_mode": "layered_ab"
  },
  "tray": {
    "sizes": [16, 24, 32],
    "macos_template": true,
    "states": {
      "calm":    { "frames": [{ "file": "calm_01.png", "ms": 1600 }, { "file": "calm_02.png", "ms": 200 }] },
      "active":  { "frames": [{ "file": "act_01.png", "ms": 450 }, { "file": "act_02.png", "ms": 450 }] },
      "intense": { "frames": [{ "file": "int_01.png", "ms": 250 }, { "file": "int_02.png", "ms": 250 }] },
      "hot":     { "frames": [{ "file": "hot_01.png", "ms": 350 }, { "file": "hot_02.png", "ms": 350 }] },
      "fan":     { "frames": [{ "file": "fan_01.png", "ms": 300 }, { "file": "fan_02.png", "ms": 300 }] }
    },
    "props": {
      "none":        { "source": "builtin:none", "driver": "none" },
      "mem_bar":     { "source": "builtin:mem_bar", "driver": "level" },
      "windmill":    { "source": "builtin:windmill", "driver": "rate" },
      "thermometer": { "source": "builtin:thermometer", "driver": "level" }
    }
  },
  "pet": {
    "canvas_size": 128,
    "anchor": [0.5, 1.0],
    "layers": {
      "body": "pet/body/",
      "face": "pet/face/",
      "fx_presets": { "breathe": true, "bounce_on_load": true, "temp_tint": true, "wind_skew": true }
    }
  },
  "default_bindings": {
    "tray_mode": "AUTO_PARALLEL",
    "tray_bindings": {
      "body_anim": { "metric": "cpu.usage", "driver": "rate", "levels": [30, 70], "fps_range": [0.5, 4.0] },
      "mood_tint": { "metric": "temp.cpu",  "fallback": "cpu.usage", "levels": [65, 80] },
      "held_prop": { "metric": "mem.usage", "prop": "mem_bar", "driver": "level", "levels": [50, 80, 92] }
    },
    "alerts": [
      { "id": "hot_alert", "metric": "temp.cpu",  "gte": 80, "enter": 2, "exit": 5, "anim": "hot",     "prop": "thermometer", "priority": 1 },
      { "id": "fan_alert", "metric": "fan.rpm",   "gte": 3000, "enter": 2, "exit": 5, "anim": "fan",   "prop": "windmill",    "priority": 2 },
      { "id": "cpu_alert", "metric": "cpu.usage", "gte": 85, "enter": 2, "exit": 5, "anim": "intense", "prop": "mem_bar",     "priority": 3 }
    ]
  }
}
```

---

## 五、 核心设计三：4 档渐进素材输入与“单图复活”管线

**原则：用户不必自备全套状态图与道具图。**

### 5.1 零作图底座（官方内置公共库）
- **公共道具库**：官方按 P7 黄金构图（`1px` 外描边 + 去框大号独立轮廓）内置风车、温度计、内存条、电池、闪电、磁盘、告警标等道具的 `16/24/32px` 托盘版与 `64/128px` 悬浮版，用户通过 `"source": "builtin:<id>"` 直接点选复用。
- **程序化动效库**：呼吸、弹跳、高频颤抖、暖红滤镜、脉冲光晕、风车连续旋转、Q 弹交互全部算法生成，**0 额外图片成本**。

### 5.2 主角素材 4 档渐进输入

| 档位 | 用户提供内容 | Studio 自动处理内容 | 目标创作者 |
| :--- | :--- | :--- | :--- |
| **Lv 0：零作图** | `0` 张图 | 使用官方/社区角色包，自由重连指标、道具、阈值与预设 | ~85% 普通用户 |
| **Lv 1：单图复活** | **仅 `1` 张静态图**（头像/宠物/立绘/像素图） | 去背景 + 锚点钉脚底 + 生成悬浮窗 60fps 微动效 + 托盘整像素烘焙 + 搭内置道具 | ~10% 轻度 DIY 玩家 |
| **Lv 2：现成动图导入** | `1–4` 个 GIF / APNG / 雪碧图 | 自动拆帧、裁透明边、智能抽帧防闪烁（2–4 帧）+ 套用绑定规则 | ~4% 表情包/二创玩家 |
| **Lv 3：专业多帧/分层** | 自绘多状态序列或 `body + face + custom_props` | 提供槽位模板、帧级时长调节、`1:1` 深浅色任务栏实时预览 | ~1% 画师与核心作者 |

### 5.3 “单图复活”纯本地 4 步算法管线（无需云端 AI）
1. **智能预处理（Canvas / 本地端侧执行）**：
   - **背景透明化**：纯色背景走边缘容差泛洪抠图；复杂背景支持可选端侧本地抠图（如 WebGPU/ONNX 轻量抠图模型）或“圆形/圆角徽章裁切”兜底。
   - **紧裁切与脚底锚点锁定**：裁除冗余透明边距，将局部坐标系锚点钉在 **`(0.5, 1.0)`（脚底居中）**，确保缩放/摇摆时脚底稳稳贴地。
   - **双路规格化**：
     - 悬浮窗路（`128 / 256px`）：像素风自动 `imageSmoothingEnabled=false`（最近邻），插画走平滑缩放，可选自动生成 `1–2px` 外描边与脚底微投影；
     - 托盘路（`16 / 24 / 32px`）：按 P7 规范缩至满画布居中 `14×15`，清理边缘半透明灰像素并可选自动补 `1px` 深色外描边。
2. **悬浮窗 60fps 数学微动效（0 额外图）**：
   - **体积守恒呼吸**（低负载）：`scaleX = 1 + 0.03·sin(ωt)`，`scaleY = 1 - 0.03·sin(ωt)` + `±2°` 轻摇；
   - **负载弹跳与微颤**（中高负载）：周期抛物线起跳拉伸/落地压扁，频率随绑定指标平滑加快，高负载叠加 `1–2px` 水平微颤；
   - **温度连续着色与告警光晕**：按温度归一化比率叠加 `0% → 45%` 暖红遮罩 + 背后程序化脉动光晕 + 可选头顶官方小贴片（`!` / 蒸汽波纹）；
   - **风吹错切与 Q 弹交互**：风扇高负载触发脚底固定的水平 `skewX` 倾斜；点击/悬停触发阻尼弹簧回弹（进阶支持极简 2×2 网格让头顶朝向鼠标微倾，无需绑骨）。
3. **托盘整像素离线烘焙管线（Pixel-Safe Baker，核心避坑）**：
   - **严禁对 `16px` 使用 `1.03x` 等亚像素缩放**（会导致边缘全糊）。全部采用整像素变换在 Studio 导出期离线烘焙为标准 `tray/` PNG 序列：
     - `calm`（2 帧）：原图 → 上半身整像素下压 `1px`（脚底锁死）；
     - `active`（4 帧）：原图 → 整体上移 `1px` → 水平偏移 `1px` → 上半身压扁 `1px`；
     - `intense`（4 帧）：`±1px` 左右急颤 + 上跳 `1px`；
     - `hot`（2 帧）：保留深色外描边不发虚，仅对内部像素做暖红着色 + `±1px` 轻抖；
     - `fan`（2 帧）：上半身向右错切 `1px`（风吹感）+ 叠盖官方大号旋转风车。
4. **可选扩展接口**：后续可在 Studio 留出“外部/AI 生成 4 帧雪碧图导入”入口，直接进入 Lv 2 拆帧管线，但不把云端 AI 作为前置依赖。

---

## 六、 技术栈综合评估与准入实测门（Gate）

### 6.1 全部可行技术栈横向对比

> 注：仅 Godot 4.7.2 为本机 **`[已验证]`** 实测值；其余方案内存与体积为基于同类桌面客户端机制的 **`[估算/待实测]`**，正式切入前需通过 **2A-2 PoC 实测门禁** 校准。

| 技术栈 | 常驻托盘内存 (无窗口) | 安装包体积 | Win + macOS 托盘控制力 | 硬件采集能力 | 悬浮窗 / UI 能力 | 与独立 Web Studio 复用度 | 综合评估 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| **1. Tauri v2** *(首选候选)*<br>Rust 常驻 + 按需 OS WebView | `~10–20 MB` *(不建窗不启 WebView)* | `~5–10 MB` | **极强**（Rust 原生 `tray-icon`） | **极强**（Rust 直调 Win32/IOKit，可选 LHM 桥） | **极强**：按需开 WebView2/WKWebView，天然透明/置顶/穿透/CSS 毛玻璃，关窗即释放 | **极高（100% 复用）**：前端与 Studio 共用 TS + Canvas 渲染与包解析代码 | 兼顾极轻常驻、跨平台、高颜值 UI 与生态复用 |
| **2. Wails (v2/v3)**<br>Go 常驻 + 按需 OS WebView | `~15–30 MB` | `~8–15 MB` | 较强 | 中强（`gopsutil` + cgo） | 同 Tauri（按需系统 WebView） | **极高（100% 复用）** | Go 调 macOS ObjC/IOKit 需 cgo，托盘细节生态略弱于 Rust |
| **3. 纯 Rust 原生**<br>(egui / iced / Slint) | `~5–18 MB` | `~5–10 MB` | 极强 | 极强 | 中（透明异形穿透窗与精致 HUD 开发成本高） | 低（Studio 仍需 Web 实现） | 渲染端与 Web Studio 要维护两套代码 |
| **4. 双端原生**<br>(Win C# + macOS Swift，类似 RunCat) | `~10–30 MB` | `~5–20 MB` | **天花板级** | **天花板级**（Win 直连 LHM，Mac 直调 IOKit） | 极强 | 低（仅共享 `Pack v2` 协议） | 长期需维护两套完全独立的客户端工程 |
| **5. C# / .NET**<br>(Win 原生 / Avalonia) | Win `~15–35 MB`<br>Avalonia `~40–80 MB` | `~15–40 MB` | Win 极强；macOS 需桥接 | Win 最强 | 强 | 中低 | macOS 原生菜单栏与系统适配不如 Rust/Swift 顺手 |
| **6. C++ (原生 / Qt 6)** | 原生 `~5–15 MB`<br>Qt `~40–90 MB` | 原生 `~2–5 MB`<br>Qt `~40–80 MB` | 强 | 极强 | 强 | 低 | 纯原生研发慢；Qt 体积重且有 LGPL 约束 |
| **7. Godot 4.7.2** *(`[已验证]`)* | **`212–217 MB`** *(ANGLE/GL)*<br>`118 MB` *(dummy)* | **`~36 MiB`** *(压缩)*<br>`104 MiB` *(解压)* | 中（主根窗禁 `visible=false`） | 需 GDExtension | 强（适合重度游戏风特效） | 若悬浮用 Godot 需另配工具 | 常驻过重，保留为“重型按需悬浮层备选”，**不作常驻托盘壳** |
| **8. Python** *(pystray + Qt)* | `~30–130 MB` | `~25–150 MB` | 中弱（macOS 较脆弱） | 弱（仍需 C/C# 桥） | 中 | 低 | PyInstaller 杀软误报高、打包重，**仅用于开发期辅助脚本** |
| **9. Electron** | `~80–150 MB` | `~80–120 MB` | 中 | 需 Native Addon | 极强 | 极高 | 常驻过重，直接淘汰 |

### 6.2 推荐收敛路线与“实测拍板门禁”
- **首选架构**：**`Tauri v2`（Rust 常驻托盘与硬件采集 + 按需 OS WebView 悬浮窗/设置）+ 独立 Web 版 `PulseSprite Studio`**。
  - **关键优势**：默认不开启任何窗口（不启动 WebView2/WKWebView）时只是纯 Rust 进程；桌面悬浮窗与独立 Web Studio **共用同一套 TypeScript + Canvas 动画与单图复活代码**。
- **准入实测门（Phase 2A-2 必须先验过再全面铺开）**：
  1. 空托盘 + `2.0 fps` 动画常驻 `Working Set < 25 MB`、`CPU < 0.2%`、`GDI Diff == 0`；
  2. 打开 WebView 悬浮窗后关闭，**确认 `WebView2` 子进程随窗销毁或内存完整回收**，不会长期挂留 `100+ MB`。
  - 若实测发现 Tauri v2 销毁窗口后 WebView2 仍残留无法接受，则立即回退为：**“纯 Rust 常驻托盘守护进程 + 独立按需子进程窗口”**（因为采集与托盘逻辑都在 Rust，切换成本极低）。

---

## 七、 v2 分阶段推进路线图（Phase 2A → 2E）

> **推进原则**：每步只攻克一个明确小目标，用真机数据验收过门禁后再进下一步；`TelemetrySchema v2` 与 `Pack Manifest v2` 全程保持唯一事实来源。

### 总览路线表

| 阶段 | 当前状态 | 核心目标 | 关键产出 | 验收门禁（Done 定义） |
| :--- | :--- | :--- | :--- | :--- |
| **Phase 2A** | **`[已完成 ✅]`** | 底层止险与技术栈拍板 | Rust 采集库 + Tauri/Rust 托盘内存 PoC | 无提权采集边界明确；常驻 `WS < 25 MB`、GDI 零泄漏 |
| **Phase 2B** | **`[已完成 ✅]`** | 自由绑定引擎与角色包 v2 运行时 | `Pack v2` 解析 + `Metric→Slot` 绑定 + 真实采集上托盘 | 任一指标可绑定任意槽位，`fallback` 与滞回防抖实测通过 |
| **Phase 2C** | **`[Windows 原生已实现 ✅ / macOS 预留壳]`** | 超轻量角落悬浮角色 + 同屏多状态 | 共享纯 Rust RGBA 渲染 + Win32 原生分层窗壳（零 WebView2） | `WS < 25 MB`、GDI 零泄漏；姿态+道具+4 项实时读数同屏清晰可读 |
| **Phase 2D** | **`[已完成 ✅]`** | 独立 PulseSprite Studio MVP | Web 版创作工具 + 单图复活 + 整像素烘焙 + 1:1 预览 | 拖入 1 张图 1 分钟导出角色包，本体直接热加载清晰播放 |
| **Phase 2E** | **`[Windows 闭环 ✅ / macOS 暂缓]`** | 平台适配、签名分发与合规收尾 | Windows 便携双包 + 签名流水线 + 品牌初查；macOS 暂缓 | Windows 全链路验收集成通过；生产签名与 macOS 待续 |

---

### 7.1 Phase 2A：底层止险与技术栈拍板（当前立即衔接）
- **Step 2A-1：Windows 真实硬件采集核心库 PoC（Rust：`crates/pulsesprite-telemetry`）**
  - 输出与现有 [telemetry_schema.gd](../archive/poc_godot_v1/scripts/core/telemetry_schema.gd) 对齐的 `TelemetrySchema v2` JSON（补充 `gpu.usage`、`net.speed`、`battery` 及标准化 `metrics` 字典）。
  - **重点实测（无管理员提权）**：
    1. CPU 总占用、内存（已用/总量/占比）、磁盘吞吐/占比、网络速率、电池电量、Windows GPU Engine 占用；
    2. 本机实测无提权下 **CPU/GPU 温度与风扇转速** 到底能读到多少（WMI/ACPI ThermalZone、NVML/ADL/Intel IGCL 等），不可读项严格通过 `capabilities` 标记 `available: false` 并触发 `fallback`；
    3. 评估“可选独立轻量采集助手（如仅用户需要主板温度/风扇时再启用的 LibreHardwareMonitor 桥）”的边界，不强制主程序请求 UAC 提权。
- **Step 2A-2：轻量原生托盘常驻与内存对撞 PoC（`src-tauri` / Rust `tray-icon`）**
  - 加载现有外部 [packs/sprite_default](../packs/sprite_default)（2.0 fps 动态更新托盘图标 + 右键菜单 + Tooltip），**复用 [measure_process.ps1](../tools/measure_process.ps1)** 实测 120 秒。
  - 重点验证 3 件事：
    1. 不建 WebView 窗口时的常驻 `Working Set` / `Private Memory` / `CPU %` / `GDI Objects`（与 Godot Release 的 `211.5 MB / 149.2 MB` 直接对比）；
    2. 拉起透明窗口再关闭后，WebView2 内存与进程是否彻底回收；
    3. 是否同时解决 Godot 4.7.2 主窗口无法隐藏到托盘的问题。

### 7.2 Phase 2B：自由绑定引擎与角色包 v2 运行时
- **Step 2B-1**：实现 `Pack Manifest v2` 解析器、帧级时长（`ms`）调度器、`Metric → Visual Slot` 自由连线解析器、懒缓存预合成池、自定义 `alerts[]` 滞回状态机及 `fallback` 自动降级链。
- **Step 2B-2**：接入 2A-1 真实采集数据流并实现托盘外部目录热重载；在真实 100% / 125% / 150% / 200% DPI 显示器上补齐 [p1_p2_checklist.md](./reports/p1_p2_checklist.md) 清晰度评分定稿。

### 7.3 Phase 2C：按需桌面悬浮角色原型
- **Step 2C-1（窗口与生命周期）**：实现托盘菜单主动开启/关闭的透明、无边框、始终置顶、鼠标穿透窗口；Hover 热区切换可交互毛玻璃 HUD；实测关窗后的完整内存回收。
- **Step 2C-2（A+B 悬浮窗渲染器）**：实现与 Studio 同源的 TypeScript + Canvas 渲染器（支持帧序列兜底 + 4 层正交微动效 + 微缩几何挂件 + 异常视觉升级），支持共用同一份 `Binding Profile`。

### 7.4 Phase 2D：独立创作工具 PulseSprite Studio MVP（Web）
- **Step 2D-1（基础工作台与预览）**：搭建独立 Web 工程（`studio/`），集成官方内置公共道具库、多格式导入拆帧（PNG 序列 / SpriteSheet / GIF / APNG）、深浅色任务栏 `1:1`（16/20/24/32px）与悬浮窗双预览、内置硬件模拟滑块。
- **Step 2D-2（单图复活 + 自由绑定导出闭环）**：落地第 5.3 节 4 步“单图复活”本地管线与托盘整像素离线烘焙器；新增“指标 ↔ 槽位”可视化连线面板；导出 `.zip` / 文件夹角色包并在本体中实测“拖图→导出→热加载”全流程。

### 7.5 Phase 2E：macOS 适配、代码签名与发布收尾
- **macOS 原生适配**：`NSStatusItem` + `isTemplate` 单色剪影自动适配深浅菜单栏；Apple Silicon 下通过 `IOKit` / `SMC` 特征检测真实采集，缺失字段优雅降级。
- **双端代码签名与系统合规**：解决 Windows Authenticode 签名（确保在开启 Smart App Control 的 Windows 11 上可直接安装运行）与 macOS 公证（Notarization）。
- **品牌合规核查**：落实 [implementation_plan.md](./implementation_plan.md#L322-L331) 第 11 节（`PulseSprite` 中美商标、域名、GitHub 与商店重名检查）。

---

## 八、 范围边界（v2 明确不做）与风险清单

### 8.1 明确不做（防范围膨胀）
- 不支持 Linux 桌面；
- 不做 Live2D / Spine 级自由网格变形与复杂骨骼物理绑骨编辑器；
- 不强制依赖付费或云端 AI 生图服务（“单图复活”核心管线必须 100% 本地离线可用）；
- 不把 PulseSprite Studio 打进常驻托盘客户端安装包；
- 托盘层严格守住单帧 `1 主 + 1 次` 上限，绝不堆粒子、多颗汗滴或同时 2 个以上道具。

### 8.2 核心风险与应对矩阵

| 风险项 | 影响 | 应对措施 |
| :--- | :--- | :--- |
| **Windows 无提权拿不到部分温度/风扇** | 依赖 `temp.cpu` / `fan.rpm` 的绑定失效 | `capabilities` 诚实标记 + 绑定配置强制带 `fallback` 链路；高级传感器通过可选独立小桥接按需授权，不绑架主程序提权 |
| **WebView2 关闭窗口后未彻底释放内存** | 悬浮窗用完关闭，常驻内存仍留在 `80+ MB` | 2A-2 PoC 实测验证；若会驻留，则将托盘常驻与悬浮窗拆为两个原生子进程，关悬浮窗直接退出子进程 |
| **复杂照片走“单图复活”后在 `16px` 托盘不可读** | 写实照片缩成 16px 变成色块 | Studio 强制提供 `1:1` 任务栏实景对比预览，支持一键切“圆形/圆角徽章裁切 + 1px 外描边”，并在导出前提示清晰度 |
| **Windows Smart App Control 拦截未签名安装包** | 用户下载后无法运行 | 2E 分发阶段必须纳入 Authenticode 代码签名流程（测试阶段记录放行说明） |
| **现有 Godot 第一阶段工程资产复用** | 避免前期 PoC 白费 | `packs/sprite_default`、`packs/sprite_alt`、`TelemetrySchema` 字段契约、P7 视觉尺寸规范、P8 滞回与双时钟规则**100% 沿用至 v2** |

---

## 九、 已落地演进补充：多图层透明动画场景协议（`scene`）

为响应用户“像游戏地图编辑器一样自由叠加透明动画帧（角色、出汗、火焰、道具或多只并排小灵），同时客户端保持简洁、仅可修改颜色与状态基础绑定”的需求，在既有 v2 方案基础上已完成跨 Rust 运行时与 Web Studio 的统一 `scene` 协议扩展：

1. **统一场景协议（[scene.rs](../crates/pulsesprite-core/src/scene.rs) ↔ [sceneTypes.ts](../studio/src/core/sceneTypes.ts)）**：
   - `Pack Manifest v2` 新增可选 `scene: SceneDef` 字段（`width × height`、`layers[]`、`composite_rules[]`），图层帧存放在 `scene/layers/<layer_id>/*.png`；完全向后兼容既有无 `scene` 角色包；
   - 每个图层独立支持坐标 `(x, y)`、`scale`、`z_index`、`opacity`、无绑定纯背景/前景静态与循环播放、硬件驱动（`loop` / `speed` / `level_frame` / 按阈值切换多套循环动画的 `stage_anim` + `stages[].fps`）、条件显隐（`visible_gte` / `visible_lte` / `only_when_composite`）、保深色外描边调色板着色（`TintPalette`：`none` / `thermal` / `cool_blue` / `neon_purple` / `alert_red` / `eco_green`）及随指标渐变的动态透明度（`opacity_metric`）；
   - 全局 `composite_rules[]` 支持 `all` / `any` 多条件组合逻辑，自动按指标动态显隐图层、覆盖全局色彩或触发告警光晕。
2. **Rust 客户端运行时与职责边界（[lib.rs](../app/src-tauri/src/lib.rs)、[tray.rs](../app/src-tauri/src/tray.rs)、[config.rs](../app/src-tauri/src/config.rs)、[app/ui/](../app/ui/index.html)）**：
   - 悬浮小灵独立 ~`8 fps` 驱动 `SceneRuntime` 并按任意矩形画布尺寸通过 `UpdateLayeredWindow` 渲染；系统托盘保持 P7 规范与 `<= 4.0 fps` 硬上限互不干扰；
   - 客户端设置面板严守**“仅基本状态/颜色绑定设置，不做动画/帧/坐标编辑”**：经典皮肤提供“颜色变化跟随”开关，多图层场景提供按包保存的 `ScenePackOverride`（图层开关、绑定指标、显示阈值、染色指标/色板及综合规则开关，IPC 命令 `save_scene_override` / `reset_scene_override`）。
3. **Web Studio 场景编辑器（[sceneEditor.ts](../studio/src/sceneEditor.ts)、[sceneCompositor.ts](../studio/src/core/sceneCompositor.ts)）**：
   - 默认进入精简双栏「场景创作」工作台并打开新建入口弹窗：支持以任意宽高空白透明画布重头搭建，或从 `natural_expression`（`64×64`）、`three_sprites`（`160×64`）、`desk_dashboard`（`96×64`）起步；右侧固定顺序整合图层名、驱动/试玩、原位动画帧区（分档支持独立 `FPS`、单行摘要手风琴与一键复制且新档默认留空）、按需展开的颜色/透明度效果；点击“+ 添加图层”弹窗区隔自定义上传（支持 PNG 序列 / **Godot 式雪碧图网格 FPS 切帧** / GIF·APNG / 单图去背，默认不绑状态且按画布宽高自适应保留清晰度）与内置透明像素动态素材；导出标准 `.zip` 可直接热加载至 `PulseSprite.exe`（跨语言 `160×64` 宽画布 E2E 与 `29/29` Rust、`8/8` Studio 单测均已实测通过）。
