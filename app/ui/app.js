(function () {
  const I18N = window.PulseSpriteI18n;
  const t = I18N.t;

  const METRIC_OPTIONS = [
    { key: "cpu.usage", max: 100, step: 1, unit: "%" },
    { key: "mem.usage", max: 100, step: 1, unit: "%" },
    { key: "gpu.usage", max: 100, step: 1, unit: "%" },
    { key: "disk.usage", max: 100, step: 1, unit: "%" },
    { key: "net.speed", max: 100, step: 0.5, unit: "Mbps" },
    { key: "temp.cpu", max: 110, step: 1, unit: "°C" },
    { key: "temp.gpu", max: 110, step: 1, unit: "°C" },
    { key: "fan.cpu", max: 5000, step: 100, unit: "rpm" },
    { key: "fan.sys", max: 5000, step: 100, unit: "rpm" },
    { key: "battery.level", max: 100, step: 1, unit: "%" }
  ];
  const METRIC_MAP = new Map(METRIC_OPTIONS.map((m) => [m.key, m]));

  const TRY_SCENARIOS = {
    idle: {
      "cpu.usage": 12,
      "gpu.usage": 8,
      "mem.usage": 38,
      "disk.usage": 4,
      "net.speed": 1.5,
      "temp.cpu": 44,
      "temp.gpu": 40,
      "fan.cpu": 1000,
      "fan.sys": 800,
      "battery.level": 92
    },
    busy: {
      "cpu.usage": 52,
      "gpu.usage": 48,
      "mem.usage": 68,
      "disk.usage": 35,
      "net.speed": 22,
      "temp.cpu": 68,
      "temp.gpu": 66,
      "fan.cpu": 2100,
      "fan.sys": 1600,
      "battery.level": 60
    },
    full: {
      "cpu.usage": 94,
      "gpu.usage": 92,
      "mem.usage": 90,
      "disk.usage": 78,
      "net.speed": 65,
      "temp.cpu": 78,
      "temp.gpu": 76,
      "fan.cpu": 3200,
      "fan.sys": 2400,
      "battery.level": 25
    }
  };

  function defaultMoodStops() {
    return [
      { value: 0, color: "#36d7cf", strength: 0 },
      { value: 60, color: "#ff9434", strength: 0.25 },
      { value: 85, color: "#ff4430", strength: 0.45 }
    ];
  }

  function legacyPaletteToStops(palette) {
    if (palette === "thermal") {
      return [
        { value: 0, color: "#ffaf40", strength: 0 },
        { value: 50, color: "#ff822c", strength: 0.24 },
        { value: 100, color: "#ff382c", strength: 0.58 }
      ];
    }
    if (palette === "cool_blue") {
      return [
        { value: 0, color: "#48b8ff", strength: 0 },
        { value: 100, color: "#48b8ff", strength: 0.45 }
      ];
    }
    if (palette === "neon_purple") {
      return [
        { value: 0, color: "#ca60ff", strength: 0 },
        { value: 100, color: "#ca60ff", strength: 0.46 }
      ];
    }
    if (palette === "alert_red") {
      return [
        { value: 0, color: "#ff3a36", strength: 0 },
        { value: 100, color: "#ff3a36", strength: 0.52 }
      ];
    }
    if (palette === "eco_green") {
      return [
        { value: 0, color: "#38da8a", strength: 0.34 },
        { value: 65, color: "#38da8a", strength: 0.34 },
        { value: 100, color: "#fa4e30", strength: 0.54 }
      ];
    }
    return defaultMoodStops();
  }

  function nextTintStop(existing) {
    if (!existing || !existing.length) {
      return { value: 0, color: "#36d7cf", strength: 0 };
    }
    const sorted = existing.slice().sort((a, b) => a.value - b.value);
    const last = sorted[sorted.length - 1];
    const nextVal = Math.min(100, Math.round(last.value < 80 ? last.value + 25 : 100));
    const nextStr = Math.min(1, Math.round(((last.strength || 0) + 0.2) * 100) / 100);
    return {
      value: nextVal,
      color: last.value < 50 ? "#ff9434" : "#ff4430",
      strength: nextStr
    };
  }

  function clampPct(v) {
    return Math.max(0, Math.min(100, Math.round(Number(v) || 0)));
  }

  function isActivelyTypingInput(container) {
    if (!container) return false;
    const act = document.activeElement;
    if (!act || !container.contains(act)) return false;
    if (act.tagName === "TEXTAREA") return true;
    if (act.tagName === "INPUT") {
      const tp = String(act.type || "text").toLowerCase();
      return tp !== "checkbox" && tp !== "radio" && tp !== "color" && tp !== "button" && tp !== "range";
    }
    return false;
  }

  function makePctInputWrap(prefixSymbol, valuePct, titleText, onCommit) {
    const wrap = document.createElement("div");
    wrap.className = "tint-stop-input";
    if (titleText) wrap.title = titleText;
    const prefix = document.createElement("span");
    prefix.textContent = prefixSymbol;
    const inp = document.createElement("input");
    inp.type = "number";
    inp.min = "0";
    inp.max = "100";
    inp.step = "1";
    inp.value = String(clampPct(valuePct));
    inp.onchange = () => {
      onCommit(clampPct(inp.value));
    };
    const unit = document.createElement("span");
    unit.textContent = "%";
    wrap.append(prefix, inp, unit);
    return wrap;
  }

  function makeColHeaderRow(gridClass, labels) {
    const head = document.createElement("div");
    head.className = "tune-col-head " + gridClass;
    for (const txt of labels) {
      const sp = document.createElement("span");
      sp.textContent = txt || "";
      head.appendChild(sp);
    }
    return head;
  }

  function makeModeSwitchBar(isLinear, manualLabel, rightContent, onPickLinear, onPickManual) {
    const bar = document.createElement("div");
    bar.className = "tune-mode-bar";

    const seg = document.createElement("div");
    seg.className = "mode-seg";

    const linBtn = document.createElement("button");
    linBtn.type = "button";
    linBtn.className = "mode-seg-btn" + (isLinear ? " active" : "");
    linBtn.textContent = t("tune.modeLinear");
    linBtn.onclick = () => {
      if (!isLinear) onPickLinear();
    };

    const manBtn = document.createElement("button");
    manBtn.type = "button";
    manBtn.className = "mode-seg-btn" + (!isLinear ? " active" : "");
    manBtn.textContent = manualLabel;
    manBtn.onclick = () => {
      if (isLinear) onPickManual();
    };

    seg.append(linBtn, manBtn);
    bar.append(seg);
    if (rightContent) {
      bar.appendChild(rightContent);
    }
    return bar;
  }

  function renderEndpointMapRow(prefixSymbol, pctVal, targetText, onCommit) {
    const row = document.createElement("div");
    row.className = "grid-two-col";
    const pctBox = makePctInputWrap(prefixSymbol, pctVal, "", onCommit);
    const tgt = document.createElement("div");
    tgt.className = "endpoint-map-target";
    tgt.textContent = targetText;
    row.append(pctBox, tgt);
    return row;
  }

  function mountEndpointTunePanel(rootEl, col1Title, col2Title, hintText, rowsSpec) {
    if (!rootEl) return;
    if (hintText) {
      const hint = document.createElement("div");
      hint.className = "muted-tag";
      hint.textContent = hintText;
      rootEl.appendChild(hint);
    }
    rootEl.appendChild(makeColHeaderRow("grid-two-col", [col1Title, col2Title]));
    const listWrap = document.createElement("div");
    listWrap.className = "tint-stops-list";
    for (const r of rowsSpec) {
      listWrap.appendChild(renderEndpointMapRow(r.prefix, r.pct, r.target, r.onCommit));
    }
    rootEl.appendChild(listWrap);
  }

  function makePlainPctInput(valuePct, titleText, onCommit, step = 5) {
    const wrap = document.createElement("div");
    wrap.className = "tint-stop-input";
    if (titleText) wrap.title = titleText;
    const inp = document.createElement("input");
    inp.type = "number";
    inp.min = "0";
    inp.max = "100";
    inp.step = String(step);
    inp.value = String(clampPct(valuePct));
    inp.onchange = () => onCommit(clampPct(inp.value));
    const unit = document.createElement("span");
    unit.textContent = "%";
    wrap.append(inp, unit);
    return wrap;
  }

  function makeOptionSelect(options, selectedValue, parseValue, onSelect) {
    const sel = document.createElement("select");
    for (const optDef of options) {
      const o = document.createElement("option");
      o.value = String(optDef.value);
      o.textContent = optDef.label;
      sel.appendChild(o);
    }
    sel.value = String(selectedValue);
    sel.onchange = () => onSelect(parseValue(sel.value));
    return sel;
  }

  function mountStagedTunePanel(rootEl, cfg) {
    if (!rootEl) return;
    rootEl.innerHTML = "";

    const options = cfg.options && cfg.options.length ? cfg.options : [{ value: "calm", label: I18N.stateLabel("calm") }];
    const maxCount = options.length;
    const isLinear = Boolean(cfg.isLinear);
    const validValues = options.map((o) => o.value);
    const parseOptVal = (raw) => (typeof validValues[0] === "number" ? parseInt(raw, 10) || 0 : raw);

    const startPct = clampPct(cfg.linearRange ? cfg.linearRange[0] : 0);
    const endPct = clampPct(cfg.linearRange ? cfg.linearRange[1] : 100);
    const startTarget =
      cfg.linearEndpoints && validValues.includes(cfg.linearEndpoints[0])
        ? cfg.linearEndpoints[0]
        : validValues[0];
    const endTarget =
      cfg.linearEndpoints && validValues.includes(cfg.linearEndpoints[1])
        ? cfg.linearEndpoints[1]
        : validValues[validValues.length - 1];
    const spanCount =
      Math.abs(Math.max(0, validValues.indexOf(endTarget)) - Math.max(0, validValues.indexOf(startTarget))) + 1;

    let rightEl;
    if (isLinear) {
      const hint = document.createElement("span");
      hint.className = "muted-tag";
      hint.textContent = t("tune.linearHintStages", { count: spanCount });
      rightEl = hint;
    } else {
      const grp = document.createElement("div");
      grp.className = "btn-group";
      const capHint = document.createElement("span");
      capHint.className = "muted-tag";
      capHint.textContent = t("tune.manualStagesHint", { max: maxCount });
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "btn btn-xs btn-primary";
      addBtn.textContent = t("tray.addStage");
      const atCap = (cfg.manualRows || []).length >= maxCount;
      addBtn.disabled = atCap;
      if (atCap) addBtn.title = t("tune.maxStagesReached", { max: maxCount });
      addBtn.onclick = () => {
        if ((cfg.manualRows || []).length >= maxCount) return;
        cfg.onAddManual();
      };
      grp.append(capHint, addBtn);
      rightEl = grp;
    }

    rootEl.appendChild(
      makeModeSwitchBar(isLinear, t("tune.modeManualStages"), rightEl, cfg.onSwitchToLinear, cfg.onSwitchToManual)
    );

    if (isLinear) {
      rootEl.appendChild(makeColHeaderRow("grid-two-col", [t("col.rangePct"), cfg.colTargetLabel]));
      const listWrap = document.createElement("div");
      listWrap.className = "tint-stops-list";

      const linSpecs = [
        {
          prefix: t("tune.prefixStart"),
          pct: startPct,
          target: startTarget,
          onPct: (v) => cfg.onCommitLinear([v, endPct], [startTarget, endTarget]),
          onTarget: (tv) => cfg.onCommitLinear([startPct, endPct], [tv, endTarget])
        },
        {
          prefix: t("tune.prefixEnd"),
          pct: endPct,
          target: endTarget,
          onPct: (v) => cfg.onCommitLinear([startPct, v], [startTarget, endTarget]),
          onTarget: (tv) => cfg.onCommitLinear([startPct, endPct], [startTarget, tv])
        }
      ];
      for (const sp of linSpecs) {
        const row = document.createElement("div");
        row.className = "grid-two-col";
        row.append(
          makePctInputWrap(sp.prefix, sp.pct, "", sp.onPct),
          makeOptionSelect(options, sp.target, parseOptVal, sp.onTarget)
        );
        listWrap.appendChild(row);
      }
      rootEl.appendChild(listWrap);
      return;
    }

    const list = (cfg.manualRows || []).slice(0, maxCount).map((r) => ({
      min_value: clampPct(r.min_value),
      targetValue: validValues.includes(r.targetValue) ? r.targetValue : validValues[0]
    }));

    rootEl.appendChild(makeColHeaderRow("grid-stage-manual", [t("col.thresholdPct"), cfg.colTargetLabel, ""]));
    const listWrap = document.createElement("div");
    listWrap.className = "tint-stops-list";

    list.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = "grid-stage-manual";

      const valWrap = makePctInputWrap("≥", item.min_value, "", (v) => {
        cfg.onCommitManual(list.map((it, i) => (i === idx ? Object.assign({}, it, { min_value: v }) : it)));
      });

      const sel = makeOptionSelect(options, item.targetValue, parseOptVal, (parsed) => {
        cfg.onCommitManual(list.map((it, i) => (i === idx ? Object.assign({}, it, { targetValue: parsed }) : it)));
      });

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "icon-btn";
      delBtn.textContent = "×";
      delBtn.disabled = list.length <= 1;
      delBtn.onclick = () => {
        if (list.length <= 1) return;
        cfg.onCommitManual(list.filter((_, i) => i !== idx));
      };

      row.append(valWrap, sel, delBtn);
      listWrap.appendChild(row);
    });
    rootEl.appendChild(listWrap);
  }

  function resolveSpeedMode(modeKey, lov) {
    if (speedModeMap.has(modeKey)) {
      return speedModeMap.get(modeKey) === "linear";
    }
    const stops = lov && Array.isArray(lov.speed_stops) ? lov.speed_stops : [];
    return stops.length <= 2;
  }

  function mountSpeedTunePanel(rootEl, modeKey, lov, onCommit, onModeRefresh) {
    if (!rootEl) return;
    rootEl.innerHTML = "";

    const hasStops = Array.isArray(lov && lov.speed_stops) && lov.speed_stops.length > 0;
    const isLinear = resolveSpeedMode(modeKey, lov);
    const curRange =
      Array.isArray(lov && lov.linear_pct_range) && lov.linear_pct_range.length === 2
        ? [clampPct(lov.linear_pct_range[0]), clampPct(lov.linear_pct_range[1])]
        : [0, 100];

    const baseStops = hasStops
      ? lov.speed_stops.map((s) => ({ value: clampPct(s.value), speed_pct: clampPct(s.speed_pct) }))
      : [
        { value: curRange[0], speed_pct: 0 },
        { value: curRange[1], speed_pct: 100 }
      ];

    let rightEl;
    if (isLinear) {
      const hint = document.createElement("span");
      hint.className = "muted-tag";
      hint.textContent = t("tune.linearHintSpeed");
      rightEl = hint;
    } else {
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "btn btn-xs btn-primary";
      addBtn.textContent = t("tint.addStop");
      addBtn.onclick = () => {
        const sorted = baseStops.slice().sort((a, b) => a.value - b.value);
        const last = sorted[sorted.length - 1] || { value: 50, speed_pct: 50 };
        const nextStop = {
          value: Math.min(100, last.value < 80 ? last.value + 25 : 100),
          speed_pct: Math.min(100, last.speed_pct + 20)
        };
        onCommit({ speed_stops: baseStops.concat([nextStop]), linear_pct_range: null, use_normalized: true });
      };
      rightEl = addBtn;
    }

    rootEl.appendChild(
      makeModeSwitchBar(
        isLinear,
        t("tune.modeManualStops"),
        rightEl,
        () => {
          speedModeMap.set(modeKey, "linear");
          if (baseStops.length > 2) {
            const first = Object.assign({}, baseStops[0]);
            const last = Object.assign({}, baseStops[baseStops.length - 1]);
            onCommit({ speed_stops: [first, last], linear_pct_range: null, use_normalized: true });
          } else {
            onModeRefresh();
          }
        },
        () => {
          speedModeMap.set(modeKey, "manual");
          if (!hasStops) {
            onCommit({ speed_stops: baseStops, linear_pct_range: null, use_normalized: true });
          } else {
            onModeRefresh();
          }
        }
      )
    );

    if (isLinear) {
      const viewStops = [
        baseStops[0],
        baseStops.length >= 2 ? baseStops[baseStops.length - 1] : { value: 100, speed_pct: 100 }
      ];
      rootEl.appendChild(makeColHeaderRow("grid-speed-linear", [t("col.rangePct"), t("col.speedPct")]));
      const listWrap = document.createElement("div");
      listWrap.className = "tint-stops-list";

      viewStops.forEach((stop, idx) => {
        const row = document.createElement("div");
        row.className = "grid-speed-linear";
        const commitPair = (patch) => {
          const nextPair = viewStops.map((it, i) => (i === idx ? Object.assign({}, it, patch) : it));
          onCommit({ speed_stops: nextPair, linear_pct_range: null, use_normalized: true });
        };
        row.append(
          makePctInputWrap(idx === 0 ? t("tune.prefixStart") : t("tune.prefixEnd"), stop.value, t("col.rangePct"), (v) =>
            commitPair({ value: v })
          ),
          makePlainPctInput(stop.speed_pct, t("col.speedPct"), (sp) => commitPair({ speed_pct: sp }))
        );
        listWrap.appendChild(row);
      });
      rootEl.appendChild(listWrap);
      return;
    }

    rootEl.appendChild(
      makeColHeaderRow("grid-speed-manual", [t("col.nodePct"), t("col.speedPct"), ""])
    );
    const listWrap = document.createElement("div");
    listWrap.className = "tint-stops-list";

    baseStops.forEach((stop, idx) => {
      const row = document.createElement("div");
      row.className = "grid-speed-manual";

      const commitEdit = (patch) => {
        const nextStops = baseStops.map((it, i) => (i === idx ? Object.assign({}, it, patch) : it));
        onCommit({ speed_stops: nextStops, linear_pct_range: null, use_normalized: true });
      };

      const valWrap = makePlainPctInput(stop.value, t("col.nodePct"), (v) =>
        commitEdit({ value: v }),
        1
      );
      const spdWrap = makePlainPctInput(stop.speed_pct, t("col.speedPct"), (sp) =>
        commitEdit({ speed_pct: sp })
      );

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "icon-btn";
      delBtn.textContent = "×";
      delBtn.disabled = baseStops.length <= 1;
      delBtn.onclick = () => {
        if (baseStops.length <= 1) return;
        onCommit({
          speed_stops: baseStops.filter((_, i) => i !== idx),
          linear_pct_range: null,
          use_normalized: true
        });
      };

      row.append(valWrap, spdWrap, delBtn);
      listWrap.appendChild(row);
    });

    rootEl.appendChild(listWrap);
  }

  function mountSceneCustomStageSection(rootEl, cfg) {
    const maxCount = cfg.options.length;
    const isLinear = !Array.isArray(cfg.customStages) || cfg.customStages.length === 0;
    const linearRange = cfg.linearRange;
    const linearEndpoints =
      Array.isArray(cfg.linearStageRange) && cfg.linearStageRange.length === 2
        ? [
          Math.max(0, Math.min(maxCount - 1, parseInt(cfg.linearStageRange[0], 10) || 0)),
          Math.max(0, Math.min(maxCount - 1, parseInt(cfg.linearStageRange[1], 10) || 0))
        ]
        : [0, Math.max(0, maxCount - 1)];
    const manualRows = (cfg.customStages || []).slice(0, maxCount).map((cs) => ({
      min_value: clampPct(cs.min_value),
      targetValue: Math.max(0, Math.min(maxCount - 1, parseInt(cs.stage_index, 10) || 0))
    }));
    mountStagedTunePanel(rootEl, {
      isLinear,
      linearRange,
      linearEndpoints,
      colTargetLabel: cfg.colTargetLabel,
      options: cfg.options,
      manualRows,
      onSwitchToLinear: () => {
        let nextRange = [0, 100];
        let nextEndpoints = [0, Math.max(0, maxCount - 1)];
        if (Array.isArray(cfg.customStages) && cfg.customStages.length >= 2) {
          const sorted = cfg.customStages
            .slice()
            .sort((a, b) => (Number(a.min_value) || 0) - (Number(b.min_value) || 0));
          const first = sorted[0];
          const last = sorted[sorted.length - 1];
          nextRange = [clampPct(first.min_value), clampPct(last.min_value)];
          nextEndpoints = [
            Math.max(0, Math.min(maxCount - 1, parseInt(first.stage_index, 10) || 0)),
            Math.max(0, Math.min(maxCount - 1, parseInt(last.stage_index, 10) || 0))
          ];
        }
        cfg.onCommitPatch({
          custom_stages: null,
          linear_pct_range: nextRange,
          linear_stage_range: nextEndpoints,
          use_normalized: true
        });
      },
      onCommitLinear: (pair, endpoints) =>
        cfg.onCommitPatch({
          custom_stages: null,
          linear_pct_range: pair,
          linear_stage_range: endpoints,
          use_normalized: true
        }),
      onSwitchToManual: () => {
        const [lo, hi] = linearRange;
        const [s0, s1] = linearEndpoints;
        const indices = [];
        const step = s0 <= s1 ? 1 : -1;
        for (let idx = s0; step > 0 ? idx <= s1 : idx >= s1; idx += step) {
          indices.push(idx);
        }
        const rows = indices.map((stageIdx, i) => ({
          min_value: indices.length <= 1 ? lo : Math.round(lo + ((hi - lo) * i) / indices.length),
          stage_index: stageIdx
        }));
        cfg.onCommitPatch({
          linear_pct_range: null,
          linear_stage_range: null,
          custom_stages: rows,
          use_normalized: true
        });
      },
      onCommitManual: (rows) => {
        cfg.onCommitPatch({
          linear_pct_range: null,
          linear_stage_range: null,
          custom_stages: rows.map((r) => ({
            min_value: clampPct(r.min_value),
            stage_index: Number(r.targetValue) || 0
          })),
          use_normalized: true
        });
      },
      onAddManual: () => {
        const cur = (cfg.customStages || []).slice(0, maxCount);
        const usedIdx = new Set(cur.map((s) => parseInt(s.stage_index, 10) || 0));
        let nextIdx = cfg.options.findIndex((_, i) => !usedIdx.has(i));
        if (nextIdx < 0) nextIdx = maxCount - 1;
        const maxMin = cur.reduce((mx, s) => Math.max(mx, Number(s.min_value) || 0), 0);
        const nextRows = cur.concat([
          { min_value: Math.min(100, maxMin < 90 ? maxMin + 15 : 100), stage_index: nextIdx }
        ]);
        cfg.onCommitPatch({
          linear_pct_range: null,
          linear_stage_range: null,
          custom_stages: nextRows,
          use_normalized: true
        });
      }
    });
  }

  function resolveTintMode(modeKey, stops, savedMode) {
    if (savedMode === "step") return false;
    if (savedMode === "linear") return true;
    if (tintModeMap.has(modeKey)) {
      return tintModeMap.get(modeKey) === "linear";
    }
    return (stops || []).length <= 2;
  }

  function mountTintTunePanel(rootEl, modeKey, stops, savedMode, onCommit, onModeRefresh) {
    if (!rootEl) return;
    rootEl.innerHTML = "";
    const list = (stops && stops.length ? stops : defaultMoodStops()).map((s) => ({
      value: clampPct(s.value),
      color: normalizeHexColor(s.color || "#ff9434"),
      strength: Math.max(0, Math.min(1, Number(s.strength) || 0))
    }));
    const isLinear = resolveTintMode(modeKey, list, savedMode);
    const activeMode = isLinear ? "linear" : "step";

    let rightEl;
    if (isLinear) {
      const hint = document.createElement("span");
      hint.className = "muted-tag";
      hint.textContent = t("tune.linearHintTint");
      rightEl = hint;
    } else {
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "btn btn-xs btn-primary";
      addBtn.textContent = t("tray.addStage");
      addBtn.onclick = () => onCommit(list.concat([nextTintStop(list)]), "step");
      rightEl = addBtn;
    }

    rootEl.appendChild(
      makeModeSwitchBar(
        isLinear,
        t("tune.modeManualStages"),
        rightEl,
        () => {
          tintModeMap.set(modeKey, "linear");
          const first = Object.assign({}, list[0]);
          const last = Object.assign({}, list.length >= 2 ? list[list.length - 1] : { value: 100, color: "#ff4430", strength: 0.45 });
          if (first.value > last.value) first.value = 0;
          onCommit([first, last], "linear");
        },
        () => {
          tintModeMap.set(modeKey, "step");
          onCommit(list, "step");
        }
      )
    );

    const gridCls = isLinear ? "grid-tint-linear" : "grid-tint-manual";
    const cols = isLinear
      ? [t("col.rangePct"), t("col.color"), t("col.strengthPct")]
      : [t("col.thresholdPct"), t("col.color"), t("col.strengthPct"), ""];
    rootEl.appendChild(makeColHeaderRow(gridCls, cols));

    const viewList = isLinear
      ? [
        list[0],
        list.length >= 2 ? list[list.length - 1] : { value: 100, color: "#ff4430", strength: 0.45 }
      ]
      : list;

    const listWrap = document.createElement("div");
    listWrap.className = "tint-stops-list";

    viewList.forEach((stop, idx) => {
      const row = document.createElement("div");
      row.className = gridCls;

      const commitEdit = (patch) => {
        const next = viewList.map((it, i) => (i === idx ? Object.assign({}, it, patch) : it));
        onCommit(next, activeMode);
      };

      const prefixLbl = isLinear ? (idx === 0 ? t("tune.prefixStart") : t("tune.prefixEnd")) : "≥";
      const valWrap = makePctInputWrap(prefixLbl, stop.value, t("tint.threshold"), (v) => commitEdit({ value: v }));

      const colInp = document.createElement("input");
      colInp.type = "color";
      colInp.className = "color-swatch-input";
      colInp.value = stop.color;
      colInp.onchange = () => commitEdit({ color: normalizeHexColor(colInp.value) });

      const strWrap = document.createElement("div");
      strWrap.className = "tint-stop-input";
      strWrap.title = t("tint.strength");
      const strInp = document.createElement("input");
      strInp.type = "number";
      strInp.min = "0";
      strInp.max = "100";
      strInp.step = "5";
      strInp.value = String(Math.round(stop.strength * 100));
      strInp.onchange = () => {
        const pct = clampPct(strInp.value);
        commitEdit({ strength: pct / 100 });
      };
      const strUnit = document.createElement("span");
      strUnit.textContent = "%";
      strWrap.append(strInp, strUnit);

      row.append(valWrap, colInp, strWrap);
      if (!isLinear) {
        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "icon-btn";
        delBtn.textContent = "×";
        delBtn.disabled = viewList.length <= 1;
        delBtn.onclick = () => {
          if (viewList.length <= 1) return;
          onCommit(viewList.filter((_, i) => i !== idx), "step");
        };
        row.appendChild(delBtn);
      }
      listWrap.appendChild(row);
    });

    rootEl.appendChild(listWrap);
  }

  let activeTab = "sprite";
  let activeSurface = "tray";
  let stateCache = null;
  let simDraft = null;
  let activeTryScenario = "live";
  let simPushInFlight = false;
  let simPushPending = false;

  // Tray animation preview state
  const offscreenCanvas = document.createElement("canvas");
  let previewFrames = [];
  let previewWidth = 16;
  let previewHeight = 16;
  let previewKey = "";
  let previewIdx = 0;
  let previewTimer = null;

  // Floating pet live preview polling state
  let petPreviewTimer = null;
  let petPreviewInFlight = false;

  // Render caches & UI state
  let mutationEpoch = 0;
  let refreshInFlight = false;
  let lastSceneSig = "";
  let lastTrayBodyStagesSig = "";
  let lastTrayStopsSig = "";
  let lastTrySigs = { tray: "", pet: "" };
  let lastPacksModalSig = "";
  const expandedSceneLayers = new Set();
  const tintModeMap = new Map();
  const speedModeMap = new Map();

  function resolveOverrideMetric(ovVal, defaultVal) {
    if (ovVal === undefined || ovVal === null) return defaultVal || "";
    if (ovVal === "__none__" || ovVal === "none" || ovVal === "") return "";
    return ovVal;
  }

  function rawMetricValToPct(metricKey, rawVal, metricScales) {
    const val = Number(rawVal);
    if (!Number.isFinite(val)) return 0;
    const ms = metricScales || {};
    let lo = 0;
    let hi = 100;
    if (metricKey === "temp.cpu") {
      [lo, hi] = Array.isArray(ms.temp_cpu) && ms.temp_cpu.length === 2 ? ms.temp_cpu : [35, 95];
    } else if (metricKey === "temp.gpu") {
      [lo, hi] = Array.isArray(ms.temp_gpu) && ms.temp_gpu.length === 2 ? ms.temp_gpu : [35, 90];
    } else if (metricKey === "fan.cpu" || metricKey === "fan.sys") {
      [lo, hi] = Array.isArray(ms.fan_rpm) && ms.fan_rpm.length === 2 ? ms.fan_rpm : [800, 3500];
    } else if (metricKey === "net.speed") {
      [lo, hi] = Array.isArray(ms.net_speed) && ms.net_speed.length === 2 ? ms.net_speed : [0, 100];
    }
    if (hi <= lo) return Math.max(0, Math.min(100, Math.round(val)));
    return Math.max(0, Math.min(100, Math.round(((val - lo) / (hi - lo)) * 100)));
  }

  function orderedPackStates(data) {
    const raw = (data && data.active_pack && Array.isArray(data.active_pack.states))
      ? data.active_pack.states
      : [];
    const order = ["calm", "active", "intense", "fan", "hot"];
    const list = [];
    for (const s of order) {
      if (raw.includes(s) && !list.includes(s)) list.push(s);
    }
    for (const s of raw) {
      if (s && !list.includes(s)) list.push(s);
    }
    return list.length ? list : ["calm", "active", "intense"];
  }

  function defaultTrayProgressionStates(packStates) {
    const core = ["calm", "active", "intense"].filter((s) => packStates.includes(s));
    return core.length >= 2 ? core : packStates.slice(0, 3);
  }

  function sliceStatesBetween(allStates, startSt, endSt) {
    if (!allStates || !allStates.length) return [];
    const i0 = allStates.indexOf(startSt);
    const i1 = allStates.indexOf(endSt);
    if (i0 < 0 || i1 < 0) return defaultTrayProgressionStates(allStates);
    const out = [];
    const step = i0 <= i1 ? 1 : -1;
    for (let i = i0; step > 0 ? i <= i1 : i >= i1; i += step) {
      out.push(allStates[i]);
    }
    return out;
  }

  function invoke(cmd, args) {
    if (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) {
      return window.__TAURI__.core.invoke(cmd, args || {});
    }
    return Promise.reject(new Error("Tauri IPC unavailable"));
  }

  function defaultFillRangeForMetric(metric) {
    if (metric === "fan.cpu" || metric === "fan.sys") return [800, 3500];
    if (metric && metric.startsWith("temp.")) return [40, 90];
    return [0, 100];
  }

  function normalizeHexColor(hex) {
    const raw = String(hex || "").trim().replace(/^#/, "");
    if (/^[0-9a-fA-F]{6}$/.test(raw)) return "#" + raw.toLowerCase();
    if (/^[0-9a-fA-F]{3}$/.test(raw)) {
      return "#" + raw.split("").map((c) => c + c).join("").toLowerCase();
    }
    return "#36d7cf";
  }

  function formatMetricValue(meta, value) {
    const num = Number(value) || 0;
    if (meta.unit === "rpm") return Math.round(num) + " rpm";
    if (meta.unit === "Mbps") return num.toFixed(1) + " Mbps";
    return Math.round(num) + " " + meta.unit;
  }

  // ---- Metric availability (from the live snapshot + sensor diagnostics) ----
  function unavailableSig() {
    const snap = stateCache && stateCache.snapshot;
    if (!snap || !snap.metrics) return "";
    return METRIC_OPTIONS.filter((m) => !(snap.metrics[m.key] && snap.metrics[m.key].available))
      .map((m) => m.key)
      .join(",");
  }

  function metricUnavailableReason(key) {
    const snap = stateCache && stateCache.snapshot;
    if (!snap || !snap.metrics) return null;
    const m = snap.metrics[key];
    if (m && m.available) return null;
    const diag = (snap.diagnostics || []).find((d) => d.sensor === key && !d.available);
    const base = t("metric.unavailableReason");
    return diag && diag.detail ? base + " (" + diag.detail + ")" : base;
  }

  function markMetricOption(opt, key, isSelected) {
    const reason = metricUnavailableReason(key);
    if (!reason) {
      opt.disabled = false;
      opt.removeAttribute("title");
      return;
    }
    opt.title = reason;
    // Greyed out even when it is the current value; the select keeps showing it (programmatic
    // selection of a disabled option still displays) and flags it red via flagMetricSelect.
    opt.disabled = true;
  }

  function flagMetricSelect(selectEl, key) {
    if (!selectEl) return;
    const reason = key && key !== "__none__" ? metricUnavailableReason(key) : null;
    selectEl.classList.toggle("metric-unavailable", Boolean(reason));
    if (reason) selectEl.title = reason;
    else selectEl.removeAttribute("title");
    let hint = selectEl.nextElementSibling;
    if (hint && !hint.classList.contains("metric-warn-hint")) hint = null;
    if (reason) {
      if (!hint) {
        hint = document.createElement("span");
        hint.className = "metric-warn-hint";
        selectEl.insertAdjacentElement("afterend", hint);
      }
      hint.textContent = "\u26A0 " + reason;
    } else if (hint) {
      hint.remove();
    }
  }

  function refreshMetricAvailabilityMarks() {
    if (!stateCache) return;
    for (const id of ["simple-body-metric", "simple-mood-metric", "simple-fill-metric"]) {
      const sel = document.getElementById(id);
      if (!sel) continue;
      for (const opt of Array.from(sel.options)) {
        if (opt.value) markMetricOption(opt, opt.value, opt.value === sel.value);
      }
      flagMetricSelect(sel, sel.value);
    }
  }

  function fillMetricSelect(selectEl, allowNone, selectedVal, noneLabelKey) {
    if (!selectEl) return;
    selectEl.innerHTML = "";
    if (allowNone) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = t(noneLabelKey || "adv.noFallback");
      selectEl.appendChild(opt);
    }
    for (const m of METRIC_OPTIONS) {
      const opt = document.createElement("option");
      opt.value = m.key;
      opt.textContent = I18N.metricLabel(m.key);
      markMetricOption(opt, m.key, m.key === selectedVal);
      selectEl.appendChild(opt);
    }
    if (selectedVal && !Array.from(selectEl.options).some((o) => o.value === selectedVal)) {
      const extra = document.createElement("option");
      extra.value = selectedVal;
      extra.textContent = I18N.metricLabel(selectedVal);
      selectEl.appendChild(extra);
    }
    selectEl.value = selectedVal || "";
    flagMetricSelect(selectEl, selectedVal);
  }

  function populateStaticSelects() {
    const bodyCur = stateCache ? stateCache.binding_profile.tray_bindings.body_anim.metric : "";
    const moodCfg = stateCache ? stateCache.binding_profile.tray_bindings.mood_tint : null;
    const moodCur = moodCfg && moodCfg.enabled ? (moodCfg.metric || "temp.cpu") : "";
    const fillCfg = stateCache && stateCache.binding_profile.tray_bindings.fill_gauge;
    const fillCur = fillCfg ? (fillCfg.metric || "mem.usage") : "mem.usage";

    fillMetricSelect(document.getElementById("simple-body-metric"), false, bodyCur);
    fillMetricSelect(document.getElementById("simple-mood-metric"), true, moodCur, "tray.moodNone");
    fillMetricSelect(document.getElementById("simple-fill-metric"), false, fillCur);
  }

  // ==================== NAVIGATION (ORTHOGONAL L1 + L2) ====================
  function setActiveTab(tab) {
    const devAllowed = Boolean(stateCache && stateCache.dev_mode);
    if (tab === "dev" && !devAllowed) {
      tab = "sprite";
    }
    activeTab = tab;

    const tabs = [
      { id: "sprite", btn: "btn-tab-sprite", view: "view-sprite" },
      { id: "general", btn: "btn-tab-general", view: "view-general" },
      { id: "dev", btn: "btn-tab-dev", view: "view-dev" }
    ];
    for (const item of tabs) {
      const isAct = item.id === activeTab;
      const b = document.getElementById(item.btn);
      const v = document.getElementById(item.view);
      if (b) {
        b.classList.toggle("active", isAct);
        b.setAttribute("aria-selected", isAct ? "true" : "false");
      }
      if (v) {
        v.classList.toggle("active", isAct);
      }
    }

    syncPetPreviewLoop();
    if (activeTab === "sprite" && activeSurface === "tray") {
      drawPreviewFrame();
    }
  }

  function setActiveSurface(surface) {
    activeSurface = surface === "pet" ? "pet" : "tray";
    const surfaces = [
      { id: "tray", btn: "btn-surface-tray", view: "surface-tray" },
      { id: "pet", btn: "btn-surface-pet", view: "surface-pet" }
    ];
    for (const item of surfaces) {
      const isAct = item.id === activeSurface;
      const b = document.getElementById(item.btn);
      const v = document.getElementById(item.view);
      if (b) {
        b.classList.toggle("active", isAct);
        b.setAttribute("aria-selected", isAct ? "true" : "false");
      }
      if (v) {
        v.classList.toggle("active", isAct);
      }
    }

    syncPetPreviewLoop();
    if (activeSurface === "tray") {
      drawPreviewFrame();
    }
  }

  // ==================== TRAY & FLOATING PREVIEWS ====================
  function drawPreviewFrame() {
    if (!previewFrames.length) return;
    const c4 = document.getElementById("canvas-tray-4x");
    if (!c4) return;
    const frame = previewFrames[previewIdx % previewFrames.length];
    offscreenCanvas.width = previewWidth;
    offscreenCanvas.height = previewHeight;
    const offCtx = offscreenCanvas.getContext("2d");
    offCtx.putImageData(new ImageData(new Uint8ClampedArray(frame.rgba), previewWidth, previewHeight), 0, 0);

    const scale = 4;
    c4.width = previewWidth * scale;
    c4.height = previewHeight * scale;
    const ctx4 = c4.getContext("2d");
    ctx4.imageSmoothingEnabled = false;
    ctx4.clearRect(0, 0, c4.width, c4.height);
    ctx4.drawImage(offscreenCanvas, 0, 0, c4.width, c4.height);
  }

  // The preview shows exactly the icon the backend last sent to the tray (composed tray layers,
  // mood tint, fill gauge and badge), so it can never diverge from the real tray.
  function scheduleNextPreviewTick() {}

  let trayPreviewInFlight = false;
  async function pollTrayPreview() {
    if (trayPreviewInFlight) return;
    trayPreviewInFlight = true;
    try {
      const dto = await invoke("get_tray_preview_frame");
      if (!dto || !dto.width || !dto.height) return;
      previewWidth = dto.width;
      previewHeight = dto.height;
      previewFrames = [{ rgba: dto.rgba, duration_ms: 100 }];
      previewIdx = 0;
      const pxBadge = document.getElementById("tray-px-badge");
      if (pxBadge) pxBadge.textContent = previewWidth + "px";
      drawPreviewFrame();
    } catch (err) {
      console.error("pollTrayPreview failed:", err);
    } finally {
      trayPreviewInFlight = false;
    }
  }

  async function ensurePreviewFrames() {
    if (!previewTimer) {
      previewTimer = setInterval(() => {
        if (activeTab === "sprite" && activeSurface === "tray") void pollTrayPreview();
      }, 100);
    }
    await pollTrayPreview();
  }

  async function pollPetPreview() {
    if (petPreviewInFlight) return;
    petPreviewInFlight = true;
    try {
      const dto = await invoke("get_pet_preview_frame");
      const canvas = document.getElementById("canvas-pet-preview");
      if (!canvas || !dto || !dto.width || !dto.height) return;
      if (canvas.width !== dto.width) canvas.width = dto.width;
      if (canvas.height !== dto.height) canvas.height = dto.height;
      const ctx = canvas.getContext("2d");
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      ctx.putImageData(new ImageData(new Uint8ClampedArray(dto.rgba), dto.width, dto.height), 0, 0);
      const opacityInp = document.getElementById("pet-opacity");
      const activeOpacity =
        opacityInp && document.activeElement === opacityInp
          ? Number(opacityInp.value)
          : Number(dto.opacity || 100);
      canvas.style.opacity = String(Math.max(0.35, Math.min(1, activeOpacity / 100)));
    } catch (err) {
      console.error("pollPetPreview failed:", err);
    } finally {
      petPreviewInFlight = false;
    }
  }

  function syncPetPreviewLoop() {
    const shouldPoll = activeTab === "sprite" && activeSurface === "pet";
    if (!shouldPoll) {
      if (petPreviewTimer) {
        clearInterval(petPreviewTimer);
        petPreviewTimer = null;
      }
      return;
    }
    void pollPetPreview();
    if (!petPreviewTimer) {
      petPreviewTimer = setInterval(() => {
        if (activeTab === "sprite" && activeSurface === "pet") {
          void pollPetPreview();
        }
      }, 150);
    }
  }

  // ==================== TRY-IT SCENARIOS & CONTEXT SLIDERS ====================
  function getTrayBoundMetrics(profile) {
    const keys = [];
    const pushUnique = (k) => {
      if (k && METRIC_MAP.has(k) && !keys.includes(k)) keys.push(k);
    };
    const tb = profile && profile.tray_bindings;
    if (tb) {
      pushUnique(tb.body_anim && tb.body_anim.metric);
      if (tb.mood_tint && tb.mood_tint.enabled) pushUnique(tb.mood_tint.metric);
      if (tb.fill_gauge && tb.fill_gauge.style !== "none") pushUnique(tb.fill_gauge.metric);
    }
    return keys;
  }

  function getPetBoundMetrics(data) {
    if (!data || !data.active_pack || !data.active_pack.has_scene || !data.active_pack.scene_def) {
      return getTrayBoundMetrics(data && data.binding_profile);
    }
    const keys = [];
    const pushUnique = (k) => {
      if (k && METRIC_MAP.has(k) && !keys.includes(k)) keys.push(k);
    };
    const sceneDef = data.active_pack.scene_def;
    const ov = data.scene_override || { layer_overrides: {}, composite_enabled: {} };

    for (const layer of sceneDef.layers || []) {
      const lov = (ov.layer_overrides && ov.layer_overrides[layer.id]) || {};
      const effEnabled = lov.enabled !== undefined && lov.enabled !== null ? lov.enabled : layer.enabled;
      if (!effEnabled) continue;
      if (layer.kind === "tint") {
        const effPalette =
          lov.tint_palette !== undefined && lov.tint_palette !== null
            ? lov.tint_palette
            : layer.tint_palette;
        if (effPalette && effPalette !== "none") {
          const effTintMetric = resolveOverrideMetric(lov.metric, layer.metric || layer.tint_metric);
          pushUnique(effTintMetric);
        }
        continue;
      }
      const effMetric = resolveOverrideMetric(lov.metric, layer.metric);
      pushUnique(effMetric);
      pushUnique(resolveOverrideMetric(lov.opacity_metric, layer.opacity_metric));
    }
    if (!keys.length) {
      return getTrayBoundMetrics(data.binding_profile);
    }
    return keys;
  }

  function ensureSimDraft(sim) {
    if (!simDraft && sim) {
      simDraft = JSON.parse(JSON.stringify(sim));
    }
    if (!simDraft) {
      simDraft = { enabled: false, metrics: {} };
    }
    for (const m of METRIC_OPTIONS) {
      if (!simDraft.metrics[m.key]) {
        simDraft.metrics[m.key] = { value: 0, available: true };
      }
    }
  }

  function pushSimulationQueued() {
    if (!simDraft) return;
    simPushPending = true;
    if (simPushInFlight) return;
    void (async () => {
      simPushInFlight = true;
      try {
        while (simPushPending) {
          simPushPending = false;
          mutationEpoch++;
          await invoke("set_simulation", {
            enabled: Boolean(simDraft.enabled),
            metrics: simDraft.metrics
          });
        }
        await refreshAll(false);
        if (activeSurface === "pet") void pollPetPreview();
      } catch (err) {
        console.error("pushSimulationQueued failed:", err);
      } finally {
        simPushInFlight = false;
      }
    })();
  }

  function syncScenarioButtons() {
    const simOn = Boolean(simDraft && simDraft.enabled);
    const activeKey = simOn ? activeTryScenario : "live";
    document.querySelectorAll("[data-try-scenario]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-try-scenario") === activeKey);
    });
  }

  async function applyTryScenario(scenario) {
    if (!stateCache) return;
    ensureSimDraft(stateCache.simulation);
    if (scenario === "live") {
      activeTryScenario = "live";
      simDraft.enabled = false;
      syncScenarioButtons();
      mutationEpoch++;
      await invoke("set_simulation", { enabled: false, metrics: null });
      await refreshAll(false);
      if (activeSurface === "pet") void pollPetPreview();
      return;
    }
    const presetVals = TRY_SCENARIOS[scenario];
    if (!presetVals) return;
    activeTryScenario = scenario;
    simDraft.enabled = true;
    for (const [k, v] of Object.entries(presetVals)) {
      simDraft.metrics[k] = { value: v, available: true };
    }
    syncScenarioButtons();
    lastTrySigs = { tray: "", pet: "" };
    pushSimulationQueued();
    renderTrySliders(stateCache);
  }

  function renderTrySliderBox(containerId, surfaceKey, metricKeys, data) {
    const container = document.getElementById(containerId);
    if (!container) return;

    const sig = I18N.getLang() + "|" + metricKeys.join(",");
    const simOn = Boolean(data.simulation && data.simulation.enabled);
    const liveMetrics = (data.snapshot && data.snapshot.metrics) || {};

    if (lastTrySigs[surfaceKey] !== sig) {
      lastTrySigs[surfaceKey] = sig;
      container.innerHTML = "";
      if (!metricKeys.length) {
        const empty = document.createElement("div");
        empty.className = "muted-tag";
        empty.textContent = t("try.noMetrics");
        container.appendChild(empty);
        return;
      }
      for (const key of metricKeys) {
        const meta = METRIC_MAP.get(key);
        if (!meta) continue;

        const item = document.createElement("div");
        item.className = "try-slider-item";
        item.dataset.metricKey = key;

        const head = document.createElement("div");
        head.className = "try-slider-head";
        const lbl = document.createElement("span");
        lbl.textContent = I18N.metricShortLabel(key);
        const valStrong = document.createElement("strong");
        head.append(lbl, valStrong);

        const range = document.createElement("input");
        range.type = "range";
        range.min = "0";
        range.max = String(meta.max);
        range.step = String(meta.step);
        range.oninput = () => {
          ensureSimDraft(stateCache && stateCache.simulation);
          const nextVal = parseFloat(range.value);
          simDraft.enabled = true;
          simDraft.metrics[key] = { value: nextVal, available: true };
          activeTryScenario = null;
          syncScenarioButtons();
          valStrong.textContent = formatMetricValue(meta, nextVal);
          pushSimulationQueued();
        };

        item.append(head, range);
        container.appendChild(item);
      }
    }

    // Update current displayed slider values without clobbering active drag
    container.querySelectorAll(".try-slider-item").forEach((item) => {
      const key = item.dataset.metricKey;
      const meta = METRIC_MAP.get(key);
      if (!meta) return;
      const range = item.querySelector("input[type='range']");
      const valStrong = item.querySelector("strong");
      if (!range || !valStrong) return;
      if (document.activeElement === range) return;

      let displayVal = 0;
      if (simOn && simDraft && simDraft.metrics[key]) {
        displayVal = simDraft.metrics[key].value;
      } else if (liveMetrics[key] && liveMetrics[key].available) {
        displayVal = liveMetrics[key].value;
      } else if (simDraft && simDraft.metrics[key]) {
        displayVal = simDraft.metrics[key].value;
      }
      range.value = String(displayVal);
      valStrong.textContent = formatMetricValue(meta, displayVal);
    });
  }

  function renderTrySliders(data) {
    renderTrySliderBox("tray-try-sliders", "tray", getTrayBoundMetrics(data.binding_profile), data);
    renderTrySliderBox("pet-try-sliders", "pet", getPetBoundMetrics(data), data);
    syncScenarioButtons();
  }

  // ==================== CHARACTER BAR & PICKER MODAL ====================
  function packBadgeText(p) {
    if (p.has_scene) return t("char.badgeScene");
    return p.source_kind === "zip" ? t("char.badgeZip") : t("char.badgeBuiltin");
  }

  function renderCharacterBar(data) {
    const pack = data.active_pack;
    document.getElementById("active-char-name").textContent = pack.name || pack.id;
    const badge = document.getElementById("active-char-badge");
    badge.textContent = packBadgeText(pack);
    badge.classList.toggle("scene", Boolean(pack.has_scene));
  }

  function renderCharacterModalList(data) {
    if (!data) return;
    const grid = document.getElementById("char-picker-grid");
    const emptyEl = document.getElementById("char-picker-empty");
    const query = (document.getElementById("char-picker-search").value || "").trim().toLowerCase();

    const sig =
      I18N.getLang() + "|" +
      query + "|" +
      data.active_pack.id + "|" + data.active_pack.path + "|" +
      data.available_packs.map((p) => p.id + ":" + p.path + ":" + p.name + ":" + p.has_scene).join(",");
    if (sig === lastPacksModalSig) return;
    lastPacksModalSig = sig;

    grid.innerHTML = "";
    const filtered = data.available_packs.filter((p) => {
      if (!query) return true;
      return (
        (p.name && p.name.toLowerCase().includes(query)) ||
        (p.author && p.author.toLowerCase().includes(query)) ||
        (p.id && p.id.toLowerCase().includes(query))
      );
    });

    emptyEl.classList.toggle("hidden", filtered.length > 0);
    for (const p of filtered) {
      const isActive = data.active_pack.id === p.id && data.active_pack.path === p.path;
      const item = document.createElement("div");
      item.className = "pack-item" + (isActive ? " active" : "");

      const info = document.createElement("div");
      const titleRow = document.createElement("div");
      titleRow.className = "pack-title-row";
      const strong = document.createElement("strong");
      strong.textContent = p.name;
      const badge = document.createElement("span");
      badge.className = "pack-badge" + (p.has_scene ? " scene" : "");
      badge.textContent = packBadgeText(p);
      titleRow.append(strong, badge);

      const metaDiv = document.createElement("div");
      metaDiv.className = "pack-meta";
      metaDiv.textContent = t("char.author", { author: p.author });
      info.append(titleRow, metaDiv);

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-xs" + (isActive ? " btn-primary" : "");
      btn.textContent = isActive ? t("char.inUse") : t("char.switch");

      const choosePack = async () => {
        mutationEpoch++;
        try {
          await invoke("select_pack", { packPath: p.path });
          previewKey = "";
          lastPacksModalSig = "";
          lastSceneSig = "";
          lastTrayBodyStagesSig = "";
          lastTrayStopsSig = "";
          closeCharPickerModal();
          await refreshAll(true);
          if (activeSurface === "pet") void pollPetPreview();
          document.getElementById("pack-import-toast").textContent = t("toast.switchedPack", { name: p.name });
        } catch (err) {
          document.getElementById("pack-import-toast").textContent = t("toast.switchFailed", { err: String(err) });
        }
      };

      item.onclick = choosePack;
      btn.onclick = (ev) => {
        ev.stopPropagation();
        void choosePack();
      };

      item.append(info, btn);
      grid.appendChild(item);
    }
  }

  function openCharPickerModal() {
    const modal = document.getElementById("char-picker-modal");
    modal.classList.remove("hidden");
    lastPacksModalSig = "";
    renderCharacterModalList(stateCache);
    const search = document.getElementById("char-picker-search");
    if (search) search.focus();
  }

  function closeCharPickerModal() {
    document.getElementById("char-picker-modal").classList.add("hidden");
  }

  function openTrayConflictModal(messageKey) {
    const modal = document.getElementById("tray-conflict-modal");
    const msgEl = document.getElementById("tray-conflict-message");
    if (!modal || !msgEl) return;
    msgEl.textContent = t(messageKey);
    modal.classList.remove("hidden");
    const okBtn = document.getElementById("btn-ok-conflict-modal");
    if (okBtn) okBtn.focus();
  }

  function closeTrayConflictModal() {
    const modal = document.getElementById("tray-conflict-modal");
    if (modal) modal.classList.add("hidden");
  }

  // ==================== RENDERING TRAY, FLOATING, SCENE, GENERAL, DEV ====================
  function syncTuneButtonLabel(btnId, subId) {
    const btn = document.getElementById(btnId);
    const sub = document.getElementById(subId);
    if (!btn || !sub) return;
    const open = !sub.classList.contains("hidden");
    btn.classList.toggle("btn-primary", open);
    btn.textContent = t("scene.layerTune") + (open ? " ▴" : " ▾");
  }

  function wireInlineTuneToggle(btnId, subId) {
    const btn = document.getElementById(btnId);
    const sub = document.getElementById(subId);
    if (!btn || !sub) return;
    syncTuneButtonLabel(btnId, subId);
    btn.onclick = () => {
      sub.classList.toggle("hidden");
      syncTuneButtonLabel(btnId, subId);
    };
  }

  function renderTraySurface(data, force = false) {
    const profile = data.binding_profile;

    const restoreBtn = document.getElementById("btn-restore-tray-default");
    restoreBtn.textContent = data.active_pack.has_default_bindings
      ? t("tray.restorePackDefault")
      : t("tray.restoreDefault");

    // Primary 3 channels: Body + Color Tint + Water Fill
    const bodySel = document.getElementById("simple-body-metric");
    const bm = profile.tray_bindings.body_anim.metric;
    if (!Array.from(bodySel.options).some((o) => o.value === bm)) {
      const opt = document.createElement("option");
      opt.value = bm;
      opt.textContent = I18N.metricLabel(bm);
      bodySel.appendChild(opt);
    }
    if (document.activeElement !== bodySel) bodySel.value = bm;

    const moodSel = document.getElementById("simple-mood-metric");
    const mCfg = profile.tray_bindings.mood_tint || {
      enabled: false,
      metric: "temp.cpu",
      levels: [65, 80],
      stops: []
    };
    if (document.activeElement !== moodSel) {
      moodSel.value = mCfg.enabled ? (mCfg.metric || "temp.cpu") : "";
    }
    const moodOff = !mCfg.enabled;
    const moodTuneBtn = document.getElementById("btn-tune-mood");
    moodTuneBtn.disabled = moodOff;
    if (moodOff) {
      document.getElementById("sub-tune-mood").classList.add("hidden");
      syncTuneButtonLabel("btn-tune-mood", "sub-tune-mood");
    }

    const effMoodStops = mCfg.stops && mCfg.stops.length ? mCfg.stops : defaultMoodStops();
    const effMoodMode = mCfg.mode || (effMoodStops.length > 2 ? "step" : "linear");
    const stopsRoot = document.getElementById("sub-tune-mood");
    const moodModeKey = "tray_mood";
    const stopsSig =
      I18N.getLang() + "|" + effMoodMode + "|" + (tintModeMap.get(moodModeKey) || "auto") + "|" + JSON.stringify(effMoodStops);
    if (stopsRoot && (force || !isActivelyTypingInput(stopsRoot)) && stopsSig !== lastTrayStopsSig) {
      lastTrayStopsSig = stopsSig;
      mountTintTunePanel(
        stopsRoot,
        moodModeKey,
        effMoodStops,
        effMoodMode,
        (nextStops, nextMode, toastKey) => {
          void saveProfileMutation((p) => {
            p.tray_bindings.mood_tint.enabled = true;
            p.tray_bindings.mood_tint.stops = nextStops;
            p.tray_bindings.mood_tint.mode = nextMode;
          }, "tray-save-toast", t(toastKey || "toast.autoSaved"));
        },
        () => {
          lastTrayStopsSig = "";
          if (stateCache) renderTraySurface(stateCache, true);
        }
      );
    }

    const fg = profile.tray_bindings.fill_gauge || {
      style: "backdrop",
      metric: "mem.usage",
      color: "#36d7cf",
      range: [0, 100],
      use_global_scale: true
    };
    const fillStyleSel = document.getElementById("simple-fill-style");
    if (document.activeElement !== fillStyleSel) fillStyleSel.value = fg.style || "backdrop";

    const fillMetricSel = document.getElementById("simple-fill-metric");
    if (document.activeElement !== fillMetricSel) fillMetricSel.value = fg.metric || "mem.usage";

    const fillColorInp = document.getElementById("simple-fill-color");
    const normColor = normalizeHexColor(fg.color);
    if (document.activeElement !== fillColorInp) {
      fillColorInp.value = normColor;
    }

    const fillOff = (fg.style || "backdrop") === "none";
    fillMetricSel.disabled = fillOff;
    fillColorInp.disabled = fillOff;

    const conflictBanner = document.getElementById("tray-conflict-banner");
    if (conflictBanner) {
      const hasConflict = Boolean(mCfg.enabled) && (fg.style || "backdrop") === "body";
      conflictBanner.classList.toggle("hidden", !hasConflict);
    }

    // Fine-tune panel for Tray Body Anim ([自动线性 | 手动分档] + column headers, zero fps controls)
    const packStates = orderedPackStates(data);
    const progStates = defaultTrayProgressionStates(packStates);
    const b = profile.tray_bindings.body_anim;
    const isBodyLinear = !Array.isArray(b.stages) || b.stages.length === 0;
    const effLinearRange =
      Array.isArray(b.linear_range) && b.linear_range.length === 2
        ? [clampPct(b.linear_range[0]), clampPct(b.linear_range[1])]
        : [0, 100];
    const validLinearStates = Array.isArray(b.linear_states)
      ? b.linear_states.filter((st) => packStates.includes(st))
      : [];
    const effLinearEndpoints = validLinearStates.length
      ? [validLinearStates[0], validLinearStates[validLinearStates.length - 1]]
      : [progStates[0], progStates[progStates.length - 1]];
    const bodyTuneRoot = document.getElementById("sub-tune-body");
    const bodyStagesSig =
      I18N.getLang() +
      "|" +
      packStates.join(",") +
      "|" +
      JSON.stringify({
        stages: b.stages || [],
        linear_range: b.linear_range || null,
        linear_states: b.linear_states || null,
        levels: b.levels || []
      });
    if (bodyTuneRoot && (force || !isActivelyTypingInput(bodyTuneRoot)) && bodyStagesSig !== lastTrayBodyStagesSig) {
      lastTrayBodyStagesSig = bodyStagesSig;
      const bodyOpts = packStates.map((st) => ({
        value: st,
        label: I18N.stateLabel(st)
      }));
      const manualRows = (b.stages || []).slice(0, packStates.length).map((s) => ({
        min_value: clampPct(s.min_value),
        targetValue: packStates.includes(s.state) ? s.state : packStates[0]
      }));
      mountStagedTunePanel(bodyTuneRoot, {
        isLinear: isBodyLinear,
        linearRange: effLinearRange,
        linearEndpoints: effLinearEndpoints,
        colTargetLabel: t("col.pose"),
        options: bodyOpts,
        manualRows,
        onSwitchToLinear: () => {
          let nextRange = [0, 100];
          let nextStates = progStates;
          if (Array.isArray(b.stages) && b.stages.length >= 2) {
            const sorted = b.stages.slice().sort((a, c) => (Number(a.min_value) || 0) - (Number(c.min_value) || 0));
            const first = sorted[0];
            const last = sorted[sorted.length - 1];
            nextRange = [clampPct(first.min_value), clampPct(last.min_value)];
            nextStates = sliceStatesBetween(packStates, first.state, last.state);
          }
          void saveProfileMutation((p) => {
            p.tray_bindings.body_anim.stages = [];
            p.tray_bindings.body_anim.linear_range = nextRange;
            p.tray_bindings.body_anim.linear_states = nextStates;
          }, "tray-save-toast", t("toast.autoSaved"));
        },
        onCommitLinear: (pair, endpoints) => {
          void saveProfileMutation((p) => {
            p.tray_bindings.body_anim.stages = [];
            p.tray_bindings.body_anim.linear_range = pair;
            p.tray_bindings.body_anim.linear_states = sliceStatesBetween(packStates, endpoints[0], endpoints[1]);
          }, "tray-save-toast", t("toast.autoSaved"));
        },
        onSwitchToManual: () => {
          const base = sliceStatesBetween(packStates, effLinearEndpoints[0], effLinearEndpoints[1]);
          const [lo, hi] = effLinearRange;
          const nextStages = base.map((st, idx) => ({
            min_value:
              base.length <= 1
                ? lo
                : Math.round(lo + ((hi - lo) * idx) / base.length),
            state: st
          }));
          void saveProfileMutation((p) => {
            p.tray_bindings.body_anim.linear_range = null;
            p.tray_bindings.body_anim.linear_states = null;
            p.tray_bindings.body_anim.stages = nextStages;
          }, "tray-save-toast", t("toast.autoSaved"));
        },
        onCommitManual: (rows) => {
          void saveProfileMutation((p) => {
            p.tray_bindings.body_anim.linear_range = null;
            p.tray_bindings.body_anim.linear_states = null;
            p.tray_bindings.body_anim.stages = rows.map((r) => ({
              min_value: clampPct(r.min_value),
              state: r.targetValue
            }));
          }, "tray-save-toast", t("toast.autoSaved"));
        },
        onAddManual: () => {
          const cur = (b.stages || []).slice(0, packStates.length);
          const maxMin = cur.reduce((mx, s) => Math.max(mx, Number(s.min_value) || 0), 0);
          const used = new Set(cur.map((s) => s.state));
          const nextState = packStates.find((s) => !used.has(s)) || packStates[packStates.length - 1] || "calm";
          const nextStages = cur.concat([
            { min_value: Math.min(100, Math.round(maxMin < 90 ? maxMin + 20 : 100)), state: nextState }
          ]);
          void saveProfileMutation((p) => {
            p.tray_bindings.body_anim.linear_range = null;
            p.tray_bindings.body_anim.linear_states = null;
            p.tray_bindings.body_anim.stages = nextStages;
          }, "tray-save-toast", t("toast.autoSaved"));
        }
      });
    }
  }

  function renderPetSurface(data) {
    const pc = data.pet_config || {
      enabled: true,
      size_px: 64,
      show_metrics: true,
      click_through: false,
      opacity: 100
    };

    const hiddenBadge = document.getElementById("pet-preview-badge");
    hiddenBadge.classList.toggle("hidden", Boolean(pc.enabled));

    const statusLine = document.getElementById("pet-status-line");
    statusLine.textContent = pc.enabled
      ? t("pet.statusShown", { size: pc.size_px || 64, opacity: pc.opacity ?? 100 })
      : t("pet.statusHidden");

    const petEnabled = document.getElementById("pet-enabled");
    if (document.activeElement !== petEnabled) petEnabled.checked = Boolean(pc.enabled);

    document.querySelectorAll("[data-pet-size]").forEach((btn) => {
      const sz = parseInt(btn.getAttribute("data-pet-size"), 10);
      btn.classList.toggle("active", sz === (pc.size_px || 64));
    });

    const opacityInp = document.getElementById("pet-opacity");
    const opacityVal = pc.opacity ?? 100;
    if (document.activeElement !== opacityInp) {
      opacityInp.value = String(opacityVal);
      document.getElementById("pet-opacity-val").textContent = opacityVal + "%";
    }

    const petShowMetrics = document.getElementById("pet-show-metrics");
    if (document.activeElement !== petShowMetrics) petShowMetrics.checked = Boolean(pc.show_metrics);

    const petClickThrough = document.getElementById("pet-click-through");
    if (document.activeElement !== petClickThrough) petClickThrough.checked = Boolean(pc.click_through);

    const hasScene = Boolean(data.active_pack && data.active_pack.has_scene && data.active_pack.scene_def);
    document.getElementById("pet-sync-note-card").classList.toggle("hidden", hasScene);
    renderSceneBindingsCard(data);
    renderTrayLayersCard(data);
  }

  function buildSceneOverrideDraft(data) {
    const cur = (data && data.scene_override) || {};
    return {
      layer_overrides: JSON.parse(JSON.stringify(cur.layer_overrides || {})),
      composite_enabled: JSON.parse(JSON.stringify(cur.composite_enabled || {}))
    };
  }

  async function pushSceneOverride(packId, ovDraft, toastMsg) {
    mutationEpoch++;
    const toast = document.getElementById("scene-save-toast");
    const prevOv = stateCache ? stateCache.scene_override : null;
    if (stateCache) {
      stateCache.scene_override = JSON.parse(JSON.stringify(ovDraft));
      lastSceneSig = "";
      lastTrySigs.pet = "";
      renderSceneBindingsCard(stateCache, true);
      renderTrySliders(stateCache);
    }
    toast.textContent = t("toast.applying");
    try {
      await invoke("save_scene_override", { packId, overrideCfg: ovDraft });
      lastSceneSig = "";
      lastTrySigs.pet = "";
      await refreshAll(false);
      if (activeSurface === "pet") void pollPetPreview();
      toast.textContent = toastMsg || t("toast.saved");
    } catch (err) {
      if (stateCache && prevOv !== null) {
        stateCache.scene_override = prevOv;
        lastSceneSig = "";
        renderSceneBindingsCard(stateCache, true);
      }
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  }

  // Tray layers: each plays a pack animation (speed lives in the animation); the user picks the
  // metric that drives it. Persisted as a per-layer override keyed `tray:<id>`.
  let lastTrayLayersSig = "";
  function renderTrayLayersCard(data, force = false) {
    const layers = (data.active_pack && data.active_pack.tray_layers) || [];
    const hasLayers = layers.length > 0;
    document.getElementById("tray-layers-card").classList.remove("hidden");
    const note = document.getElementById("tray-layers-note");
    note.textContent = hasLayers ? t("tray.layersNote") : t("tray.noLayers");
    const wrap = document.getElementById("tray-layers-list");
    const ov = buildSceneOverrideDraft(data);
    const sig =
      I18N.getLang() + "|" + data.active_pack.id + "|" + JSON.stringify(layers) + "|" +
      JSON.stringify(ov.layer_overrides) + "|" + unavailableSig();
    if (!force && sig === lastTrayLayersSig) return;
    if (!force && isActivelyTypingInput(wrap)) return;
    lastTrayLayersSig = sig;
    wrap.innerHTML = "";
    const packId = data.active_pack.id;
    for (const layer of layers) {
      const key = layer.id; // already the runtime id `tray:<id>`
      const lov = ov.layer_overrides[key] || {};
      const effEnabled = lov.enabled !== undefined && lov.enabled !== null ? lov.enabled : layer.enabled;
      const effMetric = resolveOverrideMetric(lov.metric, layer.metric);

      const card = document.createElement("div");
      card.className = "rule-row-card";
      const row = document.createElement("div");
      row.className = "rule-row-main";

      const enLbl = document.createElement("label");
      enLbl.className = "inline-check rule-row-name";
      const enChk = document.createElement("input");
      enChk.type = "checkbox";
      enChk.checked = Boolean(effEnabled);
      enChk.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[key] = Object.assign({}, next.layer_overrides[key], { enabled: enChk.checked });
        void pushTrayLayerOverride(packId, next);
      };
      const nameSpan = document.createElement("span");
      nameSpan.textContent = layer.name || layer.id;
      enLbl.append(enChk, nameSpan);

      const mSel = document.createElement("select");
      const constOpt = document.createElement("option");
      constOpt.value = "__none__";
      constOpt.textContent = t("scene.layerMetricNone");
      mSel.appendChild(constOpt);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = t("scene.layerMetricFollow", { metric: I18N.metricShortLabel(m.key) });
        markMetricOption(o, m.key, m.key === effMetric);
        mSel.appendChild(o);
      }
      if (effMetric && !Array.from(mSel.options).some((o) => o.value === effMetric)) {
        const extra = document.createElement("option");
        extra.value = effMetric;
        extra.textContent = t("scene.layerMetricFollow", { metric: I18N.metricShortLabel(effMetric) });
        mSel.appendChild(extra);
      }
      mSel.value = effMetric || "__none__";
      flagMetricSelect(mSel, effMetric);
      mSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[key] = Object.assign({}, next.layer_overrides[key], {
          metric: mSel.value || "__none__",
          use_normalized: true
        });
        void pushTrayLayerOverride(packId, next);
      };

      const tag = document.createElement("span");
      tag.className = "muted-tag";
      tag.textContent = t("tray.layerAnimation", { name: layer.animation_name });
      row.append(enLbl, mSel, tag);
      card.appendChild(row);
      wrap.appendChild(card);
    }
  }

  async function pushTrayLayerOverride(packId, next) {
    await pushSceneOverride(packId, next, t("toast.trayLayerSaved"));
    const toast = document.getElementById("tray-save-toast");
    if (toast) toast.textContent = t("toast.trayLayerSaved");
    lastTrayLayersSig = "";
    if (stateCache) renderTrayLayersCard(stateCache, true);
  }

  function renderSceneBindingsCard(data, force = false) {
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

    const sig =
      I18N.getLang() + "|" +
      packId + "|" +
      JSON.stringify(sceneDef) + "|" +
      JSON.stringify(ov) + "|" +
      JSON.stringify(data.metric_scales || {}) + "|" +
      unavailableSig() + "|" +
      JSON.stringify(Array.from(tintModeMap.entries())) + "|" +
      JSON.stringify(Array.from(speedModeMap.entries())) + "|" +
      Array.from(expandedSceneLayers).sort().join(",");
    if (!force && sig === lastSceneSig) return;
    const layersWrap = document.getElementById("scene-layers-bindings-list");
    if (!force && isActivelyTypingInput(layersWrap)) return;
    lastSceneSig = sig;

    layersWrap.innerHTML = "";
    for (const layer of sceneDef.layers || []) {
      const lov = ov.layer_overrides[layer.id] || {};
      const isTintLayer = layer.kind === "tint";
      const isOpacityOnlyLayer = !isTintLayer && !layer.metric && Boolean(layer.opacity_metric);
      const effEnabled = lov.enabled !== undefined && lov.enabled !== null ? lov.enabled : layer.enabled;
      const baseLayerMetric = isTintLayer
        ? layer.metric || layer.tint_metric
        : isOpacityOnlyLayer
          ? layer.opacity_metric
          : layer.metric;
      const effMetric = resolveOverrideMetric(
        isOpacityOnlyLayer ? lov.opacity_metric : lov.metric,
        baseLayerMetric
      );
      const metricChanged = effMetric !== (baseLayerMetric || "");
      const useNorm = lov.use_normalized !== undefined && lov.use_normalized !== null
        ? Boolean(lov.use_normalized)
        : metricChanged;
      const hasAuthoredVisGte = layer.visible_gte !== null && layer.visible_gte !== undefined;
      const hasAuthoredVisLte = layer.visible_lte !== null && layer.visible_lte !== undefined;
      const hasAuthoredVis = hasAuthoredVisGte || hasAuthoredVisLte;
      const isStaticDecor =
        !isTintLayer &&
        layer.playback === "loop" &&
        !layer.metric &&
        !hasAuthoredVis &&
        !layer.opacity_metric;
      const isCompositeOnly = isStaticDecor && Boolean(layer.only_when_composite);

      const effVisGte = lov.visible_gte !== undefined && lov.visible_gte !== null ? lov.visible_gte : layer.visible_gte;
      const effVisLte = lov.visible_lte !== undefined && lov.visible_lte !== null ? lov.visible_lte : layer.visible_lte;

      const cardEl = document.createElement("div");
      cardEl.className = "rule-row-card";

      const enLbl = document.createElement("label");
      enLbl.className = "inline-check rule-row-name";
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

      // Static decorative or composite-linked layer (no direct metric/vis controls)
      if (isStaticDecor) {
        const staticRow = document.createElement("div");
        staticRow.className = "rule-row-static";
        const tag = document.createElement("span");
        tag.className = "muted-tag";
        tag.textContent = isCompositeOnly ? t("scene.compositeLayer") : t("scene.staticLayer");
        staticRow.append(enLbl, tag);
        cardEl.appendChild(staticRow);
        layersWrap.appendChild(cardEl);
        continue;
      }

      const mainRow = document.createElement("div");
      mainRow.className = "rule-row-main";

      const mSel = document.createElement("select");
      const constOpt = document.createElement("option");
      constOpt.value = "__none__";
      constOpt.textContent = isTintLayer ? t("tray.moodNone") : t("scene.layerMetricNone");
      mSel.appendChild(constOpt);
      for (const m of METRIC_OPTIONS) {
        const o = document.createElement("option");
        o.value = m.key;
        o.textContent = t("scene.layerMetricFollow", { metric: I18N.metricShortLabel(m.key) });
        markMetricOption(o, m.key, m.key === effMetric);
        mSel.appendChild(o);
      }
      if (effMetric && !Array.from(mSel.options).some((o) => o.value === effMetric)) {
        const extra = document.createElement("option");
        extra.value = effMetric;
        extra.textContent = t("scene.layerMetricFollow", { metric: I18N.metricShortLabel(effMetric) });
        mSel.appendChild(extra);
      }
      mSel.value = effMetric || "__none__";
      flagMetricSelect(mSel, effMetric);
      mSel.onchange = () => {
        const next = buildSceneOverrideDraft(stateCache);
        const patch = isOpacityOnlyLayer
          ? { opacity_metric: mSel.value || "__none__", use_normalized: true }
          : { metric: mSel.value || "__none__", use_normalized: true };
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], patch);
        void pushSceneOverride(
          packId,
          next,
          isTintLayer ? t("toast.sceneTintMetricSaved") : t("toast.sceneMetricSaved")
        );
      };

      const isExpanded = expandedSceneLayers.has(layer.id);
      const subRow = document.createElement("div");
      subRow.className = "rule-row-sub rule-sub-block" + (isExpanded ? "" : " hidden");

      // Independent Tint Layer: metric dropdown + [微调 ▾] ([自动线性 | 手动节点] + column headers)
      if (isTintLayer) {
        const baseTintKey = layer.metric || layer.tint_metric || "temp.cpu";
        const effStops =
          Array.isArray(lov.tint_stops) && lov.tint_stops.length > 0
            ? lov.tint_stops
            : layer.tint_palette === "custom" && Array.isArray(layer.tint_stops) && layer.tint_stops.length > 0
              ? layer.tint_stops.map((s) => ({
                value: rawMetricValToPct(baseTintKey, s.value, data.metric_scales),
                color: s.color,
                strength: s.strength
              }))
              : legacyPaletteToStops(layer.tint_palette);

        mountTintTunePanel(
          subRow,
          "scene:" + layer.id,
          effStops,
          lov.tint_mode || null,
          (nextStops, nextMode, toastKey) => {
            const next = buildSceneOverrideDraft(stateCache);
            next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
              tint_palette: "custom",
              tint_stops: nextStops,
              tint_mode: nextMode,
              use_normalized: true
            });
            void pushSceneOverride(packId, next, t(toastKey || "toast.scenePaletteSaved"));
          },
          () => {
            lastSceneSig = "";
            if (stateCache) renderSceneBindingsCard(stateCache, true);
          }
        );

        const tuneBtn = document.createElement("button");
        tuneBtn.type = "button";
        tuneBtn.className = "btn btn-xs" + (isExpanded ? " btn-primary" : "");
        tuneBtn.textContent = t("scene.layerTune") + (isExpanded ? " ▴" : " ▾");
        tuneBtn.onclick = () => {
          if (expandedSceneLayers.has(layer.id)) {
            expandedSceneLayers.delete(layer.id);
          } else {
            expandedSceneLayers.add(layer.id);
          }
          const openNow = expandedSceneLayers.has(layer.id);
          subRow.classList.toggle("hidden", !openNow);
          tuneBtn.classList.toggle("btn-primary", openNow);
          tuneBtn.textContent = t("scene.layerTune") + (openNow ? " ▴" : " ▾");
        };

        mainRow.append(enLbl, mSel, tuneBtn);
        cardEl.append(mainRow, subRow);
        layersWrap.appendChild(cardEl);
        continue;
      }

      const normalizeValToPct = (raw, metricKeyOverride) => {
        const mKey = metricKeyOverride || layer.metric;
        if (mKey) {
          return rawMetricValToPct(mKey, raw, data.metric_scales);
        }
        const rng = layer.level_range || [0, 100];
        if (useNorm && rng[1] > rng[0]) {
          return Math.round(((raw - rng[0]) / (rng[1] - rng[0])) * 100);
        }
        return raw;
      };

      const pushLayerPatch = (patch) => {
        const next = buildSceneOverrideDraft(stateCache);
        next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], patch);
        void pushSceneOverride(packId, next, t("toast.autoSaved"));
      };

      let hasTuneSections = false;

      // Section 1: Unified Tuning (StageAnim / Speed / LevelFrame / Dynamic Opacity — zero client FPS!)
      if (layer.playback === "stage_anim" && Array.isArray(layer.stages) && layer.stages.length > 0) {
        hasTuneSections = true;
        const stageLinearRange =
          Array.isArray(lov.linear_pct_range) && lov.linear_pct_range.length === 2
            ? [clampPct(lov.linear_pct_range[0]), clampPct(lov.linear_pct_range[1])]
            : [0, 100];
        const stageWrap = document.createElement("div");
        stageWrap.className = "rule-sub-block";
        mountSceneCustomStageSection(stageWrap, {
          customStages: lov.custom_stages,
          linearRange: stageLinearRange,
          linearStageRange: lov.linear_stage_range,
          colTargetLabel: t("col.clip"),
          options: layer.stages.map((st, idx) => ({ value: idx, label: st.name })),
          onCommitPatch: pushLayerPatch
        });
        subRow.appendChild(stageWrap);
      } else if (layer.playback === "speed") {
        hasTuneSections = true;
        const spdWrap = document.createElement("div");
        spdWrap.className = "rule-sub-block";
        mountSpeedTunePanel(
          spdWrap,
          layer.id,
          lov,
          pushLayerPatch,
          () => {
            lastSceneSig = "";
            if (stateCache) renderSceneBindingsCard(stateCache, true);
          }
        );
        subRow.appendChild(spdWrap);
      } else if (layer.playback === "level_frame" && Array.isArray(layer.frames) && layer.frames.length > 1) {
        hasTuneSections = true;
        const curRange =
          Array.isArray(lov.linear_pct_range) && lov.linear_pct_range.length === 2
            ? [clampPct(lov.linear_pct_range[0]), clampPct(lov.linear_pct_range[1])]
            : [
              clampPct(normalizeValToPct(layer.level_range ? layer.level_range[0] : 0, useNorm ? layer.metric : null)),
              clampPct(normalizeValToPct(layer.level_range ? layer.level_range[1] : 100, useNorm ? layer.metric : null))
            ];
        const lvlWrap = document.createElement("div");
        lvlWrap.className = "rule-sub-block";
        mountSceneCustomStageSection(lvlWrap, {
          customStages: lov.custom_stages,
          linearRange: curRange,
          linearStageRange: lov.linear_stage_range,
          colTargetLabel: t("col.frame"),
          options: layer.frames.map((_, idx) => ({
            value: idx,
            label: t("tune.frameOption", { idx: idx + 1 })
          })),
          onCommitPatch: pushLayerPatch
        });
        subRow.appendChild(lvlWrap);
      } else if (isOpacityOnlyLayer) {
        hasTuneSections = true;
        const curRange =
          Array.isArray(lov.linear_pct_range) && lov.linear_pct_range.length === 2
            ? [clampPct(lov.linear_pct_range[0]), clampPct(lov.linear_pct_range[1])]
            : [0, 100];
        const rawOut =
          Array.isArray(lov.opacity_output_range) && lov.opacity_output_range.length === 2
            ? lov.opacity_output_range
            : Array.isArray(layer.opacity_output_range) && layer.opacity_output_range.length === 2
              ? layer.opacity_output_range
              : [0.2, 1.0];
        const outPct = [clampPct(Math.round(rawOut[0] * 100)), clampPct(Math.round(rawOut[1] * 100))];
        const opWrap = document.createElement("div");
        opWrap.className = "rule-sub-block";
        opWrap.appendChild(makeColHeaderRow("grid-speed-linear", [t("col.rangePct"), t("col.opacityPct")]));
        const opList = document.createElement("div");
        opList.className = "tint-stops-list";
        [
          { prefix: t("tune.prefixStart"), pct: curRange[0], op: outPct[0], idx: 0 },
          { prefix: t("tune.prefixEnd"), pct: curRange[1], op: outPct[1], idx: 1 }
        ].forEach((sp) => {
          const row = document.createElement("div");
          row.className = "grid-speed-linear";
          row.append(
            makePctInputWrap(sp.prefix, sp.pct, t("col.rangePct"), (v) => {
              const nextRange = sp.idx === 0 ? [v, curRange[1]] : [curRange[0], v];
              pushLayerPatch({ linear_pct_range: nextRange, use_normalized: true });
            }),
            makePlainPctInput(sp.op, t("col.opacityPct"), (opVal) => {
              const nextOut =
                sp.idx === 0 ? [opVal / 100, outPct[1] / 100] : [outPct[0] / 100, opVal / 100];
              pushLayerPatch({ opacity_output_range: nextOut, use_normalized: true });
            })
          );
          opList.appendChild(row);
        });
        opWrap.appendChild(opList);
        subRow.appendChild(opWrap);
      }

      // Section 2: Visibility threshold with column headers (ONLY if authored in Studio)
      if (hasAuthoredVis) {
        hasTuneSections = true;
        const visRows = [];
        if (hasAuthoredVisGte) {
          visRows.push({
            prefix: "≥",
            pct: normalizeValToPct(effVisGte, useNorm ? layer.metric : null),
            target: t("tune.visShowTarget"),
            onCommit: (gVal) => {
              const next = buildSceneOverrideDraft(stateCache);
              next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
                visible_gte: gVal,
                use_normalized: true
              });
              void pushSceneOverride(packId, next, t("toast.sceneGteSaved"));
            }
          });
        }
        if (hasAuthoredVisLte) {
          visRows.push({
            prefix: "≤",
            pct: normalizeValToPct(effVisLte, useNorm ? layer.metric : null),
            target: t("tune.visShowTarget"),
            onCommit: (lVal) => {
              const next = buildSceneOverrideDraft(stateCache);
              next.layer_overrides[layer.id] = Object.assign({}, next.layer_overrides[layer.id], {
                visible_lte: lVal,
                use_normalized: true
              });
              void pushSceneOverride(packId, next, t("toast.sceneGteSaved"));
            }
          });
        }
        const visWrap = document.createElement("div");
        visWrap.className = "rule-sub-block";
        mountEndpointTunePanel(visWrap, t("col.thresholdPct"), t("col.effect"), null, visRows);
        subRow.appendChild(visWrap);
      }

      if (hasTuneSections) {
        const tuneBtn = document.createElement("button");
        tuneBtn.type = "button";
        tuneBtn.className = "btn btn-xs" + (isExpanded ? " btn-primary" : "");
        tuneBtn.textContent = t("scene.layerTune") + (isExpanded ? " ▴" : " ▾");
        tuneBtn.onclick = () => {
          if (expandedSceneLayers.has(layer.id)) {
            expandedSceneLayers.delete(layer.id);
          } else {
            expandedSceneLayers.add(layer.id);
          }
          const openNow = expandedSceneLayers.has(layer.id);
          subRow.classList.toggle("hidden", !openNow);
          tuneBtn.classList.toggle("btn-primary", openNow);
          tuneBtn.textContent = t("scene.layerTune") + (openNow ? " ▴" : " ▾");
        };
        mainRow.append(enLbl, mSel, tuneBtn);
        cardEl.append(mainRow, subRow);
      } else {
        mainRow.classList.add("rule-row-main-nofillbtn");
        mainRow.append(enLbl, mSel);
        cardEl.appendChild(mainRow);
      }

      layersWrap.appendChild(cardEl);
    }
  }

  function renderGeneralAndDev(data) {
    const autoChk = document.getElementById("chk-autostart");
    if (document.activeElement !== autoChk) autoChk.checked = Boolean(data.autostart_enabled);

    const pausedChk = document.getElementById("chk-paused");
    if (document.activeElement !== pausedChk) pausedChk.checked = Boolean(data.paused);

    const policy = data.unavailable_policy === "static" ? "static" : "hide";
    document.getElementById("btn-unavail-hide").classList.toggle("active", policy === "hide");
    document.getElementById("btn-unavail-static").classList.toggle("active", policy === "static");

    document.getElementById("packs-dir-path").textContent = data.user_packs_dir || data.packs_dir;
    document.getElementById("app-version-label").textContent = "v" + (data.app_version || "0.2.0");

    if (data.metric_scales) {
      const ms = data.metric_scales;
      const syncPair = (minId, maxId, arr) => {
        const e0 = document.getElementById(minId);
        const e1 = document.getElementById(maxId);
        if (e0 && document.activeElement !== e0 && Array.isArray(arr)) e0.value = String(arr[0]);
        if (e1 && document.activeElement !== e1 && Array.isArray(arr)) e1.value = String(arr[1]);
      };
      syncPair("scale-temp-cpu-min", "scale-temp-cpu-max", ms.temp_cpu);
      syncPair("scale-temp-gpu-min", "scale-temp-gpu-max", ms.temp_gpu);
      syncPair("scale-fan-rpm-min", "scale-fan-rpm-max", ms.fan_rpm);
      syncPair("scale-net-speed-min", "scale-net-speed-max", ms.net_speed);
    }

    const simActive = Boolean(data.simulation && data.simulation.enabled);
    document.getElementById("sim-warning-banner").classList.toggle("hidden", !simActive);

    const sensorSupported = data.sensor_sources_supported !== false;
    const sensorCard = document.getElementById("sensor-source-card");
    if (sensorCard) sensorCard.classList.toggle("hidden", !sensorSupported);
    if (sensorSupported && data.sensor_status) {
      renderSensorSourceCard(data.sensor_status);
      syncSensorPromptModal(data.sensor_status);
    }

    // Dev diagnostics visibility strictly controlled by --dev flag
    const devMode = Boolean(data.dev_mode);
    document.getElementById("btn-tab-dev").classList.toggle("hidden", !devMode);
    document.getElementById("view-dev").classList.toggle("hidden", !devMode);
    if (!devMode && activeTab === "dev") {
      setActiveTab("sprite");
    }
    if (devMode) {
      renderDevTab(data);
    }
  }

  function updatePinnedFieldsVisibility(mode) {
    const isPinned = mode === "PINNED";
    document.getElementById("wrap-pinned-state").classList.toggle("hidden", !isPinned);
    document.getElementById("wrap-pinned-fill").classList.toggle("hidden", !isPinned);
  }

  function syncPinnedFillLabel(level) {
    const lvl = Math.max(0, Math.min(8, Math.round(Number(level) || 0)));
    const pct = Math.round((lvl / 8) * 100);
    document.getElementById("bind-pinned-fill-label").textContent = lvl + "/8 · " + pct + "%";
  }

  let devSimBuiltLang = "";
  function renderDevTab(data) {
    const p = data.binding_profile;
    const modeSel = document.getElementById("bind-tray-mode");
    const normMode = p.tray_mode === "PINNED" ? "PINNED" : "AUTO_PARALLEL";
    if (document.activeElement !== modeSel) modeSel.value = normMode;
    updatePinnedFieldsVisibility(normMode);

    const stateSel = document.getElementById("bind-pinned-state");
    if (document.activeElement !== stateSel) stateSel.value = p.pinned_state || "calm";

    const fillSlider = document.getElementById("bind-pinned-fill-level");
    const fillLvl = Math.max(0, Math.min(8, Math.round(Number(p.pinned_fill_level ?? 4))));
    if (document.activeElement !== fillSlider) {
      fillSlider.value = String(fillLvl);
      syncPinnedFillLabel(fillLvl);
    }

    ensureSimDraft(data.simulation);
    const simChk = document.getElementById("sim-enabled");
    if (document.activeElement !== simChk) {
      simChk.checked = Boolean(data.simulation && data.simulation.enabled);
    }

    const container = document.getElementById("sim-controls");
    if (devSimBuiltLang !== I18N.getLang() || !container.children.length) {
      devSimBuiltLang = I18N.getLang();
      container.innerHTML = "";
      for (const meta of METRIC_OPTIONS) {
        const item = document.createElement("div");
        item.className = "sim-item";
        item.dataset.metricKey = meta.key;

        const head = document.createElement("div");
        head.className = "sim-item-head";
        const lbl = document.createElement("span");
        lbl.textContent = I18N.metricShortLabel(meta.key);
        const valStrong = document.createElement("strong");
        head.append(lbl, valStrong);

        const range = document.createElement("input");
        range.type = "range";
        range.min = "0";
        range.max = String(meta.max);
        range.step = String(meta.step);
        range.oninput = () => {
          ensureSimDraft(stateCache && stateCache.simulation);
          const v = parseFloat(range.value);
          simDraft.metrics[meta.key].value = v;
          valStrong.textContent = formatMetricValue(meta, v);
          activeTryScenario = null;
          if (simDraft.enabled) pushSimulationQueued();
        };

        const availLbl = document.createElement("label");
        availLbl.className = "inline-check";
        const availChk = document.createElement("input");
        availChk.type = "checkbox";
        availChk.onchange = () => {
          ensureSimDraft(stateCache && stateCache.simulation);
          simDraft.metrics[meta.key].available = availChk.checked;
          if (simDraft.enabled) pushSimulationQueued();
        };
        const availSpan = document.createElement("span");
        availSpan.textContent = t("dev.simSensorAvail");
        availLbl.append(availChk, availSpan);

        item.append(head, range, availLbl);
        container.appendChild(item);
      }
    }

    // Sync dev slider values without disrupting active drag
    container.querySelectorAll(".sim-item").forEach((item) => {
      const key = item.dataset.metricKey;
      const meta = METRIC_MAP.get(key);
      if (!meta || !simDraft || !simDraft.metrics[key]) return;
      const entry = simDraft.metrics[key];
      const range = item.querySelector("input[type='range']");
      const availChk = item.querySelector("input[type='checkbox']");
      const valStrong = item.querySelector("strong");
      if (range && document.activeElement !== range) {
        range.value = String(entry.value);
        if (valStrong) valStrong.textContent = formatMetricValue(meta, entry.value);
      }
      if (availChk && document.activeElement !== availChk) {
        availChk.checked = Boolean(entry.available);
      }
    });

    const diag = data.snapshot
      ? { capabilities: data.snapshot.capabilities, diagnostics: data.snapshot.diagnostics }
      : { info: t("dev.diagWaiting") };
    document.getElementById("diag-json").textContent = JSON.stringify(diag, null, 2);
  }

  // ==================== LANGUAGE & REFRESH ====================
  function applyLanguageUi(lang, persistToBackend) {
    const normalized = I18N.setLang(lang);
    document.getElementById("btn-lang-zh").classList.toggle("active", normalized === "zh-CN");
    document.getElementById("btn-lang-en").classList.toggle("active", normalized === "en-US");

    I18N.applyDomTranslations(document);
    populateStaticSelects();
    syncTuneButtonLabel("btn-tune-body", "sub-tune-body");
    syncTuneButtonLabel("btn-tune-mood", "sub-tune-mood");

    lastSceneSig = "";
    lastTrayBodyStagesSig = "";
    lastTrayStopsSig = "";
    lastTrySigs = { tray: "", pet: "" };
    lastPacksModalSig = "";

    if (stateCache) {
      stateCache.language = normalized;
      renderCharacterBar(stateCache);
      renderTraySurface(stateCache);
      renderPetSurface(stateCache);
      renderTrySliders(stateCache);
      renderGeneralAndDev(stateCache);
      if (!document.getElementById("char-picker-modal").classList.contains("hidden")) {
        renderCharacterModalList(stateCache);
      }
    }

    if (persistToBackend) {
      mutationEpoch++;
      void invoke("set_language", { language: normalized }).catch((err) => {
        console.error("set_language failed:", err);
      });
    }
  }

  async function refreshAll(forceFull) {
    if (!forceFull && refreshInFlight) return;
    const startEpoch = mutationEpoch;
    refreshInFlight = true;
    try {
      const data = await invoke("get_full_state");
      if (!forceFull && startEpoch !== mutationEpoch) {
        return;
      }
      stateCache = data;
      if (data.simulation && !data.simulation.enabled) {
        activeTryScenario = "live";
      }
      if (!simDraft || forceFull) {
        simDraft = JSON.parse(JSON.stringify(data.simulation || { enabled: false, metrics: {} }));
      } else {
        simDraft.enabled = Boolean(data.simulation && data.simulation.enabled);
      }
      if (data.language && I18N.normalizeLang(data.language) !== I18N.getLang()) {
        applyLanguageUi(data.language, false);
      } else if (forceFull) {
        populateStaticSelects();
      }
      renderCharacterBar(data);
      renderTraySurface(data);
      renderPetSurface(data);
      renderTrySliders(data);
      renderGeneralAndDev(data);
      refreshMetricAvailabilityMarks();
      if (!document.getElementById("char-picker-modal").classList.contains("hidden")) {
        renderCharacterModalList(data);
      }
      await ensurePreviewFrames(data.resolved, data.active_pack.id);
    } catch (err) {
      console.error("refreshAll failed:", err);
    } finally {
      refreshInFlight = false;
    }
  }

  // ==================== MUTATION HELPERS ====================
  async function saveProfileMutation(mutator, toastId, toastMsg) {
    if (!stateCache) return;
    mutationEpoch++;
    const toast = document.getElementById(toastId);
    if (toast) toast.textContent = t("toast.applying");
    const prevProfile = stateCache.binding_profile;
    try {
      const next = JSON.parse(JSON.stringify(prevProfile));
      next.id = "custom";
      next.name = "Custom";
      mutator(next);
      stateCache.binding_profile = next;
      lastTrayBodyStagesSig = "";
      lastTrayStopsSig = "";
      lastTrySigs.tray = "";
      populateStaticSelects();
      renderTraySurface(stateCache, true);
      renderTrySliders(stateCache);
      await invoke("save_binding_profile", { profile: next });
      await refreshAll(true);
      if (activeSurface === "pet") void pollPetPreview();
      if (toast) toast.textContent = toastMsg || t("toast.autoSaved");
    } catch (err) {
      stateCache.binding_profile = prevProfile;
      lastTrayBodyStagesSig = "";
      lastTrayStopsSig = "";
      renderTraySurface(stateCache, true);
      if (toast) toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  }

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
      if (activeSurface === "pet") void pollPetPreview();
      toast.textContent = toastMsg || t("toast.saved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  }

  async function handlePackZipImport(input) {
    const file = input.files && input.files[0];
    if (!file) return;
    mutationEpoch++;
    const toast = document.getElementById("pack-import-toast");
    toast.textContent = t("toast.importing", { name: file.name });
    try {
      const buf = await file.arrayBuffer();
      const bytes = Array.from(new Uint8Array(buf));
      const summary = await invoke("import_pack_zip", {
        filename: file.name,
        bytes,
        applyDefaultBindings: true
      });
      previewKey = "";
      lastPacksModalSig = "";
      lastSceneSig = "";
      lastTrayBodyStagesSig = "";
      lastTrayStopsSig = "";
      closeCharPickerModal();
      await refreshAll(true);
      if (activeSurface === "pet") void pollPetPreview();
      toast.textContent = t("toast.imported", { name: summary.name });
    } catch (err) {
      toast.textContent = t("toast.importFailed", { err: String(err) });
    } finally {
      input.value = "";
    }
  }

  // ==================== EVENT WIRING ====================
  document.getElementById("btn-tab-sprite").onclick = () => setActiveTab("sprite");
  document.getElementById("btn-tab-general").onclick = () => setActiveTab("general");
  document.getElementById("btn-tab-dev").onclick = () => setActiveTab("dev");

  document.getElementById("btn-surface-tray").onclick = () => setActiveSurface("tray");
  document.getElementById("btn-surface-pet").onclick = () => setActiveSurface("pet");
  document.getElementById("btn-goto-tray").onclick = () => setActiveSurface("tray");

  document.getElementById("btn-open-char-picker").onclick = openCharPickerModal;
  document.getElementById("btn-close-char-modal").onclick = closeCharPickerModal;
  document.getElementById("char-picker-modal").onclick = (e) => {
    if (e.target && e.target.id === "char-picker-modal") closeCharPickerModal();
  };
  document.getElementById("btn-close-conflict-modal").onclick = closeTrayConflictModal;
  document.getElementById("btn-ok-conflict-modal").onclick = closeTrayConflictModal;
  document.getElementById("tray-conflict-modal").onclick = (e) => {
    if (e.target && e.target.id === "tray-conflict-modal") closeTrayConflictModal();
  };
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      if (!document.getElementById("tray-conflict-modal").classList.contains("hidden")) {
        closeTrayConflictModal();
      } else if (!document.getElementById("char-picker-modal").classList.contains("hidden")) {
        closeCharPickerModal();
      }
    }
  });
  document.getElementById("char-picker-search").oninput = () => {
    lastPacksModalSig = "";
    renderCharacterModalList(stateCache);
  };

  document.getElementById("modal-pack-zip-input").onchange = (e) => void handlePackZipImport(e.target);

  document.getElementById("btn-exit-sim").onclick = () => void applyTryScenario("live");
  document.querySelectorAll("[data-try-scenario]").forEach((btn) => {
    btn.onclick = () => {
      const sc = btn.getAttribute("data-try-scenario");
      if (sc) void applyTryScenario(sc);
    };
  });

  wireInlineTuneToggle("btn-tune-body", "sub-tune-body");
  wireInlineTuneToggle("btn-tune-mood", "sub-tune-mood");

  for (const btn of document.querySelectorAll("[data-policy]")) {
    btn.onclick = () => {
      const policy = btn.getAttribute("data-policy");
      mutationEpoch++;
      if (stateCache) stateCache.unavailable_policy = policy;
      document.getElementById("btn-unavail-hide").classList.toggle("active", policy === "hide");
      document.getElementById("btn-unavail-static").classList.toggle("active", policy === "static");
      void invoke("set_unavailable_policy", { policy })
        .then(() => refreshAll(true))
        .catch((err) => console.error("set_unavailable_policy failed:", err));
    };
  }

  // Tray primary controls (auto-save)
  document.getElementById("simple-body-metric").onchange = (e) => {
    const metric = e.target.value;
    void saveProfileMutation((p) => {
      p.tray_bindings.body_anim.metric = metric;
      if (p.tray_mode === "PINNED") p.tray_mode = "AUTO_PARALLEL";
    }, "tray-save-toast", t("toast.bodySaved"));
  };

  document.getElementById("simple-mood-metric").onchange = (e) => {
    const metric = e.target.value;
    const tb = stateCache && stateCache.binding_profile && stateCache.binding_profile.tray_bindings;
    const curFillStyle = (tb && tb.fill_gauge && tb.fill_gauge.style) || "backdrop";
    if (metric && curFillStyle === "body") {
      const prevMood = tb && tb.mood_tint && tb.mood_tint.enabled ? (tb.mood_tint.metric || "temp.cpu") : "";
      e.target.value = prevMood;
      openTrayConflictModal("tray.conflictMoodBlocked");
      return;
    }
    void saveProfileMutation((p) => {
      if (!metric) {
        p.tray_bindings.mood_tint.enabled = false;
      } else {
        p.tray_bindings.mood_tint.enabled = true;
        p.tray_bindings.mood_tint.metric = metric;
        if (!Array.isArray(p.tray_bindings.mood_tint.stops) || !p.tray_bindings.mood_tint.stops.length) {
          p.tray_bindings.mood_tint.stops = defaultMoodStops();
        }
      }
      if (p.tray_mode === "PINNED") p.tray_mode = "AUTO_PARALLEL";
    }, "tray-save-toast", metric ? t("toast.moodSaved") : t("toast.moodDisabled"));
  };

  document.getElementById("simple-fill-style").onchange = (e) => {
    const style = e.target.value || "backdrop";
    const tb = stateCache && stateCache.binding_profile && stateCache.binding_profile.tray_bindings;
    const moodEnabled = Boolean(tb && tb.mood_tint && tb.mood_tint.enabled);
    if (style === "body" && moodEnabled) {
      const prevStyle = (tb && tb.fill_gauge && tb.fill_gauge.style) || "backdrop";
      e.target.value = prevStyle;
      openTrayConflictModal("tray.conflictBodyFillBlocked");
      return;
    }
    void saveProfileMutation((p) => {
      if (!p.tray_bindings.fill_gauge) {
        p.tray_bindings.fill_gauge = {
          style: "backdrop",
          metric: "mem.usage",
          color: "#36d7cf",
          range: [0, 100],
          use_global_scale: true
        };
      }
      p.tray_bindings.fill_gauge.style = style;
      p.tray_bindings.fill_gauge.use_global_scale = true;
      if (p.tray_mode === "PINNED") p.tray_mode = "AUTO_PARALLEL";
    }, "tray-save-toast", t("toast.fillStyleSaved"));
  };

  document.getElementById("simple-fill-metric").onchange = (e) => {
    const metric = e.target.value || "mem.usage";
    void saveProfileMutation((p) => {
      if (!p.tray_bindings.fill_gauge) {
        p.tray_bindings.fill_gauge = {
          style: "backdrop",
          metric: "mem.usage",
          color: "#36d7cf",
          range: [0, 100],
          use_global_scale: true
        };
      }
      p.tray_bindings.fill_gauge.metric = metric;
      p.tray_bindings.fill_gauge.range = [0, 100];
      p.tray_bindings.fill_gauge.use_global_scale = true;
      if (p.tray_mode === "PINNED") p.tray_mode = "AUTO_PARALLEL";
    }, "tray-save-toast", t("toast.fillMetricSaved"));
  };

  document.getElementById("simple-fill-color").onchange = (e) => {
    const color = normalizeHexColor(e.target.value);
    void saveProfileMutation((p) => {
      if (!p.tray_bindings.fill_gauge) {
        p.tray_bindings.fill_gauge = {
          style: "backdrop",
          metric: "mem.usage",
          color,
          range: [0, 100],
          use_global_scale: true
        };
      }
      p.tray_bindings.fill_gauge.color = color;
    }, "tray-save-toast", t("toast.fillColorSaved"));
  };

  document.getElementById("btn-restore-tray-default").onclick = async () => {
    if (!stateCache) return;
    mutationEpoch++;
    const toast = document.getElementById("tray-save-toast");
    try {
      if (stateCache.active_pack && stateCache.active_pack.has_default_bindings) {
        await invoke("apply_pack_default_bindings");
        toast.textContent = t("toast.restoredPackBindings");
      } else {
        await invoke("reset_default_bindings");
        toast.textContent = t("toast.restoredDefault");
      }
      lastTrySigs.tray = "";
      lastTrayBodyStagesSig = "";
      lastTrayStopsSig = "";
      await refreshAll(true);
      if (activeSurface === "pet") void pollPetPreview();
    } catch (err) {
      toast.textContent = t("toast.applyFailed", { err: String(err) });
    }
  };

  // Floating controls
  document.getElementById("pet-enabled").onchange = (e) => {
    const enabled = e.target.checked;
    void savePetConfigUpdate((pc) => { pc.enabled = enabled; }, enabled ? t("toast.petShown") : t("toast.petHidden"));
  };

  document.querySelectorAll("[data-pet-size]").forEach((btn) => {
    btn.onclick = () => {
      const size = parseInt(btn.getAttribute("data-pet-size"), 10) || 64;
      void savePetConfigUpdate((pc) => { pc.size_px = size; }, t("toast.petSizeChanged", { size }));
    };
  });

  document.getElementById("pet-opacity").oninput = (e) => {
    const op = Math.max(35, Math.min(100, parseInt(e.target.value, 10) || 100));
    document.getElementById("pet-opacity-val").textContent = op + "%";
    const canvas = document.getElementById("canvas-pet-preview");
    if (canvas) canvas.style.opacity = String(op / 100);
  };
  document.getElementById("pet-opacity").onchange = (e) => {
    const op = Math.max(35, Math.min(100, parseInt(e.target.value, 10) || 100));
    void savePetConfigUpdate((pc) => { pc.opacity = op; }, t("toast.petOpacityChanged", { opacity: op }));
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

  document.getElementById("btn-reset-scene-override").onclick = async () => {
    if (!stateCache || !stateCache.active_pack) return;
    mutationEpoch++;
    const toast = document.getElementById("scene-save-toast");
    try {
      await invoke("reset_scene_override", { packId: stateCache.active_pack.id });
      lastSceneSig = "";
      lastTrySigs.pet = "";
      await refreshAll(false);
      if (activeSurface === "pet") void pollPetPreview();
      toast.textContent = t("toast.sceneReset");
    } catch (err) {
      toast.textContent = t("toast.resetFailed", { err: String(err) });
    }
  };

  // General settings
  document.getElementById("chk-autostart").onchange = async (e) => {
    const chk = e.target;
    const toast = document.getElementById("general-toast");
    mutationEpoch++;
    try {
      const actual = await invoke("set_autostart", { enabled: chk.checked });
      chk.checked = Boolean(actual);
      toast.textContent = t("toast.autostartUpdated");
    } catch (err) {
      chk.checked = !chk.checked;
      toast.textContent = t("toast.autostartFailed", { err: String(err) });
    }
  };

  document.getElementById("chk-paused").onchange = async () => {
    mutationEpoch++;
    await invoke("toggle_pause");
    await refreshAll(false);
    scheduleNextPreviewTick();
    document.getElementById("general-toast").textContent = t("toast.pauseUpdated");
  };

  document.getElementById("btn-lang-zh").onclick = () => applyLanguageUi("zh-CN", true);
  document.getElementById("btn-lang-en").onclick = () => applyLanguageUi("en-US", true);

  document.getElementById("btn-open-packs").onclick = async () => {
    await invoke("open_packs_folder");
  };
  document.getElementById("btn-rescan-packs").onclick = async () => {
    mutationEpoch++;
    await invoke("reload_packs");
    previewKey = "";
    lastPacksModalSig = "";
    lastSceneSig = "";
    await refreshAll(true);
    document.getElementById("general-toast").textContent = t("toast.packsRefreshed");
  };

  // Global Hardware Metric Scales
  const saveMetricScales = async () => {
    mutationEpoch++;
    const toast = document.getElementById("scales-toast");
    const numVal = (id, fb) => {
      const v = parseFloat(document.getElementById(id).value);
      return Number.isFinite(v) ? v : fb;
    };
    try {
      const next = {
        temp_cpu: [numVal("scale-temp-cpu-min", 35), numVal("scale-temp-cpu-max", 95)],
        temp_gpu: [numVal("scale-temp-gpu-min", 35), numVal("scale-temp-gpu-max", 90)],
        fan_rpm: [numVal("scale-fan-rpm-min", 800), numVal("scale-fan-rpm-max", 3500)],
        net_speed: [numVal("scale-net-speed-min", 0), numVal("scale-net-speed-max", 100)]
      };
      const updated = await invoke("update_metric_scales", { metricScales: next });
      if (stateCache) stateCache.metric_scales = updated;
      await refreshAll(false);
      toast.textContent = t("scales.saved");
    } catch (err) {
      toast.textContent = t("toast.saveFailed", { err: String(err) });
    }
  };
  [
    "scale-temp-cpu-min",
    "scale-temp-cpu-max",
    "scale-temp-gpu-min",
    "scale-temp-gpu-max",
    "scale-fan-rpm-min",
    "scale-fan-rpm-max",
    "scale-net-speed-min",
    "scale-net-speed-max"
  ].forEach((id) => {
    const el = document.getElementById(id);
    if (el) el.onchange = () => void saveMetricScales();
  });
  document.getElementById("btn-reset-metric-scales").onclick = async () => {
    mutationEpoch++;
    const toast = document.getElementById("scales-toast");
    try {
      const updated = await invoke("reset_metric_scales");
      if (stateCache) stateCache.metric_scales = updated;
      await refreshAll(true);
      toast.textContent = t("scales.resetToast");
    } catch (err) {
      toast.textContent = t("toast.resetFailed", { err: String(err) });
    }
  };

  // --dev diagnostics wiring
  document.getElementById("bind-tray-mode").onchange = (e) => {
    const mode = e.target.value === "PINNED" ? "PINNED" : "AUTO_PARALLEL";
    updatePinnedFieldsVisibility(mode);
    void saveProfileMutation((p) => { p.tray_mode = mode; }, "dev-save-toast", t("toast.autoSaved"));
  };
  document.getElementById("bind-pinned-state").onchange = (e) => {
    const st = e.target.value || "calm";
    void saveProfileMutation((p) => { p.pinned_state = st; }, "dev-save-toast", t("toast.autoSaved"));
  };
  document.getElementById("bind-pinned-fill-level").oninput = (e) => {
    syncPinnedFillLabel(e.target.value);
  };
  document.getElementById("bind-pinned-fill-level").onchange = (e) => {
    const lvl = Math.max(0, Math.min(8, parseInt(e.target.value, 10) || 0));
    void saveProfileMutation((p) => { p.pinned_fill_level = lvl; }, "dev-save-toast", t("toast.autoSaved"));
  };
  document.getElementById("sim-enabled").onchange = (e) => {
    ensureSimDraft(stateCache && stateCache.simulation);
    simDraft.enabled = e.target.checked;
    activeTryScenario = simDraft.enabled ? null : "live";
    syncScenarioButtons();
    pushSimulationQueued();
  };

  // Sensor source management & startup/disconnect/conflict prompt modal
  let lastRenderedPromptKind = null;
  let sensorActionBusy = false;
  let activeSensorTab = "mode";

  function setActiveSensorTab(tab) {
    activeSensorTab = tab || "mode";
    document.querySelectorAll("[data-sensor-tab]").forEach((btn) => {
      btn.classList.toggle("active", btn.getAttribute("data-sensor-tab") === activeSensorTab);
    });
    const tMode = document.getElementById("sensor-tab-mode");
    const tExt = document.getElementById("sensor-tab-external");
    const tBuiltin = document.getElementById("sensor-tab-builtin");
    if (tMode) tMode.classList.toggle("hidden", activeSensorTab !== "mode");
    if (tExt) tExt.classList.toggle("hidden", activeSensorTab !== "external");
    if (tBuiltin) tBuiltin.classList.toggle("hidden", activeSensorTab !== "builtin");
  }

  function setSensorPill(el, ok, warn, text) {
    if (!el) return;
    el.textContent = text;
    el.className = "sensor-pill " + (ok ? "sensor-pill-ok" : warn ? "sensor-pill-warn" : "");
  }

  function renderSensorSourceCard(st) {
    if (!st) return;
    const cfg = st.config || {};
    const pref = cfg.preference || "ask";

    const activePill = document.getElementById("sensor-pill-active");
    const isConnected = st.active_source && st.active_source !== "none";
    const isWarn = !isConnected && pref === "builtin_pawn_io" && !st.pawnio_installed;
    setSensorPill(
      activePill,
      isConnected,
      isWarn,
      isConnected
        ? t("sensor.activeOk", { src: st.active_source_label || st.active_source })
        : t("sensor.activeNone")
    );

    const prefSel = document.getElementById("sensor-pref-select");
    if (prefSel && document.activeElement !== prefSel) {
      prefSel.value = pref;
    }
    const prefDescEl = document.getElementById("sensor-pref-desc");
    if (prefDescEl) {
      const descMap = {
        ask: "sensor.prefDescAsk",
        external_server: "sensor.prefDescExt",
        builtin_pawn_io: "sensor.prefDescBuiltin",
        disabled: "sensor.prefDescDisabled"
      };
      prefDescEl.textContent = t(descMap[pref] || "sensor.prefDescAsk");
    }

    const extStatus = document.getElementById("sensor-ext-status");
    if (extStatus) {
      extStatus.textContent = st.external_server_online
        ? t("sensor.extStatusOnline", { name: st.external_server_name || "Server" })
        : t("sensor.extStatusOffline");
    }

    const portInput = document.getElementById("sensor-ext-port");
    if (portInput && document.activeElement !== portInput) {
      portInput.value = String(cfg.external_http_port || 8085);
    }
    const pathInput = document.getElementById("sensor-ext-path");
    if (pathInput && document.activeElement !== pathInput) {
      pathInput.value = cfg.external_app_path || "";
    }
    const autoLaunchChk = document.getElementById("chk-sensor-auto-launch-ext");
    if (autoLaunchChk && document.activeElement !== autoLaunchChk) {
      autoLaunchChk.checked = Boolean(cfg.auto_launch_external);
    }

    const builtinStatus = document.getElementById("sensor-builtin-status");
    if (builtinStatus) {
      if (!st.helper_exe_found) {
        builtinStatus.textContent = t("sensor.builtinStatusNoExe");
      } else if (!st.pawnio_installed) {
        builtinStatus.textContent = t("sensor.builtinStatusNoDriver");
      } else if (st.helper_running) {
        builtinStatus.textContent = t("sensor.builtinStatusRunning");
      } else {
        builtinStatus.textContent = t("sensor.builtinStatusReady");
      }
    }

    const btnInstall = document.getElementById("btn-sensor-install-pawnio");
    const btnStart = document.getElementById("btn-sensor-start-helper");
    const btnStop = document.getElementById("btn-sensor-stop-helper");
    if (btnInstall) btnInstall.classList.toggle("hidden", Boolean(st.pawnio_installed));
    if (btnStart) {
      btnStart.disabled = !st.helper_exe_found || Boolean(st.helper_running);
      btnStart.classList.toggle("hidden", Boolean(st.helper_running));
    }
    if (btnStop) btnStop.classList.toggle("hidden", !st.helper_running);

    setActiveSensorTab(activeSensorTab);
  }

  function showSensorError(targetEl, err) {
    if (!targetEl) return;
    const raw = String(err || "");
    const msg = raw.includes("EXTERNAL_APP_NOT_FOUND")
      ? t("sensor.errExtNotFound")
      : t("sensor.errActionFailed", { err: raw });
    targetEl.textContent = msg;
    targetEl.classList.remove("hidden");
  }

  async function runSensorCommand(cmd, args, toastId, okKey, errBox) {
    sensorActionBusy = true;
    const toast = toastId ? document.getElementById(toastId) : null;
    if (toast) toast.textContent = t("sensor.working");
    if (errBox) errBox.classList.add("hidden");
    try {
      const updated = await invoke(cmd, args || {});
      if (updated && stateCache) {
        stateCache.sensor_status = updated;
        renderSensorSourceCard(updated);
      }
      if (toast && okKey) toast.textContent = t(okKey);
      await refreshAll(false);
      return updated;
    } catch (err) {
      await refreshAll(false);
      if (errBox) showSensorError(errBox, err);
      if (toast) {
        const raw = String(err || "");
        toast.textContent = raw.includes("EXTERNAL_APP_NOT_FOUND")
          ? t("sensor.errExtNotFound")
          : t("sensor.errActionFailed", { err: raw });
      }
      return null;
    } finally {
      sensorActionBusy = false;
    }
  }

  function syncSensorPromptModal(st) {
    const modal = document.getElementById("sensor-prompt-modal");
    if (!modal || !st) return;
    const kind = st.pending_prompt;
    if (!kind) {
      if (!sensorActionBusy) {
        modal.classList.add("hidden");
        lastRenderedPromptKind = null;
      }
      return;
    }
    if (sensorActionBusy || (!modal.classList.contains("hidden") && lastRenderedPromptKind === kind)) {
      return;
    }

    lastRenderedPromptKind = kind;
    const titleEl = document.getElementById("sensor-prompt-title");
    const bodyEl = document.getElementById("sensor-prompt-body");
    const errEl = document.getElementById("sensor-prompt-error");
    const actionsEl = document.getElementById("sensor-prompt-actions");
    const remEl = document.getElementById("sensor-prompt-remember");

    if (errEl) errEl.classList.add("hidden");
    if (remEl) remEl.checked = Boolean(st.config && st.config.remembered);

    const extName = st.external_server_name || "LibreHardwareMonitor / HWiNFO64";
    if (kind === "startup_conflict_both") {
      titleEl.textContent = t("sensor.promptConflictTitle");
      bodyEl.textContent = t("sensor.promptConflictBody", { ext: extName });
    } else if (kind === "external_disconnected") {
      titleEl.textContent = t("sensor.promptDisconnectTitle");
      bodyEl.textContent = t("sensor.promptDisconnectBody");
    } else {
      titleEl.textContent = t("sensor.promptNoServerTitle");
      bodyEl.textContent = t("sensor.promptNoServerBody");
    }

    const buildChoice = (titleText, descText, handler) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "sensor-choice-btn";
      const strong = document.createElement("strong");
      strong.textContent = titleText;
      const span = document.createElement("span");
      span.textContent = descText;
      btn.append(strong, span);
      btn.onclick = async () => {
        const allBtns = actionsEl.querySelectorAll("button");
        allBtns.forEach((b) => { b.disabled = true; });
        try {
          await handler();
        } finally {
          allBtns.forEach((b) => { b.disabled = false; });
        }
      };
      return btn;
    };

    const runResolve = async (action) => {
      const remember = Boolean(remEl && remEl.checked);
      const res = await runSensorCommand(
        "resolve_sensor_prompt",
        { action, remember },
        "sensor-toast",
        "sensor.saved",
        errEl
      );
      if (res && !res.pending_prompt) {
        modal.classList.add("hidden");
        lastRenderedPromptKind = null;
      }
      return res;
    };

    actionsEl.innerHTML = "";
    if (kind === "startup_conflict_both") {
      actionsEl.append(
        buildChoice(
          t("sensor.actUseExternalTitle", { ext: extName }),
          t("sensor.actUseExternalDesc"),
          () => runResolve("use_external")
        ),
        buildChoice(
          t("sensor.actRunBothTitle"),
          t("sensor.actRunBothDesc"),
          () => runResolve("run_both")
        ),
        buildChoice(
          t("sensor.actOnlyBuiltinTitle"),
          t("sensor.actOnlyBuiltinDesc"),
          () => runResolve("use_builtin_pawnio")
        )
      );
    } else {
      const hasExtPath = Boolean(st.config && st.config.external_app_path);
      actionsEl.append(
        buildChoice(
          hasExtPath ? t("sensor.actLaunchExtTitle") : t("sensor.actPickExtTitle"),
          t("sensor.actLaunchExtDesc"),
          async () => {
            try {
              if (!hasExtPath) {
                const picked = await invoke("browse_external_sensor_app");
                if (!picked) return;
              }
              await runResolve("launch_external");
            } catch (err) {
              showSensorError(errEl, err);
            }
          }
        ),
        buildChoice(
          st.pawnio_installed ? t("sensor.actStartBuiltinTitle") : t("sensor.actBuiltinPawnioTitle"),
          st.pawnio_installed ? t("sensor.actStartBuiltinDesc") : t("sensor.actBuiltinPawnioDesc"),
          () => runResolve("use_builtin_pawnio")
        ),
        buildChoice(
          t("sensor.actDisableFanTitle"),
          t("sensor.actDisableFanDesc"),
          () => runResolve("disable_fan")
        )
      );
    }

    modal.classList.remove("hidden");
  }

  async function saveSensorConfigDraft(mutator) {
    if (!stateCache || !stateCache.sensor_status) return;
    const cfg = JSON.parse(JSON.stringify(stateCache.sensor_status.config || {}));
    mutator(cfg);
    await runSensorCommand("update_sensor_source_config", { sensorSource: cfg }, "sensor-toast", "sensor.saved", null);
  }

  document.querySelectorAll("[data-sensor-tab]").forEach((btn) => {
    btn.onclick = () => setActiveSensorTab(btn.getAttribute("data-sensor-tab"));
  });
  document.getElementById("sensor-pref-select").onchange = async (e) => {
    const pref = e.target.value || "ask";
    if (!stateCache || !stateCache.sensor_status) return;
    const cfg = JSON.parse(JSON.stringify(stateCache.sensor_status.config || {}));
    cfg.preference = pref;
    cfg.remembered = pref !== "ask";
    await runSensorCommand(
      "update_sensor_source_config",
      { sensorSource: cfg },
      "sensor-toast",
      "sensor.saved",
      null
    );
  };
  document.getElementById("chk-sensor-auto-launch-ext").onchange = (e) => {
    const checked = e.target.checked;
    void saveSensorConfigDraft((c) => { c.auto_launch_external = checked; });
  };
  document.getElementById("sensor-ext-port").onchange = (e) => {
    const port = Math.max(1024, Math.min(65535, parseInt(e.target.value, 10) || 8085));
    void saveSensorConfigDraft((c) => { c.external_http_port = port; });
  };
  document.getElementById("sensor-ext-path").onchange = (e) => {
    const p = (e.target.value || "").trim();
    void saveSensorConfigDraft((c) => { c.external_app_path = p || null; });
  };
  document.getElementById("btn-sensor-browse-ext").onclick = async () => {
    await runSensorCommand("browse_external_sensor_app", {}, "sensor-toast", "sensor.saved", null);
  };
  document.getElementById("btn-sensor-launch-ext").onclick = async () => {
    await runSensorCommand("launch_external_sensor_app", {}, "sensor-toast", "sensor.extLaunched", null);
  };
  document.getElementById("btn-reprobe-sensors").onclick = async () => {
    await runSensorCommand("reprobe_sensor_sources", {}, "sensor-toast", "sensor.probed", null);
  };
  document.getElementById("btn-sensor-install-pawnio").onclick = async () => {
    await runSensorCommand("install_pawnio_driver", {}, "sensor-toast", "sensor.pawnioInstalled", null);
  };
  document.getElementById("btn-sensor-start-helper").onclick = async () => {
    await runSensorCommand("start_builtin_sensor_helper", {}, "sensor-toast", "sensor.helperStarted", null);
  };
  document.getElementById("btn-sensor-stop-helper").onclick = async () => {
    await runSensorCommand("stop_builtin_sensor_helper", {}, "sensor-toast", "sensor.helperStoppedToast", null);
  };
  const dismissSensorPrompt = async () => {
    const modal = document.getElementById("sensor-prompt-modal");
    if (modal) modal.classList.add("hidden");
    lastRenderedPromptKind = null;
    await runSensorCommand("resolve_sensor_prompt", { action: "dismiss", remember: false }, null, null, null);
  };
  document.getElementById("btn-close-sensor-prompt").onclick = () => void dismissSensorPrompt();
  document.getElementById("btn-dismiss-sensor-prompt").onclick = () => void dismissSensorPrompt();

  // Init
  applyLanguageUi(I18N.getLang(), false);
  setActiveTab("sprite");
  setActiveSurface("tray");
  void refreshAll(true);
  setInterval(() => void refreshAll(false), 1000);
})();
