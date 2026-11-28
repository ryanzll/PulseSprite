(function () {
  const LANG_STORAGE_KEY = "pacespirit_app_lang_v1";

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
      "app.title": "PaceSpirit - 设置",
      "nav.mainAria": "主导航",
      "nav.surfaceAria": "显示载体",
      "nav.spirit": "角色",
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
      "toast.importFailed": "导入失败：{err}"
    },
    "en-US": {
      "app.title": "PaceSpirit - Settings",
      "nav.mainAria": "Main Navigation",
      "nav.surfaceAria": "Display Surface",
      "nav.spirit": "Character",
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
      "general.autostartDesc": "Start PaceSpirit automatically in the system tray on sign-in",
      "general.paused": "Pause All Animations",
      "general.pausedDesc": "Freeze tray icon and floating window animations",
      "general.language": "Language",
      "general.languageDesc": "Shared across Settings, Tray menu, and Floating menu",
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
      "toast.importFailed": "Import failed: {err}"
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
      .replace(/降级->/g, "fallback->")
      .replace(/Bench固定/g, "Bench fixed");
  }

  window.PaceSpiritI18n = {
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
