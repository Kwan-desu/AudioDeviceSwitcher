export type DeviceKind = "headphones" | "monitor" | "bluetooth" | "speaker" | string;

export interface PlaybackDevice {
  id: string;
  name: string;
  isDefault: boolean;
  volume: number;
  muted: boolean;
  kind: DeviceKind;
}

export interface AppAudioSession {
  key: string;
  name: string;
  processName: string;
  pid: number;
  volume: number;
  muted: boolean;
  peak: number;
  active: boolean;
  isSystem: boolean;
  iconDataUrl?: string | null;
}

export interface AudioState {
  defaultDeviceId: string;
  defaultDeviceName: string;
  defaultDeviceKind: DeviceKind;
  masterVolume: number;
  masterMuted: boolean;
  masterPeak: number;
  devices: PlaybackDevice[];
  sessions: AppAudioSession[];
}

export interface SessionMeter {
  key: string;
  volume: number;
  muted: boolean;
  peak: number;
  active: boolean;
}

export interface LiveMeters {
  masterVolume: number;
  masterMuted: boolean;
  masterPeak: number;
  sessions: SessionMeter[];
}

export interface DeviceConfig {
  id: string;
  name: string;
  badge: string;
  quickSwitch: boolean;
  showInMixer: boolean;
  order: number;
}

export interface AppConfig {
  theme: "dark" | "light" | string;
  startWithWindows: boolean;
  enableHotkeys: boolean;
  quickSwitchHotkey: string;
  mixerHotkey: string;
  osdDurationMs: number;
  scrollStep: number;
  devices: DeviceConfig[];
}

export interface OsdPayload {
  title: string;
  subtitle: string;
  kind: DeviceKind;
  volume: number | null;
  durationMs: number;
}
