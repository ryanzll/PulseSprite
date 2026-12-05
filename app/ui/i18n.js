(function () {
  const LANG_STORAGE_KEY = "pulsesprite_app_lang_v1";

  function normalizeLang(raw) {
    if (typeof raw === "string" && raw.trim().toLowerCase().startsWith("en")) {
      return "en-US";
    }
    return "zh-CN";
  }

  function detectInitialLang() {
    try {
      const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (saved) return normalizeLang(saved);
    } catch (_) { }
    if (typeof navigator !== "undefined" && navigator.language) {
      return normalizeLang(navigator.language);
    }
    return "zh-CN";
  }

  let currentLang = detectInitialLang();

  const MESSAGES = {
    "zh-CN": {
      "app.title": "PulseSprite - 设置",
      "nav.mainAria": "主导航",
      "nav.surfaceAria": "显示载体",
      "nav.sprite": "角色",
      "nav.settings": "设置",
      "nav.dev": "诊断",

      "surface.tray": "托盘",
      "surface.pet": "悬浮",

      "sim.banner": "正在预览模拟状态 · 关闭设置窗口将自动恢复真实监控",
      "sim.exit": "恢复真实监控",

      "char.current": "当前角色",
      "char.modalTitle": "选择角色",
      "char.searchPlaceholder": "搜索角色名称或作者...",
      "char.importModal": "+ 导入角色包 (.zip)",
      "char.empty": "没有匹配的角色",
      "char.badgeScene": "场景",
      "char.badgeZip": "导入",
      "char.badgeBuiltin": "内置",
      "char.author": "作者：{author}",
      "char.inUse": "使用中",
      "char.switch": "切换",

      "tray.previewTitle": "托盘实时预览",
      "tray.settingsTitle": "托盘规则",
      "tray.settingsSub": "动作、染色、水位独立绑定，修改后自动保存",
      "tray.restoreDefault": "恢复默认",
      "tray.restorePackDefault": "恢复角色默认",
      "tray.bodyMetric": "动作跟随",
      "tray.layersTitle": "托盘图层",
      "tray.layersNote": "动画速度由动画本身决定（属于角色包），这里只选择驱动各图层的硬件指标。",
      "tray.noLayers": "此角色包没有托盘图层，托盘显示应用图标；本体染色与水位在此状态下不生效。",
      "tray.layerAnimation": "动画：{name}",
      "toast.trayLayerSaved": "托盘图层已更新",
      "tray.addStage": "+ 添加档位",
      "tray.moodMetric": "本体染色",
      "tray.moodNone": "不染色（保持原色）",
      "tray.fillChannel": "水位填充",
      "tray.fillColor": "水位颜色",
      "tray.conflictTitle": "设置冲突",
      "tray.conflictOk": "我知道了",
      "tray.conflictMoodBlocked": "当前「水位填充」已设为「中空内充（躯干灌水）」，与「本体染色」互斥。请先将「水位填充」改为「背景水位」或「关闭水位」，再回来设置「本体染色」。",
      "tray.conflictBodyFillBlocked": "当前已启用「本体染色」，与「中空内充（躯干灌水）」互斥。请先将「本体染色」改为「不染色（保持原色）」，再回来选择「中空内充」。",
      "tray.conflictBanner": "当前配置同时启用了「本体染色」与「中空内充」，二者互斥（已暂停本体染色）。请先修改其中一项以解除冲突。",

      "tint.hint": "按 0–100% 强度平滑变色（强度 0% = 原色）",
      "tint.addStop": "+ 添加节点",
      "tint.threshold": "阈值 %",
      "tint.strength": "强度 %",
      "tint.metric": "染色指标",
      "tint.followPrimary": "跟随主指标",

      "tune.modeLinear": "自动线性",
      "tune.modeManualStages": "手动分档",
      "tune.modeManualStops": "手动节点",
      "tune.linearHintStages": "仅设起止点，中间共 {count} 档按比例自动线性对应",
      "tune.linearHintSpeed": "起止区间内按 Studio 预设节奏自动线性加速",
      "tune.linearHintTint": "起止双色平滑线性渐变（强度 0% = 原色）",
      "tune.manualStagesHint": "最多可配 {max} 档",
      "tune.maxStagesReached": "已达该动画最大档位数 ({max})",

      "col.thresholdPct": "触发阈值 (%)",
      "col.nodePct": "节点位置 (%)",
      "col.rangePct": "起止阈值 (%)",
      "col.color": "颜色",
      "col.strengthPct": "混合强度 (%)",
      "col.pose": "对应动作",
      "col.clip": "对应动画片段",
      "col.frame": "对应帧",
      "col.boundStage": "首尾对应档位",
      "col.effect": "对应效果",
      "col.speedPct": "速度比例 (%)",
      "col.opacityPct": "不透明度 (%)",

      "tune.prefixStart": "起点",
      "tune.prefixEnd": "终点",
      "tune.startTag": "起点：{label}",
      "tune.endTag": "终点：{label}",
      "tune.frameOption": "第 {idx} 帧",
      "tune.speedMinTarget": "起点：最慢速度（Studio 预设）",
      "tune.speedMaxTarget": "终点：最快速度（Studio 预设）",
      "tune.opacityMinTarget": "起点：起始透明度（Studio 预设）",
      "tune.opacityMaxTarget": "终点：结束透明度（Studio 预设）",
      "tune.levelFrameHint": "起止区间内自动线性切换第 1 ~ {count} 帧",
      "tune.levelStartTarget": "起点：第 1 帧",
      "tune.levelEndTarget": "终点：第 {count} 帧",
      "tune.visShowTarget": "显示此图层",

      "fill.styleBackdrop": "背景水位（纯水波）",
      "fill.styleBody": "中空内充（躯干灌水）",
      "fill.styleNone": "关闭水位",
      "fill.shortBackdrop": "背景水位",
      "fill.shortBody": "内充水位",
      "fill.shortNone": "无水位",

      "try.title": "试一试",
      "try.hint": "拖动看实时变化",
      "try.live": "真实",
      "try.idle": "空闲",
      "try.busy": "忙碌",
      "try.full": "满载",
      "try.noMetrics": "当前未绑定硬件指标",

      "preview.fpsLine": "动画节奏 {fps} fps",
      "preview.statusWithFill": "{state} · {style} {pct}%",

      "pet.previewTitle": "悬浮实时预览",
      "pet.hiddenBadge": "桌面已隐藏 · 仅预览",
      "pet.statusShown": "桌面悬浮窗已开启 · {size}px · {opacity}%",
      "pet.statusHidden": "桌面悬浮窗已隐藏（预览仍可调参试看）",
      "pet.title": "悬浮窗设置",
      "pet.enabled": "开启桌面悬浮窗",
      "pet.size": "尺寸",
      "pet.size48Short": "小 48px",
      "pet.size64Short": "中 64px",
      "pet.size96Short": "大 96px",
      "pet.opacity": "不透明度",
      "pet.showMetrics": "底部显示实时读数",
      "pet.clickThrough": "锁定位置（鼠标穿透）",
      "pet.resetPos": "回到右下角",
      "pet.syncNote": "当前角色的桌面悬浮窗自动同步「托盘」的监控规则。",
      "pet.gotoTray": "前往托盘设置 →",

      "scene.title": "场景状态绑定",
      "scene.sub": "调整各图层跟随的硬件指标与触发阈值",
      "scene.reset": "恢复场景默认",
      "scene.layerMetricNone": "状态：常显/不绑",
      "scene.layerMetricFollow": "跟随 {metric}",
      "scene.layerTune": "微调",
      "scene.staticLayer": "常驻图层",
      "scene.compositeLayer": "条件联动图层",
      "scene.stagesTitle": "分档阈值 (%)",
      "scene.appearTitle": "出现阈值 (%)",
      "scene.visGteShort": "≥ 阈值 (%)",
      "scene.visLteShort": "≤ 阈值 (%)",

      "adv.fpsMin": "最低帧率 (fps)",
      "adv.fpsMax": "最高帧率 (fps)",

      "scales.title": "硬件指标量程",
      "scales.sub": "定义非百分比指标对应 0% ~ 100% 动画强度的物理范围，所有角色通用",
      "scales.fanRpm": "风扇转速 (rpm)",
      "scales.reset": "恢复默认",
      "scales.saved": "量程已保存",
      "scales.resetToast": "已恢复默认硬件量程",

      "general.title": "通用设置",
      "general.autostart": "开机自动启动",
      "general.autostartDesc": "登录系统后自动在后台托盘运行",
      "general.paused": "暂停全部动画",
      "general.pausedDesc": "暂停托盘图标与桌面悬浮窗动画刷新",
      "general.language": "界面语言",
      "general.languageDesc": "设置窗口、托盘菜单与悬浮窗共用语言",
      "general.unavailable": "指标读不到时",
      "general.unavailableDesc": "绑定的指标在本机读不到时，对应的图像/动画如何显示（短暂读取失败会先保持上一次的值）",
      "general.unavailableHide": "不显示",
      "general.unavailableStatic": "静态显示",
      "metric.unavailableReason": "此设备读不到该指标",
      "metric.unavailableWarn": "读不到",
      "general.packsDir": "角色包目录",
      "general.openDir": "打开目录",
      "general.rescan": "重新扫描",
      "general.about": "关于",

      "dev.pinnedTitle": "固定预览模式 (PINNED)",
      "dev.pinnedSub": "锁定状态与水位格数用于静态验收",
      "dev.trayMode": "播放模式",
      "dev.modeLive": "实时三通道 (AUTO_PARALLEL)",
      "dev.modePinned": "固定预览 (PINNED)",
      "dev.pinnedState": "固定姿态",
      "dev.pinnedFill": "固定水位 (0–8)",
      "dev.simTitle": "全传感器模拟测试台",
      "dev.simEnable": "启用模拟输入",
      "dev.simSensorAvail": "传感器可用",
      "dev.diagTitle": "硬件采集诊断 (JSON)",
      "dev.diagLoading": "加载中...",
      "dev.diagWaiting": "等待首次采样",

      "metric.cpu.usage.short": "CPU 占用",
      "metric.cpu.usage.label": "CPU 占用率 (%)",
      "metric.mem.usage.short": "内存占用",
      "metric.mem.usage.label": "内存占用率 (%)",
      "metric.gpu.usage.short": "显卡 (GPU)",
      "metric.gpu.usage.label": "显卡 (GPU) 占用率 (%)",
      "metric.disk.usage.short": "磁盘活动",
      "metric.disk.usage.label": "磁盘忙碌度 (%)",
      "metric.net.speed.short": "网络速率",
      "metric.net.speed.label": "网络速率 (Mbps)",
      "metric.temp.cpu.short": "CPU 温度",
      "metric.temp.cpu.label": "CPU 温度 (°C)",
      "metric.temp.gpu.short": "显卡温度",
      "metric.temp.gpu.label": "显卡温度 (°C)",
      "metric.fan.cpu.short": "CPU 风扇",
      "metric.fan.cpu.label": "CPU 风扇 (rpm)",
      "metric.fan.sys.short": "系统风扇",
      "metric.fan.sys.label": "系统风扇 (rpm)",
      "metric.battery.level.short": "电池电量",
      "metric.battery.level.label": "电池电量 (%)",

      "state.calm": "轻松待机",
      "state.active": "忙碌运行",
      "state.intense": "满载冲刺",
      "state.hot": "温度偏高",
      "state.fan": "高速散热",

      "mood.normal": "正常色调",
      "mood.warm": "微热偏暖",
      "mood.hot": "高温变红",

      "palette.none": "不染色",
      "palette.thermal": "热力暖红",
      "palette.cool_blue": "清凉青蓝",
      "palette.neon_purple": "霓虹魅紫",
      "palette.alert_red": "警示鲜红",
      "palette.eco_green": "生态渐变",
      "palette.custom": "自定义渐变",

      "toast.applying": "正在应用...",
      "toast.saved": "已保存生效",
      "toast.autoSaved": "已自动保存",
      "toast.linearMapped": "已按 0–100% 自动线性映射",
      "toast.saveFailed": "保存失败：{err}",
      "toast.switchedPack": "已切换为：{name}",
      "toast.switchFailed": "切换失败：{err}",
      "toast.restoredDefault": "已恢复默认配置",
      "toast.restoredPackBindings": "已恢复角色默认配置",
      "toast.applyFailed": "恢复失败：{err}",
      "toast.sceneCompositeSaved": "联动规则已更新",
      "toast.sceneLayerEnabled": "图层开关已更新",
      "toast.sceneMetricSaved": "图层指标已保存",
      "toast.sceneGteSaved": "显示阈值已保存",
      "toast.sceneTintMetricSaved": "染色指标已保存",
      "toast.scenePaletteSaved": "染色设置已保存",
      "toast.sceneReset": "已恢复场景默认绑定",
      "toast.resetFailed": "操作失败：{err}",
      "toast.autostartFailed": "自启设置失败：{err}",
      "toast.autostartUpdated": "开机自启设置已更新",
      "toast.pauseUpdated": "动画状态已更新",
      "toast.packsRefreshed": "角色列表已刷新",
      "toast.bodySaved": "动作跟随已保存",
      "toast.moodSaved": "颜色跟随已保存",
      "toast.moodDisabled": "已关闭颜色跟随",
      "toast.fillStyleSaved": "水位样式已保存",
      "toast.fillMetricSaved": "水位指标已保存",
      "toast.fillColorSaved": "水位颜色已保存",
      "toast.petShown": "已开启桌面悬浮窗",
      "toast.petHidden": "已隐藏桌面悬浮窗",
      "toast.petSizeChanged": "尺寸已设为 {size}px",
      "toast.petOpacityChanged": "不透明度已设为 {opacity}%",
      "toast.petMetricsOn": "已显示底部读数",
      "toast.petMetricsOff": "已隐藏底部读数",
      "toast.petLocked": "已锁定位置（鼠标穿透）",
      "toast.petUnlocked": "已解除位置锁定",
      "toast.petReset": "悬浮窗已回到右下角",
      "toast.importing": "正在导入 {name}...",
      "toast.imported": "已导入并启用：{name}",
      "toast.importFailed": "导入失败：{err}",

      "sensor.title": "风扇传感器",
      "sensor.reprobe": "重新检测",
      "sensor.activeOk": "已连接 · {src}",
      "sensor.activeNone": "未连接",
      "sensor.tabMode": "采集方式",
      "sensor.tabExternal": "外部服务",
      "sensor.tabBuiltin": "内置 PawnIO",
      "sensor.modeLabel": "采集方式",
      "sensor.prefAsk": "自动",
      "sensor.prefExt": "外部服务（LHM / HWiNFO64）",
      "sensor.prefBuiltin": "内置 PawnIO",
      "sensor.prefDisabled": "不提供风扇信息（关闭）",
      "sensor.prefDescAsk": "启动时检测到外部服务自动使用，否则弹窗询问",
      "sensor.prefDescExt": "固定连接外部传感服务（LibreHardwareMonitor / HWiNFO64）",
      "sensor.prefDescBuiltin": "固定使用内置 PawnIO 提权助手读取风扇与 CPU 精温",
      "sensor.prefDescDisabled": "关闭风扇采集，仅监控 CPU / 内存 / GPU 等常规指标",
      "sensor.extStatusOnline": "外部服务在线 · {name}",
      "sensor.extStatusOffline": "未检测到外部服务运行",
      "sensor.extHint": "LHM 需开启 Remote Web Server，或直接运行 HWiNFO64",
      "sensor.extPort": "端口",
      "sensor.extPathPh": "可选：LibreHardwareMonitor.exe / HWiNFO64.exe",
      "sensor.browse": "浏览",
      "sensor.launchExt": "启动",
      "sensor.autoLaunchExt": "启动 PulseSprite 时自动启动外部服务（未运行时）",
      "sensor.builtinStatusRunning": "PawnIO 已安装 · 助手运行中",
      "sensor.builtinStatusReady": "PawnIO 已安装 · 助手未启动",
      "sensor.builtinStatusNoDriver": "未安装 PawnIO 驱动（首次启用需管理员授权）",
      "sensor.builtinStatusNoExe": "缺少同目录传感助手程序，请重新打包或改用外部服务",
      "sensor.installPawnio": "安装 PawnIO",
      "sensor.startHelper": "启动助手 (管理员)",
      "sensor.stopHelper": "停止助手",
      "sensor.working": "正在处理，若弹出系统授权 (UAC) 请允许...",
      "sensor.saved": "传感策略已保存",
      "sensor.probed": "已刷新传感服务状态",
      "sensor.pawnioInstalled": "PawnIO 驱动已安装",
      "sensor.helperStarted": "内置传感助手已启动",
      "sensor.helperStoppedToast": "内置传感助手已停止",
      "sensor.extLaunched": "已尝试启动外部传感程序",
      "sensor.errExtNotFound": "未找到 LibreHardwareMonitor.exe 或 HWiNFO64.exe，请先点击「选择外部程序...」指定路径，或改用内置 PawnIO。",
      "sensor.errActionFailed": "操作未完成：{err}",
      "sensor.promptRemember": "记住我的选择（可在「设置 → 风扇与高级传感器采集」随时修改）",
      "sensor.promptLater": "稍后再说",

      "sensor.promptNoServerTitle": "未检测到本地风扇传感服务",
      "sensor.promptNoServerBody": "Windows 非提权模式下无法直接读取主板风扇转速。启动时未检测到 LibreHardwareMonitor 或 HWiNFO64，请选择处理方式：",
      "sensor.promptConflictTitle": "检测到外部服务已在运行",
      "sensor.promptConflictBody": "你之前记住了启用「内置 PawnIO 助手」，但当前检测到外部传感服务（{ext}）已在运行。是否同时运行两个，还是切换回外部服务？",
      "sensor.promptDisconnectTitle": "本地传感服务已关闭或断开",
      "sensor.promptDisconnectBody": "之前正在使用的外部硬件传感服务（LibreHardwareMonitor / HWiNFO64）似乎已关闭，当前暂时无法获取风扇转速：",

      "sensor.actLaunchExtTitle": "启动外部传感服务（推荐，若已安装 LHM / HWiNFO）",
      "sensor.actLaunchExtDesc": "拉起 LibreHardwareMonitor / HWiNFO64（若尚未指定程序路径会先让你选择），不安装内核驱动。",
      "sensor.actPickExtTitle": "选择本地 LibreHardwareMonitor.exe / HWiNFO64.exe 并启动",
      "sensor.actPickExtDesc": "手动指定程序位置，后续可直接一键拉起。",
      "sensor.actBuiltinPawnioTitle": "安装 PawnIO 并以管理员权限运行内置助手",
      "sensor.actBuiltinPawnioDesc": "自动安装微软签名的 PawnIO 驱动并仅拉起后台传感助手（主界面仍保持普通权限），无需开第三方软件。",
      "sensor.actStartBuiltinTitle": "以管理员权限启动内置 PawnIO 助手（已安装驱动）",
      "sensor.actStartBuiltinDesc": "直接启动同目录 PulseSpriteSensorHelper.exe 接管风扇采集。",
      "sensor.actDisableFanTitle": "暂不启用（本地不显示风扇信息）",
      "sensor.actDisableFanDesc": "继续以纯轻量零提权模式运行，CPU / 内存 / GPU 等绑定正常工作。",
      "sensor.actUseExternalTitle": "切换为仅使用外部服务（{ext}）",
      "sensor.actUseExternalDesc": "直接复用已打开的外部服务，不启动内置 PawnIO 助手。",
      "sensor.actRunBothTitle": "两个都要运行（优先内置助手，外部兜底）",
      "sensor.actRunBothDesc": "保留外部服务的同时，也以管理员权限启动内置 PulseSpriteSensorHelper.exe。",
      "sensor.actOnlyBuiltinTitle": "只用内置 PawnIO 助手（本会话忽略外部端口）",
      "sensor.actOnlyBuiltinDesc": "以管理员权限启动内置助手读取主板传感器。"
    },
    "en-US": {
      "app.title": "PulseSprite - Settings",
      "nav.mainAria": "Main Navigation",
      "nav.surfaceAria": "Display Surface",
      "nav.sprite": "Character",
      "nav.settings": "Settings",
      "nav.dev": "Diagnostics",

      "surface.tray": "Tray",
      "surface.pet": "Floating",

      "sim.banner": "Previewing simulated metrics · Closing this window restores live telemetry",
      "sim.exit": "Restore Live Telemetry",

      "char.current": "Character",
      "char.modalTitle": "Select Character",
      "char.searchPlaceholder": "Search by name or author...",
      "char.importModal": "+ Import Pack (.zip)",
      "char.empty": "No matching character packs",
      "char.badgeScene": "Scene",
      "char.badgeZip": "Imported",
      "char.badgeBuiltin": "Built-in",
      "char.author": "Author: {author}",
      "char.inUse": "Active",
      "char.switch": "Use",

      "tray.previewTitle": "Live Tray Preview",
      "tray.settingsTitle": "Tray Rules",
      "tray.settingsSub": "Bind motion, body tint, and water fill independently (auto-saves)",
      "tray.restoreDefault": "Reset Defaults",
      "tray.restorePackDefault": "Restore Pack Defaults",
      "tray.bodyMetric": "Motion Follows",
      "tray.layersTitle": "Tray layers",
      "tray.layersNote": "Animation speed belongs to the animation (part of the pack); here you only choose which metric drives each layer.",
      "tray.noLayers": "This pack has no tray layers, so the tray shows the app icon; body tint and fill gauge do not apply.",
      "tray.layerAnimation": "Animation: {name}",
      "toast.trayLayerSaved": "Tray layer updated",
      "tray.addStage": "+ Add Stage",
      "tray.moodMetric": "Body Tint",
      "tray.moodNone": "No tint (original color)",
      "tray.fillChannel": "Water Fill",
      "tray.fillColor": "Water Color",
      "tray.conflictTitle": "Conflicting Settings",
      "tray.conflictOk": "Got it",
      "tray.conflictMoodBlocked": "\"Water Fill\" is currently set to \"Hollow Body Fill\", which conflicts with \"Body Tint\". Please change \"Water Fill\" to \"Backdrop Water\" or \"Fill Off\" first, then come back to configure \"Body Tint\".",
      "tray.conflictBodyFillBlocked": "\"Body Tint\" is currently enabled, which conflicts with \"Hollow Body Fill\". Please change \"Body Tint\" to \"No tint (original color)\" first, then come back to select \"Hollow Body Fill\".",
      "tray.conflictBanner": "Both \"Body Tint\" and \"Hollow Body Fill\" are enabled in the current config, which conflict (Body Tint is paused). Please change one of them to resolve the conflict.",

      "tint.hint": "Smooth tint across 0–100% scale (0% strength = original)",
      "tint.addStop": "+ Add Stop",
      "tint.threshold": "Stop %",
      "tint.strength": "Strength %",
      "tint.metric": "Tint Metric",
      "tint.followPrimary": "Follow Primary",

      "tune.modeLinear": "Auto Linear",
      "tune.modeManualStages": "Manual Stages",
      "tune.modeManualStops": "Manual Stops",
      "tune.linearHintStages": "Set start & end; all {count} stages map linearly in between",
      "tune.linearHintSpeed": "Accelerates linearly across Studio's preset speed range",
      "tune.linearHintTint": "Smooth 2-color linear gradient (0% strength = original)",
      "tune.manualStagesHint": "Up to {max} stages",
      "tune.maxStagesReached": "Max stages reached ({max})",

      "col.thresholdPct": "Threshold (%)",
      "col.nodePct": "Node (%)",
      "col.rangePct": "Start / End (%)",
      "col.color": "Color",
      "col.strengthPct": "Strength (%)",
      "col.pose": "Target Pose",
      "col.clip": "Animation Clip",
      "col.frame": "Target Frame",
      "col.boundStage": "Start / End Stage",
      "col.effect": "Target Effect",
      "col.speedPct": "Speed (%)",
      "col.opacityPct": "Opacity (%)",

      "tune.prefixStart": "Start",
      "tune.prefixEnd": "End",
      "tune.startTag": "Start: {label}",
      "tune.endTag": "End: {label}",
      "tune.frameOption": "Frame {idx}",
      "tune.speedMinTarget": "Start: Slowest Pace (Studio Preset)",
      "tune.speedMaxTarget": "End: Fastest Pace (Studio Preset)",
      "tune.opacityMinTarget": "Start: Min Opacity (Studio Preset)",
      "tune.opacityMaxTarget": "End: Max Opacity (Studio Preset)",
      "tune.levelFrameHint": "Linearly maps 1..{count} frames across start/end",
      "tune.levelStartTarget": "Start: Frame 1",
      "tune.levelEndTarget": "End: Frame {count}",
      "tune.visShowTarget": "Show Layer",

      "fill.styleBackdrop": "Backdrop Water (Pure fill)",
      "fill.styleBody": "Hollow Body Fill (Inside character)",
      "fill.styleNone": "Fill Off",
      "fill.shortBackdrop": "Backdrop Fill",
      "fill.shortBody": "Body Fill",
      "fill.shortNone": "No Fill",

      "try.title": "Try It Out",
      "try.hint": "Drag sliders to test",
      "try.live": "Live",
      "try.idle": "Idle",
      "try.busy": "Busy",
      "try.full": "Full",
      "try.noMetrics": "No metrics bound yet",

      "preview.fpsLine": "Pace {fps} fps",
      "preview.statusWithFill": "{state} · {style} {pct}%",

      "pet.previewTitle": "Live Floating Preview",
      "pet.hiddenBadge": "Desktop Hidden · Preview Only",
      "pet.statusShown": "Floating window ON · {size}px · {opacity}%",
      "pet.statusHidden": "Floating window hidden (preview still active)",
      "pet.title": "Floating Window",
      "pet.enabled": "Enable Floating Window",
      "pet.size": "Size",
      "pet.size48Short": "S 48px",
      "pet.size64Short": "M 64px",
      "pet.size96Short": "L 96px",
      "pet.opacity": "Opacity",
      "pet.showMetrics": "Show bottom metric readouts",
      "pet.clickThrough": "Lock position (click-through)",
      "pet.resetPos": "Reset to Bottom-Right",
      "pet.syncNote": "For this character, the floating window automatically mirrors Tray rules.",
      "pet.gotoTray": "Go to Tray Settings →",

      "scene.title": "Scene Layer Bindings",
      "scene.sub": "Bind each layer to a hardware metric and threshold",
      "scene.reset": "Reset Scene Defaults",
      "scene.layerMetricNone": "Always / Unbound",
      "scene.layerMetricFollow": "Follow {metric}",
      "scene.layerTune": "Tune",
      "scene.staticLayer": "Static Layer",
      "scene.compositeLayer": "Composite Layer",
      "scene.stagesTitle": "Stage Thresholds (%)",
      "scene.appearTitle": "Visibility Threshold (%)",
      "scene.visGteShort": "≥ (%)",
      "scene.visLteShort": "≤ (%)",

      "adv.fpsMin": "Min FPS",
      "adv.fpsMax": "Max FPS",

      "scales.title": "Hardware Metric Scales",
      "scales.sub": "Calibrate the physical 0%–100% range for non-percentage sensors across all characters",
      "scales.fanRpm": "Fan Speed (rpm)",
      "scales.reset": "Reset Defaults",
      "scales.saved": "Scales saved",
      "scales.resetToast": "Restored default metric scales",

      "general.title": "General Settings",
      "general.autostart": "Launch on Startup",
      "general.autostartDesc": "Start PulseSprite automatically in the system tray on sign-in",
      "general.paused": "Pause All Animations",
      "general.pausedDesc": "Freeze tray icon and floating window animations",
      "general.language": "Language",
      "general.languageDesc": "Shared across Settings, Tray menu, and Floating menu",
      "general.unavailable": "When a metric is unavailable",
      "general.unavailableDesc": "How effects bound to a metric this device cannot read are drawn (brief read failures hold the last value first)",
      "general.unavailableHide": "Hide",
      "general.unavailableStatic": "Show static",
      "metric.unavailableReason": "This metric cannot be read on this device",
      "metric.unavailableWarn": "Unavailable",
      "general.packsDir": "Packs Directory",
      "general.openDir": "Open Folder",
      "general.rescan": "Rescan",
      "general.about": "About",

      "dev.pinnedTitle": "Pinned Preview Mode (PINNED)",
      "dev.pinnedSub": "Lock state and fill level for static verification",
      "dev.trayMode": "Playback Mode",
      "dev.modeLive": "Live 3-Channel (AUTO_PARALLEL)",
      "dev.modePinned": "Pinned Preview (PINNED)",
      "dev.pinnedState": "Pinned State",
      "dev.pinnedFill": "Pinned Fill (0–8)",
      "dev.simTitle": "Full Sensor Simulator",
      "dev.simEnable": "Enable Simulated Input",
      "dev.simSensorAvail": "Sensor available",
      "dev.diagTitle": "Telemetry Diagnostics (JSON)",
      "dev.diagLoading": "Loading...",
      "dev.diagWaiting": "Waiting for first sample",

      "metric.cpu.usage.short": "CPU Usage",
      "metric.cpu.usage.label": "CPU Usage (%)",
      "metric.mem.usage.short": "RAM Usage",
      "metric.mem.usage.label": "RAM Usage (%)",
      "metric.gpu.usage.short": "GPU Usage",
      "metric.gpu.usage.label": "GPU Usage (%)",
      "metric.disk.usage.short": "Disk Activity",
      "metric.disk.usage.label": "Disk Activity (%)",
      "metric.net.speed.short": "Network",
      "metric.net.speed.label": "Network Speed (Mbps)",
      "metric.temp.cpu.short": "CPU Temp",
      "metric.temp.cpu.label": "CPU Temp (°C)",
      "metric.temp.gpu.short": "GPU Temp",
      "metric.temp.gpu.label": "GPU Temp (°C)",
      "metric.fan.cpu.short": "CPU Fan",
      "metric.fan.cpu.label": "CPU Fan (rpm)",
      "metric.fan.sys.short": "System Fan",
      "metric.fan.sys.label": "System Fan (rpm)",
      "metric.battery.level.short": "Battery",
      "metric.battery.level.label": "Battery Level (%)",

      "state.calm": "Idle / Calm",
      "state.active": "Busy / Active",
      "state.intense": "Full Load",
      "state.hot": "Running Hot",
      "state.fan": "High Fan",

      "mood.normal": "Normal tint",
      "mood.warm": "Warm tint",
      "mood.hot": "Hot red tint",

      "palette.none": "No tint",
      "palette.thermal": "Thermal Red",
      "palette.cool_blue": "Cool Blue",
      "palette.neon_purple": "Neon Purple",
      "palette.alert_red": "Alert Red",
      "palette.eco_green": "Eco Gradient",
      "palette.custom": "Custom Gradient",

      "toast.applying": "Applying...",
      "toast.saved": "Saved",
      "toast.autoSaved": "Auto-saved",
      "toast.linearMapped": "Applied 0–100% linear mapping",
      "toast.saveFailed": "Save failed: {err}",
      "toast.switchedPack": "Switched to: {name}",
      "toast.switchFailed": "Switch failed: {err}",
      "toast.restoredDefault": "Restored defaults",
      "toast.restoredPackBindings": "Restored character pack defaults",
      "toast.applyFailed": "Failed: {err}",
      "toast.sceneCompositeSaved": "Rule updated",
      "toast.sceneLayerEnabled": "Layer visibility updated",
      "toast.sceneMetricSaved": "Layer metric saved",
      "toast.sceneGteSaved": "Threshold saved",
      "toast.sceneTintMetricSaved": "Tint metric saved",
      "toast.scenePaletteSaved": "Tint settings saved",
      "toast.sceneReset": "Restored scene defaults",
      "toast.resetFailed": "Reset failed: {err}",
      "toast.autostartFailed": "Autostart failed: {err}",
      "toast.autostartUpdated": "Startup preference updated",
      "toast.pauseUpdated": "Playback state updated",
      "toast.packsRefreshed": "Packs refreshed",
      "toast.bodySaved": "Motion rule saved",
      "toast.moodSaved": "Tint rule saved",
      "toast.moodDisabled": "Tint disabled",
      "toast.fillStyleSaved": "Fill style saved",
      "toast.fillMetricSaved": "Fill metric saved",
      "toast.fillColorSaved": "Water color saved",
      "toast.petShown": "Floating window enabled",
      "toast.petHidden": "Floating window hidden",
      "toast.petSizeChanged": "Size set to {size}px",
      "toast.petOpacityChanged": "Opacity set to {opacity}%",
      "toast.petMetricsOn": "Bottom readouts enabled",
      "toast.petMetricsOff": "Bottom readouts hidden",
      "toast.petLocked": "Position locked (click-through ON)",
      "toast.petUnlocked": "Position unlocked",
      "toast.petReset": "Moved to bottom-right",
      "toast.importing": "Importing {name}...",
      "toast.imported": "Imported & activated: {name}",
      "toast.importFailed": "Import failed: {err}",

      "sensor.title": "Fan Sensors",
      "sensor.reprobe": "Re-detect",
      "sensor.activeOk": "Connected · {src}",
      "sensor.activeNone": "Not connected",
      "sensor.tabMode": "Mode",
      "sensor.tabExternal": "External Server",
      "sensor.tabBuiltin": "Built-in PawnIO",
      "sensor.modeLabel": "Mode",
      "sensor.prefAsk": "Auto",
      "sensor.prefExt": "External Server (LHM / HWiNFO64)",
      "sensor.prefBuiltin": "Built-in PawnIO",
      "sensor.prefDisabled": "No Fan Info (Off)",
      "sensor.prefDescAsk": "Auto-uses external server on startup; prompts if none detected",
      "sensor.prefDescExt": "Always use external server (LibreHardwareMonitor / HWiNFO64)",
      "sensor.prefDescBuiltin": "Always use built-in PawnIO helper for fans & CPU temp",
      "sensor.prefDescDisabled": "Disable fan monitoring; keep CPU, RAM, and GPU metrics only",
      "sensor.extStatusOnline": "External server online · {name}",
      "sensor.extStatusOffline": "No external server detected",
      "sensor.extHint": "Enable Remote Web Server in LHM, or run HWiNFO64",
      "sensor.extPort": "Port",
      "sensor.extPathPh": "Optional: LibreHardwareMonitor.exe / HWiNFO64.exe",
      "sensor.browse": "Browse",
      "sensor.launchExt": "Launch",
      "sensor.autoLaunchExt": "Auto-launch external server on startup (if not running)",
      "sensor.builtinStatusRunning": "PawnIO installed · Helper running",
      "sensor.builtinStatusReady": "PawnIO installed · Helper stopped",
      "sensor.builtinStatusNoDriver": "PawnIO driver not installed (requires admin UAC once)",
      "sensor.builtinStatusNoExe": "Sensor helper executable missing next to PulseSprite.exe",
      "sensor.installPawnio": "Install PawnIO",
      "sensor.startHelper": "Start Helper (Admin)",
      "sensor.stopHelper": "Stop Helper",
      "sensor.working": "Working... Please accept Windows UAC prompt if shown.",
      "sensor.saved": "Sensor strategy saved",
      "sensor.probed": "Sensor status refreshed",
      "sensor.pawnioInstalled": "PawnIO driver installed",
      "sensor.helperStarted": "Built-in sensor helper started",
      "sensor.helperStoppedToast": "Built-in sensor helper stopped",
      "sensor.extLaunched": "Launched external sensor app",
      "sensor.errExtNotFound": "Could not locate LibreHardwareMonitor.exe or HWiNFO64.exe. Please browse to select it or use Built-in PawnIO.",
      "sensor.errActionFailed": "Action failed: {err}",
      "sensor.promptRemember": "Remember my choice (changeable anytime in Settings)",
      "sensor.promptLater": "Later",

      "sensor.promptNoServerTitle": "No Local Fan Sensor Server Detected",
      "sensor.promptNoServerBody": "Unprivileged Windows apps cannot read motherboard fan speeds directly. Neither LibreHardwareMonitor nor HWiNFO64 was detected on startup. How would you like to proceed?",
      "sensor.promptConflictTitle": "External Sensor Server Already Running",
      "sensor.promptConflictBody": "Your saved preference is Built-in PawnIO, while an external server ({ext}) is currently running. Would you like to run both or switch to the external server?",
      "sensor.promptDisconnectTitle": "Local Sensor Server Disconnected",
      "sensor.promptDisconnectBody": "The external hardware sensor server (LibreHardwareMonitor / HWiNFO64) appears to have closed, so fan speeds are unavailable:",

      "sensor.actLaunchExtTitle": "Launch External Sensor Server",
      "sensor.actLaunchExtDesc": "Start LibreHardwareMonitor / HWiNFO64 (prompts to locate the .exe if unknown) without installing a kernel driver.",
      "sensor.actPickExtTitle": "Select LibreHardwareMonitor.exe / HWiNFO64.exe & Launch",
      "sensor.actPickExtDesc": "Choose the executable path so PulseSprite can launch it directly.",
      "sensor.actBuiltinPawnioTitle": "Install PawnIO & Run Built-in Helper as Admin",
      "sensor.actBuiltinPawnioDesc": "Installs signed PawnIO driver and starts only the co-located background helper elevated (main app stays unprivileged).",
      "sensor.actStartBuiltinTitle": "Start Built-in PawnIO Helper as Admin (Driver Installed)",
      "sensor.actStartBuiltinDesc": "Launch co-located PulseSpriteSensorHelper.exe to read motherboard fans & CPU temps.",
      "sensor.actDisableFanTitle": "Skip (Do Not Show Fan Metrics)",
      "sensor.actDisableFanDesc": "Stay lightweight and unprivileged; CPU, RAM, and GPU bindings work normally.",
      "sensor.actUseExternalTitle": "Switch to External Server ({ext})",
      "sensor.actUseExternalDesc": "Use the running external sensor server and leave the built-in helper stopped.",
      "sensor.actRunBothTitle": "Run Both (Prefer Built-in Helper)",
      "sensor.actRunBothDesc": "Keep external server running and also launch PulseSpriteSensorHelper.exe as admin.",
      "sensor.actOnlyBuiltinTitle": "Use Built-in PawnIO Only",
      "sensor.actOnlyBuiltinDesc": "Launch the elevated built-in helper and prioritize it for motherboard sensors."
    }
  };

  function getLang() {
    return currentLang;
  }

  function setLang(lang) {
    currentLang = normalizeLang(lang);
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, currentLang);
    } catch (_) { }
    if (typeof document !== "undefined" && document.documentElement) {
      document.documentElement.lang = currentLang;
    }
    return currentLang;
  }

  function t(key, vars) {
    const dict = MESSAGES[currentLang] || MESSAGES["zh-CN"];
    let str = dict[key] !== undefined ? dict[key] : MESSAGES["zh-CN"][key];
    if (str === undefined) return key;
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        str = str.split("{" + k + "}").join(String(v));
      }
    }
    return str;
  }

  function applyDomTranslations(root) {
    const scope = root || document;
    if (scope === document && document.documentElement) {
      document.documentElement.lang = currentLang;
      document.title = t("app.title");
    }
    scope.querySelectorAll("[data-i18n]").forEach((node) => {
      const key = node.getAttribute("data-i18n");
      if (key) node.textContent = t(key);
    });
    scope.querySelectorAll("[data-i18n-aria]").forEach((node) => {
      const key = node.getAttribute("data-i18n-aria");
      if (key) node.setAttribute("aria-label", t(key));
    });
    scope.querySelectorAll("[data-i18n-placeholder]").forEach((node) => {
      const key = node.getAttribute("data-i18n-placeholder");
      if (key) node.setAttribute("placeholder", t(key));
    });
    scope.querySelectorAll("[data-i18n-title]").forEach((node) => {
      const key = node.getAttribute("data-i18n-title");
      if (key) node.setAttribute("title", t(key));
    });
  }

  function metricShortLabel(key) {
    const k = "metric." + key + ".short";
    const val = t(k);
    return val === k ? key : val;
  }

  function metricLabel(key) {
    const k = "metric." + key + ".label";
    const val = t(k);
    return val === k ? key : val;
  }

  function stateLabel(state) {
    const k = "state." + state;
    const val = t(k);
    return val === k ? state : val;
  }

  function moodLabel(mood) {
    const k = "mood." + mood;
    const val = t(k);
    return val === k ? "" : val;
  }

  function tintPaletteLabel(id) {
    const k = "palette." + id;
    const val = t(k);
    return val === k ? id : val;
  }

  function fillStyleLabel(style) {
    if (style === "body") return t("fill.shortBody");
    if (style === "none") return t("fill.shortNone");
    return t("fill.shortBackdrop");
  }

  function localizeStatusDesc(raw) {
    if (!raw || currentLang === "zh-CN") return raw || "";
    return String(raw)
      .replace(/初始化/g, "Initializing")
      .replace(/固定预览/g, "Pinned")
      .replace(/固定状态/g, "Pinned")
      .replace(/水位 /g, "Fill ")
      .replace(/无填充/g, "No fill")
      .replace(/Bench固定/g, "Bench fixed");
  }

  window.PulseSpriteI18n = {
    MESSAGES,
    normalizeLang,
    getLang,
    setLang,
    t,
    applyDomTranslations,
    metricShortLabel,
    metricLabel,
    stateLabel,
    moodLabel,
    fillStyleLabel,
    tintPaletteLabel,
    localizeStatusDesc
  };
})();
