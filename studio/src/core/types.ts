import type { SceneDef } from "./sceneTypes.ts";

export type TrayMode = "AUTO_PARALLEL" | "AUTO_ROTATE" | "PRIORITY_ONLY" | "PINNED";
export type PropDriver = "none" | "level" | "rate";
export type MoodTintLevel = "normal" | "warm" | "hot";
export type FillStyle = "none" | "backdrop" | "body";
export type TrayStateName = "calm" | "active" | "intense" | "hot" | "fan";

export const TRAY_STATES: TrayStateName[] = ["calm", "active", "intense", "hot", "fan"];

export interface RgbaBuffer {
  width: number;
  height: number;
  data: Uint8ClampedArray;
}

export interface FrameDef {
  file: string;
  ms: number;
}

export interface StateDef {
  frames: FrameDef[];
}

export interface PropDef {
  source?: string;
  driver: PropDriver;
  frames?: string[];
}

export interface BodyAnimBinding {
  metric: string;
  fallback: string | null;
  driver: PropDriver;
  levels: [number, number];
  fps_range: [number, number];
}

export interface MoodTintBinding {
  enabled: boolean;
  metric: string;
  fallback: string | null;
  levels: [number, number];
}

export interface FillGaugeBinding {
  style: FillStyle;
  metric: string;
  fallback: string | null;
  color: string;
  range: [number, number];
}

export interface HeldPropBinding {
  enabled: boolean;
  metric: string;
  fallback: string | null;
  prop: string;
  driver: PropDriver;
  levels: number[];
}

export interface TraySlotBindings {
  body_anim: BodyAnimBinding;
  mood_tint: MoodTintBinding;
  fill_gauge: FillGaugeBinding;
  held_prop?: HeldPropBinding;
}

export interface AlertRule {
  id: string;
  enabled: boolean;
  metric: string;
  fallback: string | null;
  gte: number;
  enter: number;
  exit: number;
  anim: TrayStateName;
  prop: string;
  priority: number;
}

export interface RotationSlot {
  label: string;
  body_anim: BodyAnimBinding;
  held_prop: HeldPropBinding;
}

export interface BindingProfile {
  id: string;
  name: string;
  tray_mode: TrayMode;
  rotation_interval_sec?: number;
  pinned_state: TrayStateName;
  pinned_fill_level?: number;
  pinned_prop?: string;
  tray_bindings: TraySlotBindings;
  alerts?: AlertRule[];
  tray_rotation_slots?: RotationSlot[];
}

export interface PackManifestV2 {
  schema_version: 2;
  id: string;
  name: string;
  author: string;
  capabilities: {
    has_tray: boolean;
    has_pet: boolean;
  };
  tray: {
    sizes: [16, 24, 32];
    macos_template: boolean;
    states: Record<string, StateDef>;
    props: Record<string, PropDef>;
  };
  scene?: SceneDef;
  default_bindings: BindingProfile;
}

export interface BakedTrayFrame {
  ms: number;
  img16: RgbaBuffer;
  img24: RgbaBuffer;
  img32: RgbaBuffer;
}

export type BakedTrayStates = Record<TrayStateName, BakedTrayFrame[]>;

export interface MetricMeta {
  key: string;
  label: string;
  unit: string;
  max: number;
  step: number;
  defaultVal: number;
  defaultAvailable: boolean;
}

