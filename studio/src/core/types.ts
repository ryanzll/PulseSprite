import type { SceneDef } from "./sceneTypes.ts";

export type TrayMode = "AUTO_PARALLEL" | "AUTO_ROTATE" | "PRIORITY_ONLY" | "PINNED";
export type PropDriver = "none" | "level" | "rate";
export type MoodTintLevel = "normal" | "warm" | "hot";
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
  held_prop: HeldPropBinding;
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
  rotation_interval_sec: number;
  pinned_state: TrayStateName;
  pinned_prop: string;
  tray_bindings: TraySlotBindings;
  alerts: AlertRule[];
  tray_rotation_slots: RotationSlot[];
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
  { key: "fan.rpm", label: "风扇转速", unit: "rpm", max: 5000, step: 100, defaultVal: 1600, defaultAvailable: false },
  { key: "battery.level", label: "电池电量", unit: "%", max: 100, step: 1, defaultVal: 85, defaultAvailable: false }
];

function cloneProfile(p: BindingProfile): BindingProfile {
  return JSON.parse(JSON.stringify(p)) as BindingProfile;
}

const DAILY_BALANCED: BindingProfile = {
  id: "daily_balanced",
  name: "日常综合",
  tray_mode: "AUTO_PARALLEL",
  rotation_interval_sec: 5,
  pinned_state: "calm",
  pinned_prop: "builtin:mem_bar",
  tray_bindings: {
    body_anim: { metric: "cpu.usage", fallback: "mem.usage", driver: "rate", levels: [30, 70], fps_range: [0.5, 4.0] },
    mood_tint: { enabled: true, metric: "temp.cpu", fallback: "cpu.usage", levels: [65, 80] },
    held_prop: { enabled: true, metric: "mem.usage", fallback: null, prop: "builtin:mem_bar", driver: "level", levels: [50, 80, 92] }
  },
  alerts: [
    { id: "hot_alert", enabled: true, metric: "temp.cpu", fallback: null, gte: 80, enter: 2, exit: 5, anim: "hot", prop: "builtin:thermometer", priority: 1 },
    { id: "fan_alert", enabled: true, metric: "fan.rpm", fallback: null, gte: 3000, enter: 2, exit: 5, anim: "fan", prop: "builtin:windmill", priority: 2 },
    { id: "cpu_alert", enabled: true, metric: "cpu.usage", fallback: null, gte: 85, enter: 2, exit: 5, anim: "intense", prop: "builtin:bolt", priority: 3 },
    { id: "mem_alert", enabled: true, metric: "mem.usage", fallback: null, gte: 92, enter: 2, exit: 5, anim: "intense", prop: "builtin:mem_bar", priority: 4 }
  ],
  tray_rotation_slots: [
    {
      label: "CPU + 内存",
      body_anim: { metric: "cpu.usage", fallback: null, driver: "rate", levels: [30, 70], fps_range: [0.5, 4.0] },
      held_prop: { enabled: true, metric: "mem.usage", fallback: null, prop: "builtin:mem_bar", driver: "level", levels: [50, 80, 92] }
    },
    {
      label: "GPU + 温度",
      body_anim: { metric: "gpu.usage", fallback: "cpu.usage", driver: "rate", levels: [30, 75], fps_range: [0.5, 4.0] },
      held_prop: { enabled: true, metric: "temp.cpu", fallback: "disk.usage", prop: "builtin:thermometer", driver: "level", levels: [55, 70, 80] }
    },
    {
      label: "磁盘 + 网络",
      body_anim: { metric: "disk.usage", fallback: "cpu.usage", driver: "rate", levels: [25, 70], fps_range: [0.5, 4.0] },
      held_prop: { enabled: true, metric: "net.speed", fallback: "mem.usage", prop: "builtin:bolt", driver: "rate", levels: [5, 30, 80] }
    }
  ]
};

