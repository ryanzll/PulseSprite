import type { MoodTintLevel, TrayStateName } from "./core/types.ts";

export type StudioLang = "zh-CN" | "en-US";

const LANG_STORAGE_KEY = "pulsesprite_studio_lang_v1";

export function normalizeLang(raw?: string | null): StudioLang {
  if (typeof raw === "string" && raw.trim().toLowerCase().startsWith("en")) {
    return "en-US";
  }
  return "zh-CN";
}

function detectInitialLang(): StudioLang {
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (saved) return normalizeLang(saved);
    }
  } catch {
    // ignore storage access issues
  }
  if (typeof navigator !== "undefined" && navigator.language) {
    return normalizeLang(navigator.language);
  }
  return "zh-CN";
}

let currentLang: StudioLang = detectInitialLang();

export const MESSAGES: Record<StudioLang, Record<string, string>> = {
  "zh-CN": {
    "app.title": "PulseSprite Studio · PulseSprite角色创作台",
    "hdr.brandSub": "PulseSprite场景创作台",
    "hdr.wsAria": "创作模式",
    "hdr.langAria": "界面语言",
    "hdr.wsScene": "场景创作",
    "hdr.wsTray": "托盘图标 (高级)",
    "hdr.openConfig": "打开配置",
    "hdr.saveConfig": "保存配置",
    "hdr.newTpl": "新建 / 模板",
    "hdr.exportScene": "导出场景包",
    "hdr.resetDefault": "重置默认",
    "hdr.exportDir": "导出文件夹",
    "hdr.exportZip": "导出 .zip",
    "hdr.blankCanvasBadge": "{w}×{h} · 空白画布",
    "hdr.sceneLayersBadge": "{w}×{h} · {count} 图层",
    "hdr.trayFramesBadge": "{count} 帧 × 3 尺寸",

    "sc.stageAria": "透明舞台预览",
    "sc.width": "宽",
    "sc.height": "高",
    "sc.zoom": "缩放",
    "sc.zoomAuto": "自动",
    "sc.grid": "网格",
    "sc.bgToggle": "深/浅底",
    "sc.play": "播放",
    "sc.pause": "暂停",
    "sc.emptyTitle": "空白透明画布已就绪",
    "sc.emptySub": "一键新建空白图层后在右侧上传图片/动图或配置分档动画，也可直接导入内置素材或模板",
    "sc.emptyAdd": "+ 新建图层",
    "sc.emptyBuiltin": "内置素材",
    "sc.emptyTpl": "使用模板",
    "sc.emptyOpenZip": "打开已有配置 (.zip)",
    "sc.simNap": "安静",
    "sc.simSweat": "高载",
    "sc.simBurn": "满载发烫",
    "sc.allMetricsClosed": "全部指标 ▾",
    "sc.allMetricsOpen": "全部指标 ▴",
    "sc.allMetricsTitle": "全部 9 项硬件指标手动调节（仅试玩）",
    "sc.allMetricsHint": "各图层主试玩滑块已内嵌至右侧编辑器",
    "sc.statusEmpty": "画布 {w}×{h} · 空白画布 ({scale}×)",
    "sc.statusActive": "{w}×{h} ({scale}×) · 选中：{name}{extra}",
    "sc.statusAlert": " · 红光告警中",
    "sc.statusHot": " · 高热染色",
    "sc.badgeTriggered": "触发：{name}",

    "sc.inspAria": "图层、状态绑定与试玩",
    "sc.tabLayer": "图层与单状态",
    "sc.tabComposite": "综合状态规则",
    "sc.dragHint": "直接拖动左侧画布调整位置",
    "sc.layersStack": "图层栈（",
    "sc.layersStackClose": "）",
    "sc.addLayer": "+ 新建图层",
    "sc.addTintLayer": "+ 新建染色层",
    "sc.addBuiltin": "内置素材",
    "sc.noLayerTitle": "还没有任何图层",
    "sc.noLayerHintHtml": "点击上方 <strong>+ 新建图层</strong> 立即创建空白图层，或点击 <strong>内置素材</strong> 直接导入角色、特效或道具。",
    "sc.layerName": "图层名称",
    "sc.layerDefaultName": "图层 {n}",
    "sc.tintLayerDefaultName": "染色层 {n}",
    "sc.layerCopySuffix": " (副本)",
    "sc.hwTitle": "硬件驱动与实时试玩",
    "sc.followMetric": "跟随指标",
    "sc.metricNone": "不关联状态（纯背景 / 前景 / 装饰）",
    "sc.playbackMode": "动画响应方式",
    "sc.pbLoop": "恒速循环播放",
    "sc.pbSpeed": "随指标变快/变慢",
    "sc.pbLevel": "随指标换单帧 (1..N)",
    "sc.pbStage": "按数值分档播放动画（如少汗→多汗）",
    "sc.spdMin": "最低 FPS",
    "sc.spdMax": "最高 FPS",
    "sc.lvlMin": "映射起始值",
    "sc.lvlMax": "映射满值",
    "sc.visWhen": "何时出现",
    "sc.visAlways": "始终显示",
    "sc.visGte": "指标 ≥ 阈值时出现",
    "sc.visLte": "指标 ≤ 阈值时出现",
    "sc.visRange": "在 [低, 高] 区间内出现",
    "sc.visComposite": "仅由综合状态规则触发",
    "sc.visGteLabel": "≥ 阈值",
    "sc.visLteLabel": "≤ 阈值",
    "sc.framesTitle": "动画帧",
    "sc.addFrame": "+ 加图/动图",
    "sc.addSheet": "+ 切大图",
    "sc.addCutout": "+ 单图去背",
    "sc.framesEmptyDrop": "暂无动画帧 — 拖入 PNG / GIF / APNG 到此，或点击上方「+ 加图/动图」「+ 切大图」「+ 单图去背」",
    "sc.frameMsTitle": "帧时长 (ms)",
    "sc.delShort": "删",
    "sc.stagesTitle": "分档动画（点击展开或点 ▶ 在左侧预览）",
    "sc.addStage": "+ 添加档位",
    "sc.stageDefaultName": "档位 {n}",
    "sc.stagePreviewHintNoSensor": "当前隐藏：{metric} 传感器未启用（勾选上方开关或点击下方档位「▶」预览）",
    "sc.stagePreviewHintBelow": "当前隐藏：{metric} {val}{unit} 低于最低档 ≥{min}（点击下方档位或拉高滑块预览）",
    "sc.stagePreviewHintEmpty": "当前命中「{name}」（{metric} {val}{unit}），该档尚未添加动画帧",
    "sc.stagePreviewing": "正在左侧画布预览：{name} · {fps} FPS（{metric} {val}{unit}）",
    "sc.stageSummary": "{name} · ≥{min} · {fps} FPS · {countLabel}",
    "sc.stageNeedFrames": "待加帧",
    "sc.stageFramesCount": "{count}帧",
    "sc.stageName": "档位名",
    "sc.stageMinVal": "≥ 阈值",
    "sc.stageFps": "FPS (帧/秒)",
    "sc.stageFramesTitle": "本档动画帧（{count}）",
    "sc.stageEmptyHint": "暂无动画帧，可将 PNG / GIF / APNG 拖入此处，或点击右上方「+ 加图/动图」「+ 切大图」导入。",
    "sc.stagePreviewTitle": "在左侧画布预览此档位",
    "sc.stageDupTitle": "复制此档位",
    "sc.stageDupShort": "复",
    "sc.stageDelTitle": "删除此档位",

    "sc.fxTitle": "附加实时效果（作用于当前动态帧）",
    "sc.fxTitleOpacityOnly": "透明度随指标变化（可选）",
    "sc.fxTintOff": "+ 随指标变色",
    "sc.fxTintOn": "✓ 随指标变色",
    "sc.fxOpacityOff": "+ 随指标变透明",
    "sc.fxOpacityOn": "✓ 随指标变透明",
    "sc.tintLayerTitle": "独立染色层（保留深色描边）",
    "sc.tintTarget": "作用目标图层",
    "sc.tintTargetAll": "全体下方图层 (全局)",
    "sc.tintTargetMissing": "（目标图层已删除）",
    "sc.tintZLabel": "Z层顺序",
    "sc.tintBindNone": "固定颜色（不随指标变化）",
    "sc.tintSectionLabel": "颜色渐变（如奔跑时按温度变红）",
    "sc.tintPalette": "染色色带",
    "sc.tintMetric": "颜色跟随指标",
    "sc.tintFollowPrimary": "（跟随上方绑定指标）",
    "sc.tintBarTitle": "当前变色渐变预览",
    "sc.tintStart": "起始值",
    "sc.tintMax": "满染值",
    "sc.tintToCustom": "转为自定义编辑",
    "sc.tintCustomHint": "自定义渐变节点（按指标值平滑变色，强度 0% = 原色）",
    "sc.tintAddStop": "+ 添加颜色节点",
    "sc.tintStopColorTitle": "选择该阈值节点的目标颜色",
    "sc.tintStopValUnit": "值({unit})",
    "sc.tintStopVal": "阈值",
    "sc.tintStopStr": "强度%",
    "sc.tintStopStrTitle": "染色混合强度（0%=保持原色，100%=纯目标色，黑描边始终保留）",
    "sc.tintStopDelTitle": "删除此颜色节点",
    "sc.opSectionLabel": "透明度渐变（如低电量变淡、高负载渐显）",
    "sc.opMetric": "透明度跟随指标",
    "sc.opSelectMetric": "（选定跟随指标）",
    "sc.opMin": "起始阈值",
    "sc.opMax": "结束阈值",
    "sc.opAlpha0": "起始透明%",
    "sc.opAlpha1": "结束透明%",
    "sc.transformSummary": "位置与外观 (X:{x}, Y:{y} · 缩放 {scale}× · Z:{z} · 透明度 {pct}%)",
    "sc.transformDefault": "位置与外观 (X:0, Y:0 · 1× · 100%)",
    "sc.posScale": "缩放",
    "sc.posZ": "Z层",
    "sc.posOpacity": "透明度 (%)",
    "sc.zBottom": "置底 (作为背景)",
    "sc.zTop": "置顶 (作为前景)",
    "sc.fitCanvas": "重置铺齐 (0,0)",

    "sc.simStaticNote": "未关联状态：该图层作为纯静态图或循环动图持续展示（适合背景或前景装饰）。",
    "sc.simTintFixedNote": "固定强度的颜色染印（选择“颜色跟随指标”可随负载渐变）。",
    "sc.simTintReuseNote": "当前复用上方「{metric}」滑块同步测试变色。",
    "sc.simOpReuseNote": "当前复用「{metric}」滑块同步测试透明度渐变。",
    "sc.simPrefixTrial": "试玩调值 · ",
    "sc.simPrefixTint": "试玩变色 · ",
    "sc.simPrefixOp": "试玩透明 · ",
    "sc.simPrefixComp": "试玩触发 · ",

    "sc.compTitle": "综合状态规则（多指标联动）",
    "sc.compAdd": "+ 新增规则",
    "sc.compHint": "当多个硬件条件同时（或任一）满足时，统一显隐指定图层、全局染色或亮起警报光晕。",
    "sc.compEmptySim": "暂无联动条件；点击「+ 新增规则」后，此处将自动呈现相关指标的实时测试滑块。",
    "sc.compDefaultName": "综合状态 {n}",
    "sc.compMatchAll": "全部条件满足 (AND)",
    "sc.compMatchAny": "任一条件满足 (OR)",
    "sc.compPickMetric": "选指标",
    "sc.compAddCond": "+ 添加触发条件",
    "sc.compShowLayers": "点亮图层：",
    "sc.compNoLayers": "（请先添加图层）",
    "sc.compNoForceTint": "不强制改色",
    "sc.compTintPrefix": "全体染色：{label}",
    "sc.compAlertHalo": "红光警报",
    "sc.delete": "删除",

    "sc.layerHidden": "已隐藏",
    "sc.layerComp": "综合触发",
    "sc.layerUnboundEmpty": "未绑状态 · 待加图",
    "sc.layerLoop": "循环动图",
    "sc.layerStatic": "静态图",
    "sc.layerStageSummary": "{metric}·分档({count})",
    "sc.layerModeSpeed": "调速",
    "sc.layerModeLevel": "随值切帧",
    "sc.layerModeLoop": "循环",
    "sc.layerModeSummary": "{metric}·{mode}",
    "sc.layerTintTargetSummary": "染色→{target}·{metric}",
    "sc.layerTagTint": "变色",
    "sc.layerTagOpacity": "透明",
    "sc.layerTagFrames": "{count}帧",
    "sc.visBtnShow": "显",
    "sc.visBtnHide": "隐",
    "sc.visBtnTitle": "切换显示/隐藏",
    "sc.upBtnTitle": "上移一层 (提高 z-index)",
    "sc.dnBtnTitle": "下移一层 (降低 z-index)",
    "sc.dupBtnTitle": "复制此图层",
    "sc.delBtnTitle": "删除图层",

    "tray.p1Aria": "4档素材输入与烘焙",
    "tray.p1Title": "1. 素材输入与整像素烘焙",
    "tray.p1Tag": "4 档渐进输入",
    "tray.lv0Tab": "Lv 0 模板",
    "tray.lv1Tab": "Lv 1 单图复活",
    "tray.lv2Tab": "Lv 2 动图拆帧",
    "tray.lv3Tab": "Lv 3 帧级精调",
    "tray.lv0HintHtml": "无需作图：选用官方 16×16 黄金构图起点模板，自动离线烘焙 <code>calm / active / intense / hot / fan</code> 五套托盘状态序列。",
    "tray.tplSub": "ID: {id} · 16×16 黄金构图",
    "tray.tplUsing": "使用中",
    "tray.tplUse": "选用模板",

    "tray.lv1Drop": "拖入 1 张静态图片（PNG / JPG / WebP）",
    "tray.lv1DropSub": "纯本地执行：去背景 → 脚底 (0.5, 1.0) 紧裁切 → 1px 外描边 → 5 状态整像素烘焙",
    "tray.lv1Pick": "选择图片",
    "tray.lv1Demo": "加载内置示例图",
    "tray.lv1ParamsTitle": "单图复活预处理参数",
    "tray.lv1BgMode": "去背 / 裁切模式",
    "tray.lv1BgFlood": "纯色边缘泛洪去背",
    "tray.lv1BgCircle": "圆形徽章裁切",
    "tray.lv1BgRounded": "圆角徽章裁切",
    "tray.lv1BgNone": "保留原图透明通道",
    "tray.lv1Scaling": "缩放采样",
    "tray.lv1ScaleAuto": "自动 (≤64px 最近邻)",
    "tray.lv1ScaleNearest": "强制最近邻 (像素风)",
    "tray.lv1ScaleSmooth": "硬Alpha Crisp 盒采样",
    "tray.lv1Tolerance": "泛洪容差：",
    "tray.lv1AddOutline": "自动补齐 1px 深色外描边（防止浅色任务栏隐身）",
    "tray.lv1DiagTitle": "紧裁切与 16px 归一化诊断",
    "tray.lv1TrimCap": "去背紧裁切",
    "tray.lv1BaseCap": "16×16 4×",
    "tray.lv1Waiting": "等待载入单图或点击“加载内置示例图”",
    "tray.lv1Stats1": "原图尺寸：{w}×{h} → 裁剪：{cw}×{ch}",
    "tray.lv1Stats2": "有效轮廓占比：{ratio}% · 边缘对比度：{contrast}",
    "tray.lv1WarnPrefix": "可读性提醒：{msg}",
    "tray.lv1BakedTitle": "5 状态 16px 整像素离线烘焙条（点击状态可去 Lv 3 精调）",

    "tray.lv2TargetState": "导入到目标状态",
    "tray.lv2StateCalm": "calm (平静)",
    "tray.lv2StateActive": "active (活跃)",
    "tray.lv2StateIntense": "intense (高载)",
    "tray.lv2StateHot": "hot (高温)",
    "tray.lv2StateFan": "fan (吹风)",
    "tray.lv2ImportMode": "解析方式",
    "tray.lv2ModeAuto": "自动识别 GIF / APNG",
    "tray.lv2ModeSheet": "雪碧图网格切分",
    "tray.lv2Cols": "列数 Cols",
    "tray.lv2Rows": "行数 Rows",
    "tray.lv2DefaultMs": "默认帧时长 ms",
    "tray.lv2MaxFrames": "防闪烁最大抽帧数",
    "tray.lv2Max2": "2 帧 (极简稳重)",
    "tray.lv2Max3": "3 帧",
    "tray.lv2Max4": "4 帧 (上限防闪烁)",
    "tray.lv2AddOutline": "统一补 1px 外描边",
    "tray.lv2Drop": "拖入 GIF / APNG / 雪碧图 PNG",
    "tray.lv2DropSub": "自动拆帧 → 联合透明包围盒裁切 → 智能抽帧 (2–4 帧)",
    "tray.lv2Pick": "选择动图 / 雪碧图",
    "tray.lv2ResultTitle": "拆帧与抽帧结果",
    "tray.lv2NotLoaded": "尚未导入文件",
    "tray.lv2ApplyBtn": "应用到当前选定状态",
    "tray.lv2DecodedSummary": "{src}: {raw} 帧 → 抽帧 {out} 帧",
    "tray.lv2DecodeErr": "解析失败: {err}",
    "tray.lv2SrcSheet": "雪碧图 {cols}×{rows}",
    "tray.lv2SrcStaticPng": "静态 PNG",
    "tray.lv2SrcStaticBmp": "静态位图",
    "tray.lv2ErrNoFrames": "未解析出有效非透明帧",

    "tray.lv3SelectState": "选择编辑状态",
    "tray.lv3HintHtml": "支持非均匀帧时长（如睁眼 <code>1600ms</code> → 眨眼 <code>200ms</code>），运行时由 <code>FrameScheduler</code> 强制锁定均速 <code>≤ 4.0 fps</code> 防闪烁。",
    "tray.lv3BatchAdd": "+ 批量导入 PNG 帧到当前状态",
    "tray.lv3StateStats": "{count} 帧 · 总 {total}ms · 基准 {fps} fps",
    "tray.lv3PresetMsTitle": "设为 {ms}ms",
    "tray.lv3Dup": "复制",
    "tray.lv3Replace": "替换图",
    "tray.overviewTitle": "当前 5 状态烘焙总览",
    "tray.overviewHint": "点击状态跳转 Lv 3",
    "tray.chipTitle": "点击进入 Lv 3 编辑 {state}",

    "tray.p2Aria": "任务栏1比1双实景预览与硬件模拟台",
    "tray.p2Title": "2. Windows 11 任务栏 1:1 实景对比 & 硬件模拟台",
    "tray.tbDarkLabel": "深色任务栏 1:1 实景 (Dark Taskbar)",
    "tray.tbLightLabel": "浅色任务栏 1:1 实景 (Light Taskbar)",
    "tray.tbIme": "中",
    "tray.zoomTitlePrefix": "6× 像素放大检视 (",
    "tray.playPause": "暂停动画",
    "tray.playResume": "播放动画",
    "tray.stepFrame": "单步下一帧",
    "tray.lockAuto": "跟随模拟台 & 自由连线",
    "tray.lockManual": "锁定检视指定组合",
    "tray.manualState": "姿态",
    "tray.manualMood": "色调",
    "tray.manualFillStyle": "水位样式",
    "tray.manualFillLevel": "水位 (0–8)",
    "tray.manualFillColor": "水色",
    "tray.readoutCombo": "姿态 / 色调 / 水位：",
    "tray.readoutTiming": "调度帧率与时长：",
    "tray.readoutDesc": "解析状态描述：",
    "tray.timingLine": "{fps} fps · 倍速 {speed}× · 当前帧 {delay}ms (帧 {idx}/{total})",
    "tray.manualDesc": "手动锁定预览 ({state} · {fillStyle} {fillLevel}/8)",
    "tray.simTitle": "9 指标硬件模拟台（验证三通道联动 / 缺传感器 Fallback / 死区防抖）",
    "tray.simCadence": "每秒采样 1 次",
    "tray.scenLow": "日常低载",
    "tray.scenGaming": "游戏高载",
    "tray.scenHot": "高热场景 (86°C)",
    "tray.scenFan": "高风速 (3800rpm)",
    "tray.scenNoSensors": "缺传感器降级 (Fallback)",
    "tray.scenMem": "高内存 (95%)",
    "tray.simStep": "步进 +1s",
    "tray.simAvail": "传感器可用 (available)",

    "tray.p3Aria": "角色包元信息、三通道绑定与导出",
    "tray.p3Title": "3. 三通道规则与角色包导出",
    "tray.metaTitle": "Pack 元信息",
    "tray.metaId": "Pack ID",
    "tray.metaName": "显示名称",
    "tray.metaDefaultName": "PulseSprite水滴 (Studio 创作)",
    "tray.metaAuthor": "作者",
    "tray.metaMacos": "标记 macOS Template 适配",
    "tray.presetsTitle": "一键情景预设（同步右侧三通道绑定）",
    "tray.presetSubDaily": "CPU 动作 · 温度染色 · 靛蓝背景水波显示内存",
    "tray.presetSubGaming": "GPU 动作 · GPU 温度染色 · 紫水背景看风扇",
    "tray.presetSubQuiet": "低帧率动作 · 温度染色 · 绿水背景看电量",
    "tray.wiringTitle": "托盘主模式与三通道正交绑定",
    "tray.modeLabel": "托盘模式",
    "tray.modeParallel": "AUTO_PARALLEL (实时三通道)",
    "tray.modePinned": "PINNED (固定预览)",
    "tray.pinnedState": "PINNED 姿态",
    "tray.pinnedFill": "PINNED 水位格数 (0–8)",
    "tray.slot1Html": "槽位 1：主角动作 (<code>body_anim</code>)",
    "tray.slot2Html": "槽位 2：冷暖色调 (<code>mood_tint</code>)",
    "tray.slot3Html": "槽位 3：单色水位填充 (<code>fill_gauge</code>)",
    "tray.enable": "启用",
    "tray.bindMetric": "绑定指标",
    "tray.fallback": "Fallback",
    "tray.noFallback": "(无降级)",
    "tray.activeGte": "活跃≥",
    "tray.intenseGte": "高载≥",
    "tray.minFps": "低FPS",
    "tray.maxFps": "高FPS",
    "tray.warmGte": "温热阈值≥",
    "tray.hotGte": "高温阈值≥",
    "tray.fillStyle": "填充样式",
    "tray.fillStyleBackdrop": "背景纯水",
    "tray.fillStyleBody": "中空内充",
    "tray.fillStyleNone": "关闭填充",
    "tray.fillColor": "固定水色",
    "tray.fillMin": "0% 起始值",
    "tray.fillMax": "100% 满格值",
    "tray.exportTitle": "导出标准角色包 (兼容 PulseSprite.exe 热加载)",
    "tray.exportStats": "5 状态 · {frames} 帧 × 3 尺寸 · 共 {files} 个文件 · ZIP 体积 {kb} KB",
    "tray.exportZipBtn": "导出 .zip 角色包",
    "tray.exportDirBtn": "导出到文件夹",
    "tray.manifestPreviewHtml": "<span>实时 <code>manifest.json</code> 预览</span>",
    "tray.copyJson": "复制 JSON",

    "modal.close": "关闭",
    "modal.startTitle": "开始创作 / 新建场景",
    "modal.startHint": "可随时点击顶部「新建 / 模板」重新选择",
    "modal.startBlankTitle": "从空白画布重头创建",
    "modal.startBlankDesc": "自由定义画布尺寸，之后上传透明 PNG 帧 / GIF 动图 / 单图，像地图编辑器一样一层层搭建你的专属小灵或联动场景。",
    "modal.size64": "64×64 (单灵)",
    "modal.size96": "96×64 (桌面组合)",
    "modal.size160": "160×64 (多灵并排)",
    "modal.startW": "画布宽 (px)",
    "modal.startH": "画布高 (px)",
    "modal.startBlankBtn": "创建空白画布",
    "modal.startTplTitle": "或从内置模板起步（含预置图层与示例绑定）",
    "modal.startOpenTitle": "打开已有配置 / 角色包继续编辑",
    "modal.startOpenDescHtml": "支持直接导入 Studio 导出的 <code>.zip</code> 场景包或解压后的角色包文件夹",
    "modal.startOpenZip": "导入 .zip 配置",
    "modal.startOpenDir": "导入文件夹",

    "modal.builtinTitle": "导入内置素材",
    "modal.builtinDesc": "点选任一内置角色、情绪特效或道具即可直接生成图层",
    "modal.catAll": "全部",
    "modal.catChar": "角色",
    "modal.catEffect": "情绪 / 特效",
    "modal.catProp": "道具 / 仪表",
    "modal.assetItem": "+ {name} ({count}帧)",

    "modal.exportTitle": "导出场景包 (Pack v2)",
    "modal.exportEmptyWarn": "当前场景还没有任何透明图层，请至少添加 1 个图层后再导出。",
    "modal.exportNoFramesWarn": "图层「{name}」还没有添加任何动画帧，请在动画帧区添加后再导出。",
    "modal.exportStats": "场景 {w}×{h} · {layers} 图层 · {rules} 条综合规则 · ZIP {kb} KB",
    "modal.exportBlockedStats": "画布 {w}×{h} · {layers} 图层",
    "modal.exportSceneZip": "导出 .zip 场景包",
    "modal.exportManifestHtml": "<span>实时场景 <code>manifest.json</code> 预览</span>",
    "modal.scDefaultName": "PulseSprite场景包",

    "modal.ssTitle": "从多帧大图切帧（雪碧图）",
    "modal.ssDesc": "设定行列网格后，逐格点击即可按顺序挑选动画帧（支持 Shift 连选整段）",
    "modal.ssDrop": "拖入包含多帧的大图（如横向连帧条、网格雪碧图 PNG）",
    "modal.ssDropSub": "也可点击下方按钮浏览文件",
    "modal.ssPickFile": "选择多帧大图",
    "modal.ssRepick": "换图",
    "modal.ssCols": "列",
    "modal.ssRows": "行",
    "modal.ssCropUnion": "自动对齐去透明边",
    "modal.ssSelectNonEmpty": "全选非空",
    "modal.ssSelectAll": "全选",
    "modal.ssClear": "清空",
    "modal.ssSelRow": "选第 {row} 行",
    "modal.ssSelEmpty": "已选 0 帧（请至少点选 1 个格子）",
    "modal.ssSelStats": "已选 {count} 帧 · 单帧 {cw}×{ch} · {fps} FPS",
    "modal.ssConfirm": "确认导入选中帧",

    "metric.cpu.usage": "CPU 占用",
    "metric.gpu.usage": "GPU 占用",
    "metric.mem.usage": "内存占比",
    "metric.disk.usage": "磁盘活动",
    "metric.net.speed": "网络速率",
    "metric.temp.cpu": "CPU 温度",
    "metric.temp.gpu": "GPU 温度",
    "metric.fan.cpu": "CPU 风扇",
    "metric.fan.sys": "系统风扇",
    "metric.battery.level": "电池电量",

    "prop.builtin:none": "无道具",
    "prop.builtin:mem_bar": "内存条 (RAM)",
    "prop.builtin:windmill": "旋转风车",
    "prop.builtin:thermometer": "温度计",
    "prop.builtin:battery": "电池格",
    "prop.builtin:bolt": "高压闪电",
    "prop.builtin:disk": "磁盘读写灯",
    "prop.builtin:alert": "三角告警标",

    "preset.daily_balanced": "日常综合",
    "preset.gaming_ai": "游戏与 AI",
    "preset.quiet_office": "静音办公",
    "preset.custom": "自定义配置",

    "palette.none": "不染色（关闭）",
    "palette.thermal": "热力暖红（正常→橙→红）",
    "palette.cool_blue": "清凉青蓝",
    "palette.neon_purple": "霓虹魅紫",
    "palette.alert_red": "警示鲜红",
    "palette.eco_green": "生态渐变（绿→红）",
    "palette.custom": "自定义渐变（自选颜色与数值范围）",

    "tpl.lv0.water_drop": "PulseSprite水滴 (官方默认)",
    "tpl.lv0.cat_sprite": "青紫猫耳 (备选)",
    "tpl.lv0.cyber_orb": "核心视界机",

    "tpl.scene.star_aqua_tank.name": "星核水境（旋转星灵 · 温度变色 · 全宽水位 · 风车）",
    "tpl.scene.star_aqua_tank.desc": "五角星灵随 CPU 越忙转越快，颜色随温度由青→金→红渐变；全宽双层波浪水位线随内存平滑升降，右下四叶风车跟风扇转速（缺传感器自动跟温度）",
    "tpl.scene.natural_expression.name": "自然表情流（动作+变色+出汗）",
    "tpl.scene.natural_expression.desc": "不靠道具：奔跑看 CPU、身体变色看温度、额头汗量看内存，高热过载自动冒蒸汽/着火，低载打盹",
    "tpl.scene.three_sprites.name": "三小灵排排坐（无主角多Sprite）",
    "tpl.scene.three_sprites.desc": "左猫看 CPU、中水滴看内存并冒汗、右能量球看 GPU，互不干扰同时反映三路状态",
    "tpl.scene.desk_dashboard.name": "主角 + 左右挂件混搭",
    "tpl.scene.desk_dashboard.desc": "中间猫耳看 CPU+温度，左侧内存条随内存升降，右侧风车跟转速，额头随时冒汗",

    "asset.hero_star_spin": "旋转星核小灵 (12帧自转)",
    "asset.hero_drop": "水滴小灵",
    "asset.hero_cat": "青紫猫耳",
    "asset.hero_orb": "赛博能量球",
    "asset.fx_sweat": "汗滴 (3档渐多)",
    "asset.fx_steam": "头顶蒸汽",
    "asset.fx_fire": "着火光环",
    "asset.fx_zzz": "打盹 Zzz",
    "asset.fx_alert": "告警感叹号",
    "asset.prop_pinwheel_hd": "四叶彩色风车 (8帧)",
    "asset.fx_waterline_50": "波浪水位线 (50%)",
    "asset.prop_mem": "内存条 (3档)",
    "asset.prop_windmill": "旋转风车",
    "asset.prop_temp": "温度计 (3档)",

    "toast.tplBaked": "已选用模板并烘焙 5 状态：{name}",
    "toast.lv1Done": "单图复活完成，已离线烘焙 5 状态 14 帧",
    "toast.imgLoadFailed": "图片加载失败: {err}",
    "toast.lv2Applied": "已将 {count} 帧写入状态 {state}",
    "toast.lv3Appended": "已向 {state} 批量追加 {count} 帧",
    "toast.lv3Replaced": "已替换 {state} 第 {idx} 帧",
    "toast.simScenario": "已切换模拟情景：{scenario}",
    "toast.presetSwitched": "已切换情景预设：{name}",
    "toast.exportedZip": "已导出 {id}.zip ({kb} KB)",
    "toast.exportedDir": "已写入目录，共生成 {count} 个文件",
    "toast.resetDefault": "已恢复默认水滴模板与日常综合预设",
    "toast.copiedManifest": "已复制 manifest.json 到剪贴板",
    "toast.copyUnavailable": "剪贴板不可用，请直接从下方预览复制",
    "toast.simStep": "模拟时钟步进至 {sec}s",
    "toast.blankCreated": "已创建 {w}×{h} 空白透明画布",
    "toast.tplLoaded": "已载入场景模板：{name}",
    "toast.layerCreated": "已新建空白图层：{name}（可在右侧改名、绑定状态或导入图片）",
    "toast.layerAppended": "已向「{name}」{action} {count} 帧",
    "toast.actionImport": "导入",
    "toast.actionSheet": "切帧导入",
    "toast.actionCutout": "去背导入",
    "toast.builtinImported": "已导入内置素材：{name} ({count} 帧)",
    "toast.layerDuplicated": "已复制图层：{name}",
    "toast.stageImported": "已导入 {count} 帧到档位 {name}",
    "toast.saveEmptyBlocked": "当前空白画布暂无图层，请先新建至少 1 个图层后再保存配置",
    "toast.savedWithEmptyLayer": "已保存完整配置 {id}.zip ({kb} KB，含未加帧空图层，可随时点击「打开配置」继续编辑)",
    "toast.savedPack": "已保存完整配置 {id}.zip ({kb} KB，可直接导入 Studio 或 PulseSprite.exe)",
    "toast.loadedClassicNote": "（由经典托盘包自动转为 64×64 场景）",
    "toast.loadedConfig": "已加载配置「{name}」{note}：{layers} 个图层 · 共 {frames} 帧 ({source})",
    "toast.loadConfigFailed": "加载配置失败：{err}",
    "toast.loadDirFailed": "导入文件夹配置失败：{err}",
    "toast.dirSourceLabel": "文件夹",
    "toast.exportedSceneZip": "已导出场景包 {id}.zip ({kb} KB)",
    "toast.exportedSceneDir": "已写入目录，共 {count} 个文件"
  },
  "en-US": {
    "app.title": "PulseSprite Studio · Character & Scene Workbench",
    "hdr.brandSub": "Scene & Pack Workbench",
    "hdr.wsAria": "Workspace Mode",
    "hdr.langAria": "Language",
    "hdr.wsScene": "Scene Editor",
    "hdr.wsTray": "Tray Icon (Advanced)",
    "hdr.openConfig": "Open Config",
    "hdr.saveConfig": "Save Config",
    "hdr.newTpl": "New / Templates",
    "hdr.exportScene": "Export Scene Pack",
    "hdr.resetDefault": "Reset Default",
    "hdr.exportDir": "Export Folder",
    "hdr.exportZip": "Export .zip",
    "hdr.blankCanvasBadge": "{w}×{h} · Blank Canvas",
    "hdr.sceneLayersBadge": "{w}×{h} · {count} Layers",
    "hdr.trayFramesBadge": "{count} frames × 3 sizes",

    "sc.stageAria": "Transparent Stage Preview",
    "sc.width": "W",
    "sc.height": "H",
    "sc.zoom": "Zoom",
    "sc.zoomAuto": "Auto",
    "sc.grid": "Grid",
    "sc.bgToggle": "Dark/Light",
    "sc.play": "Play",
    "sc.pause": "Pause",
    "sc.emptyTitle": "Blank Transparent Canvas Ready",
    "sc.emptySub": "Create a blank layer and upload PNG/GIF/APNG frames or configure staged animations, or start with built-in assets/templates",
    "sc.emptyAdd": "+ New Layer",
    "sc.emptyBuiltin": "Built-in Assets",
    "sc.emptyTpl": "Use Template",
    "sc.emptyOpenZip": "Open Existing Pack (.zip)",
    "sc.simNap": "Idle",
    "sc.simSweat": "Busy",
    "sc.simBurn": "Full + Hot",
    "sc.allMetricsClosed": "All Metrics ▾",
    "sc.allMetricsOpen": "All Metrics ▴",
    "sc.allMetricsTitle": "Manual Trial Sliders for All 9 Metrics",
    "sc.allMetricsHint": "Primary sliders for the selected layer are embedded in the inspector",
    "sc.statusEmpty": "Canvas {w}×{h} · Empty ({scale}×)",
    "sc.statusActive": "{w}×{h} ({scale}×) · Selected: {name}{extra}",
    "sc.statusAlert": " · Alert Halo",
    "sc.statusHot": " · Hot Tint",
    "sc.badgeTriggered": "Triggered: {name}",

    "sc.inspAria": "Layers, Bindings & Trial",
    "sc.tabLayer": "Layers & Metrics",
    "sc.tabComposite": "Composite Rules",
    "sc.dragHint": "Drag directly on the stage to position",
    "sc.layersStack": "Layers (",
    "sc.layersStackClose": ")",
    "sc.addLayer": "+ New Layer",
    "sc.addTintLayer": "+ New Tint Layer",
    "sc.addBuiltin": "Built-in Assets",
    "sc.noLayerTitle": "No Layers Yet",
    "sc.noLayerHintHtml": "Click <strong>+ New Layer</strong> above to start from scratch, or click <strong>Built-in Assets</strong> to add characters, effects, or props.",
    "sc.layerName": "Layer Name",
    "sc.layerDefaultName": "Layer {n}",
    "sc.tintLayerDefaultName": "Tint Layer {n}",
    "sc.layerCopySuffix": " (Copy)",
    "sc.hwTitle": "Hardware Driver & Live Trial",
    "sc.followMetric": "Follow Metric",
    "sc.metricNone": "Unbound (Static / Loop Decoration)",
    "sc.playbackMode": "Animation Response",
    "sc.pbLoop": "Constant Speed Loop",
    "sc.pbSpeed": "Scale Speed by Metric",
    "sc.pbLevel": "Pick Frame by Level (1..N)",
    "sc.pbStage": "Staged Animations by Threshold",
    "sc.spdMin": "Min FPS",
    "sc.spdMax": "Max FPS",
    "sc.lvlMin": "Map Start",
    "sc.lvlMax": "Map Full",
    "sc.visWhen": "Visibility",
    "sc.visAlways": "Always visible",
    "sc.visGte": "Show when metric ≥ threshold",
    "sc.visLte": "Show when metric ≤ threshold",
    "sc.visRange": "Show inside [min, max]",
    "sc.visComposite": "Composite rule trigger only",
    "sc.visGteLabel": "≥ Threshold",
    "sc.visLteLabel": "≤ Threshold",
    "sc.framesTitle": "Frames",
    "sc.addFrame": "+ Add Image/GIF",
    "sc.addSheet": "+ Slice Sheet",
    "sc.addCutout": "+ Cutout Image",
    "sc.framesEmptyDrop": "No frames yet — drop PNG / GIF / APNG here, or use + Add Image/GIF, + Slice Sheet, + Cutout Image",
    "sc.frameMsTitle": "Frame duration (ms)",
    "sc.delShort": "Del",
    "sc.stagesTitle": "Staged Animations (click to expand or ▶ to preview)",
    "sc.addStage": "+ Add Stage",
    "sc.stageDefaultName": "Stage {n}",
    "sc.stagePreviewHintNoSensor": "Hidden: {metric} sensor disabled (check toggle above or click ▶ below to preview)",
    "sc.stagePreviewHintBelow": "Hidden: {metric} {val}{unit} is below min stage ≥{min} (click ▶ or raise slider)",
    "sc.stagePreviewHintEmpty": "Matched \"{name}\" ({metric} {val}{unit}), no frames added to this stage yet",
    "sc.stagePreviewing": "Previewing on stage: {name} · {fps} FPS ({metric} {val}{unit})",
    "sc.stageSummary": "{name} · ≥{min} · {fps} FPS · {countLabel}",
    "sc.stageNeedFrames": "No frames",
    "sc.stageFramesCount": "{count}f",
    "sc.stageName": "Stage Name",
    "sc.stageMinVal": "≥ Threshold",
    "sc.stageFps": "FPS",
    "sc.stageFramesTitle": "Stage Frames ({count})",
    "sc.stageEmptyHint": "No frames yet. Drop PNG / GIF / APNG here, or click + Add Image/GIF or + Slice Sheet.",
    "sc.stagePreviewTitle": "Preview this stage on canvas",
    "sc.stageDupTitle": "Duplicate stage",
    "sc.stageDupShort": "Dup",
    "sc.stageDelTitle": "Delete stage",

    "sc.fxTitle": "Live Effects (Applied to Current Frame)",
    "sc.fxTitleOpacityOnly": "Dynamic Opacity (Optional)",
    "sc.fxTintOff": "+ Dynamic Tint",
    "sc.fxTintOn": "✓ Dynamic Tint",
    "sc.fxOpacityOff": "+ Dynamic Opacity",
    "sc.fxOpacityOn": "✓ Dynamic Opacity",
    "sc.tintLayerTitle": "Independent Tint Layer (Preserves Dark Outlines)",
    "sc.tintTarget": "Target Layer",
    "sc.tintTargetAll": "All Layers Below (Global)",
    "sc.tintTargetMissing": "(Target layer missing)",
    "sc.tintZLabel": "Z-Index",
    "sc.tintBindNone": "Fixed Color (No Metric)",
    "sc.tintSectionLabel": "Color Gradient (e.g. turn red as temperature rises)",
    "sc.tintPalette": "Tint Palette",
    "sc.tintMetric": "Tint Metric",
    "sc.tintFollowPrimary": "(Follow primary metric)",
    "sc.tintBarTitle": "Current gradient preview",
    "sc.tintStart": "Start Value",
    "sc.tintMax": "Full Tint Value",
    "sc.tintToCustom": "Convert to Custom Stops",
    "sc.tintCustomHint": "Custom gradient stops (smooth interpolation; 0% strength = original color)",
    "sc.tintAddStop": "+ Add Color Stop",
    "sc.tintStopColorTitle": "Select target color for this stop",
    "sc.tintStopValUnit": "Val({unit})",
    "sc.tintStopVal": "Value",
    "sc.tintStopStr": "Str%",
    "sc.tintStopStrTitle": "Tint blend strength (0% = original, 100% = target color; dark outlines preserved)",
    "sc.tintStopDelTitle": "Delete color stop",
    "sc.opSectionLabel": "Opacity Gradient (e.g. fade on low battery)",
    "sc.opMetric": "Opacity Metric",
    "sc.opSelectMetric": "(Select metric)",
    "sc.opMin": "Start Value",
    "sc.opMax": "End Value",
    "sc.opAlpha0": "Start Alpha%",
    "sc.opAlpha1": "End Alpha%",
    "sc.transformSummary": "Transform & Look (X:{x}, Y:{y} · Scale {scale}× · Z:{z} · Opacity {pct}%)",
    "sc.transformDefault": "Transform & Look (X:0, Y:0 · 1× · 100%)",
    "sc.posScale": "Scale",
    "sc.posZ": "Z-Index",
    "sc.posOpacity": "Opacity (%)",
    "sc.zBottom": "Send to Back",
    "sc.zTop": "Bring to Front",
    "sc.fitCanvas": "Reset (0,0)",

    "sc.simStaticNote": "Unbound: renders continuously as a static image or loop (ideal for backgrounds/frames).",
    "sc.simTintFixedNote": "Fixed-strength tint (pick a Tint Metric to vary smoothly with load).",
    "sc.simTintReuseNote": "Reusing the \"{metric}\" slider above to test tint live.",
    "sc.simOpReuseNote": "Reusing the \"{metric}\" slider above to test opacity live.",
    "sc.simPrefixTrial": "Trial · ",
    "sc.simPrefixTint": "Tint · ",
    "sc.simPrefixOp": "Opacity · ",
    "sc.simPrefixComp": "Trigger · ",

    "sc.compTitle": "Composite Rules (Multi-Metric Triggers)",
    "sc.compAdd": "+ Add Rule",
    "sc.compHint": "Show/hide layers, apply global tint, or pulse an alert halo when combined conditions match.",
    "sc.compEmptySim": "No conditions yet; click + Add Rule to reveal live trial sliders for referenced metrics.",
    "sc.compDefaultName": "Composite Rule {n}",
    "sc.compMatchAll": "Match ALL (AND)",
    "sc.compMatchAny": "Match ANY (OR)",
    "sc.compPickMetric": "Metric",
    "sc.compAddCond": "+ Add Condition",
    "sc.compShowLayers": "Show Layers:",
    "sc.compNoLayers": "(Add layers first)",
    "sc.compNoForceTint": "No global tint override",
    "sc.compTintPrefix": "Global tint: {label}",
    "sc.compAlertHalo": "Alert Halo",
    "sc.delete": "Delete",

    "sc.layerHidden": "Hidden",
    "sc.layerComp": "Composite",
    "sc.layerUnboundEmpty": "Unbound · Empty",
    "sc.layerLoop": "Loop",
    "sc.layerStatic": "Static",
    "sc.layerStageSummary": "{metric} · Staged({count})",
    "sc.layerModeSpeed": "Speed",
    "sc.layerModeLevel": "LevelFrame",
    "sc.layerModeLoop": "Loop",
    "sc.layerModeSummary": "{metric} · {mode}",
    "sc.layerTintTargetSummary": "Tint→{target}·{metric}",
    "sc.layerTagTint": "Tint",
    "sc.layerTagOpacity": "Alpha",
    "sc.layerTagFrames": "{count}f",
    "sc.visBtnShow": "On",
    "sc.visBtnHide": "Off",
    "sc.visBtnTitle": "Toggle visibility",
    "sc.upBtnTitle": "Move up (z-index +1)",
    "sc.dnBtnTitle": "Move down (z-index -1)",
    "sc.dupBtnTitle": "Duplicate layer",
    "sc.delBtnTitle": "Delete layer",

    "tray.p1Aria": "4-Level Asset Input & Baking",
    "tray.p1Title": "1. Asset Input & Pixel-Safe Baking",
    "tray.p1Tag": "4 Progressive Levels",
    "tray.lv0Tab": "Lv 0 Templates",
    "tray.lv1Tab": "Lv 1 Single Image",
    "tray.lv2Tab": "Lv 2 GIF / Sheet",
    "tray.lv3Tab": "Lv 3 Frame Editor",
    "tray.lv0HintHtml": "Zero artwork needed: pick an official 16×16 starter template to bake all 5 tray states (<code>calm / active / intense / hot / fan</code>) locally.",
    "tray.tplSub": "ID: {id} · 16×16 Golden Framing",
    "tray.tplUsing": "Active",
    "tray.tplUse": "Use Template",

    "tray.lv1Drop": "Drop 1 static image (PNG / JPG / WebP)",
    "tray.lv1DropSub": "Local pipeline: BG removal → foot anchor (0.5, 1.0) tight crop → 1px outline → 5-state pixel-safe bake",
    "tray.lv1Pick": "Choose Image",
    "tray.lv1Demo": "Load Built-in Demo",
    "tray.lv1ParamsTitle": "Single-Image Revival Parameters",
    "tray.lv1BgMode": "BG Removal / Crop",
    "tray.lv1BgFlood": "Edge Floodfill BG Removal",
    "tray.lv1BgCircle": "Circle Badge Crop",
    "tray.lv1BgRounded": "Rounded Badge Crop",
    "tray.lv1BgNone": "Keep Original Alpha",
    "tray.lv1Scaling": "Downscale Sampling",
    "tray.lv1ScaleAuto": "Auto (≤64px Nearest)",
    "tray.lv1ScaleNearest": "Force Nearest (Pixel Art)",
    "tray.lv1ScaleSmooth": "Crisp Hard-Alpha Box",
    "tray.lv1Tolerance": "Floodfill Tolerance: ",
    "tray.lv1AddOutline": "Auto-add 1px dark outline (prevents vanishing on light taskbars)",
    "tray.lv1DiagTitle": "Tight Crop & 16px Diagnostics",
    "tray.lv1TrimCap": "Trimmed",
    "tray.lv1BaseCap": "16×16 4×",
    "tray.lv1Waiting": "Drop an image or click \"Load Built-in Demo\"",
    "tray.lv1Stats1": "Source: {w}×{h} → Cropped: {cw}×{ch}",
    "tray.lv1Stats2": "Opaque ratio: {ratio}% · Edge contrast: {contrast}",
    "tray.lv1WarnPrefix": "Readability tip: {msg}",
    "tray.lv1BakedTitle": "5-State 16px Baked Strip (click any state to edit in Lv 3)",

    "tray.lv2TargetState": "Target State",
    "tray.lv2StateCalm": "calm (Idle)",
    "tray.lv2StateActive": "active (Busy)",
    "tray.lv2StateIntense": "intense (Full Load)",
    "tray.lv2StateHot": "hot (High Temp)",
    "tray.lv2StateFan": "fan (Cooling)",
    "tray.lv2ImportMode": "Decoder Mode",
    "tray.lv2ModeAuto": "Auto-detect GIF / APNG",
    "tray.lv2ModeSheet": "Sprite Sheet Grid",
    "tray.lv2Cols": "Cols",
    "tray.lv2Rows": "Rows",
    "tray.lv2DefaultMs": "Default ms",
    "tray.lv2MaxFrames": "Anti-Flicker Frame Cap",
    "tray.lv2Max2": "2 frames (Calmest)",
    "tray.lv2Max3": "3 frames",
    "tray.lv2Max4": "4 frames (Max anti-flicker)",
    "tray.lv2AddOutline": "Add 1px dark outline",
    "tray.lv2Drop": "Drop GIF / APNG / Sprite Sheet PNG",
    "tray.lv2DropSub": "Auto-extract → union alpha crop → smart decimation (2–4 frames)",
    "tray.lv2Pick": "Choose Animation / Sheet",
    "tray.lv2ResultTitle": "Decoded & Decimated Frames",
    "tray.lv2NotLoaded": "No file imported yet",
    "tray.lv2ApplyBtn": "Apply to Selected State",
    "tray.lv2DecodedSummary": "{src}: {raw}f → decimated {out}f",
    "tray.lv2DecodeErr": "Decode failed: {err}",
    "tray.lv2SrcSheet": "Sheet {cols}×{rows}",
    "tray.lv2SrcStaticPng": "Static PNG",
    "tray.lv2SrcStaticBmp": "Static Bitmap",
    "tray.lv2ErrNoFrames": "No non-transparent frames decoded",

    "tray.lv3SelectState": "Select State to Edit",
    "tray.lv3HintHtml": "Supports uneven frame durations (e.g. open <code>1600ms</code> → blink <code>200ms</code>). <code>FrameScheduler</code> enforces <code>≤ 4.0 fps</code> at runtime.",
    "tray.lv3BatchAdd": "+ Batch Append PNG Frames",
    "tray.lv3StateStats": "{count} frames · Total {total}ms · Base {fps} fps",
    "tray.lv3PresetMsTitle": "Set to {ms}ms",
    "tray.lv3Dup": "Dup",
    "tray.lv3Replace": "Replace",
    "tray.overviewTitle": "5-State Baked Overview",
    "tray.overviewHint": "Click to jump to Lv 3",
    "tray.chipTitle": "Click to edit {state} in Lv 3",

    "tray.p2Aria": "Taskbar 1:1 Dual Preview & Hardware Simulator",
    "tray.p2Title": "2. Windows 11 Taskbar 1:1 Preview & Hardware Simulator",
    "tray.tbDarkLabel": "Dark Taskbar (1:1)",
    "tray.tbLightLabel": "Light Taskbar (1:1)",
    "tray.tbIme": "EN",
    "tray.zoomTitlePrefix": "6× Pixel Inspector (",
    "tray.playPause": "Pause",
    "tray.playResume": "Play",
    "tray.stepFrame": "Step +1",
    "tray.lockAuto": "Follow Simulator & Bindings",
    "tray.lockManual": "Lock Manual Combo",
    "tray.manualState": "State",
    "tray.manualMood": "Mood",
    "tray.manualFillStyle": "Fill Style",
    "tray.manualFillLevel": "Fill (0–8)",
    "tray.manualFillColor": "Water Color",
    "tray.readoutCombo": "State / Mood / Fill: ",
    "tray.readoutTiming": "Scheduler Timing: ",
    "tray.readoutDesc": "Resolved Status: ",
    "tray.timingLine": "{fps} fps · Speed {speed}× · Delay {delay}ms (Frame {idx}/{total})",
    "tray.manualDesc": "Manual preview ({state} · {fillStyle} {fillLevel}/8)",
    "tray.simTitle": "9-Metric Simulator (3-Channel Bindings / Fallback / Deadband)",
    "tray.simCadence": "1 Hz tick",
    "tray.scenLow": "Idle Load",
    "tray.scenGaming": "Gaming Load",
    "tray.scenHot": "High Temp (86°C)",
    "tray.scenFan": "High Fan (3800rpm)",
    "tray.scenNoSensors": "Missing Sensors (Fallback)",
    "tray.scenMem": "High RAM (95%)",
    "tray.simStep": "Step +1s",
    "tray.simAvail": "Sensor available",

    "tray.p3Aria": "Pack Metadata, 3-Channel Bindings & Export",
    "tray.p3Title": "3. 3-Channel Bindings & Export",
    "tray.metaTitle": "Pack Metadata",
    "tray.metaId": "Pack ID",
    "tray.metaName": "Display Name",
    "tray.metaDefaultName": "Aqua Droplet (Studio)",
    "tray.metaAuthor": "Author",
    "tray.metaMacos": "Mark macOS Template compatible",
    "tray.presetsTitle": "Quick Scenario Presets",
    "tray.presetSubDaily": "CPU motion · Temp tint · Indigo backdrop fill tracks RAM",
    "tray.presetSubGaming": "GPU motion · GPU temp tint · Purple backdrop tracks Fan RPM",
    "tray.presetSubQuiet": "Gentle pace · Temp tint · Green backdrop tracks Battery",
    "tray.wiringTitle": "Tray Mode & 3-Channel Orthogonal Bindings",
    "tray.modeLabel": "Tray Mode",
    "tray.modeParallel": "AUTO_PARALLEL (Live 3-Channel)",
    "tray.modePinned": "PINNED (Fixed preview)",
    "tray.pinnedState": "PINNED State",
    "tray.pinnedFill": "PINNED Fill Level (0–8)",
    "tray.slot1Html": "Slot 1: Body Motion (<code>body_anim</code>)",
    "tray.slot2Html": "Slot 2: Mood Tint (<code>mood_tint</code>)",
    "tray.slot3Html": "Slot 3: Single-Color Water Fill (<code>fill_gauge</code>)",
    "tray.enable": "Enable",
    "tray.bindMetric": "Metric",
    "tray.fallback": "Fallback",
    "tray.noFallback": "(None)",
    "tray.activeGte": "Active ≥",
    "tray.intenseGte": "Intense ≥",
    "tray.minFps": "Min FPS",
    "tray.maxFps": "Max FPS",
    "tray.warmGte": "Warm ≥",
    "tray.hotGte": "Hot ≥",
    "tray.fillStyle": "Fill Style",
    "tray.fillStyleBackdrop": "Backdrop Fill",
    "tray.fillStyleBody": "Body Fill",
    "tray.fillStyleNone": "Fill Off",
    "tray.fillColor": "Water Color",
    "tray.fillMin": "0% Min Value",
    "tray.fillMax": "100% Max Value",
    "tray.exportTitle": "Export Pack v2 (Hot-reloadable in PulseSprite.exe)",
    "tray.exportStats": "5 states · {frames} frames × 3 sizes · {files} files · ZIP {kb} KB",
    "tray.exportZipBtn": "Export .zip Pack",
    "tray.exportDirBtn": "Export to Folder",
    "tray.manifestPreviewHtml": "<span>Live <code>manifest.json</code> Preview</span>",
    "tray.copyJson": "Copy JSON",

    "modal.close": "Close",
    "modal.startTitle": "Start Creating / New Scene",
    "modal.startHint": "Reopen anytime via \"New / Templates\" in the top bar",
    "modal.startBlankTitle": "Start from a Blank Canvas",
    "modal.startBlankDesc": "Choose custom dimensions, then upload transparent PNG frames, GIFs, or static images layer by layer.",
    "modal.size64": "64×64 (Single)",
    "modal.size96": "96×64 (Companion)",
    "modal.size160": "160×64 (Multi-Sprite)",
    "modal.startW": "Width (px)",
    "modal.startH": "Height (px)",
    "modal.startBlankBtn": "Create Blank Canvas",
    "modal.startTplTitle": "Or Start from a Built-in Template (with layers & bindings)",
    "modal.startOpenTitle": "Open Existing Pack / Project",
    "modal.startOpenDescHtml": "Supports importing Studio-exported <code>.zip</code> packs or unpacked pack folders",
    "modal.startOpenZip": "Import .zip Pack",
    "modal.startOpenDir": "Import Folder",

    "modal.builtinTitle": "Import Built-in Assets",
    "modal.builtinDesc": "Click any built-in character, effect, or prop to add it as a layer",
    "modal.catAll": "All",
    "modal.catChar": "Characters",
    "modal.catEffect": "Effects / Mood",
    "modal.catProp": "Props / Gauges",
    "modal.assetItem": "+ {name} ({count}f)",

    "modal.exportTitle": "Export Scene Pack (Pack v2)",
    "modal.exportEmptyWarn": "No transparent layers yet. Add at least 1 layer before exporting.",
    "modal.exportNoFramesWarn": "Layer \"{name}\" has no animation frames yet. Add frames before exporting.",
    "modal.exportStats": "Scene {w}×{h} · {layers} layers · {rules} composite rules · ZIP {kb} KB",
    "modal.exportBlockedStats": "Canvas {w}×{h} · {layers} layers",
    "modal.exportSceneZip": "Export Scene .zip",
    "modal.exportManifestHtml": "<span>Live Scene <code>manifest.json</code> Preview</span>",
    "modal.scDefaultName": "PulseSprite Scene Pack",

    "modal.ssTitle": "Slice Sprite Sheet into Frames",
    "modal.ssDesc": "Set grid rows/columns, then click cells in order to pick frames (Shift+Click selects a range)",
    "modal.ssDrop": "Drop a multi-frame sprite sheet image (PNG strip or grid)",
    "modal.ssDropSub": "Or click below to browse files",
    "modal.ssPickFile": "Choose Sprite Sheet",
    "modal.ssRepick": "Change Image",
    "modal.ssCols": "Cols",
    "modal.ssRows": "Rows",
    "modal.ssCropUnion": "Auto-align & trim alpha",
    "modal.ssSelectNonEmpty": "Select Non-Empty",
    "modal.ssSelectAll": "Select All",
    "modal.ssClear": "Clear",
    "modal.ssSelRow": "Row {row}",
    "modal.ssSelEmpty": "0 frames selected (click at least 1 cell)",
    "modal.ssSelStats": "{count} frames selected · Cell {cw}×{ch} · {fps} FPS",
    "modal.ssConfirm": "Import Selected Frames",

    "metric.cpu.usage": "CPU Usage",
    "metric.gpu.usage": "GPU Usage",
    "metric.mem.usage": "RAM Usage",
    "metric.disk.usage": "Disk Activity",
    "metric.net.speed": "Network Speed",
    "metric.temp.cpu": "CPU Temp",
    "metric.temp.gpu": "GPU Temp",
    "metric.fan.cpu": "CPU Fan",
    "metric.fan.sys": "System Fan",
    "metric.battery.level": "Battery",

    "prop.builtin:none": "None",
    "prop.builtin:mem_bar": "RAM Stick",
    "prop.builtin:windmill": "Pinwheel",
    "prop.builtin:thermometer": "Thermometer",
    "prop.builtin:battery": "Battery",
    "prop.builtin:bolt": "Lightning Bolt",
    "prop.builtin:disk": "Disk LED",
    "prop.builtin:alert": "Alert Triangle",

    "preset.daily_balanced": "Daily Balanced",
    "preset.gaming_ai": "Gaming & AI",
    "preset.quiet_office": "Quiet Office",
    "preset.custom": "Custom Profile",

    "palette.none": "No tint (Off)",
    "palette.thermal": "Thermal Red (Normal → Orange → Red)",
    "palette.cool_blue": "Cool Blue",
    "palette.neon_purple": "Neon Purple",
    "palette.alert_red": "Alert Red",
    "palette.eco_green": "Eco Gradient (Green → Red)",
    "palette.custom": "Custom Gradient (Custom Stops)",

    "tpl.lv0.water_drop": "Aqua Droplet (Default)",
    "tpl.lv0.cat_sprite": "Violet Cat Sprite",
    "tpl.lv0.cyber_orb": "Cyber Visor Orb",

    "tpl.scene.star_aqua_tank.name": "Star Aqua Tank (Spinning Star · Thermal Tint · Waterline · Pinwheel)",
    "tpl.scene.star_aqua_tank.desc": "Star sprite spins faster with CPU load and shifts cyan→gold→red with temp; full-width dual wave waterline tracks RAM; pinwheel tracks fan RPM (or CPU temp fallback)",
    "tpl.scene.natural_expression.name": "Natural Expressions (Motion + Tint + Sweat)",
    "tpl.scene.natural_expression.desc": "Prop-free: speed tracks CPU, body tint tracks temp, sweat tracks RAM, high heat triggers steam/fire, low load triggers Zzz nap",
    "tpl.scene.three_sprites.name": "Three Sprites Side-by-Side",
    "tpl.scene.three_sprites.desc": "Left cat tracks CPU, center droplet tracks RAM + sweat, right orb tracks GPU independently",
    "tpl.scene.desk_dashboard.name": "Hero + Side Widgets",
    "tpl.scene.desk_dashboard.desc": "Center cat tracks CPU + temp, left RAM bar tracks memory, right pinwheel tracks fan RPM, forehead sweats under load",

    "asset.hero_star_spin": "Spinning Star Sprite (12f)",
    "asset.hero_drop": "Aqua Droplet",
    "asset.hero_cat": "Violet Cat",
    "asset.hero_orb": "Cyber Energy Orb",
    "asset.fx_sweat": "Sweat Drops (3 levels)",
    "asset.fx_steam": "Head Steam",
    "asset.fx_fire": "Fire Aura",
    "asset.fx_zzz": "Sleepy Zzz",
    "asset.fx_alert": "Alert Bang (!)",
    "asset.prop_pinwheel_hd": "4-Blade Colorful Pinwheel (8f)",
    "asset.fx_waterline_50": "Wave Waterline (50%)",
    "asset.prop_mem": "RAM Bar (3 levels)",
    "asset.prop_windmill": "Pinwheel",
    "asset.prop_temp": "Thermometer (3 levels)",

    "toast.tplBaked": "Template baked across 5 states: {name}",
    "toast.lv1Done": "Single image revived & baked into 5 states (14 frames)",
    "toast.imgLoadFailed": "Failed to load image: {err}",
    "toast.lv2Applied": "Wrote {count} frames to state {state}",
    "toast.lv3Appended": "Appended {count} frames to {state}",
    "toast.lv3Replaced": "Replaced {state} frame #{idx}",
    "toast.simScenario": "Switched simulator scenario: {scenario}",
    "toast.presetSwitched": "Applied preset: {name}",
    "toast.exportedZip": "Exported {id}.zip ({kb} KB)",
    "toast.exportedDir": "Exported {count} files to directory",
    "toast.resetDefault": "Reset to default droplet template & Daily Balanced preset",
    "toast.copiedManifest": "Copied manifest.json to clipboard",
    "toast.copyUnavailable": "Clipboard unavailable; copy from preview below",
    "toast.simStep": "Simulation clock stepped to {sec}s",
    "toast.blankCreated": "Created {w}×{h} blank transparent canvas",
    "toast.tplLoaded": "Loaded scene template: {name}",
    "toast.layerCreated": "Created blank layer: {name} (rename, bind metrics, or add frames on the right)",
    "toast.layerAppended": "{action} {count} frame(s) into \"{name}\"",
    "toast.actionImport": "Imported",
    "toast.actionSheet": "Sliced & imported",
    "toast.actionCutout": "Cut out & imported",
    "toast.builtinImported": "Imported built-in asset: {name} ({count} frames)",
    "toast.layerDuplicated": "Duplicated layer: {name}",
    "toast.stageImported": "Imported {count} frame(s) into stage {name}",
    "toast.saveEmptyBlocked": "Canvas has no layers yet. Add at least 1 layer before saving.",
    "toast.savedWithEmptyLayer": "Saved config {id}.zip ({kb} KB, includes empty layers; reopen anytime via \"Open Config\")",
    "toast.savedPack": "Saved config {id}.zip ({kb} KB, ready for Studio or PulseSprite.exe)",
    "toast.loadedClassicNote": " (auto-converted from classic tray pack to 64×64 scene)",
    "toast.loadedConfig": "Loaded \"{name}\"{note}: {layers} layers · {frames} frames ({source})",
    "toast.loadConfigFailed": "Failed to load config: {err}",
    "toast.loadDirFailed": "Failed to import folder: {err}",
    "toast.dirSourceLabel": "Folder",
    "toast.exportedSceneZip": "Exported scene pack {id}.zip ({kb} KB)",
    "toast.exportedSceneDir": "Wrote {count} files to folder"
  }
};

