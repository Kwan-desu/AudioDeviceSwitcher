import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { AppConfig, AudioState, LiveMeters, OsdPayload } from "../types";

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const MOCK_STATE: AudioState = {
  defaultDeviceId: "dev-hp",
  defaultDeviceName: "FiiO JA11 USB-C DAC Headphones",
  defaultDeviceKind: "headphones",
  masterVolume: 0.68,
  masterMuted: false,
  masterPeak: 0.34,
  devices: [
    {
      id: "dev-hp",
      name: "FiiO JA11 USB-C DAC Headphones",
      isDefault: true,
      volume: 0.68,
      muted: false,
      kind: "headphones",
    },
    {
      id: "dev-spk",
      name: "Realtek High Definition Speakers",
      isDefault: false,
      volume: 0.45,
      muted: false,
      kind: "speaker",
    },
    {
      id: "dev-mon",
      name: "LG UltraGear DisplayPort Audio",
      isDefault: false,
      volume: 0.5,
      muted: false,
      kind: "monitor",
    },
  ],
  sessions: [
    {
      key: "spotify.exe",
      name: "Spotify",
      processName: "Spotify.exe",
      pid: 4102,
      volume: 0.82,
      muted: false,
      peak: 0.42,
      active: true,
      isSystem: false,
    },
    {
      key: "chrome.exe",
      name: "Google Chrome",
      processName: "chrome.exe",
      pid: 8820,
      volume: 0.64,
      muted: false,
      peak: 0.18,
      active: true,
      isSystem: false,
    },
    {
      key: "discord.exe",
      name: "Discord",
      processName: "Discord.exe",
      pid: 5112,
      volume: 0.9,
      muted: false,
      peak: 0.05,
      active: true,
      isSystem: false,
    },
  ],
};

const MOCK_CONFIG: AppConfig = {
  theme: "dark",
  startWithWindows: false,
  enableHotkeys: true,
  quickSwitchHotkey: "Ctrl+Shift+S",
  mixerHotkey: "Ctrl+Shift+M",
  osdDurationMs: 1600,
  scrollStep: 4,
  devices: [
    {
      id: "dev-hp",
      name: "FiiO JA11 USB-C DAC Headphones",
      badge: "HP",
      quickSwitch: true,
      showInMixer: true,
      order: 0,
    },
    {
      id: "dev-spk",
      name: "Realtek High Definition Speakers",
      badge: "SPK",
      quickSwitch: true,
      showInMixer: true,
      order: 1,
    },
    {
      id: "dev-mon",
      name: "LG UltraGear DisplayPort Audio",
      badge: "MON",
      quickSwitch: false,
      showInMixer: true,
      order: 2,
    },
  ],
};

export const api = {
  async getAudioState(): Promise<AudioState> {
    if (!isTauri()) return structuredClone(MOCK_STATE);
    return invoke<AudioState>("get_audio_state");
  },

  async getLiveMeters(): Promise<LiveMeters> {
    if (!isTauri()) {
      return {
        masterVolume: MOCK_STATE.masterVolume,
        masterMuted: MOCK_STATE.masterMuted,
        masterPeak: Math.random() * 0.45,
        sessions: MOCK_STATE.sessions.map((s) => ({
          key: s.key,
          volume: s.volume,
          muted: s.muted,
          peak: s.muted ? 0 : Math.random() * 0.5,
          active: s.active,
        })),
      };
    }
    return invoke<LiveMeters>("get_live_meters");
  },

  async setDefaultDevice(
    deviceId: string,
    deviceName: string,
    deviceKind: string
  ): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_default_device", { deviceId, deviceName, deviceKind });
  },

  async quickSwitch(): Promise<string> {
    if (!isTauri()) return "Realtek High Definition Speakers";
    return invoke<string>("quick_switch");
  },

  async setMasterVolume(volume: number): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_master_volume", { volume });
  },

  async setMasterMute(muted: boolOrBoolean): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_master_mute", { muted });
  },

  async setAppVolume(sessionKey: string, volume: number): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_app_volume", { sessionKey, volume });
  },

  async setAppMute(sessionKey: string, muted: boolean): Promise<void> {
    if (!isTauri()) return;
    return invoke("set_app_mute", { sessionKey, muted });
  },

  async getConfig(): Promise<AppConfig> {
    if (!isTauri()) return structuredClone(MOCK_CONFIG);
    return invoke<AppConfig>("get_config");
  },

  async saveConfig(config: AppConfig): Promise<void> {
    if (!isTauri()) return;
    return invoke("save_config", { config });
  },

  async openSettings(): Promise<void> {
    if (!isTauri()) return;
    return invoke("open_settings");
  },

  async hideMixer(): Promise<void> {
    if (!isTauri()) return;
    return invoke("hide_mixer");
  },

  async hideOsd(): Promise<void> {
    if (!isTauri()) return;
    return invoke("hide_osd");
  },

  async getPendingOsd(): Promise<OsdPayload | null> {
    if (!isTauri()) return null;
    return invoke<OsdPayload | null>("get_pending_osd");
  },

  async resizeMixer(height: number): Promise<void> {
    if (!isTauri()) return;
    return invoke("resize_mixer", { height: Math.round(height) });
  },

  async quitApp(): Promise<void> {
    if (!isTauri()) return;
    return invoke("quit_app");
  },

  async minimizeCurrentWindow(): Promise<void> {
    if (!isTauri()) return;
    await getCurrentWindow().minimize();
  },

  async hideCurrentWindow(): Promise<void> {
    if (!isTauri()) return;
    await getCurrentWindow().close();
  },

  async listenEvent<T>(
    eventName: string,
    handler: (payload: T) => void
  ): Promise<UnlistenFn> {
    if (!isTauri()) return () => {};
    return listen<T>(eventName, (event) => handler(event.payload));
  },
};

type boolOrBoolean = boolean;
