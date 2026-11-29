# PulseSpriteWindows 全流程交付与发布就绪报告

> **验证日期**：`2026-11-22`  
> **目标平台**：Windows 10 / 11（x64）  
> **构建版本**：`v0.2.0`  
> **工具链环境**：`rustc 1.100.0` / `cargo 1.100.0`、`MSVC 14.51.36231`、Windows SDK `10.0.26100.0`（含 `signtool.exe`）、Node `v26.13.1`、WebView2 Runtime `157.0.4341.46`

---

## 1. 免安装直接验证与使用指南（无需安装包）

PulseSprite 全套采用绿色免安装便携形态，你可在本机直接双击验证所有功能：

1. **直接运行桌面常驻客户端（PulseSprite 本体）**：
   - 双击 [PulseSprite.exe](../../target/release/PulseSprite.exe)（单文件约 `4.20 MiB`），或解压 [PulseSprite-v0.2.0-win64-portable.zip](../../dist/windows/PulseSprite-v0.2.0-win64-portable.zip) 到任意目录后双击 `PulseSprite.exe`。
   - **桌面角落迷你悬浮小灵（默认开启，可随时右键托盘切换隐藏）**：
     - 采用**“共享纯 Rust RGBA 渲染层 + 极薄原生窗口壳（Win32 `WS_EX_LAYERED` + `UpdateLayeredWindow`）”**实现（零 WebView2 / 零 GPU 驱动常驻，后续 macOS 仅需约 200 行 `NSPanel + CGImage` 适配即可复用全部核心渲染）。
     - **同屏多状态并显 + 多图层透明动画场景协议（`scene`）**：在角落清晰展示 `64px`（可选 `48/64/96px`，支持自定义矩形画布如 `160×64` 多灵并排场景，按系统 DPI 锐利缩放）角色姿态/道具/汗滴/火焰等多图层叠加 + 高温/告警光晕，底部附带紧凑 2×2 多指标实时胶囊（默认显示最多 4 项本机可用传感器的数值与彩色进度条，无传感器自动补齐不留 `N/A`）。
     - **交互与防打扰**：左键直接拖拽至任意角落（记忆位置、失屏自动钳位回屏幕内）、双击打开设置面板、右键弹出快捷菜单，支持一键**锁定位置（鼠标穿透）**与**回到右下角**。
   - **右键系统托盘图标**可体验：
     - **显隐 / 穿透 / 复位悬浮小灵** + **打开设置面板**（默认进入「**简洁模式**」，窗口点 `×` 即自动销毁 WebView2 回收内存，顶部支持随时切换「**高级模式**」；客户端仅保留**颜色/状态基本绑定设置**，不包含动画帧或坐标编辑）：
       - 顶栏：**开机自启**开关（写入当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，零 UAC）与 **暂停/恢复动画**；
       - **简洁模式（懒人版）**：① 托盘实时预览 + 本机可用传感器核心状态；② **桌面悬浮小灵**即时开关与尺寸/多读数/穿透/复位；③ 3 张大场景预设卡片 + 快速绑定选项（含经典皮肤“颜色变化跟随”与多图层场景的“当前场景状态绑定”卡片，支持按包覆盖各图层开关/指标/阈值/染色方案与综合规则开关并一键重置）自动保存生效；④ 皮肤切换与 **`+ 导入皮肤包 (.zip)`**；
       - **高级模式（按 4 个折叠区减负整理）**：① 精细监控规则；② 异常提醒规则卡片；③ 多指标轮播槽位；④ 开发者调试工具（默认折叠）。
     - 右键菜单快捷切换 presets / 暂停恢复 / 重新扫描角色包 / 开关开机自启动 / 退出。
2. **直接启动独立创作工具（PulseSprite Studio）**：
   - 仓库内双击 [open_studio.bat](../../tools/open_studio.bat)（或解压 `PulseSprite-Studio-v0.2.0-web.zip` 后双击 `Open_PulseSprite_Studio.bat` / 运行 `start_studio.ps1`），零 Node/Python 依赖自动拉起本地静态服务并打开默认浏览器。
   - 顶栏支持切换「**场景创作**」（默认开启，精简双栏工作台）与「**托盘图标 (高级)**」；进入场景创作后直接弹出「**开始创作 / 新建场景**」入口（支持自定义空白画布从头搭建，或点选内置模板起步）；主舞台居中展示纯净透明画布、支持穿透透明区域的像素级点击选中与拖动 `(x, y)`；右侧同一面板融合图层栈、渐进式单状态驱动（切换驱动方式时下方动画区固定同位不跳动）、内嵌试玩滑块与按需展开的附加实时效果（**随指标渐变变色** 与 **随指标渐变透明**）。点击 **「+ 新建图层」** 即可一键生成空白默认名称图层（`图层 1` 等）并直接在右侧原地改名、绑状态、上传或拖入 PNG/GIF/APNG、雪碧图切帧与单图去背；**「内置素材」** 拆分为独立导入弹窗。**按数值分档播放 (`stage_anim`)** 采用「单行状态摘要手风琴 + 唯一展开编辑卡」，带实时预览状态条、档位 **`▶` 一键预览**、点击展开自动联动左侧画布试玩（约 30Hz 刷新），新建档位默认 0 帧空白、支持拖拽入图与 `[复]` 一键复制，每个档位与 **Godot 式雪碧图网格切帧器** 均直接以 **FPS（帧/秒）** 控制播放帧率；导出 `.zip` 后直接在客户端导入生效。