export function getLang(): StudioLang {
  return currentLang;
}

export function setLang(lang: StudioLang | string): StudioLang {
  currentLang = normalizeLang(lang);
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.setItem(LANG_STORAGE_KEY, currentLang);
    }
  } catch {
    // ignore
  }
  if (typeof document !== "undefined" && document.documentElement) {
    document.documentElement.lang = currentLang;
  }
  return currentLang;
}

export function t(key: string, vars?: Record<string, string | number>): string {
  const dict = MESSAGES[currentLang] ?? MESSAGES["zh-CN"];
  let str = dict[key] ?? MESSAGES["zh-CN"][key];
  if (str === undefined) return key;
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      str = str.split(`{${k}}`).join(String(v));
    }
  }
  return str;
}

export function applyDomTranslations(root: ParentNode = document): void {
  if (typeof document !== "undefined" && root === document && document.documentElement) {
    document.documentElement.lang = currentLang;
    document.title = t("app.title");
  }
  root.querySelectorAll<HTMLElement>("[data-i18n]").forEach((node) => {
    const key = node.dataset.i18n;
    if (key) node.textContent = t(key);
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-html]").forEach((node) => {
    const key = node.dataset.i18nHtml;
    if (key) node.innerHTML = t(key);
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-aria]").forEach((node) => {
    const key = node.dataset.i18nAria;
    if (key) node.setAttribute("aria-label", t(key));
  });
  root.querySelectorAll<HTMLElement>("[data-i18n-title]").forEach((node) => {
    const key = node.dataset.i18nTitle;
    if (key) node.setAttribute("title", t(key));
  });
}