export const STANDARD_METRICS: MetricMeta[] = [
  { key: "cpu.usage", label: "CPU 占用", unit: "%", max: 100, step: 1, defaultVal: 24, defaultAvailable: true },
  { key: "gpu.usage", label: "GPU 占用", unit: "%", max: 100, step: 1, defaultVal: 18, defaultAvailable: true },
  { key: "mem.usage", label: "内存占比", unit: "%", max: 100, step: 1, defaultVal: 58, defaultAvailable: true },
  { key: "disk.usage", label: "磁盘活动", unit: "%", max: 100, step: 1, defaultVal: 8, defaultAvailable: true },
  { key: "net.speed", label: "网络速率", unit: "Mbps", max: 100, step: 0.5, defaultVal: 4.5, defaultAvailable: true },
  { key: "temp.cpu", label: "CPU 温度", unit: "°C", max: 110, step: 1, defaultVal: 54, defaultAvailable: true },
  { key: "temp.gpu", label: "GPU 温度", unit: "°C", max: 110, step: 1, defaultVal: 48, defaultAvailable: false },
  { key: "fan.cpu", label: "CPU 风扇", unit: "rpm", max: 5000, step: 100, defaultVal: 1600, defaultAvailable: false },
  { key: "fan.sys", label: "系统风扇", unit: "rpm", max: 5000, step: 100, defaultVal: 1200, defaultAvailable: false },
  { key: "battery.level", label: "电池电量", unit: "%", max: 100, step: 1, defaultVal: 85, defaultAvailable: false }
];

export function defaultFillRangeForMetric(metric: string): [number, number] {
  if (metric === "fan.cpu" || metric === "fan.sys") return [800, 3500];
  if (metric.startsWith("temp.")) return [40, 90];
  return [0, 100];
}

function cloneProfile(p: BindingProfile): BindingProfile {
  return JSON.parse(JSON.stringify(p)) as BindingProfile;
}

const DAILY_BALANCED: BindingProfile = {
  id: "daily_balanced",
  name: "日常综合",
  tray_mode: "AUTO_PARALLEL",
  pinned_state: "calm",
  pinned_fill_level: 4,
  tray_bindings: {
    body_anim: { metric: "cpu.usage", fallback: "mem.usage", driver: "rate", levels: [30, 70], fps_range: [0.5, 4.0] },
    mood_tint: { enabled: true, metric: "temp.cpu", fallback: "cpu.usage", levels: [65, 80] },
    fill_gauge: { style: "backdrop", metric: "mem.usage", fallback: null, color: "#7c8cf8", range: [0, 100] }
  },
  alerts: [],
  tray_rotation_slots: []
};

const GAMING_AI: BindingProfile = {
  id: "gaming_ai",
  name: "游戏与 AI",
  tray_mode: "AUTO_PARALLEL",
  pinned_state: "active",
  pinned_fill_level: 5,
  tray_bindings: {
    body_anim: { metric: "gpu.usage", fallback: "cpu.usage", driver: "rate", levels: [25, 70], fps_range: [0.8, 4.0] },
    mood_tint: { enabled: true, metric: "temp.gpu", fallback: "temp.cpu", levels: [65, 82] },
    fill_gauge: { style: "backdrop", metric: "fan.cpu", fallback: "mem.usage", color: "#a78bfa", range: [800, 3500] }
  },
  alerts: [],
  tray_rotation_slots: []
};

const QUIET_OFFICE: BindingProfile = {
  id: "quiet_office",
  name: "静音办公",
  tray_mode: "AUTO_PARALLEL",
  pinned_state: "calm",
  pinned_fill_level: 6,
  tray_bindings: {
    body_anim: { metric: "cpu.usage", fallback: "mem.usage", driver: "rate", levels: [40, 80], fps_range: [0.5, 2.0] },
    mood_tint: { enabled: true, metric: "temp.cpu", fallback: "mem.usage", levels: [75, 88] },
    fill_gauge: { style: "backdrop", metric: "battery.level", fallback: "mem.usage", color: "#34d399", range: [0, 100] }
  },
  alerts: [],
  tray_rotation_slots: []
};

export function getPresetProfiles(): BindingProfile[] {
  return [cloneProfile(DAILY_BALANCED), cloneProfile(GAMING_AI), cloneProfile(QUIET_OFFICE)];
}

export function getPresetById(id: string): BindingProfile {
  const found = getPresetProfiles().find((p) => p.id === id);
  return found ?? cloneProfile(DAILY_BALANCED);
}