---

## 2. 产物清单、解耦验证与校验值

按架构设计，客户端本体包与创作工具 Studio **彻底解耦分发**：

| 产物 | 路径 | 体积 | SHA-256 | 包含内容与解耦边界 |
| :--- | :--- | :---: | :--- | :--- |
| **客户端 Release 主程序** | `target/release/PulseSprite.exe` | `4,400,640` bytes (`4.20 MiB`) | `5968A0AA24C224926B253562516FECBC1FEE74A5021F16F0E98F889959F808C8` | 纯 Rust + Tauri v2 原生托盘 + Win32 原生分层悬浮小灵（`icon.ico` 16–256px） |
| **Windows 便携客户端包** | `dist/windows/PulseSprite-v0.2.0-win64-portable.zip` | `1,627,983` bytes (`1.55 MiB`) | `C820EBD14DB16D276F1CDAE90374FFEB85FC5415DDB9EF5213C3034DDBDF4126` | `PulseSprite.exe` + `packs/sprite_default` + `packs/sprite_alt` + `README_WINDOWS.txt`（**零 Studio 文件**） |
| **Studio 独立 Web 包** | `dist/windows/PulseSprite-Studio-v0.2.0-web.zip` | `58,376` bytes (`57.01 KiB`) | `35E1019C01E95800D9F874826E5C853ABCB8E8A2745B9A05AB1A8747512C9B48` | `studio/dist/*` + `start_studio.ps1` + `Open_PulseSprite_Studio.bat` + `README_STUDIO.txt` |

> 校验文件：[dist/windows/SHA256SUMS.txt](../../dist/windows/SHA256SUMS.txt)

---

## 3. 自动化单元测试与 Windows 全链路端到端验收实测

### 3.1 单元测试（100% 通过）
- **Rust 工作区**（`cargo test --workspace --offline`）：**29/29 通过**
  - `pulsesprite_lib`（`win_platform` / `config` / `pet_window`）：6/6（单实例互斥锁、自启命令编码与注册表查询、旧版配置兼容、悬浮窗尺寸透明度规范化、多屏钳位）；
  - `pulsesprite-core`：20/20（含 `pet_renderer` 预乘 BGRA / 4 指标去重 / 矩形渲染、`scene` 调色板保描边着色 / `level_frame`·`stage_anim`（含 `fps` 帧率与空档位安全处理）·`opacity_metric` 动态透明与综合规则状态机、`loader` 多图层 Scene `.zip` 加载与目录兼容）；
  - `pulsesprite-telemetry`：3/3。
- **PulseSprite Studio**（`npm --prefix studio test`）：**8/8 通过**（[studio_pipeline.test.ts](../../studio/src/tests/studio_pipeline.test.ts)，含多图层场景渲染、综合规则、调色板着色、空白画布与 0 帧空图层安全渲染、Godot 式雪碧图网格切帧、`stage_anim` 与 `fps` 空档位安全渲染、动态透明与 Scene `.zip` 导出测试）。

### 3.2 Windows 全链路端到端验收（`tools/verify_windows_release.ps1` + Scene 实测）