export function metricLabel(key: string): string {
  const k = `metric.${key}`;
  const val = t(k);
  return val === k ? key : val;
}

export function propLabel(propId: string, fallback?: string): string {
  const k = `prop.${propId}`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? propId;
}

export function presetName(id: string, fallback?: string): string {
  const k = `preset.${id}`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? id;
}

export function lv0TemplateName(id: string, fallback?: string): string {
  const k = `tpl.lv0.${id}`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? id;
}

export function sceneTemplateName(id: string, fallback?: string): string {
  const k = `tpl.scene.${id}.name`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? id;
}

export function sceneTemplateDesc(id: string, fallback?: string): string {
  const k = `tpl.scene.${id}.desc`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? "";
}

export function builtinAssetName(id: string, fallback?: string): string {
  const k = `asset.${id}`;
  if (MESSAGES[currentLang]?.[k] !== undefined || MESSAGES["zh-CN"][k] !== undefined) {
    return t(k);
  }
  return fallback ?? id;
}

export function tintPaletteLabel(id: string): string {
  const k = `palette.${id}`;
  const val = t(k);
  return val === k ? id : val;
}

export function trayStateLabel(st: TrayStateName | string): string {
  return st;
}

export function moodLabel(mood: MoodTintLevel): string {
  return mood;
}

