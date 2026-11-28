import { normalizeHexColor } from "./previewCompositor.ts";
import type {
  BindingProfile,
  BodyAnimBinding,
  FillStyle,
  MoodTintLevel,
  TrayStateName
} from "./types.ts";

export interface SimMetricReading {
  value: number;
  ratio: number;
  unit: string;
  available: boolean;
}

export type SimSnapshotMap = Record<string, SimMetricReading>;

export interface PreviewResolved {
  state: TrayStateName;
  moodTint: MoodTintLevel;
  fillStyle: FillStyle;
  fillLevel: number;
  fillRatio: number;
  fillColor: string;
  targetFps: number;
  speedMultiplier: number;
  statusDesc: string;
  visualSwitched: boolean;
}

export function computeRatio(key: string, value: number): number {
  if (!Number.isFinite(value)) return 0;
  if (key === "net.speed") return Math.min(1, Math.max(0, value / 100));
  if (key === "temp.cpu" || key === "temp.gpu") return Math.min(1, Math.max(0, (value - 30) / 70));
  if (key === "fan.cpu" || key === "fan.sys") return Math.min(1, Math.max(0, value / 5000));
  return Math.min(1, Math.max(0, value / 100));
}

export function resolveMetric(
  snapshot: SimSnapshotMap,
  primary: string,
  fallback: string | null
): { key: string; reading: SimMetricReading } | null {
  const p = snapshot[primary];
  if (p && p.available) return { key: primary, reading: p };
  if (fallback) {
    const f = snapshot[fallback];
    if (f && f.available) return { key: fallback, reading: f };
  }
  return null;
}

export class PreviewResolver {
  private profile: BindingProfile;
  private lastFillLevel: number | null = null;
  private lastVisualKey = "";

  constructor(profile: BindingProfile) {
    this.profile = profile;
  }

  setProfile(profile: BindingProfile): void {
    this.profile = profile;
    this.lastFillLevel = null;
  }

  private evalMood(snapshot: SimSnapshotMap): MoodTintLevel {
    const mt = this.profile.tray_bindings.mood_tint;
    if (!mt.enabled) return "normal";
    const m = resolveMetric(snapshot, mt.metric, mt.fallback);
    if (!m) return "normal";
    if (m.reading.value >= mt.levels[1]) return "hot";
    if (m.reading.value >= mt.levels[0]) return "warm";
    return "normal";
  }

  private evalBody(snapshot: SimSnapshotMap, b: BodyAnimBinding): {
    state: TrayStateName;
    fps: number;
    desc: string;
  } {
    const m = resolveMetric(snapshot, b.metric, b.fallback);
    if (!m) {
      return {
        state: "calm",
        fps: Math.min(4, Math.max(0.5, b.fps_range[0])),
        desc: `${b.metric}: N/A`
      };
    }
    const state: TrayStateName =
      m.reading.value >= b.levels[1] ? "intense" : m.reading.value >= b.levels[0] ? "active" : "calm";
    const lo = Math.min(4, Math.max(0.5, b.fps_range[0]));
    const hi = Math.min(4, Math.max(lo, b.fps_range[1]));
    const fps = lo + Math.min(1, Math.max(0, m.reading.ratio)) * (hi - lo);
    const fb = m.key !== b.metric ? `(降级->${m.key})` : "";
    return { state, fps, desc: `${m.key}${fb} ${Math.round(m.reading.value)}${m.reading.unit}` };
  }

