(function () {
  const UI_MODE_STORAGE_KEY = "pacespirit_ui_mode_v2";
  const I18N = window.PaceSpiritI18n;
  const t = I18N.t;

  const METRIC_OPTIONS = [
    { key: "cpu.usage", max: 100, step: 1, unit: "%" },
    { key: "mem.usage", max: 100, step: 1, unit: "%" },
    { key: "gpu.usage", max: 100, step: 1, unit: "%" },
    { key: "disk.usage", max: 100, step: 1, unit: "%" },
    { key: "net.speed", max: 100, step: 0.5, unit: "Mbps" },
    { key: "temp.cpu", max: 110, step: 1, unit: "°C" },
    { key: "temp.gpu", max: 110, step: 1, unit: "°C" },
    { key: "fan.rpm", max: 5000, step: 100, unit: "rpm" },
    { key: "battery.level", max: 100, step: 1, unit: "%" }
  ];

  const QUICK_PROP_CONFIGS = {
    "builtin:mem_bar": { metric: "mem.usage", fallback: null, driver: "level", levels: [50, 80, 92] },
    "builtin:windmill": { metric: "fan.rpm", fallback: "cpu.usage", driver: "rate", levels: [1500, 2500, 3500] },
    "builtin:thermometer": { metric: "temp.cpu", fallback: "cpu.usage", driver: "level", levels: [55, 70, 80] },
    "builtin:bolt": { metric: "net.speed", fallback: "gpu.usage", driver: "rate", levels: [5, 30, 80] },
    "builtin:disk": { metric: "disk.usage", fallback: "mem.usage", driver: "rate", levels: [30, 70] },
    "builtin:battery": { metric: "battery.level", fallback: "mem.usage", driver: "level", levels: [30, 60, 85] },
    "builtin:none": { metric: "mem.usage", fallback: null, driver: "none", levels: [50, 80, 92] }
  };

  const TINT_PALETTE_IDS = [
    "none",
    "thermal",
    "cool_blue",
    "neon_purple",
    "alert_red",
    "eco_green",
    "custom"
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

  function syncThemeButtonLabel() {
    const stage = document.getElementById("tray-stage");
    const btn = document.getElementById("btn-theme-toggle");
    if (!stage || !btn) return;
    btn.textContent = stage.classList.contains("dark") ? t("preview.toLight") : t("preview.toDark");
  }

  function syncRotationIntervalOptionLabels() {
    const sel = document.getElementById("bind-rot-interval");
    if (!sel) return;
    sel.querySelectorAll("option[data-rot-sec]").forEach((opt) => {
      opt.textContent = t("adv.rotSec", { sec: opt.getAttribute("data-rot-sec") });
    });
  }

  function applyLanguageUi(lang, persistToBackend) {
    const normalized = I18N.setLang(lang);
    document.getElementById("btn-lang-zh").classList.toggle("active", normalized === "zh-CN");
    document.getElementById("btn-lang-en").classList.toggle("active", normalized === "en-US");

    I18N.applyDomTranslations(document);
    syncThemeButtonLabel();
    syncRotationIntervalOptionLabels();

    lastPresetsSigs = {};
    lastPacksSig = "";
    lastSceneSig = "";

    if (stateCache) {
      stateCache.language = normalized;
      renderGlobalAndDev(stateCache);
      renderSimpleMode(stateCache);
      renderSimulationControls(stateCache.simulation, true);
      if (uiMode === "advanced" || draftProfile) {
        renderBindingsEditor(stateCache);
      }
    }

    if (persistToBackend) {
      mutationEpoch++;
      void invoke("set_language", { language: normalized }).catch((err) => {
        console.error("set_language failed:", err);
      });
    }
  }

  function propDisplayName(propId) {
    return I18N.propLabel(propId, propId);
  }

  function fillMetricSelect(selectEl, allowNone, selectedVal) {
    selectEl.innerHTML = "";
    if (allowNone) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = t("adv.noFallback");
      selectEl.appendChild(opt);
    }
    for (const m of METRIC_OPTIONS) {
      const opt = document.createElement("option");
      opt.value = m.key;
      opt.textContent = I18N.metricLabel(m.key);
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
      out.push({ id: b.id, label: I18N.propLabel(b.id, b.label) });
    }
    for (const p of packProps) {
      if (!seen.has(p) && !seen.has("builtin:" + p) && p !== "none") {
        seen.add(p);
        out.push({ id: p, label: t("prop.packPrefix", { id: p }) });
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

    const stateTxt = I18N.stateLabel(res.state);
    const propTxt = propDisplayName(res.prop);
    const moodTxt = I18N.moodLabel(res.mood_tint);
    const noProp = !res.prop || res.prop === "none" || res.prop === "builtin:none";
    const statusText = noProp
      ? stateTxt
      : t("preview.statusWithProp", { state: stateTxt, prop: propTxt });

    document.getElementById("simple-status-line").textContent = statusText;
    document.getElementById("simple-fps-line").textContent = t("preview.fpsLine", {
      fps: res.target_fps.toFixed(1),
      mood: moodTxt ? " · " + moodTxt : ""
    });

    document.getElementById("adv-status-line").textContent = statusText;
    document.getElementById("adv-fps-line").textContent = t("preview.advFpsLine", {
      fps: res.target_fps.toFixed(1),
      desc: I18N.localizeStatusDesc(res.status_desc)
    });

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
      nameSpan.textContent = I18N.metricShortLabel(meta.key);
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
      availNote.textContent = t("metrics.sampling");
    } else if (hiddenCount > 0) {
      availNote.textContent = t("metrics.hiddenSensors", { count: hiddenCount });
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
      I18N.getLang() + "|" +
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
        badge.textContent = p.source_kind === "zip" ? t("skins.badgeZip") : t("skins.badgeBuiltin");
        titleRow.append(strong, badge);

        const metaDiv = document.createElement("div");
        metaDiv.className = "pack-meta";
        metaDiv.textContent = t("skins.author", { author: p.author });
        info.append(titleRow, metaDiv);

        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn btn-xs" + (isActive ? " btn-primary" : "");
        btn.textContent = isActive ? t("skins.inUse") : t("skins.switch");
        btn.onclick = async () => {
          mutationEpoch++;
          try {
            await invoke("select_pack", { packPath: p.path });
            previewKey = "";
            await refreshAll(true);
            document.getElementById("pack-import-toast").textContent = t("toast.switchedPack", { name: p.name });
          } catch (err) {
            document.getElementById("pack-import-toast").textContent = t("toast.switchFailed", { err: String(err) });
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
    toast.textContent = t("toast.applying");
    try {
      await invoke("save_scene_override", { packId, overrideCfg: ovDraft });
      lastSceneSig = "";
      await refreshAll(false);
      toast.textContent = toastMsg || t("toast.saved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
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
      I18N.getLang() + "|" +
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
        void pushSceneOverride(packId, next, t("toast.sceneCompositeSaved"));
      };
      const span = document.createElement("span");
      span.textContent = t("scene.compPrefix") + rule.name + (triggered ? t("scene.compTriggered") : "");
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
        void pushSceneOverride(packId, next, t("toast.sceneLayerEnabled"));
      };
      const nameSpan = document.createElement("span");
      nameSpan.textContent = layer.name;
      enLbl.append(enChk, nameSpan);

      const mSel = document.createElement("select");
      mSel.title = t("scene.layerMetricTitle");
      const constOpt = document.createElement("option");
      constOpt.value = "";
      constOpt.textContent = t("scene.layerMetricNone");
      mSel.appendChild(constOpt);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = t("scene.layerMetricFollow", { metric: I18N.metricShortLabel(m.key) });
        mSel.appendChild(o);
      }
      mSel.value = effMetric || "";
      mSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          metric: mSel.value || null
        });
        void pushSceneOverride(packId, next, t("toast.sceneMetricSaved"));
      };

      const gteInp = document.createElement("input");
      gteInp.type = "number";
      gteInp.step = "1";
      gteInp.placeholder = t("scene.layerGtePlaceholder");
      gteInp.title = t("scene.layerGteTitle");
      gteInp.value = effVisGte !== null && effVisGte !== undefined ? String(effVisGte) : "";
      gteInp.onchange = () => {
        const raw = gteInp.value.trim();
        const val = raw === "" ? null : parseFloat(raw);
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          visible_gte: Number.isFinite(val) ? val : null
        });
        void pushSceneOverride(packId, next, t("toast.sceneGteSaved"));
      };

      const tmSel = document.createElement("select");
      tmSel.title = t("scene.layerTintTitle");
      const tmNone = document.createElement("option");
      tmNone.value = "";
      tmNone.textContent = t("scene.layerTintFollowPrimary");
      tmSel.appendChild(tmNone);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = t("scene.layerTintFollow", { metric: I18N.metricShortLabel(m.key) });
        tmSel.appendChild(o);
      }
      tmSel.value = effTintMetric || "";
      tmSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          tint_metric: tmSel.value || null
        });
        void pushSceneOverride(packId, next, t("toast.sceneTintMetricSaved"));
      };

      const palSel = document.createElement("select");
      palSel.title = t("scene.layerPaletteTitle");
      for (const pid of TINT_PALETTE_IDS) {
        const o = document.createElement("option");
        o.value = pid;
        o.textContent = I18N.tintPaletteLabel(pid);
        palSel.appendChild(o);
      }
      palSel.value = effPalette || "none";
      palSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
          tint_palette: palSel.value
        });
        void pushSceneOverride(packId, next, t("toast.scenePaletteSaved"));
      };

      row.append(enLbl, mSel, gteInp, tmSel, palSel);
      layersWrap.appendChild(row);
    }
  }

  function renderPresetCards(container, data, toastId, sigKey) {
    const sig =
      I18N.getLang() + "|" +
      data.binding_profile.id + "|" + data.presets.map((p) => p.id + ":" + p.name).join(",");
    if (lastPresetsSigs[sigKey] === sig) return;
    lastPresetsSigs[sigKey] = sig;

    container.innerHTML = "";
    for (const p of data.presets) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "preset-card" + (data.binding_profile.id === p.id ? " active" : "");

      const displayName = I18N.presetName(p.id, p.name);
      const title = document.createElement("div");
      title.className = "p-title";
      title.textContent = displayName;

      const desc = document.createElement("div");
      desc.className = "p-desc";
      desc.textContent = I18N.presetDesc(p.id, p.tray_mode);

      btn.append(title, desc);
      btn.onclick = async () => {
        mutationEpoch++;
        try {
          await invoke("apply_preset", { presetId: p.id });
          draftProfile = null;
          await refreshAll(true);
          const toast = document.getElementById(toastId);
          if (toast) toast.textContent = t("toast.switchedPreset", { name: displayName });
        } catch (err) {
          const toast = document.getElementById(toastId);
          if (toast) toast.textContent = t("toast.switchFailed", { err: String(err) });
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

  function renderSimulationControls(sim, forceRebuild) {
    if (simDraft && !forceRebuild) return;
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
      lbl.textContent = I18N.metricShortLabel(meta.key);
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
      availSpan.textContent = t("adv.simSensorAvail");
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
      chk.title = t("adv.alertEnableTitle");
      chk.onchange = () => { a.enabled = chk.checked; };

      const idInp = document.createElement("input");
      idInp.type = "text";
      idInp.value = a.id;
      idInp.title = t("adv.alertIdTitle");
      idInp.oninput = () => { a.id = idInp.value; };

      const whenTxt = document.createElement("span");
      whenTxt.textContent = t("adv.alertWhen");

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
      prioTxt.textContent = t("adv.alertPriority");

      const prioInp = document.createElement("input");
      prioInp.type = "number";
      prioInp.min = "1";
      prioInp.max = "99";
      prioInp.value = String(a.priority);
      prioInp.oninput = () => { a.priority = parseInt(prioInp.value, 10) || 1; };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = t("adv.delete");
      delBtn.onclick = () => {
        draftProfile.alerts.splice(idx, 1);
        renderAlertsList();
      };

      line1.append(chk, idInp, whenTxt, mSel, geTxt, gteInp, prioTxt, prioInp, delBtn);

      const line2 = document.createElement("div");
      line2.className = "rule-line";

      const thenTxt = document.createElement("span");
      thenTxt.textContent = t("adv.alertThen");

      const animSel = document.createElement("select");
      for (const st of STATE_OPTIONS) {
        const o = document.createElement("option");
        o.value = st;
        o.textContent = I18N.stateLabel(st) + " (" + st + ")";
        animSel.appendChild(o);
      }
      animSel.value = a.anim;
      animSel.onchange = () => { a.anim = animSel.value; };

      const propTxt = document.createElement("span");
      propTxt.textContent = t("adv.alertPlusProp");

      const propSel = document.createElement("select");
      fillPropSelect(propSel, a.prop);
      propSel.onchange = () => { a.prop = propSel.value; };

      const debTxt1 = document.createElement("span");
      debTxt1.textContent = t("adv.alertConsec");

      const enterInp = document.createElement("input");
      enterInp.type = "number";
      enterInp.min = "1";
      enterInp.max = "10";
      enterInp.value = String(a.enter);
      enterInp.oninput = () => { a.enter = Math.max(1, parseInt(enterInp.value, 10) || 2); };

      const debTxt2 = document.createElement("span");
      debTxt2.textContent = t("adv.alertEnterSuffix");

      const exitInp = document.createElement("input");
      exitInp.type = "number";
      exitInp.min = "1";
      exitInp.max = "20";
      exitInp.value = String(a.exit);
      exitInp.oninput = () => { a.exit = Math.max(1, parseInt(exitInp.value, 10) || 5); };

      const debTxt3 = document.createElement("span");
      debTxt3.textContent = t("adv.alertExitSuffix");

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
      bmTxt.textContent = t("adv.slotBody");
      const bm = document.createElement("select");
      fillMetricSelect(bm, false, s.body_anim.metric);
      bm.onchange = () => { s.body_anim.metric = bm.value; };

      const pmTxt = document.createElement("span");
      pmTxt.textContent = t("adv.slotPropMetric");
      const pm = document.createElement("select");
      fillMetricSelect(pm, false, s.held_prop.metric);
      pm.onchange = () => { s.held_prop.metric = pm.value; };

      const pfbTxt = document.createElement("span");
      pfbTxt.textContent = t("adv.slotFallback");
      const pfb = document.createElement("select");
      fillMetricSelect(pfb, true, s.held_prop.fallback || "");
      pfb.onchange = () => { s.held_prop.fallback = pfb.value || null; };

      const pr = document.createElement("select");
      fillPropSelect(pr, s.held_prop.prop);
      pr.onchange = () => { s.held_prop.prop = pr.value; };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-xs btn-danger";
      delBtn.textContent = t("adv.deleteShort");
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
    draftProfile.name = t("preset.custom.name");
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
    const profileLabel = I18N.presetName(data.binding_profile.id, data.binding_profile.name);
    document.getElementById("hdr-subline").textContent = t("hdr.subline", {
      pack: data.active_pack.name,
      profile: profileLabel
    });

    const autoChk = document.getElementById("chk-autostart");
    if (document.activeElement !== autoChk) {
      autoChk.checked = Boolean(data.autostart_enabled);
    }
    document.getElementById("btn-pause").textContent = data.paused ? t("hdr.resume") : t("hdr.pause");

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
      span.textContent = id + (ch.active ? t("adv.badgeActive") : "") + " [" + ch.enter_count + "/" + ch.exit_count + "]";
      badgesEl.appendChild(span);
    }

    document.getElementById("packs-dir-path").textContent = data.user_packs_dir || data.packs_dir;
    const diag = data.snapshot
      ? { capabilities: data.snapshot.capabilities, diagnostics: data.snapshot.diagnostics }
      : { info: t("adv.diagWaiting") };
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
      if (data.language && I18N.normalizeLang(data.language) !== I18N.getLang()) {
        applyLanguageUi(data.language, false);
      }
      renderGlobalAndDev(data);
      renderSimpleMode(data);
      renderSimulationControls(data.simulation, false);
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
    toast.textContent = t("toast.applying");
    try {
      const next = JSON.parse(JSON.stringify(stateCache.binding_profile));
      next.id = "custom";
      next.name = t("preset.custom.name");
      mutator(next);
      await invoke("save_binding_profile", { profile: next });
      draftProfile = null;
      await refreshAll(true);
      toast.textContent = toastMsg || t("toast.autoSaved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  }

  // ==================== EVENT WIRING ====================
  document.getElementById("btn-lang-zh").onclick = () => applyLanguageUi("zh-CN", true);
  document.getElementById("btn-lang-en").onclick = () => applyLanguageUi("en-US", true);
  document.getElementById("btn-mode-simple").onclick = () => setUiMode("simple");
  document.getElementById("btn-mode-advanced").onclick = () => setUiMode("advanced");

  document.getElementById("btn-exit-sim").onclick = async () => {
    mutationEpoch++;
    if (simDraft) simDraft.enabled = false;
    await invoke("set_simulation", { enabled: false, metrics: null });
    await refreshAll(false);
  };

  document.getElementById("btn-theme-toggle").onclick = () => {
    const stage = document.getElementById("tray-stage");
    const toLight = stage.classList.contains("dark");
    stage.classList.toggle("dark", !toLight);
    stage.classList.toggle("light", toLight);
    syncThemeButtonLabel();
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
      document.getElementById("pack-import-toast").textContent = t("toast.autostartFailed", { err: String(err) });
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
    }, t("toast.bodySaved"));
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
    }, metric ? t("toast.moodSaved") : t("toast.moodDisabled"));
  };

  document.getElementById("btn-reset-scene-override").onclick = async () => {
    if (!stateCache || !stateCache.active_pack) return;
    mutationEpoch++;
    const toast = document.getElementById("scene-save-toast");
    try {
      await invoke("reset_scene_override", { packId: stateCache.active_pack.id });
      lastSceneSig = "";
      await refreshAll(false);
      toast.textContent = t("toast.sceneReset");
    } catch (err) {
      toast.textContent = t("toast.resetFailed", { err: String(err) });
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
    }, t("toast.propSaved"));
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
    }, enabled ? t("toast.hotAlertOn") : t("toast.hotAlertOff"));
  };

  async function savePetConfigUpdate(mutator, toastMsg) {
    if (!stateCache || !stateCache.pet_config) return;
    mutationEpoch++;
    const toast = document.getElementById("pet-save-toast");
    toast.textContent = t("toast.applying");
    try {
      const next = JSON.parse(JSON.stringify(stateCache.pet_config));
      mutator(next);
      const updated = await invoke("update_pet_config", { petConfig: next });
      stateCache.pet_config = updated;
      await refreshAll(false);
      toast.textContent = toastMsg || t("toast.saved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  }

  document.getElementById("pet-enabled").onchange = (e) => {
    const enabled = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.enabled = enabled; }, enabled ? t("toast.petShown") : t("toast.petHidden"));
  };

  document.getElementById("pet-size").onchange = (e) => {
    const size = parseInt(e.target.value, 10) || 64;
    void savePetConfigUpdate((pc) => { pc.size_px = size; }, t("toast.petSizeChanged", { size }));
  };

  document.getElementById("pet-show-metrics").onchange = (e) => {
    const show = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.show_metrics = show; }, show ? t("toast.petMetricsOn") : t("toast.petMetricsOff"));
  };

  document.getElementById("pet-click-through").onchange = (e) => {
    const lock = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.click_through = lock; }, lock ? t("toast.petLocked") : t("toast.petUnlocked"));
  };

  document.getElementById("btn-pet-reset-pos").onclick = async () => {
    mutationEpoch++;
    const toast = document.getElementById("pet-save-toast");
    try {
      const updated = await invoke("reset_pet_position");
      if (stateCache) stateCache.pet_config = updated;
      toast.textContent = t("toast.petReset");
    } catch (err) {
      toast.textContent = t("toast.resetFailed", { err: String(err) });
    }
  };

  // Skins & import
  document.getElementById("pack-zip-input").onchange = async (e) => {
    const input = e.target;
    const file = input.files && input.files[0];
    if (!file) return;
    mutationEpoch++;
    const toast = document.getElementById("pack-import-toast");
    toast.textContent = t("toast.importing", { name: file.name });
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
      toast.textContent = t("toast.imported", { name: summary.name });
    } catch (err) {
      toast.textContent = t("toast.importFailed", { err: String(err) });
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
      toast.textContent = t("toast.restoredPackBindings");
    } catch (err) {
      toast.textContent = t("toast.applyFailed", { err: String(err) });
    }
  };

  document.getElementById("btn-rescan-packs").onclick = async () => {
    mutationEpoch++;
    await invoke("reload_packs");
    previewKey = "";
    await refreshAll(true);
    document.getElementById("pack-import-toast").textContent = t("toast.packsRefreshed");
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
      label: t("adv.slotPrefix", { n: draftProfile.tray_rotation_slots.length + 1 }),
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
      toast.textContent = t("toast.advSaved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  };

  applyLanguageUi(I18N.getLang(), false);
  setUiMode(uiMode);
  void refreshAll(true);
  setInterval(() => void refreshAll(false), 1000);
})();