const GAMING_AI: BindingProfile = {
  id: "gaming_ai",
  name: "游戏与 AI",
  tray_mode: "AUTO_PARALLEL",
  rotation_interval_sec: 5,
  pinned_state: "active",
  pinned_prop: "builtin:windmill",
  tray_bindings: {
    body_anim: { metric: "gpu.usage", fallback: "cpu.usage", driver: "rate", levels: [25, 70], fps_range: [0.8, 4.0] },
    mood_tint: { enabled: true, metric: "temp.gpu", fallback: "temp.cpu", levels: [65, 82] },
    held_prop: { enabled: true, metric: "mem.usage", fallback: "disk.usage", prop: "builtin:mem_bar", driver: "level", levels: [55, 80, 92] }
  },
  alerts: [
    { id: "gpu_hot_alert", enabled: true, metric: "temp.gpu", fallback: "temp.cpu", gte: 82, enter: 2, exit: 5, anim: "hot", prop: "builtin:thermometer", priority: 1 },
    { id: "gpu_full_alert", enabled: true, metric: "gpu.usage", fallback: null, gte: 90, enter: 2, exit: 5, anim: "intense", prop: "builtin:bolt", priority: 2 },
    { id: "cpu_alert", enabled: true, metric: "cpu.usage", fallback: null, gte: 88, enter: 2, exit: 5, anim: "intense", prop: "builtin:windmill", priority: 3 }
  ],
  tray_rotation_slots: cloneProfile(DAILY_BALANCED).tray_rotation_slots
};

const QUIET_OFFICE: BindingProfile = {
  id: "quiet_office",
  name: "静音办公",
  tray_mode: "AUTO_ROTATE",
  rotation_interval_sec: 5,
  pinned_state: "calm",
  pinned_prop: "builtin:battery",
  tray_bindings: {
    body_anim: { metric: "cpu.usage", fallback: "mem.usage", driver: "rate", levels: [40, 80], fps_range: [0.5, 2.0] },
    mood_tint: { enabled: true, metric: "temp.cpu", fallback: "mem.usage", levels: [75, 88] },
    held_prop: { enabled: true, metric: "battery.level", fallback: "mem.usage", prop: "builtin:battery", driver: "level", levels: [30, 60, 85] }
  },
  alerts: [
    { id: "hot_alert", enabled: true, metric: "temp.cpu", fallback: null, gte: 85, enter: 2, exit: 5, anim: "hot", prop: "builtin:thermometer", priority: 1 },
    { id: "mem_alert", enabled: true, metric: "mem.usage", fallback: null, gte: 92, enter: 2, exit: 5, anim: "intense", prop: "builtin:mem_bar", priority: 2 }
  ],
  tray_rotation_slots: [
    {
      label: "CPU + 电池/内存",
      body_anim: { metric: "cpu.usage", fallback: null, driver: "rate", levels: [40, 80], fps_range: [0.5, 2.0] },
      held_prop: { enabled: true, metric: "battery.level", fallback: "mem.usage", prop: "builtin:battery", driver: "level", levels: [30, 60, 85] }
    },
    {
      label: "内存 + 磁盘",
      body_anim: { metric: "mem.usage", fallback: null, driver: "level", levels: [60, 85], fps_range: [0.5, 2.0] },
      held_prop: { enabled: true, metric: "disk.usage", fallback: "net.speed", prop: "builtin:disk", driver: "rate", levels: [30, 70] }
    },
    {
      label: "网络",
      body_anim: { metric: "net.speed", fallback: "cpu.usage", driver: "rate", levels: [10, 50], fps_range: [0.5, 2.0] },
      held_prop: { enabled: true, metric: "net.speed", fallback: null, prop: "builtin:bolt", driver: "rate", levels: [10, 50] }
    }
  ]
};

export function getPresetProfiles(): BindingProfile[] {
  return [cloneProfile(DAILY_BALANCED), cloneProfile(GAMING_AI), cloneProfile(QUIET_OFFICE)];
}

export function getPresetById(id: string): BindingProfile {
  const found = getPresetProfiles().find((p) => p.id === id);
  return found ?? cloneProfile(DAILY_BALANCED);
}
