(function () {
  const UI_MODE_STORAGE_KEY = "pacespirit_ui_mode_v2";

  const METRIC_OPTIONS = [
    { key: "cpu.usage", shortLabel: "CPU 占用", label: "CPU 占用率 (%)", max: 100, step: 1, unit: "%" },
    { key: "mem.usage", shortLabel: "内存占用", label: "内存占用率 (%)", max: 100, step: 1, unit: "%" },
    { key: "gpu.usage", shortLabel: "显卡 (GPU)", label: "显卡 (GPU) 占用率 (%)", max: 100, step: 1, unit: "%" },
    { key: "disk.usage", shortLabel: "磁盘活动", label: "磁盘忙碌度 (%)", max: 100, step: 1, unit: "%" },
    { key: "net.speed", shortLabel: "网络速率", label: "网络速率 (Mbps)", max: 100, step: 0.5, unit: "Mbps" },
    { key: "temp.cpu", shortLabel: "CPU 温度", label: "CPU 温度 (°C)", max: 110, step: 1, unit: "°C" },
    { key: "temp.gpu", shortLabel: "显卡温度", label: "显卡温度 (°C)", max: 110, step: 1, unit: "°C" },
    { key: "fan.rpm", shortLabel: "风扇转速", label: "风扇转速 (rpm)", max: 5000, step: 100, unit: "rpm" },
    { key: "battery.level", shortLabel: "电池电量", label: "电池电量 (%)", max: 100, step: 1, unit: "%" }
  ];

  const STATE_LABELS = {
    calm: "轻松待机",
    active: "忙碌运行",
    intense: "满载冲刺",
    hot: "温度偏高",
    fan: "高速散热"
  };

  const MOOD_LABELS = {
    normal: "正常色调",
    warm: "微热偏暖",
    hot: "高温变红"
  };

  const PROP_LABELS = {
    "builtin:none": "不拿道具",
    "builtin:mem_bar": "内存条",
    "builtin:windmill": "旋转风车",
    "builtin:thermometer": "温度计",
    "builtin:battery": "电池格",
    "builtin:bolt": "高压闪电",
    "builtin:disk": "磁盘读写灯",
    "builtin:alert": "三角告警标"
  };

  const QUICK_PROP_CONFIGS = {
    "builtin:mem_bar": { metric: "mem.usage", fallback: null, driver: "level", levels: [50, 80, 92] },
    "builtin:windmill": { metric: "fan.rpm", fallback: "cpu.usage", driver: "rate", levels: [1500, 2500, 3500] },
    "builtin:thermometer": { metric: "temp.cpu", fallback: "cpu.usage", driver: "level", levels: [55, 70, 80] },
    "builtin:bolt": { metric: "net.speed", fallback: "gpu.usage", driver: "rate", levels: [5, 30, 80] },
    "builtin:disk": { metric: "disk.usage", fallback: "mem.usage", driver: "rate", levels: [30, 70] },
    "builtin:battery": { metric: "battery.level", fallback: "mem.usage", driver: "level", levels: [30, 60, 85] },
    "builtin:none": { metric: "mem.usage", fallback: null, driver: "none", levels: [50, 80, 92] }
  };

  const PRESET_DESCS = {
    daily_balanced: "最省心：小灵跟着 CPU 动，手里拿内存条，发烫会变红",
    gaming_ai: "玩游戏 / 跑模型：重点盯住显卡 (GPU) 与内存，高热立即提醒",
    quiet_office: "柔和低打扰：每 5 秒慢速轮流看 CPU、电池/内存、磁盘与网络"
  };

  const TINT_PALETTES = [
    { id: "none", label: "不染色" },
    { id: "thermal", label: "热力暖红" },
    { id: "cool_blue", label: "清凉青蓝" },
    { id: "neon_purple", label: "霓虹魅紫" },
    { id: "alert_red", label: "警示鲜红" },
    { id: "eco_green", label: "生态渐变" },
    { id: "custom", label: "自定义渐变" }
  ];

  const STATE_OPTIONS = ["calm", "active", "intense", "hot", "fan"];

  let uiMode = loadSavedUiMode();
  let stateCache = null;
  let draftProfile = null;
  let simDraft = null;
  let previewFrames = [];
  let previewWidth = 16;
  let previewHeight = 16;
  let previewKey = "";
  let previewIdx = 0;
  let previewTimer = null;

  let mutationEpoch = 0;
  let refreshInFlight = false;
  let lastPresetsSigs = {};
  let lastPacksSig = "";
  let lastSceneSig = "";

  function loadSavedUiMode() {
    try {
      return window.localStorage.getItem(UI_MODE_STORAGE_KEY) === "advanced" ? "advanced" : "simple";
    } catch (_) {
      return "simple";
    }
  }

  function setUiMode(mode) {
    uiMode = mode === "advanced" ? "advanced" : "simple";
    try {
      window.localStorage.setItem(UI_MODE_STORAGE_KEY, uiMode);
    } catch (_) { }

    document.getElementById("btn-mode-simple").classList.toggle("active", uiMode === "simple");
    document.getElementById("btn-mode-advanced").classList.toggle("active", uiMode === "advanced");
    document.getElementById("view-simple").classList.toggle("active", uiMode === "simple");
    document.getElementById("view-advanced").classList.toggle("active", uiMode === "advanced");

    if (uiMode === "advanced" && stateCache) {
      renderBindingsEditor(stateCache);
    }
    drawPreviewFrame();
  }

  function invoke(cmd, args) {
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
      return window.__TAURI__.core.invoke(cmd, args || {});
    }
    return Promise.reject(new Error("Tauri IPC unavailable"));
  }

  function propDisplayName(propId) {
    if (!propId || propId === "none") return "不拿道具";
    if (PROP_LABELS[propId]) return PROP_LABELS[propId];
    if (PROP_LABELS["builtin:" + propId]) return PROP_LABELS["builtin:" + propId];
    return propId;
  }

  function fillMetricSelect(selectEl, allowNone, selectedVal) {
    selectEl.innerHTML = "";
    if (allowNone) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "（不使用替补）";
      selectEl.appendChild(opt);
    }
    for (const m of METRIC_OPTIONS) {
      const opt = document.createElement("option");
      opt.value = m.key;
      opt.textContent = m.label;
      selectEl.appendChild(opt);
    }
    selectEl.value = selectedVal || "";
  }

  function getAllPropOptions() {
    const builtins = stateCache ? stateCache.builtin_props : [];
    const packProps = stateCache && stateCache.active_pack ? stateCache.active_pack.pack_props : [];
    const seen = new Set();
    const out = [];
    for (const b of builtins) {
      seen.add(b.id);
      out.push({ id: b.id, label: b.label });
    }
    for (const p of packProps) {
      if (!seen.has(p) && !seen.has("builtin:" + p) && p !== "none") {
        seen.add(p);
        out.push({ id: p, label: "皮肤内置道具：" + p });
      }
    }
    return out;
  }

  function fillPropSelect(selectEl, selectedVal) {
    selectEl.innerHTML = "";
    for (const p of getAllPropOptions()) {
      const opt = document.createElement("option");
      opt.value = p.id;
      opt.textContent = p.label;
      selectEl.appendChild(opt);
    }
    selectEl.value = selectedVal || "builtin:none";
  }

  function drawFrameToPair(c1Id, c4Id, frame, scale4) {
    const c1 = document.getElementById(c1Id);
    const c4 = document.getElementById(c4Id);
    if (!c1 || !c4) return;
    c1.width = previewWidth;
    c1.height = previewHeight;
    c4.width = previewWidth * scale4;
    c4.height = previewHeight * scale4;

    const ctx1 = c1.getContext("2d");
    const imgData = new ImageData(new Uint8ClampedArray(frame.rgba), previewWidth, previewHeight);
    ctx1.putImageData(imgData, 0, 0);

    const ctx4 = c4.getContext("2d");
    ctx4.imageSmoothingEnabled = false;
    ctx4.clearRect(0, 0, c4.width, c4.height);
    ctx4.drawImage(c1, 0, 0, c4.width, c4.height);
  }

  function drawPreviewFrame() {
    if (!previewFrames.length) return;
    const frame = previewFrames[previewIdx % previewFrames.length];
    drawFrameToPair("canvas-1x", "canvas-4x", frame, 4);
    drawFrameToPair("canvas-adv-1x", "canvas-adv-4x", frame, 3);
  }

  function scheduleNextPreviewTick() {
    if (previewTimer) clearTimeout(previewTimer);
    if (!previewFrames.length || (stateCache && stateCache.paused)) return;
    const f = previewFrames[previewIdx % previewFrames.length];
    const speed = stateCache && stateCache.resolved ? stateCache.resolved.speed_multiplier : 1.0;
    const avg = previewFrames.reduce((a, b) => a + b.duration_ms, 0) / previewFrames.length;
    const safeSpeed = Math.min(Math.max(speed, 0.25), Math.max(avg / 250, 0.25));
    const delay = Math.min(3000, Math.max(120, Math.round(f.duration_ms / safeSpeed)));
    previewTimer = setTimeout(() => {
      previewIdx = (previewIdx + 1) % previewFrames.length;
      drawPreviewFrame();
      scheduleNextPreviewTick();
    }, delay);
  }

  async function ensurePreviewFrames(res, packId) {
    const key = packId + "|" + res.state + "|" + res.mood_tint + "|" + res.prop;
    if (key === previewKey) return;
    previewKey = key;
    const data = await invoke("get_pack_preview_frames", {
      state: res.state,
      mood: res.mood_tint,
      prop: res.prop
    });
    if (key !== previewKey) return;
    previewWidth = data.width;
    previewHeight = data.height;
    previewFrames = data.frames || [];
    previewIdx = 0;
    document.getElementById("px-label").textContent = String(previewWidth);
    drawPreviewFrame();
    scheduleNextPreviewTick();
  }

  function formatMetricValue(meta, value) {
    if (meta.unit === "rpm") return Math.round(value) + " rpm";
    if (meta.unit === "Mbps") return value.toFixed(1) + " Mbps";
    return Math.round(value) + " " + meta.unit;
  }

  function renderSimpleMode(data) {
    const snap = data.snapshot;
    const res = data.resolved;
    const profile = data.binding_profile;

    const stateCn = STATE_LABELS[res.state] || res.state;
    const propCn = propDisplayName(res.prop);
    const moodCn = MOOD_LABELS[res.mood_tint] || "";
    const statusText = propCn === "不拿道具" ? stateCn : stateCn + " · 手持" + propCn;

    document.getElementById("simple-status-line").textContent = statusText;
    document.getElementById("simple-fps-line").textContent =
      "动画节奏 " + res.target_fps.toFixed(1) + " fps" + (moodCn ? " · " + moodCn : "");

    document.getElementById("adv-status-line").textContent = statusText;
    document.getElementById("adv-fps-line").textContent =
      "当前节奏 " + res.target_fps.toFixed(1) + " fps · " + res.status_desc;

    // Simple Metrics: only show sensors available on this machine
    const list = document.getElementById("simple-metrics-list");
    list.innerHTML = "";
    const metrics = (snap && snap.metrics) || {};
    let hiddenCount = 0;

    for (const meta of METRIC_OPTIONS) {
      const m = metrics[meta.key];
      if (!m || !m.available) {
        hiddenCount++;
        continue;
      }
      const pct = Math.max(0, Math.min(100, Math.round((m.ratio || 0) * 100)));
      const item = document.createElement("div");
      item.className = "simple-metric-item";

      const top = document.createElement("div");
      top.className = "simple-metric-top";
      const nameSpan = document.createElement("span");
      nameSpan.textContent = meta.shortLabel;
      const valStrong = document.createElement("strong");
      valStrong.textContent = formatMetricValue(meta, m.value);
      top.append(nameSpan, valStrong);

      const bar = document.createElement("div");
      bar.className = "bar";
      const fill = document.createElement("div");
      fill.className = "bar-fill";
      fill.style.width = pct + "%";
      bar.appendChild(fill);

      item.append(top, bar);
      list.appendChild(item);
    }

    const availNote = document.getElementById("simple-avail-note");
    if (!snap) {
      availNote.textContent = "正在首次采样...";
    } else if (hiddenCount > 0) {
      availNote.textContent = "已隐藏 " + hiddenCount + " 项本机未接入传感器";
    } else {
      availNote.textContent = "";
    }

    // Presets cards in Simple Mode (only rebuild if changed)
    renderPresetCards(document.getElementById("simple-presets-row"), data, "simple-save-toast", "simple");

    // Quick controls sync (skip if actively focused to avoid interrupting user dropdown interaction)
    const bodySel = document.getElementById("simple-body-metric");
    const bm = profile.tray_bindings.body_anim.metric;
    if (!Array.from(bodySel.options).some((o) => o.value === bm)) {
      const opt = document.createElement("option");
      opt.value = bm;
      opt.textContent = bm;
      bodySel.appendChild(opt);
    }
    if (document.activeElement !== bodySel) {
      bodySel.value = bm;
    }

    const moodSel = document.getElementById("simple-mood-metric");
    if (moodSel && document.activeElement !== moodSel) {
      const mCfg = profile.tray_bindings.mood_tint;
      moodSel.value = mCfg && mCfg.enabled ? (mCfg.metric || "temp.cpu") : "";
    }

    const propSel = document.getElementById("simple-prop");
    const curProp = profile.tray_bindings.held_prop.enabled ? profile.tray_bindings.held_prop.prop : "builtin:none";
    if (!Array.from(propSel.options).some((o) => o.value === curProp)) {
      const opt = document.createElement("option");
      opt.value = curProp;
      opt.textContent = propDisplayName(curProp);
      propSel.appendChild(opt);
    }
    if (document.activeElement !== propSel) {
      propSel.value = curProp;
    }

    const hotChk = document.getElementById("simple-hot-alert");
    const anyTempAlert = (profile.alerts || []).some(
      (a) => a.enabled && (a.metric === "temp.cpu" || a.metric === "temp.gpu")
    );
    if (document.activeElement !== hotChk) {
      hotChk.checked = Boolean(profile.tray_bindings.mood_tint.enabled || anyTempAlert);
    }

    // Floating corner spirit controls sync
    if (data.pet_config) {
      const pc = data.pet_config;
      const petEnabled = document.getElementById("pet-enabled");
      const petSize = document.getElementById("pet-size");
      const petShowMetrics = document.getElementById("pet-show-metrics");
      const petClickThrough = document.getElementById("pet-click-through");
      if (document.activeElement !== petEnabled) petEnabled.checked = Boolean(pc.enabled);
      if (document.activeElement !== petSize) petSize.value = String(pc.size_px || 64);
      if (document.activeElement !== petShowMetrics) petShowMetrics.checked = Boolean(pc.show_metrics);
      if (document.activeElement !== petClickThrough) petClickThrough.checked = Boolean(pc.click_through);
    }

    renderSceneBindingsCard(data);

    // Skins list (only rebuild DOM when active pack or available packs change)
    const applyDefaultBtn = document.getElementById("btn-apply-pack-bindings");
    applyDefaultBtn.disabled = !data.active_pack.has_default_bindings;

    const packsSig =
      data.active_pack.id + "|" + data.active_pack.path + "|" +
      data.available_packs.map((p) => p.id + ":" + p.path + ":" + p.name).join(",");
    if (packsSig !== lastPacksSig) {
      lastPacksSig = packsSig;
      const packsList = document.getElementById("simple-packs-list");
      packsList.innerHTML = "";
      for (const p of data.available_packs) {
        const isActive = data.active_pack.id === p.id && data.active_pack.path === p.path;
        const item = document.createElement("div");
        item.className = "pack-item" + (isActive ? " active" : "");

        const info = document.createElement("div");
        const titleRow = document.createElement("div");
        titleRow.className = "pack-title-row";
        const strong = document.createElement("strong");
        strong.textContent = p.name;
        const badge = document.createElement("span");
        badge.className = "pack-badge";
        badge.textContent = p.source_kind === "zip" ? "导入皮肤 (.zip)" : "内置皮肤";
        titleRow.append(strong, badge);

        const metaDiv = document.createElement("div");
        metaDiv.className = "pack-meta";
        metaDiv.textContent = "作者：" + p.author;
        info.append(titleRow, metaDiv);

        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn btn-xs" + (isActive ? " btn-primary" : "");
        btn.textContent = isActive ? "使用中" : "切换";
        btn.onclick = async () => {
          mutationEpoch++;
          try {
            await invoke("select_pack", { packPath: p.path });
            previewKey = "";
            await refreshAll(true);
            document.getElementById("pack-import-toast").textContent = "已切换为：" + p.name;
          } catch (err) {
            document.getElementById("pack-import-toast").textContent = "切换失败：" + String(err);
          }
        };

        item.append(info, btn);
        packsList.appendChild(item);
      }
    }
  }

  function buildSceneOverrideDraft(data) {
    const cur = data.scene_override || {};
    return {
      layer_overrides: JSON.parse(JSON.stringify(cur.layer_overrides || {})),
      composite_enabled: JSON.parse(JSON.stringify(cur.composite_enabled || {}))
    };
  }

  async function pushSceneOverride(packId, ovDraft, toastMsg) {
    mutationEpoch++;
    const toast = document.getElementById("scene-save-toast");
    toast.textContent = "正在应用...";
    try {
      await invoke("save_scene_override", { packId, overrideCfg: ovDraft });
      lastSceneSig = "";
      await refreshAll(false);
      toast.textContent = toastMsg || "已保存生效";
    } catch (err) {
      toast.textContent = "保存失败：" + String(err);
    }
  }

  function renderSceneBindingsCard(data) {
    const card = document.getElementById("scene-bindings-card");
    const hasScene = Boolean(data.active_pack && data.active_pack.has_scene && data.active_pack.scene_def);
    card.classList.toggle("hidden", !hasScene);
    if (!hasScene) {
      lastSceneSig = "";
      return;
    }

    const packId = data.active_pack.id;
    const sceneDef = data.active_pack.scene_def;
    const ov = buildSceneOverrideDraft(data);
    const activeComps = data.active_composites || [];

    const sig =
      packId + "|" +
      JSON.stringify(sceneDef) + "|" +
      JSON.stringify(ov) + "|" +
      activeComps.join(",");
    if (sig === lastSceneSig) return;
    const layersWrap = document.getElementById("scene-layers-bindings-list");
    if (layersWrap.contains(document.activeElement)) return;
    lastSceneSig = sig;

    const compWrap = document.getElementById("scene-composites-list");
    compWrap.innerHTML = "";
    for (const rule of sceneDef.composite_rules || []) {
      const enabled = ov.composite_enabled[rule.id] !== undefined
        ? Boolean(ov.composite_enabled[rule.id])
        : Boolean(rule.enabled);
      const triggered = activeComps.includes(rule.name);
      const pill = document.createElement("label");
      pill.className = "scene-comp-pill" + (triggered ? " triggered" : "");
      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = enabled;
      chk.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.composite_enabled[rule.id] = chk.checked;
        void pushSceneOverride(packId, next, "综合状态规则已更新");
      };
      const span = document.createElement("span");
      span.textContent = "综合状态：" + rule.name + (triggered ? "（触发中）" : "");
      pill.append(chk, span);
      compWrap.appendChild(pill);
    }

    layersWrap.innerHTML = "";
    for (const layer of sceneDef.layers || []) {
      const lov = ov.layer_overrides[layer.id] || {};
      const effEnabled = lov.enabled !== undefined && lov.enabled !== null ? lov.enabled : layer.enabled;
      const effMetric = lov.metric !== undefined ? lov.metric : layer.metric;
      const effVisGte = lov.visible_gte !== undefined ? lov.visible_gte : layer.visible_gte;
      const effTintMetric = lov.tint_metric !== undefined ? lov.tint_metric : layer.tint_metric;
      const effPalette = lov.tint_palette !== undefined && lov.tint_palette !== null
        ? lov.tint_palette
        : layer.tint_palette;

      const row = document.createElement("div");
      row.className = "scene-layer-row";

      const enLbl = document.createElement("label");
      enLbl.className = "inline-check scene-layer-name";
      const enChk = document.createElement("input");
      enChk.type = "checkbox";
      enChk.checked = Boolean(effEnabled);
      enChk.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], { enabled: enChk.checked });
        void pushSceneOverride(packId, next, "图层显示已更新");
      };
      const nameSpan = document.createElement("span");
      nameSpan.textContent = layer.name;
      enLbl.append(enChk, nameSpan);

      const mSel = document.createElement("select");
      mSel.title = "动作/显隐绑定状态";
      const constOpt = document.createElement("option");
      constOpt.value = "";
      constOpt.textContent = "状态：恒定/不绑";
      mSel.appendChild(constOpt);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = "跟随 " + m.shortLabel;
        mSel.appendChild(o);
      }
      mSel.value = effMetric || "";
      mSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          metric: mSel.value || null
        });
        void pushSceneOverride(packId, next, "图层绑定指标已保存");
      };

      const gteInp = document.createElement("input");
      gteInp.type = "number";
      gteInp.step = "1";
      gteInp.placeholder = "常显";
      gteInp.title = "仅当指标 >= 此阈值时显示（留空=常显）";
      gteInp.value = effVisGte !== null && effVisGte !== undefined ? String(effVisGte) : "";
      gteInp.onchange = () => {
        const raw = gteInp.value.trim();
        const val = raw === "" ? null : parseFloat(raw);
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          visible_gte: Number.isFinite(val) ? val : null
        });
        void pushSceneOverride(packId, next, "显示阈值已保存");
      };

      const tmSel = document.createElement("select");
      tmSel.title = "颜色绑定指标";
      const tmNone = document.createElement("option");
      tmNone.value = "";
      tmNone.textContent = "颜色：跟随主指标";
      tmSel.appendChild(tmNone);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = "变色←" + m.shortLabel;
        tmSel.appendChild(o);
      }
      tmSel.value = effTintMetric || "";
      tmSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          tint_metric: tmSel.value || null
        });
        void pushSceneOverride(packId, next, "染色绑定已保存");
      };

      const palSel = document.createElement("select");
      palSel.title = "变色色带";
      for (const p of TINT_PALETTES) {
        const o = document.createElement("option");
        o.value = p.id;
        o.textContent = p.label;
        palSel.appendChild(o);
      }
      palSel.value = effPalette || "none";
      palSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          tint_palette: palSel.value
        });
        void pushSceneOverride(packId, next, "颜色风格已保存");
      };

      row.append(enLbl, mSel, gteInp, tmSel, palSel);
      layersWrap.appendChild(row);
    }
  }

  function renderPresetCards(container, data, toastId, sigKey) {
    const sig =
      data.binding_profile.id + "|" + data.presets.map((p) => p.id + ":" + p.name).join(",");
    if (lastPresetsSigs[sigKey] === sig) return;
    lastPresetsSigs[sigKey] = sig;

    container.innerHTML = "";
    for (const p of data.presets) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "preset-card" + (data.binding_profile.id === p.id ? " active" : "");

      const title = document.createElement("div");
      title.className = "p-title";
      title.textContent = p.name;

      const desc = document.createElement("div");
      desc.className = "p-desc";
      desc.textContent = PRESET_DESCS[p.id] || p.tray_mode;

      btn.append(title, desc);
      btn.onclick = async () => {
        mutationEpoch++;
        try {
          await invoke("apply_preset", { presetId: p.id });
          draftProfile = null;
          await refreshAll(true);
          const toast = document.getElementById(toastId);
          if (toast) toast.textContent = "已切换到预设：" + p.name;
        } catch (err) {
          const toast = document.getElementById(toastId);
          if (toast) toast.textContent = "切换失败：" + String(err);
        }
      };
      container.appendChild(btn);
    }
  }

  function updateConditionalModeFields() {
    const mode = document.getElementById("bind-tray-mode").value;
    document.getElementById("wrap-rot-interval").classList.toggle("hidden", mode !== "AUTO_ROTATE");
    document.getElementById("wrap-pinned-state").classList.toggle("hidden", mode !== "PINNED");
    document.getElementById("wrap-pinned-prop").classList.toggle("hidden", mode !== "PINNED");
  }

  function renderSimulationControls(sim) {
    if (simDraft) return;
    simDraft = JSON.parse(JSON.stringify(sim));
    const chk = document.getElementById("sim-enabled");
    chk.checked = simDraft.enabled;
    chk.onchange = () => {
      simDraft.enabled = chk.checked;
      void pushSimulation();
    };

    const container = document.getElementById("sim-controls");
    container.innerHTML = "";
    for (const meta of METRIC_OPTIONS) {
      const entry = simDraft.metrics[meta.key] || { value: 0, available: false };
      simDraft.metrics[meta.key] = entry;
      const item = document.createElement("div");
      item.className = "sim-item";

      const head = document.createElement("div");
      head.className = "sim-item-head";
      const lbl = document.createElement("span");
      lbl.textContent = meta.shortLabel;
      const valStrong = document.createElement("strong");
      valStrong.textContent = entry.value + meta.unit;
      head.append(lbl, valStrong);

      const range = document.createElement("input");
      range.type = "range";
      range.min = "0";
      range.max = String(meta.max);
      range.step = String(meta.step);
      range.value = String(entry.value);
      range.oninput = () => {
        entry.value = parseFloat(range.value);
        valStrong.textContent = entry.value + meta.unit;
        if (simDraft.enabled) void pushSimulation();
      };

      const availLabel = document.createElement("label");
      availLabel.className = "inline-check";
      const availChk = document.createElement("input");
      availChk.type = "checkbox";
      availChk.checked = Boolean(entry.available);
      availChk.onchange = () => {
        entry.available = availChk.checked;
        if (simDraft.enabled) void pushSimulation();
      };
      const availSpan = document.createElement("span");
      availSpan.textContent = "模拟传感器可用";
      availLabel.append(availChk, availSpan);

      item.append(head, range, availLabel);
      container.appendChild(item);
    }
  }

  async function pushSimulation() {
    if (!simDraft) return;
    mutationEpoch++;
    await invoke("set_simulation", { enabled: simDraft.enabled, metrics: simDraft.metrics });
    await refreshAll(false);
  }

  function renderBindingsEditor(data) {
    if (!draftProfile) {
      draftProfile = JSON.parse(JSON.stringify(data.binding_profile));
    }

    renderPresetCards(document.getElementById("adv-presets-row"), data, "save-toast", "adv");

    document.getElementById("bind-tray-mode").value = draftProfile.tray_mode;
    document.getElementById("bind-rot-interval").value = String(
      Math.round(draftProfile.rotation_interval_sec || 5)
    );
    document.getElementById("bind-pinned-state").value = draftProfile.pinned_state || "calm";
    fillPropSelect(document.getElementById("bind-pinned-prop"), draftProfile.pinned_prop);
    updateConditionalModeFields();

    const b = draftProfile.tray_bindings.body_anim;
    fillMetricSelect(document.getElementById("body-metric"), false, b.metric);
    fillMetricSelect(document.getElementById("body-fallback"), true, b.fallback || "");
    document.getElementById("body-lvl0").value = b.levels[0];
    document.getElementById("body-lvl1").value = b.levels[1];
    document.getElementById("body-fps0").value = b.fps_range[0];
    document.getElementById("body-fps1").value = b.fps_range[1];

    const m = draftProfile.tray_bindings.mood_tint;
    document.getElementById("mood-enabled").checked = m.enabled;
    fillMetricSelect(document.getElementById("mood-metric"), false, m.metric);
    fillMetricSelect(document.getElementById("mood-fallback"), true, m.fallback || "");
    document.getElementById("mood-lvl0").value = m.levels[0];
    document.getElementById("mood-lvl1").value = m.levels[1];

    const pr = draftProfile.tray_bindings.held_prop;
    document.getElementById("prop-enabled").checked = pr.enabled;
    fillMetricSelect(document.getElementById("prop-metric"), false, pr.metric);
    fillMetricSelect(document.getElementById("prop-fallback"), true, pr.fallback || "");
    fillPropSelect(document.getElementById("prop-id"), pr.prop);
    document.getElementById("prop-driver").value = pr.driver || "level";

    renderAlertsList();
    renderRotationSlots();
  }

  function renderAlertsList() {
    const list = document.getElementById("alerts-list");
    list.innerHTML = "";
    draftProfile.alerts.forEach((a, idx) => {
      const card = document.createElement("div");
      card.className = "rule-card";

      const line1 = document.createElement("div");
      line1.className = "rule-line";

      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = a.enabled;
      chk.title = "启用此规则";
      chk.onchange = () => { a.enabled = chk.checked; };

      const idInp = document.createElement("input");
      idInp.type = "text";
      idInp.value = a.id;
      idInp.title = "规则标识";
      idInp.oninput = () => { a.id = idInp.value; };

      const whenTxt = document.createElement("span");
      whenTxt.textContent = "当";

      const mSel = document.createElement("select");
      fillMetricSelect(mSel, false, a.metric);
      mSel.onchange = () => { a.metric = mSel.value; };

      const geTxt = document.createElement("span");
      geTxt.textContent = "≥";

      const gteInp = document.createElement("input");
      gteInp.type = "number";
      gteInp.step = "1";
      gteInp.value = String(a.gte);
      gteInp.oninput = () => { a.gte = parseFloat(gteInp.value) || 0; };

      const prioTxt = document.createElement("span");
      prioTxt.textContent = "优先级";

      const prioInp = document.createElement("input");
      prioInp.type = "number";
      prioInp.min = "1";
      prioInp.max = "99";
      prioInp.value = String(a.priority);
      prioInp.oninput = () => { a.priority = parseInt(prioInp.value, 10) || 1; };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = "删除";
      delBtn.onclick = () => {
        draftProfile.alerts.splice(idx, 1);
        renderAlertsList();
      };

      line1.append(chk, idInp, whenTxt, mSel, geTxt, gteInp, prioTxt, prioInp, delBtn);

      const line2 = document.createElement("div");
      line2.className = "rule-line";

      const thenTxt = document.createElement("span");
      thenTxt.textContent = "切换姿态";

      const animSel = document.createElement("select");
      for (const st of STATE_OPTIONS) {
        const o = document.createElement("option");
        o.value = st;
        o.textContent = (STATE_LABELS[st] || st) + " (" + st + ")";
        animSel.appendChild(o);
      }
      animSel.value = a.anim;
      animSel.onchange = () => { a.anim = animSel.value; };

      const propTxt = document.createElement("span");
      propTxt.textContent = "+ 道具";

      const propSel = document.createElement("select");
      fillPropSelect(propSel, a.prop);
      propSel.onchange = () => { a.prop = propSel.value; };

      const debTxt1 = document.createElement("span");
      debTxt1.textContent = "连续";

      const enterInp = document.createElement("input");
      enterInp.type = "number";
      enterInp.min = "1";
      enterInp.max = "10";
      enterInp.value = String(a.enter);
      enterInp.oninput = () => { a.enter = Math.max(1, parseInt(enterInp.value, 10) || 2); };

      const debTxt2 = document.createElement("span");
      debTxt2.textContent = "次触发 /";

      const exitInp = document.createElement("input");
      exitInp.type = "number";
      exitInp.min = "1";
      exitInp.max = "20";
      exitInp.value = String(a.exit);
      exitInp.oninput = () => { a.exit = Math.max(1, parseInt(exitInp.value, 10) || 5); };

      const debTxt3 = document.createElement("span");
      debTxt3.textContent = "次恢复";

      line2.append(thenTxt, animSel, propTxt, propSel, debTxt1, enterInp, debTxt2, exitInp, debTxt3);
      card.append(line1, line2);
      list.appendChild(card);
    });
  }

  function renderRotationSlots() {
    const list = document.getElementById("rot-slots-list");
    list.innerHTML = "";
    const slots = draftProfile.tray_rotation_slots || [];
    slots.forEach((s, idx) => {
      const card = document.createElement("div");
      card.className = "rule-card";

      const line = document.createElement("div");
      line.className = "rule-line";

      const lblInp = document.createElement("input");
      lblInp.type = "text";
      lblInp.value = s.label;
      lblInp.oninput = () => { s.label = lblInp.value; };

      const bmTxt = document.createElement("span");
      bmTxt.textContent = "动作:";
      const bm = document.createElement("select");
      fillMetricSelect(bm, false, s.body_anim.metric);
      bm.onchange = () => { s.body_anim.metric = bm.value; };

      const pmTxt = document.createElement("span");
      pmTxt.textContent = "道具指标:";
      const pm = document.createElement("select");
      fillMetricSelect(pm, false, s.held_prop.metric);
      pm.onchange = () => { s.held_prop.metric = pm.value; };

      const pfbTxt = document.createElement("span");
      pfbTxt.textContent = "替补:";
      const pfb = document.createElement("select");
      fillMetricSelect(pfb, true, s.held_prop.fallback || "");
      pfb.onchange = () => { s.held_prop.fallback = pfb.value || null; };

      const pr = document.createElement("select");
      fillPropSelect(pr, s.held_prop.prop);
      pr.onchange = () => { s.held_prop.prop = pr.value; };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = "删";
      delBtn.disabled = slots.length <= 1;
      delBtn.onclick = () => {
        if (slots.length <= 1) return;
        slots.splice(idx, 1);
        renderRotationSlots();
      };

      line.append(lblInp, bmTxt, bm, pmTxt, pm, pfbTxt, pfb, pr, delBtn);
      card.appendChild(line);
      list.appendChild(card);
    });
  }

  function collectDraftProfile() {
    draftProfile.id = "custom";
    draftProfile.name = "自定义配置";
    draftProfile.tray_mode = document.getElementById("bind-tray-mode").value;
    draftProfile.rotation_interval_sec = parseFloat(document.getElementById("bind-rot-interval").value) || 5.0;
    draftProfile.pinned_state = document.getElementById("bind-pinned-state").value;
    draftProfile.pinned_prop = document.getElementById("bind-pinned-prop").value;

    const b = draftProfile.tray_bindings.body_anim;
    b.metric = document.getElementById("body-metric").value;
    b.fallback = document.getElementById("body-fallback").value || null;
    b.levels = [
      parseFloat(document.getElementById("body-lvl0").value) || 30,
      parseFloat(document.getElementById("body-lvl1").value) || 70
    ];
    b.fps_range = [
      parseFloat(document.getElementById("body-fps0").value) || 0.5,
      parseFloat(document.getElementById("body-fps1").value) || 4.0
    ];

    const m = draftProfile.tray_bindings.mood_tint;
    m.enabled = document.getElementById("mood-enabled").checked;
    m.metric = document.getElementById("mood-metric").value;
    m.fallback = document.getElementById("mood-fallback").value || null;
    m.levels = [
      parseFloat(document.getElementById("mood-lvl0").value) || 65,
      parseFloat(document.getElementById("mood-lvl1").value) || 80
    ];

    const pr = draftProfile.tray_bindings.held_prop;
    pr.enabled = document.getElementById("prop-enabled").checked;
    pr.metric = document.getElementById("prop-metric").value;
    pr.fallback = document.getElementById("prop-fallback").value || null;
    pr.prop = document.getElementById("prop-id").value;
    pr.driver = document.getElementById("prop-driver").value;
    return draftProfile;
  }

  function renderGlobalAndDev(data) {
    document.getElementById("hdr-subline").textContent =
      "当前皮肤：" + data.active_pack.name + " · 方案：" + data.binding_profile.name;

    const autoChk = document.getElementById("chk-autostart");
    if (document.activeElement !== autoChk) {
      autoChk.checked = Boolean(data.autostart_enabled);
    }
    document.getElementById("btn-pause").textContent = data.paused ? "恢复动画" : "暂停动画";

    const simActive = Boolean(data.simulation && data.simulation.enabled);
    document.getElementById("sim-warning-banner").classList.toggle("hidden", !simActive);
    if (simDraft) {
      simDraft.enabled = simActive;
      document.getElementById("sim-enabled").checked = simActive;
    }

    const badgesEl = document.getElementById("hysteresis-badges");
    badgesEl.innerHTML = "";
    for (const [id, ch] of Object.entries(data.channels || {})) {
      const span = document.createElement("span");
      span.className = "badge" + (ch.active ? " active" : "");
      span.textContent = id + (ch.active ? " 触发中" : "") + " [" + ch.enter_count + "/" + ch.exit_count + "]";
      badgesEl.appendChild(span);
    }

    document.getElementById("packs-dir-path").textContent = data.user_packs_dir || data.packs_dir;
    const diag = data.snapshot
      ? { capabilities: data.snapshot.capabilities, diagnostics: data.snapshot.diagnostics }
      : { info: "等待首次采样" };
    document.getElementById("diag-json").textContent = JSON.stringify(diag, null, 2);
  }

  async function refreshAll(updateEditor) {
    if (!updateEditor && refreshInFlight) return;
    const startEpoch = mutationEpoch;
    refreshInFlight = true;
    try {
      const data = await invoke("get_full_state");
      if (!updateEditor && startEpoch !== mutationEpoch) {
        return;
      }
      stateCache = data;
      renderGlobalAndDev(data);
      renderSimpleMode(data);
      renderSimulationControls(data.simulation);
      if (updateEditor) {
        renderBindingsEditor(data);
      }
      await ensurePreviewFrames(data.resolved, data.active_pack.id);
    } catch (err) {
      console.error("refreshAll failed:", err);
    } finally {
      refreshInFlight = false;
    }
  }

  async function saveQuickProfileChange(mutator, toastMsg) {
    if (!stateCache) return;
    mutationEpoch++;
    const toast = document.getElementById("simple-save-toast");
    toast.textContent = "正在应用...";
    try {
      const next = JSON.parse(JSON.stringify(stateCache.binding_profile));
      next.id = "custom";
      next.name = "自定义配置";
      mutator(next);
      await invoke("save_binding_profile", { profile: next });
      draftProfile = null;
      await refreshAll(true);
      toast.textContent = toastMsg || "已自动保存生效";
    } catch (err) {
      toast.textContent = "保存失败：" + String(err);
    }
  }

  // ==================== EVENT WIRING ====================
  document.getElementById("btn-mode-simple").onclick = () => setUiMode("simple");
  document.getElementById("btn-mode-advanced").onclick = () => setUiMode("advanced");

  document.getElementById("btn-exit-sim").onclick = async () => {
    mutationEpoch++;
    if (simDraft) simDraft.enabled = false;
    await invoke("set_simulation", { enabled: false, metrics: null });
    await refreshAll(false);
  };

  document.getElementById("btn-theme-toggle").onclick = (e) => {
    const stage = document.getElementById("tray-stage");
    const toLight = stage.classList.contains("dark");
    stage.classList.toggle("dark", !toLight);
    stage.classList.toggle("light", toLight);
    e.target.textContent = toLight ? "切换深色" : "切换浅色";
  };

  document.getElementById("btn-pause").onclick = async () => {
    mutationEpoch++;
    await invoke("toggle_pause");
    await refreshAll(false);
    scheduleNextPreviewTick();
  };

  document.getElementById("chk-autostart").onchange = async (e) => {
    const chk = e.target;
    mutationEpoch++;
    try {
      const actual = await invoke("set_autostart", { enabled: chk.checked });
      chk.checked = Boolean(actual);
    } catch (err) {
      chk.checked = !chk.checked;
      document.getElementById("pack-import-toast").textContent = "自启设置失败：" + String(err);
    }
  };

  // Simple Mode quick controls (auto-save)
  document.getElementById("simple-body-metric").onchange = (e) => {
    const metric = e.target.value;
    void saveQuickProfileChange((p) => {
      p.tray_bindings.body_anim.metric = metric;
      p.tray_bindings.body_anim.fallback = metric === "mem.usage" ? "cpu.usage" : "mem.usage";
      if (metric === "net.speed") {
        p.tray_bindings.body_anim.levels = [5, 30];
      } else {
        p.tray_bindings.body_anim.levels = [30, 70];
      }
      if (p.tray_mode === "PINNED") {
        p.tray_mode = "AUTO_PARALLEL";
      }
    }, "动作规则已自动保存");
  };

  document.getElementById("simple-mood-metric").onchange = (e) => {
    const metric = e.target.value;
    void saveQuickProfileChange((p) => {
      if (!metric) {
        p.tray_bindings.mood_tint.enabled = false;
      } else {
        p.tray_bindings.mood_tint.enabled = true;
        p.tray_bindings.mood_tint.metric = metric;
        if (metric === "temp.cpu" || metric === "temp.gpu") {
          p.tray_bindings.mood_tint.levels = [65, 80];
          p.tray_bindings.mood_tint.fallback = "cpu.usage";
        } else {
          p.tray_bindings.mood_tint.levels = [50, 82];
          p.tray_bindings.mood_tint.fallback = null;
        }
      }
    }, metric ? "颜色跟随已自动保存" : "已关闭温度染色");
  };

  document.getElementById("btn-reset-scene-override").onclick = async () => {
    if (!stateCache || !stateCache.active_pack) return;
    mutationEpoch++;
    const toast = document.getElementById("scene-save-toast");
    try {
      await invoke("reset_scene_override", { packId: stateCache.active_pack.id });
      lastSceneSig = "";
      await refreshAll(false);
      toast.textContent = "已恢复场景默认绑定";
    } catch (err) {
      toast.textContent = "恢复失败：" + String(err);
    }
  };

  document.getElementById("simple-prop").onchange = (e) => {
    const propId = e.target.value;
    void saveQuickProfileChange((p) => {
      if (propId === "builtin:none") {
        p.tray_bindings.held_prop.enabled = false;
        p.tray_bindings.held_prop.prop = "builtin:none";
      } else {
        const presetCfg = QUICK_PROP_CONFIGS[propId];
        p.tray_bindings.held_prop.enabled = true;
        p.tray_bindings.held_prop.prop = propId;
        if (presetCfg) {
          p.tray_bindings.held_prop.metric = presetCfg.metric;
          p.tray_bindings.held_prop.fallback = presetCfg.fallback;
          p.tray_bindings.held_prop.driver = presetCfg.driver;
          p.tray_bindings.held_prop.levels = presetCfg.levels.slice();
        }
        p.tray_mode = "AUTO_PARALLEL";
      }
    }, "手持道具已自动保存");
  };

  document.getElementById("simple-hot-alert").onchange = (e) => {
    const enabled = e.target.checked;
    void saveQuickProfileChange((p) => {
      p.tray_bindings.mood_tint.enabled = enabled;
      for (const a of p.alerts || []) {
        if (a.metric === "temp.cpu" || a.metric === "temp.gpu") {
          a.enabled = enabled;
        }
      }
    }, enabled ? "已开启高温变红提醒" : "已关闭高温变红提醒");
  };

  async function savePetConfigUpdate(mutator, toastMsg) {
    if (!stateCache || !stateCache.pet_config) return;
    mutationEpoch++;
    const toast = document.getElementById("pet-save-toast");
    toast.textContent = "正在应用...";
    try {
      const next = JSON.parse(JSON.stringify(stateCache.pet_config));
      mutator(next);
      const updated = await invoke("update_pet_config", { petConfig: next });
      stateCache.pet_config = updated;
      await refreshAll(false);
      toast.textContent = toastMsg || "已保存生效";
    } catch (err) {
      toast.textContent = "保存失败：" + String(err);
    }
  }

  document.getElementById("pet-enabled").onchange = (e) => {
    const enabled = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.enabled = enabled; }, enabled ? "已显示桌面悬浮小灵" : "已隐藏悬浮小灵");
  };

  document.getElementById("pet-size").onchange = (e) => {
    const size = parseInt(e.target.value, 10) || 64;
    void savePetConfigUpdate((pc) => { pc.size_px = size; }, "已调整小灵尺寸为 " + size + "px");
  };

  document.getElementById("pet-show-metrics").onchange = (e) => {
    const show = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.show_metrics = show; }, show ? "已开启底部多指标读数" : "已隐藏底部读数");
  };

  document.getElementById("pet-click-through").onchange = (e) => {
    const lock = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.click_through = lock; }, lock ? "已锁定并开启鼠标穿透" : "已解除穿透（可拖拽位置）");
  };

  document.getElementById("btn-pet-reset-pos").onclick = async () => {
    mutationEpoch++;
    const toast = document.getElementById("pet-save-toast");
    try {
      const updated = await invoke("reset_pet_position");
      if (stateCache) stateCache.pet_config = updated;
      toast.textContent = "小灵已回到屏幕右下角";
    } catch (err) {
      toast.textContent = "复位失败：" + String(err);
    }
  };

  // Skins & import
  document.getElementById("pack-zip-input").onchange = async (e) => {
    const input = e.target;
    const file = input.files && input.files[0];
    if (!file) return;
    mutationEpoch++;
    const toast = document.getElementById("pack-import-toast");
    toast.textContent = "正在导入 " + file.name + "...";
    try {
      const buf = await file.arrayBuffer();
      const bytes = Array.from(new Uint8Array(buf));
      const applyDefaultBindings = document.getElementById("chk-apply-pack-bindings").checked;
      const summary = await invoke("import_pack_zip", {
        filename: file.name,
        bytes,
        applyDefaultBindings
      });
      previewKey = "";
      if (applyDefaultBindings) draftProfile = null;
      await refreshAll(true);
      toast.textContent = "已导入并启用：" + summary.name;
    } catch (err) {
      toast.textContent = "导入失败：" + String(err);
    } finally {
      input.value = "";
    }
  };

  document.getElementById("btn-apply-pack-bindings").onclick = async () => {
    mutationEpoch++;
    const toast = document.getElementById("pack-import-toast");
    try {
      await invoke("apply_pack_default_bindings");
      draftProfile = null;
      await refreshAll(true);
      toast.textContent = "已恢复当前皮肤默认显示方案";
    } catch (err) {
      toast.textContent = "应用失败：" + String(err);
    }
  };

  document.getElementById("btn-rescan-packs").onclick = async () => {
    mutationEpoch++;
    await invoke("reload_packs");
    previewKey = "";
    await refreshAll(true);
    document.getElementById("pack-import-toast").textContent = "皮肤列表已刷新";
  };

  document.getElementById("btn-open-packs").onclick = async () => {
    await invoke("open_packs_folder");
  };

  // Advanced Mode actions
  document.getElementById("bind-tray-mode").onchange = updateConditionalModeFields;

  document.getElementById("btn-add-alert").onclick = () => {
    if (!draftProfile) return;
    draftProfile.alerts.push({
      id: "custom_alert_" + (draftProfile.alerts.length + 1),
      enabled: true,
      metric: "mem.usage",
      fallback: null,
      gte: 90,
      enter: 2,
      exit: 5,
      anim: "intense",
      prop: "builtin:alert",
      priority: draftProfile.alerts.length + 1
    });
    renderAlertsList();
  };

  document.getElementById("btn-add-rot-slot").onclick = () => {
    if (!draftProfile) return;
    draftProfile.tray_rotation_slots.push({
      label: "槽位 " + (draftProfile.tray_rotation_slots.length + 1),
      body_anim: {
        metric: "cpu.usage",
        fallback: null,
        driver: "rate",
        levels: [30, 70],
        fps_range: [0.5, 4.0]
      },
      held_prop: {
        enabled: true,
        metric: "mem.usage",
        fallback: null,
        prop: "builtin:mem_bar",
        driver: "level",
        levels: [50, 80, 92]
      }
    });
    renderRotationSlots();
  };

  document.getElementById("btn-save-bindings").onclick = async () => {
    mutationEpoch++;
    const toast = document.getElementById("save-toast");
    try {
      const profile = collectDraftProfile();
      await invoke("save_binding_profile", { profile });
      draftProfile = null;
      await refreshAll(true);
      toast.textContent = "高级配置已保存并热生效";
    } catch (err) {
      toast.textContent = "保存失败：" + String(err);
    }
  };

  setUiMode(uiMode);
  void refreshAll(true);
  setInterval(() => void refreshAll(false), 1000);
})();
