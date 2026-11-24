import type {
  AlertRule,
  BindingProfile,
  BodyAnimBinding,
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

export interface HysteresisChannel {
  active: boolean;
  enterCount: number;
  exitCount: number;
}

export interface PreviewResolved {
  state: TrayStateName;
  moodTint: MoodTintLevel;
  prop: string;
  targetFps: number;
  speedMultiplier: number;
  activeAlertId: string | null;
  rotationSlotIndex: number;
  statusDesc: string;
  visualSwitched: boolean;
}

export function computeRatio(key: string, value: number): number {
  if (!Number.isFinite(value)) return 0;
  if (key === "net.speed") return Math.min(1, Math.max(0, value / 100));
  if (key === "temp.cpu" || key === "temp.gpu") return Math.min(1, Math.max(0, (value - 30) / 70));
  if (key === "fan.rpm") return Math.min(1, Math.max(0, value / 5000));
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
  private channels: Record<string, HysteresisChannel> = {};
  private rotationSlot = 0;
  private lastRotationMs: number | null = null;
  private lastVisualKey = "";

  constructor(profile: BindingProfile) {
    this.profile = profile;
    this.syncChannels();
  }

  setProfile(profile: BindingProfile): void {
    this.profile = profile;
    this.rotationSlot = 0;
    this.lastRotationMs = null;
    this.syncChannels();
  }

  getChannels(): Record<string, HysteresisChannel> {
    return { ...this.channels };
  }

  private syncChannels(): void {
    const next: Record<string, HysteresisChannel> = {};
    for (const r of this.profile.alerts) {
      next[r.id] = this.channels[r.id] ?? { active: false, enterCount: 0, exitCount: 0 };
    }
    this.channels = next;
  }

  private updateHysteresis(snapshot: SimSnapshotMap): void {
    for (const rule of this.profile.alerts) {
      const ch = this.channels[rule.id] ?? { active: false, enterCount: 0, exitCount: 0 };
      this.channels[rule.id] = ch;
      if (!rule.enabled) {
        ch.active = false;
        ch.enterCount = 0;
        ch.exitCount = 0;
        continue;
      }
      const res = resolveMetric(snapshot, rule.metric, rule.fallback);
      const isOver = res !== null && res.reading.value >= rule.gte;
      const enterReq = Math.max(1, rule.enter);
      const exitReq = Math.max(1, rule.exit);

      if (!ch.active) {
        if (isOver) {
          ch.enterCount += 1;
          ch.exitCount = 0;
          if (ch.enterCount >= enterReq) {
            ch.active = true;
            ch.enterCount = enterReq;
          }
        } else {
          ch.enterCount = 0;
        }
      } else if (!isOver) {
        ch.exitCount += 1;
        ch.enterCount = 0;
        if (ch.exitCount >= exitReq) {
          ch.active = false;
          ch.exitCount = 0;
        }
      } else {
        ch.exitCount = 0;
      }
    }
  }

  private getActiveAlert(): AlertRule | null {
    const active = this.profile.alerts
      .filter((r) => r.enabled && this.channels[r.id]?.active)
      .sort((a, b) => a.priority - b.priority);
    return active[0] ?? null;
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

  process(snapshot: SimSnapshotMap, nowMs: number): PreviewResolved {
    this.updateHysteresis(snapshot);
    let moodTint = this.evalMood(snapshot);
    const slotCount = Math.max(1, this.profile.tray_rotation_slots.length);

    let state: TrayStateName = "calm";
    let prop = "builtin:none";
    let targetFps = 2.0;
    let activeAlertId: string | null = null;
    let statusDesc = "";

    const alert = this.getActiveAlert();
    if (alert) {
      this.rotationSlot = 0;
      this.lastRotationMs = nowMs;
      state = alert.anim;
      prop = alert.prop;
      targetFps = 4.0;
      activeAlertId = alert.id;
      if (alert.anim === "hot") moodTint = "hot";
      statusDesc = `告警抢占 [${alert.id}]`;
    } else if (this.profile.tray_mode === "PINNED") {
      this.lastRotationMs = null;
      state = this.profile.pinned_state;
      prop = this.profile.pinned_prop;
      targetFps = 2.0;
      statusDesc = `固定预览 (${state})`;
    } else if (this.profile.tray_mode === "PRIORITY_ONLY") {
      this.lastRotationMs = null;
      const b = this.evalBody(snapshot, this.profile.tray_bindings.body_anim);
      state = b.state;
      targetFps = b.fps;
      statusDesc = `仅主指标 (${b.desc})`;
    } else if (this.profile.tray_mode === "AUTO_PARALLEL") {
      this.lastRotationMs = null;
      const b = this.evalBody(snapshot, this.profile.tray_bindings.body_anim);
      state = b.state;
      targetFps = b.fps;
      const hp = this.profile.tray_bindings.held_prop;
      if (hp.enabled && resolveMetric(snapshot, hp.metric, hp.fallback)) {
        prop = hp.prop;
      }
      statusDesc = `并行 (${b.desc} + ${prop})`;
    } else {
      const intervalMs = Math.min(6, Math.max(4, this.profile.rotation_interval_sec)) * 1000;
      if (this.lastRotationMs === null) {
        this.lastRotationMs = nowMs;
      } else if (nowMs - this.lastRotationMs >= intervalMs) {
        this.rotationSlot = (this.rotationSlot + 1) % slotCount;
        this.lastRotationMs = nowMs;
      }
      const slot = this.profile.tray_rotation_slots[this.rotationSlot % slotCount];
      if (slot) {
        const b = this.evalBody(snapshot, slot.body_anim);
        state = b.state;
        targetFps = b.fps;
        if (slot.held_prop.enabled && resolveMetric(snapshot, slot.held_prop.metric, slot.held_prop.fallback)) {
          prop = slot.held_prop.prop;
        }
        statusDesc = `轮播[${(this.rotationSlot % slotCount) + 1}/${slotCount}] ${slot.label}: ${b.desc}`;
      }
    }

    const speedMultiplier = Math.min(2.0, Math.max(0.25, targetFps / 2.0));
    const visualKey = `${state}|${moodTint}|${prop}`;
    const visualSwitched = visualKey !== this.lastVisualKey;
    this.lastVisualKey = visualKey;

    return {
      state,
      moodTint,
      prop,
      targetFps,
      speedMultiplier,
      activeAlertId,
      rotationSlotIndex: this.rotationSlot % slotCount,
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
