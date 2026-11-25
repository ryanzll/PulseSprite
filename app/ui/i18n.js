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
      "app.title": "PaceSpirit 芯灵 - 设置",
      "app.brand": "PaceSpirit 芯灵",
      "hdr.loading": "正在读取硬件与角色状态...",
      "hdr.subline": "当前皮肤：{pack} · 方案：{profile}",
      "hdr.modeAria": "界面模式",
      "hdr.langAria": "界面语言",
      "hdr.modeSimple": "简洁模式",
      "hdr.modeAdvanced": "高级模式",
      "hdr.autostart": "开机自启",
      "hdr.pause": "暂停动画",
      "hdr.resume": "恢复动画",

      "sim.banner": "当前正在使用模拟硬件数据，托盘暂不反映真实电脑负载。",
      "sim.exit": "恢复真实硬件监控",

      "preview.kicker": "托盘实时效果",
      "preview.toLight": "切换浅色",
      "preview.toDark": "切换深色",
      "preview.zoom4x": "4× 放大",
      "preview.fpsLine": "动画节奏 {fps} fps{mood}",
      "preview.advFpsLine": "当前节奏 {fps} fps · {desc}",
      "preview.statusWithProp": "{state} · 手持{prop}",

      "metrics.kicker": "电脑实时状态",
      "metrics.sampling": "正在首次采样...",
      "metrics.hiddenSensors": "已隐藏 {count} 项本机未接入传感器",

      "pet.title": "桌面悬浮小灵",
      "pet.desc": "角落常驻更清晰，可同时看多组硬件状态；左键拖拽摆位置，双击/右键快捷设置",
      "pet.enabled": "开启桌面悬浮小灵",
      "pet.size": "小灵尺寸",
      "pet.size48": "小 (48px)",
      "pet.size64": "中 (64px · 推荐)",
      "pet.size96": "大 (96px)",
      "pet.showMetrics": "底部同时显示多项读数",
      "pet.clickThrough": "锁定位置（鼠标穿透）",
      "pet.resetPos": "回到右下角",

      "simple.displayTitle": "你想怎么看电脑状态？",
      "simple.displaySub": "点选预设或修改下方选项后自动保存生效，无需重启",
      "simple.bodyMetric": "小灵动作跟随",
      "simple.moodMetric": "颜色变化跟随",
      "simple.moodNone": "不染色（原色）",
      "simple.moodTempCpu": "CPU 温度（越热越红）",
      "simple.moodTempGpu": "显卡温度（越热越红）",
      "simple.moodCpuUsage": "CPU 占用（越忙越红）",
      "simple.moodMemUsage": "内存占用（越满越红）",
      "simple.prop": "手里拿着的小道具",
      "simple.propMemBar": "内存条（看内存高低）",
      "simple.propWindmill": "旋转风车（看风扇或 CPU 转速）",
      "simple.propThermometer": "温度计（看温度高低）",
      "simple.propBolt": "高压闪电（看网络或显卡活跃）",
      "simple.propDisk": "磁盘灯（看硬盘读写）",
      "simple.propBattery": "电池格（看电量/内存）",
      "simple.propNone": "不拿道具（只看小灵动作）",
      "simple.hotAlert": "温度偏高时变红提醒",

      "scene.title": "当前场景状态绑定",
      "scene.sub": "只调各图层/颜色跟随哪种硬件状态（如需改动画帧或摆位，请在 Web 版 PaceSpirit Studio 编辑导出）",
      "scene.reset": "恢复场景默认绑定",
      "scene.compPrefix": "综合状态：",
      "scene.compTriggered": "（触发中）",
      "scene.layerMetricTitle": "动作/显隐绑定状态",
      "scene.layerMetricNone": "状态：恒定/不绑",
      "scene.layerMetricFollow": "跟随 {metric}",
      "scene.layerGtePlaceholder": "常显",
      "scene.layerGteTitle": "仅当指标 >= 此阈值时显示（留空=常显）",
      "scene.layerTintTitle": "颜色绑定指标",
      "scene.layerTintFollowPrimary": "颜色：跟随主指标",
      "scene.layerTintFollow": "变色←{metric}",
      "scene.layerPaletteTitle": "变色色带",

      "skins.title": "角色皮肤",
      "skins.subHtml": "支持导入 Studio 导出的 <code>.zip</code> 皮肤包，立即切换生效",
      "skins.importZip": "+ 导入皮肤包 (.zip)",
      "skins.openDir": "打开皮肤目录",
      "skins.refresh": "刷新",
      "skins.applyPackBindings": "导入皮肤时，同时采用该皮肤作者的默认显示方案",
      "skins.restorePackBindings": "恢复当前皮肤默认方案",
      "skins.badgeZip": "导入皮肤 (.zip)",
      "skins.badgeBuiltin": "内置皮肤",
      "skins.author": "作者：{author}",
      "skins.inUse": "使用中",
      "skins.switch": "切换",

      "adv.backHint": "如需切换或导入皮肤包，可切回顶部“简洁模式”",
      "adv.sec1Title": "1. 精细监控规则（播放模式 / 动作 / 色调 / 道具）",
      "adv.sec1Tag": "自由搭配任意指标与无传感器替补项",
      "adv.trayMode": "托盘播放模式",
      "adv.modeAutoParallel": "并行显示（角色动作 + 手持道具）",
      "adv.modeAutoRotate": "慢速轮播（定时轮流看多组指标）",
      "adv.modePriorityOnly": "仅角色动作（不显示道具）",
      "adv.modePinned": "固定姿态预览（仅调试用）",
      "adv.rotInterval": "轮播切换间隔",
      "adv.rotSec": "每 {sec} 秒切换",
      "adv.pinnedState": "固定预览姿态",
      "adv.pinnedProp": "固定预览道具",
      "adv.stateCalmOpt": "平静 (calm)",
      "adv.stateActiveOpt": "忙碌 (active)",
      "adv.stateIntenseOpt": "满载 (intense)",
      "adv.stateHotOpt": "高温 (hot)",
      "adv.stateFanOpt": "散热 (fan)",
      "adv.bodyPanel": "角色动作规则",
      "adv.moodPanel": "冷暖色调规则",
      "adv.propPanel": "手持道具规则",
      "adv.primaryMetric": "主绑定指标",
      "adv.fallbackMetric": "无传感器替补指标",
      "adv.noFallback": "（不使用替补）",
      "adv.lvlBusy": "忙碌阈值 ≥",
      "adv.lvlIntense": "满载阈值 ≥",
      "adv.fpsMin": "最低帧率 (fps)",
      "adv.fpsMax": "最高帧率 (fps)",
      "adv.moodEnable": "启用冷暖着色",
      "adv.lvlWarm": "温热阈值 ≥",
      "adv.lvlHot": "高温阈值 ≥",
      "adv.propEnable": "启用并行道具",
      "adv.propSelect": "显示道具",
      "adv.propDriver": "驱动方式",
      "adv.driverLevel": "按档位 / 液位显示",
      "adv.driverRate": "按转速 / 频次播放",
      "adv.driverNone": "静态显示",

      "adv.sec2Title": "2. 异常提醒规则（超阈值抢占与防抖）",
      "adv.sec2Tag": "连续达标才触发，避免瞬时抖动闪烁",
      "adv.sec2Hint": "优先级数字越小越优先显示",
      "adv.addAlert": "+ 添加告警规则",
      "adv.alertEnableTitle": "启用此规则",
      "adv.alertIdTitle": "规则标识",
      "adv.alertWhen": "当",
      "adv.alertPriority": "优先级",
      "adv.delete": "删除",
      "adv.deleteShort": "删",
      "adv.alertThen": "切换姿态",
      "adv.alertPlusProp": "+ 道具",
      "adv.alertConsec": "连续",
      "adv.alertEnterSuffix": "次触发 /",
      "adv.alertExitSuffix": "次恢复",

      "adv.sec3Title": "3. 多指标轮播槽位（仅慢速轮播模式生效）",
      "adv.sec3Tag": "自定义每格轮流展示的主指标与道具",
      "adv.sec3Hint": "建议保留 2–4 个槽位以便慢速轮播",
      "adv.addRotSlot": "+ 添加轮播槽位",
      "adv.slotPrefix": "槽位 {n}",
      "adv.slotBody": "动作:",
      "adv.slotPropMetric": "道具指标:",
      "adv.slotFallback": "替补:",
      "adv.saveBindings": "应用并保存高级配置",

      "adv.sec4Title": "4. 开发者调试工具（硬件模拟测试台 & 采集诊断）",
      "adv.sec4Tag": "离线调试滑块、滞回计数与传感器原始信息",
      "adv.simEnable": "启用模拟硬件输入（开启后可用下方滑块模拟高负载/断传感器）",
      "adv.simSensorAvail": "模拟传感器可用",
      "adv.packsDirLabel": "用户皮肤包目录：",
      "adv.diagLoading": "加载中...",
      "adv.diagWaiting": "等待首次采样",
      "adv.badgeActive": " 触发中",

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
      "metric.fan.rpm.short": "风扇转速",
      "metric.fan.rpm.label": "风扇转速 (rpm)",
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

      "prop.builtin:none": "不拿道具",
      "prop.builtin:mem_bar": "内存条",
      "prop.builtin:windmill": "旋转风车",
      "prop.builtin:thermometer": "温度计",
      "prop.builtin:battery": "电池格",
      "prop.builtin:bolt": "高压闪电",
      "prop.builtin:disk": "磁盘读写灯",
      "prop.builtin:alert": "三角告警标",
      "prop.packPrefix": "皮肤内置道具：{id}",

      "preset.daily_balanced.name": "日常综合",
      "preset.gaming_ai.name": "游戏与 AI",
      "preset.quiet_office.name": "静音办公",
      "preset.custom.name": "自定义配置",
      "preset.daily_balanced.desc": "最省心：小灵跟着 CPU 动，手里拿内存条，发烫会变红",
      "preset.gaming_ai.desc": "玩游戏 / 跑模型：重点盯住显卡 (GPU) 与内存，高热立即提醒",
      "preset.quiet_office.desc": "柔和低打扰：每 5 秒慢速轮流看 CPU、电池/内存、磁盘与网络",

      "palette.none": "不染色",
      "palette.thermal": "热力暖红",
      "palette.cool_blue": "清凉青蓝",
      "palette.neon_purple": "霓虹魅紫",
      "palette.alert_red": "警示鲜红",
      "palette.eco_green": "生态渐变",
      "palette.custom": "自定义渐变",

      "toast.applying": "正在应用...",
      "toast.saved": "已保存生效",
      "toast.autoSaved": "已自动保存生效",
      "toast.saveFailed": "保存失败：{err}",
      "toast.switchedPack": "已切换为：{name}",
      "toast.switchFailed": "切换失败：{err}",
      "toast.switchedPreset": "已切换到预设：{name}",
      "toast.sceneCompositeSaved": "综合状态规则已更新",
      "toast.sceneLayerEnabled": "图层显示已更新",
      "toast.sceneMetricSaved": "图层绑定指标已保存",
      "toast.sceneGteSaved": "显示阈值已保存",
      "toast.sceneTintMetricSaved": "染色绑定已保存",
      "toast.scenePaletteSaved": "颜色风格已保存",
      "toast.sceneReset": "已恢复场景默认绑定",
      "toast.resetFailed": "恢复失败：{err}",
      "toast.autostartFailed": "自启设置失败：{err}",
      "toast.bodySaved": "动作规则已自动保存",
      "toast.moodSaved": "颜色跟随已自动保存",
      "toast.moodDisabled": "已关闭温度染色",
      "toast.propSaved": "手持道具已自动保存",
      "toast.hotAlertOn": "已开启高温变红提醒",
      "toast.hotAlertOff": "已关闭高温变红提醒",
      "toast.petShown": "已显示桌面悬浮小灵",
      "toast.petHidden": "已隐藏悬浮小灵",
      "toast.petSizeChanged": "已调整小灵尺寸为 {size}px",
      "toast.petMetricsOn": "已开启底部多指标读数",
      "toast.petMetricsOff": "已隐藏底部读数",
      "toast.petLocked": "已锁定并开启鼠标穿透",
      "toast.petUnlocked": "已解除穿透（可拖拽位置）",
      "toast.petReset": "小灵已回到屏幕右下角",
      "toast.importing": "正在导入 {name}...",
      "toast.imported": "已导入并启用：{name}",
      "toast.importFailed": "导入失败：{err}",
      "toast.restoredPackBindings": "已恢复当前皮肤默认显示方案",
      "toast.applyFailed": "应用失败：{err}",
      "toast.packsRefreshed": "皮肤列表已刷新",
      "toast.advSaved": "高级配置已保存并热生效"
    },
    "en-US": {
      "app.title": "PaceSpirit - Settings",
      "app.brand": "PaceSpirit",
      "hdr.loading": "Reading hardware and spirit status...",
      "hdr.subline": "Skin: {pack} · Profile: {profile}",
      "hdr.modeAria": "Interface Mode",
      "hdr.langAria": "Language",
      "hdr.modeSimple": "Simple",
      "hdr.modeAdvanced": "Advanced",
      "hdr.autostart": "Launch on Startup",
      "hdr.pause": "Pause Animation",
      "hdr.resume": "Resume Animation",

      "sim.banner": "Simulated hardware data is active. Tray icon does not reflect live PC load.",
      "sim.exit": "Restore Live Telemetry",

      "preview.kicker": "Live Tray Preview",
      "preview.toLight": "Light Stage",
      "preview.toDark": "Dark Stage",
      "preview.zoom4x": "4× Zoom",
      "preview.fpsLine": "Animation {fps} fps{mood}",
      "preview.advFpsLine": "Current pace {fps} fps · {desc}",
      "preview.statusWithProp": "{state} · Holding {prop}",

      "metrics.kicker": "Live PC Telemetry",
      "metrics.sampling": "Sampling initial telemetry...",
      "metrics.hiddenSensors": "{count} unavailable sensor(s) hidden",

      "pet.title": "Desktop Floating Pet",
      "pet.desc": "Always-on-top corner companion showing multiple metrics; drag to move, double-click/right-click for quick settings",
      "pet.enabled": "Enable Floating Pet",
      "pet.size": "Pet Size",
      "pet.size48": "Small (48px)",
      "pet.size64": "Medium (64px · Recommended)",
      "pet.size96": "Large (96px)",
      "pet.showMetrics": "Show bottom metric readouts",
      "pet.clickThrough": "Lock position (click-through)",
      "pet.resetPos": "Reset to Bottom-Right",

      "simple.displayTitle": "How should PaceSpirit show system status?",
      "simple.displaySub": "Changes auto-save immediately without restart",
      "simple.bodyMetric": "Body Motion Follows",
      "simple.moodMetric": "Color Tint Follows",
      "simple.moodNone": "No tint (original)",
      "simple.moodTempCpu": "CPU Temp (warmer → red)",
      "simple.moodTempGpu": "GPU Temp (warmer → red)",
      "simple.moodCpuUsage": "CPU Usage (busier → red)",
      "simple.moodMemUsage": "RAM Usage (higher → red)",
      "simple.prop": "Held Prop",
      "simple.propMemBar": "RAM Stick (memory usage)",
      "simple.propWindmill": "Pinwheel (fan RPM / CPU)",
      "simple.propThermometer": "Thermometer (temperature)",
      "simple.propBolt": "Lightning Bolt (network / GPU)",
      "simple.propDisk": "Disk LED (drive activity)",
      "simple.propBattery": "Battery Gauge (battery / RAM)",
      "simple.propNone": "No prop (motion only)",
      "simple.hotAlert": "Highlight red when running hot",

      "scene.title": "Active Scene Bindings",
      "scene.sub": "Bind each layer's visibility/tint to hardware metrics (to edit frames or layout, use PaceSpirit Studio on the web)",
      "scene.reset": "Reset Scene Defaults",
      "scene.compPrefix": "Composite: ",
      "scene.compTriggered": " (Active)",
      "scene.layerMetricTitle": "Motion / Visibility Metric",
      "scene.layerMetricNone": "State: Always / Unbound",
      "scene.layerMetricFollow": "Follow {metric}",
      "scene.layerGtePlaceholder": "Always",
      "scene.layerGteTitle": "Show only when metric >= threshold (blank = always)",
      "scene.layerTintTitle": "Tint Metric",
      "scene.layerTintFollowPrimary": "Tint: Follow Primary",
      "scene.layerTintFollow": "Tint ← {metric}",
      "scene.layerPaletteTitle": "Tint Palette",

      "skins.title": "Character Skins",
      "skins.subHtml": "Import <code>.zip</code> packs exported from PaceSpirit Studio to switch immediately",
      "skins.importZip": "+ Import Pack (.zip)",
      "skins.openDir": "Open Packs Folder",
      "skins.refresh": "Refresh",
      "skins.applyPackBindings": "Apply the pack author's default display profile when importing",
      "skins.restorePackBindings": "Restore Active Pack Defaults",
      "skins.badgeZip": "Imported (.zip)",
      "skins.badgeBuiltin": "Built-in",
      "skins.author": "Author: {author}",
      "skins.inUse": "Active",
      "skins.switch": "Use",

      "adv.backHint": "Switch back to \"Simple\" at the top to change or import skin packs",
      "adv.sec1Title": "1. Fine-Grained Rules (Mode / Body / Tint / Prop)",
      "adv.sec1Tag": "Combine any metrics with sensor-unavailable fallbacks",
      "adv.trayMode": "Tray Playback Mode",
      "adv.modeAutoParallel": "Parallel (Body motion + Held prop)",
      "adv.modeAutoRotate": "Slow Rotate (Cycle multiple metrics)",
      "adv.modePriorityOnly": "Body Motion Only (No prop)",
      "adv.modePinned": "Pinned State (Debug preview)",
      "adv.rotInterval": "Rotation Interval",
      "adv.rotSec": "Every {sec}s",
      "adv.pinnedState": "Pinned State",
      "adv.pinnedProp": "Pinned Prop",
      "adv.stateCalmOpt": "Calm (calm)",
      "adv.stateActiveOpt": "Active (active)",
      "adv.stateIntenseOpt": "Intense (intense)",
      "adv.stateHotOpt": "Hot (hot)",
      "adv.stateFanOpt": "Cooling (fan)",
      "adv.bodyPanel": "Body Motion Rule",
      "adv.moodPanel": "Mood Tint Rule",
      "adv.propPanel": "Held Prop Rule",
      "adv.primaryMetric": "Primary Metric",
      "adv.fallbackMetric": "Fallback Metric",
      "adv.noFallback": "(No fallback)",
      "adv.lvlBusy": "Active ≥",
      "adv.lvlIntense": "Intense ≥",
      "adv.fpsMin": "Min FPS",
      "adv.fpsMax": "Max FPS",
      "adv.moodEnable": "Enable thermal mood tint",
      "adv.lvlWarm": "Warm ≥",
      "adv.lvlHot": "Hot ≥",
      "adv.propEnable": "Enable parallel prop",
      "adv.propSelect": "Prop",
      "adv.propDriver": "Driver Mode",
      "adv.driverLevel": "By level / fill",
      "adv.driverRate": "By speed / rate",
      "adv.driverNone": "Static",

      "adv.sec2Title": "2. Alert Preemption Rules (Threshold & Hysteresis)",
      "adv.sec2Tag": "Requires consecutive samples to avoid flicker",
      "adv.sec2Hint": "Smaller priority number takes precedence",
      "adv.addAlert": "+ Add Alert Rule",
      "adv.alertEnableTitle": "Enable this rule",
      "adv.alertIdTitle": "Rule ID",
      "adv.alertWhen": "When",
      "adv.alertPriority": "Priority",
      "adv.delete": "Delete",
      "adv.deleteShort": "Del",
      "adv.alertThen": "Set state",
      "adv.alertPlusProp": "+ Prop",
      "adv.alertConsec": "Enter",
      "adv.alertEnterSuffix": "hits / Exit",
      "adv.alertExitSuffix": "hits",

      "adv.sec3Title": "3. Rotation Slots (Slow Rotate Mode Only)",
      "adv.sec3Tag": "Customize metric & prop for each rotation slot",
      "adv.sec3Hint": "Recommended 2–4 slots for smooth rotation",
      "adv.addRotSlot": "+ Add Rotation Slot",
      "adv.slotPrefix": "Slot {n}",
      "adv.slotBody": "Motion:",
      "adv.slotPropMetric": "Prop Metric:",
      "adv.slotFallback": "Fallback:",
      "adv.saveBindings": "Apply & Save Advanced Config",

      "adv.sec4Title": "4. Developer Debug Tools (Simulator & Diagnostics)",
      "adv.sec4Tag": "Offline sliders, hysteresis counters & raw sensor info",
      "adv.simEnable": "Enable simulated hardware input (test high load or missing sensors)",
      "adv.simSensorAvail": "Sensor available",
      "adv.packsDirLabel": "User packs folder: ",
      "adv.diagLoading": "Loading...",
      "adv.diagWaiting": "Waiting for first sample",
      "adv.badgeActive": " ACTIVE",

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
      "metric.fan.rpm.short": "Fan Speed",
      "metric.fan.rpm.label": "Fan Speed (rpm)",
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

      "prop.builtin:none": "No prop",
      "prop.builtin:mem_bar": "RAM Stick",
      "prop.builtin:windmill": "Pinwheel",
      "prop.builtin:thermometer": "Thermometer",
      "prop.builtin:battery": "Battery",
      "prop.builtin:bolt": "Lightning Bolt",
      "prop.builtin:disk": "Disk LED",
      "prop.builtin:alert": "Alert Triangle",
      "prop.packPrefix": "Pack prop: {id}",

      "preset.daily_balanced.name": "Daily Balanced",
      "preset.gaming_ai.name": "Gaming & AI",
      "preset.quiet_office.name": "Quiet Office",
      "preset.custom.name": "Custom Profile",
      "preset.daily_balanced.desc": "Effortless: motion tracks CPU, holds RAM stick, glows red when hot",
      "preset.gaming_ai.desc": "Gaming / AI: tracks GPU & RAM closely with instant thermal alerts",
      "preset.quiet_office.desc": "Low-distraction: cycles CPU, Battery/RAM, Disk & Network every 5s",

      "palette.none": "No tint",
      "palette.thermal": "Thermal Red",
      "palette.cool_blue": "Cool Blue",
      "palette.neon_purple": "Neon Purple",
      "palette.alert_red": "Alert Red",
      "palette.eco_green": "Eco Gradient",
      "palette.custom": "Custom Gradient",

      "toast.applying": "Applying...",
      "toast.saved": "Saved & applied",
      "toast.autoSaved": "Auto-saved & applied",
      "toast.saveFailed": "Save failed: {err}",
      "toast.switchedPack": "Switched to: {name}",
      "toast.switchFailed": "Switch failed: {err}",
      "toast.switchedPreset": "Switched preset: {name}",
      "toast.sceneCompositeSaved": "Composite rule updated",
      "toast.sceneLayerEnabled": "Layer visibility updated",
      "toast.sceneMetricSaved": "Layer metric saved",
      "toast.sceneGteSaved": "Visibility threshold saved",
      "toast.sceneTintMetricSaved": "Tint metric saved",
      "toast.scenePaletteSaved": "Tint palette saved",
      "toast.sceneReset": "Restored scene default bindings",
      "toast.resetFailed": "Reset failed: {err}",
      "toast.autostartFailed": "Autostart update failed: {err}",
      "toast.bodySaved": "Motion rule saved",
      "toast.moodSaved": "Color tint rule saved",
      "toast.moodDisabled": "Color tint disabled",
      "toast.propSaved": "Held prop saved",
      "toast.hotAlertOn": "Thermal red alert enabled",
      "toast.hotAlertOff": "Thermal red alert disabled",
      "toast.petShown": "Floating pet shown",
      "toast.petHidden": "Floating pet hidden",
      "toast.petSizeChanged": "Pet size set to {size}px",
      "toast.petMetricsOn": "Bottom metric readouts enabled",
      "toast.petMetricsOff": "Bottom metric readouts hidden",
      "toast.petLocked": "Position locked (click-through ON)",
      "toast.petUnlocked": "Position unlocked (draggable)",
      "toast.petReset": "Floating pet moved to bottom-right",
      "toast.importing": "Importing {name}...",
      "toast.imported": "Imported & activated: {name}",
      "toast.importFailed": "Import failed: {err}",
      "toast.restoredPackBindings": "Restored active pack default bindings",
      "toast.applyFailed": "Apply failed: {err}",
      "toast.packsRefreshed": "Packs list refreshed",
      "toast.advSaved": "Advanced profile saved & applied"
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
    scope.querySelectorAll("[data-i18n-html]").forEach((node) => {
      const key = node.getAttribute("data-i18n-html");
      if (key) node.innerHTML = t(key);
    });
    scope.querySelectorAll("[data-i18n-aria]").forEach((node) => {
      const key = node.getAttribute("data-i18n-aria");
      if (key) node.setAttribute("aria-label", t(key));
    });
    scope.querySelectorAll("[data-i18n-title]").forEach((node) => {
      const key = node.getAttribute("data-i18n-title");
      if (key) node.setAttribute("title", t(key));
    });
    scope.querySelectorAll("[data-i18n-placeholder]").forEach((node) => {
      const key = node.getAttribute("data-i18n-placeholder");
      if (key) node.setAttribute("placeholder", t(key));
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

  function propLabel(propId, fallback) {
    if (!propId || propId === "none") return t("prop.builtin:none");
    const direct = "prop." + propId;
    if ((MESSAGES[currentLang] && MESSAGES[currentLang][direct]) || MESSAGES["zh-CN"][direct]) {
      return t(direct);
    }
    const prefixed = "prop.builtin:" + propId;
    if ((MESSAGES[currentLang] && MESSAGES[currentLang][prefixed]) || MESSAGES["zh-CN"][prefixed]) {
      return t(prefixed);
    }
    return fallback || propId;
  }

  function presetName(id, fallback) {
    const k = "preset." + id + ".name";
    if ((MESSAGES[currentLang] && MESSAGES[currentLang][k]) || MESSAGES["zh-CN"][k]) {
      return t(k);
    }
    return fallback || id;
  }

  function presetDesc(id, fallback) {
    const k = "preset." + id + ".desc";
    if ((MESSAGES[currentLang] && MESSAGES[currentLang][k]) || MESSAGES["zh-CN"][k]) {
      return t(k);
    }
    return fallback || "";
  }

  function tintPaletteLabel(id) {
    const k = "palette." + id;
    const val = t(k);
    return val === k ? id : val;
  }

  function localizeStatusDesc(raw) {
    if (!raw || currentLang === "zh-CN") return raw || "";
    return String(raw)
      .replace(/初始化/g, "Initializing")
      .replace(/告警抢占/g, "Alert")
      .replace(/固定状态/g, "Pinned")
      .replace(/仅主指标/g, "Primary only")
      .replace(/并行/g, "Parallel")
      .replace(/轮播/g, "Rotate")
      .replace(/降级->/g, "fallback->")
      .replace(/Bench固定/g, "Bench fixed")
      .replace(/CPU \+ 电池\/内存/g, "CPU + Battery/RAM")
      .replace(/CPU \+ 内存/g, "CPU + RAM")
      .replace(/GPU \+ 温度/g, "GPU + Temp")
      .replace(/磁盘 \+ 网络/g, "Disk + Net")
      .replace(/内存 \+ 磁盘/g, "RAM + Disk")
      .replace(/网络/g, "Network");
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
    propLabel,
    presetName,
    presetDesc,
    tintPaletteLabel,
    localizeStatusDesc
  };
})();