  private evalFill(snapshot: SimSnapshotMap): {
    style: FillStyle;
    level: number;
    ratio: number;
    color: string;
    desc: string;
  } {
    const fg = this.profile.tray_bindings.fill_gauge;
    const color = normalizeHexColor(fg.color);
    if (fg.style === "none") {
      this.lastFillLevel = 0;
      return { style: "none", level: 0, ratio: 0, color, desc: "" };
    }

    const m = resolveMetric(snapshot, fg.metric, fg.fallback);
    if (!m) {
      this.lastFillLevel = 0;
      return { style: fg.style, level: 0, ratio: 0, color, desc: `${fg.metric}: N/A` };
    }

    const lo = fg.range[0];
    const hi = fg.range[1];
    const ratio =
      hi > lo
        ? Math.min(1, Math.max(0, (m.reading.value - lo) / (hi - lo)))
        : Math.min(1, Math.max(0, m.reading.ratio));

    const rawLevel = Math.min(8, Math.max(0, Math.round(ratio * 8)));
    let level = rawLevel;
    if (this.lastFillLevel !== null) {
      const prev = this.lastFillLevel;
      if (rawLevel === prev) {
        level = prev;
      } else if (rawLevel > prev) {
        const threshold = (prev + 0.5) / 8 + 0.03;
        level = ratio >= 1.0 || ratio >= threshold ? rawLevel : prev;
      } else {
        const threshold = (prev - 0.5) / 8 - 0.03;
        level = ratio <= 0.0 || ratio <= threshold ? rawLevel : prev;
      }
    }
    this.lastFillLevel = level;

    const fb = m.key !== fg.metric ? `(降级->${m.key})` : "";
    return {
      style: fg.style,
      level,
      ratio,
      color,
      desc: `${m.key}${fb} ${Math.round(m.reading.value)}${m.reading.unit}`
    };
  }

  process(snapshot: SimSnapshotMap, _nowMs: number): PreviewResolved {
    const moodTint = this.evalMood(snapshot);

    let state: TrayStateName = "calm";
    let fillStyle: FillStyle = this.profile.tray_bindings.fill_gauge.style;
    let fillLevel = 0;
    let fillRatio = 0;
    const fillColor = normalizeHexColor(this.profile.tray_bindings.fill_gauge.color);
    let targetFps = 2.0;
    let statusDesc = "";

    if (this.profile.tray_mode === "PINNED") {
      state = this.profile.pinned_state;
      fillLevel =
        fillStyle === "none"
          ? 0
          : Math.min(8, Math.max(0, Math.round(this.profile.pinned_fill_level ?? 4)));
      fillRatio = fillLevel / 8;
      this.lastFillLevel = fillLevel;
      targetFps = 2.0;
      statusDesc =
        fillStyle === "none"
          ? `固定预览 (${state})`
          : `固定预览 (${state}, 水位 ${fillLevel}/8)`;
    } else {
      const b = this.evalBody(snapshot, this.profile.tray_bindings.body_anim);
      const f = this.evalFill(snapshot);
      state = b.state;
      targetFps = b.fps;
      fillStyle = f.style;
      fillLevel = f.level;
      fillRatio = f.ratio;
      statusDesc = f.style === "none" ? b.desc : `${b.desc} | 水位 ${f.desc}`;
    }

    const speedMultiplier = Math.min(2.0, Math.max(0.25, targetFps / 2.0));
    const visualKey = `${state}|${moodTint}|${fillStyle}|${fillLevel}|${fillColor}`;
    const visualSwitched = visualKey !== this.lastVisualKey;
    this.lastVisualKey = visualKey;

    return {
      state,
      moodTint,
      fillStyle,
      fillLevel,
      fillRatio,
      fillColor,
      targetFps,
      speedMultiplier,
      statusDesc,
      visualSwitched
    };
  }
}

export function effectiveFrameDelayMs(
  durationsMs: number[],
  frameIdx: number,
  speedMultiplier: number
): number {
  if (durationsMs.length === 0) return 500;
  const avgMs = durationsMs.reduce((a, b) => a + b, 0) / durationsMs.length;
  const reqSpeed = Math.min(4.0, Math.max(0.25, speedMultiplier));
  const maxSafeSpeed = Math.max(0.25, avgMs / 250.0);
  const effectiveSpeed = Math.min(reqSpeed, maxSafeSpeed);
  const curMs = durationsMs[frameIdx % durationsMs.length];
  return Math.min(3000, Math.max(120, Math.round(curMs / effectiveSpeed)));
}