export function localizeResolverDesc(desc: string): string {
  if (!desc || currentLang === "zh-CN") return desc;
  return desc
    .replace(/固定预览/g, "Pinned")
    .replace(/水位 /g, "Fill ")
    .replace(/无填充/g, "No fill")
    .replace(/并行/g, "Parallel")
    .replace(/降级->/g, "fallback->");
}

export function localizeRevivalWarning(warning: string | null): string | null {
  if (!warning || currentLang === "zh-CN") return warning;
  if (warning.includes("有效轮廓占比偏低")) {
    return "Low opaque silhouette ratio (<22%). Try raising floodfill tolerance or using Circle/Rounded Badge + 1px outline.";
  }
  if (warning.includes("轮廓对比度偏弱")) {
    return "Edge contrast looks weak at 16px. Consider enabling the 1px dark outline or badge crop mode.";
  }
  return warning;
}

export function localizeErrorMessage(msg: string): string {
  if (!msg || currentLang === "zh-CN") return msg;
  const map: Array<[string, string]> = [
    ["当前浏览器不支持 File System Access API", "Current browser does not support File System Access API; please use .zip export."],
    ["无效的 .zip 文件（文件过小）", "Invalid .zip file (too small)."],
    ["无效的 .zip 文件（未找到中央目录结束标记 EOCD）", "Invalid .zip file (missing EOCD record)."],
    ["无效的 .zip 中央目录记录", "Invalid .zip central directory entry."],
    ["未找到 manifest.json", "manifest.json not found in selected .zip or folder."],
    ["当前运行环境不支持 Deflate ZIP 解压", "Current environment does not support Deflate ZIP decompression; use a modern browser or Stored ZIP."]
  ];
  for (const [zh, en] of map) {
    if (msg.includes(zh)) return en;
  }
  return msg;
}