| 验收项 | 验证方式与条件 | 实测结果 | 结论 |
| :--- | :--- | :--- | :---: |
| **0. 包解耦与哈希校验** | 校验 `SHA256SUMS.txt`、主程序 `< 5 MiB`、遍历客户端 zip 条目 | 哈希全匹配；`PulseSprite.exe = 4.20 MiB`；0 个 Studio/`.ts`/`vite` 文件 | **`PASS`** |
| **1. 干净便携目录启动** | 解压便携 zip 到仓库外临时目录，无参数直接启动（含原生悬浮小灵默认激活） | `pack_id = "sprite_default"`、`is_fallback = false`、`loaded_raw_frames = 28`、`tray_px = 24`（150% DPI）、Working Set **`16.93 MB`**（`< 25 MB`） | **`PASS`** |
| **2. 单实例互斥锁** | 首实例存活期间再次启动 `PulseSprite.exe`（`Local\PulseSprite_SingleInstance_v2`） | 第二实例 4 秒内主动以 exit code `0` 退出且未生成第二份状态文件 | **`PASS`** |
| **3. Studio 单图复活 `.zip` → 客户端热加载** | Node 调用 Studio Lv 1 管线生成 `.zip` 并由便携版客户端加载 | `pack_id = "win_e2e_revival"`、`is_fallback = false`、`loaded_raw_frames = 14`、`tray_px = 24` | **`PASS`** |
| **4. 非提权硬件采集探针** | `telemetry_probe.exe --samples 2 --interval-ms 500` | `elevated = false`，标准 9 项指标结构完整（9/9） | **`PASS`** |
| **5. Authenticode 签名管线** | 本轮默认无证书打包（`test5_authenticode_pipeline = "skipped"`）；前序 `-TestSelfSign` 实测已验证 `signtool.exe` SHA-256 流水线可用 | 签名参数开关完整保留，待传入正式证书启用 | **`SKIPPED`** |
| **6. Studio 离线分发包** | 解压 `PulseSprite-Studio-v0.2.0-web.zip` 并以 PS AST 解析 `start_studio.ps1` | `index.html`（`43.44 kB`）、`assets/*.js`（`140.57 kB`）、`assets/*.css`（`20.87 kB`）、`start_studio.ps1`（0 语法错误）、`Open_PulseSprite_Studio.bat` 齐全 | **`PASS`** |
| **7. 主线程切道具防死锁回归** | `--allow-multiple --bench-test-prop-switch` | 约 1.2s 自动切至 `prop = "builtin:windmill"` 零卡死，`deadlock_free = true` | **`PASS`** |
| **8. 跨语言 `160×64` 多图层 Scene 联调 + 原生悬浮窗实测** | Studio 核心导出 `three_sprites_e2e.zip`（5 图层、`162,264` bytes）→ `PulseSprite.exe` 加载并发包 6s 采样 | `has_scene = true`, `is_fallback = false`, 悬浮窗 `hwnd = 2427258, visible = True, physical = 264×172 @ 3840×2160`（宽矩形匹配）；6s 采样 CPU 均值 **`0.06%`**、WS 均值 **`16.64 MB`**（峰值 `16.71 MB < 25 MB`）、Priv 均值 **`3.77 MB`**、Handles `196→196 (0)`、GDI **`9 → 9 (Diff: 0)`** | **`PASS`** |

---

## 4. Windows 生产代码签名与 Smart App Control 发布指引

- **现状说明**：当前分发的 `dist/windows/PulseSprite-v0.2.0-win64-portable.zip` 内含**未签名**二进制，用于开发与本地直接体验；在开启 Windows 11 **Smart App Control（智能应用控制）** 的外部用户机器上，未受信任签名程序可能被系统拦截。
- **公开发布接入方式**（推荐微软 **Azure Trusted Signing** 或受信任 CA **OV/EV 代码签名证书**）：
  ```powershell
  # 方式 A：使用 .pfx 证书 + DigiCert 时间戳签名并打包
  powershell -ExecutionPolicy Bypass -File tools/build_windows_release.ps1 `
    -Version 0.2.0 `
    -SignPfxPath "C:\secrets\codesign.pfx" `
    -SignPfxPassword "<your_password>"

  # 方式 B：使用已导入 Windows 证书存储区（如 Azure Trusted Signing / 硬件 UKey）的证书指纹
  powershell -ExecutionPolicy Bypass -File tools/build_windows_release.ps1 `
    -Version 0.2.0 `
    -SignCertThumbprint "<CERT_SHA1_THUMBPRINT>"
  ```
  - 签名后脚本会自动执行 `signtool.exe verify /pa /v` 并重新计算 `SHA256SUMS.txt`。

---

## 5. 第 11 节品牌、商标、域名与重名合规初查结论

> **检索日期**：`2026-11-22`（基于公开网络搜索初筛；正式商业化/上架前须在国家知识产权局商标局、USPTO TESS 及 ICANN WHOIS 进行官方精确检索）。

| 品牌标识 | 检索范围 | 初步发现 | 风险评级与建议 |
| :--- | :--- | :--- | :--- |
| **`PulseSprite`** *(英文)* | 软件项目 / GitHub / Microsoft Store / `.com`·`.app`·`.io` | 未检出同名的活跃桌面软件、GitHub 开源项目或微软商店应用（仅有美国 Pace University 校服周边店 `Pulse Sprite Wear` 等无关结果）。 | **低风险**。可优先注册 `pulsesprite.app` / `pulsesprite.com` 与 GitHub Org，并在发版前做 USPTO Class 9/42 精确检索。 |
| **`芯灵`** *(原中文名，已停用)* | 中文软件 / 科技企业主体 / 第 9·42 类商标线索 | 已检出多处重名或高度近似：华秋智联“**芯灵 AI 电子设计智能体平台**”、多家以“芯灵”命名的科技公司（上海/杭州/江苏/保定芯灵思等），以及第 9 类包含“芯灵”字样的在先注册商标（如“芯灵元创”）。 | **已停用**。中文名已检出多处重名与在先商标，故暂不使用中文名，产品统一以 `PulseSprite` 命名。若日后重新启用中文副名，建议先检索第 9 类 `0901`（计算机程序）与第 42 类在先近似商标。 |

---

## 6. 建议的人工最终目视确认（可选）

1. 在你的真实显示器缩放（`100% / 125% / 150% / 200%`）下观察托盘图标锐度，按需补全 [p1_p2_checklist.md](./p1_p2_checklist.md) 的人工目视评分。
2. 右键托盘测试“开机自启动：已开启”并在设置页 Tab 3 导入一份 Studio 导出的 `.zip` 角色包，确认任务栏图标与推荐连线同步生效。
