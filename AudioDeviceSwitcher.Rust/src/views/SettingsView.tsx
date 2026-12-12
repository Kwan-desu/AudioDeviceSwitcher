import React, { useCallback, useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  ArrowsLeftRight,
  Check,
  GearSix,
  Keyboard,
  Minus,
  Moon,
  Power,
  SlidersHorizontal,
  SpeakerHigh,
  Sun,
  Waveform,
  X,
} from "@phosphor-icons/react";
import { api } from "../lib/api";
import { DeviceIcon } from "../components/DeviceIcon";
import { VolumeFader } from "../components/VolumeFader";
import type { AppConfig, AudioState, DeviceConfig } from "../types";

type TabId = "devices" | "mixer" | "shortcuts" | "preferences";

interface SettingsViewProps {
  config: AppConfig | null;
  onConfigChange: (next: AppConfig, persist?: boolean) => Promise<void>;
}

function formatShortcutEvent(e: React.KeyboardEvent): string | null {
  const key = e.key;
  if (["Control", "Shift", "Alt", "Meta"].includes(key)) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  if (parts.length === 0) return null;

  const normalized =
    key.length === 1
      ? key.toUpperCase()
      : key === " "
      ? "Space"
      : key.startsWith("Arrow")
      ? key.replace("Arrow", "")
      : key;
  parts.push(normalized);
  return parts.join("+");
}

export function SettingsView({ config, onConfigChange }: SettingsViewProps) {
  const [tab, setTab] = useState<TabId>("devices");
  const [audio, setAudio] = useState<AudioState | null>(null);
  const [recordingField, setRecordingField] = useState<"quick" | "mixer" | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const refreshAudio = useCallback(async () => {
    try {
      const state = await api.getAudioState();
      setAudio(state);
      const freshConfig = await api.getConfig();
      await onConfigChange(freshConfig, false);
    } catch (err) {
      setStatusMsg(String(err));
    }
  }, [onConfigChange]);

  useEffect(() => {
    refreshAudio();
    let unlisten: (() => void) | undefined;
    api.listenEvent("audio-device-changed", () => {
      refreshAudio();
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [refreshAudio]);

  // Live meters when viewing Mixer tab
  useEffect(() => {
    if (tab !== "mixer") return;
    const timer = window.setInterval(async () => {
      try {
        const meters = await api.getLiveMeters();
        setAudio((prev) => {
          if (!prev) return prev;
          const map = new Map(meters.sessions.map((s) => [s.key, s]));
          return {
            ...prev,
            masterVolume: meters.masterVolume,
            masterMuted: meters.masterMuted,
            masterPeak: meters.masterPeak,
            sessions: prev.sessions.map((s) => {
              const m = map.get(s.key);
              return m
                ? { ...s, volume: m.volume, muted: m.muted, peak: m.peak, active: m.active }
                : s;
            }),
          };
        });
      } catch {
        // Ignore transient polling errors
      }
    }, 140);
    return () => window.clearInterval(timer);
  }, [tab]);

  const flashStatus = (msg: string) => {
    setStatusMsg(msg);
    window.setTimeout(() => setStatusMsg(null), 2200);
  };

  const updateConfig = async (updater: (prev: AppConfig) => AppConfig, toast?: string) => {
    if (!config) return;
    const next = updater(config);
    await onConfigChange(next);
    if (toast) flashStatus(toast);
  };

  const updateDeviceConfig = async (
    id: string,
    patch: Partial<DeviceConfig>
  ) => {
    await updateConfig((prev) => ({
      ...prev,
      devices: prev.devices.map((d) => (d.id === id ? { ...d, ...patch } : d)),
    }));
  };

  const moveDevice = async (index: number, dir: -1 | 1) => {
    if (!config) return;
    const target = index + dir;
    if (target < 0 || target >= config.devices.length) return;
    const cloned = [...config.devices];
    const [item] = cloned.splice(index, 1);
    cloned.splice(target, 0, item);
    const reordered = cloned.map((d, i) => ({ ...d, order: i }));
    await updateConfig((prev) => ({ ...prev, devices: reordered }));
  };

  const navItems: { id: TabId; label: string; icon: React.ReactNode }[] = [
    { id: "devices", label: "Devices", icon: <SpeakerHigh size={16} weight="duotone" /> },
    { id: "mixer", label: "Mixer", icon: <SlidersHorizontal size={16} weight="duotone" /> },
    { id: "shortcuts", label: "Shortcuts", icon: <Keyboard size={16} weight="duotone" /> },
    { id: "preferences", label: "Preferences", icon: <GearSix size={16} weight="duotone" /> },
  ];

  const scrollStep = config?.scrollStep ?? 4;

  return (
    <div className="h-full w-full p-0.5">
      <div
        className="flex h-full w-full flex-col overflow-hidden rounded-2xl bg-[var(--surface)]"
        style={{ boxShadow: "var(--shadow-shell)" }}
      >
        {/* Custom Draggable Titlebar */}
        <div
          data-tauri-drag-region
          className="flex h-12 shrink-0 items-center justify-between border-b border-[var(--border)] px-4"
        >
          <div data-tauri-drag-region className="flex items-center gap-2.5">
            <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-[var(--accent-soft)] text-[var(--accent)]">
              <Waveform size={16} weight="bold" />
            </div>
            <div data-tauri-drag-region>
              <span className="text-[13.5px] font-bold tracking-tight text-[var(--fg)]">
                AudioSwitch
              </span>
              <span className="ml-2 rounded-md bg-[var(--surface-subtle)] px-1.5 py-0.5 font-mono-tabular text-[10px] font-semibold text-[var(--fg-subtle)] border border-[var(--border)]">
                v2.0
              </span>
            </div>
          </div>

          <div className="flex items-center gap-1">
            {statusMsg && (
              <span className="mr-2 rounded-lg bg-[var(--signal-soft)] px-2.5 py-1 text-[11px] font-medium text-[var(--signal)]">
                {statusMsg}
              </span>
            )}
            <button
              type="button"
              onClick={() => api.minimizeCurrentWindow()}
              title="Minimize"
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--fg-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--fg)] cursor-pointer"
            >
              <Minus size={14} weight="bold" />
            </button>
            <button
              type="button"
              onClick={() => api.hideCurrentWindow()}
              title="Close to System Tray"
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--fg-muted)] hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] cursor-pointer"
            >
              <X size={14} weight="bold" />
            </button>
          </div>
        </div>

        {/* Main Layout */}
        <div className="flex min-h-0 flex-1">
          {/* Sidebar */}
          <aside className="flex w-48 shrink-0 flex-col justify-between border-r border-[var(--border)] p-3">
            <nav className="space-y-1">
              {navItems.map((item) => {
                const active = tab === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setTab(item.id)}
                    className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-[13px] font-semibold transition-all cursor-pointer ${
                      active
                        ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                        : "text-[var(--fg-muted)] hover:bg-[var(--surface-hover)] hover:text-[var(--fg)]"
                    }`}
                  >
                    {item.icon}
                    {item.label}
                  </button>
                );
              })}
            </nav>

            <div className="space-y-1.5 border-t border-[var(--border)] pt-3">
              <button
                type="button"
                onClick={async () => {
                  try {
                    const switched = await api.quickSwitch();
                    await refreshAudio();
                    flashStatus(`Switched to ${switched}`);
                  } catch (err) {
                    flashStatus(String(err));
                  }
                }}
                className="flex w-full items-center justify-center gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-2 text-[12px] font-semibold text-[var(--fg)] transition-colors hover:bg-[var(--surface-hover)] cursor-pointer"
              >
                <ArrowsLeftRight size={14} weight="bold" className="text-[var(--accent)]" />
                Quick Switch
              </button>
              <button
                type="button"
                onClick={() => api.quitApp()}
                className="flex w-full items-center justify-center gap-2 rounded-xl px-3 py-1.5 text-[11.5px] font-medium text-[var(--fg-subtle)] transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)] cursor-pointer"
              >
                <Power size={13} weight="bold" />
                Quit App
              </button>
            </div>
          </aside>

          {/* Content Panel */}
          <main className="studio-scroll flex-1 overflow-y-auto p-5">
            {tab === "devices" && (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <div>
                    <h2 className="text-[16px] font-bold text-[var(--fg)]">Playback Devices</h2>
                    <p className="text-[12px] text-[var(--fg-muted)]">
                      Choose which outputs participate in Quick Switch and the tray mixer.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={refreshAudio}
                    className="rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-1.5 text-[12px] font-semibold text-[var(--fg)] hover:bg-[var(--surface-hover)] cursor-pointer"
                  >
                    Refresh
                  </button>
                </div>

                <div className="space-y-2">
                  {(config?.devices ?? []).map((devCfg, idx) => {
                    const live = audio?.devices.find((d) => d.id === devCfg.id);
                    const isDefault = audio?.defaultDeviceId === devCfg.id;
                    const connected = Boolean(live);

                    return (
                      <div
                        key={devCfg.id}
                        className={`rounded-xl border p-3.5 transition-all ${
                          isDefault
                            ? "border-[var(--accent)]/45 bg-[var(--accent-soft)]"
                            : "border-[var(--border)] bg-[var(--surface-subtle)]"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-3">
                          <div className="flex min-w-0 items-center gap-3">
                            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-[var(--border)] bg-[var(--surface-elevated)]">
                              <DeviceIcon
                                kind={live?.kind ?? "speaker"}
                                size={18}
                                className={isDefault ? "text-[var(--accent)]" : "text-[var(--fg-muted)]"}
                              />
                            </div>
                            <div className="min-w-0">
                              <div className="flex items-center gap-2">
                                <span className="truncate text-[13px] font-semibold text-[var(--fg)]">
                                  {devCfg.name}
                                </span>
                                {isDefault && (
                                  <span className="inline-flex items-center gap-1 rounded-full bg-[var(--accent)] px-2 py-0.5 text-[10px] font-bold text-white">
                                    <Check size={10} weight="bold" /> Active
                                  </span>
                                )}
                                {!connected && (
                                  <span className="rounded-full bg-[var(--surface-elevated)] px-2 py-0.5 text-[10px] font-medium text-[var(--fg-subtle)] border border-[var(--border)]">
                                    Offline
                                  </span>
                                )}
                              </div>
                              <div className="mt-1 flex flex-wrap items-center gap-3 text-[11.5px] text-[var(--fg-muted)]">
                                <label className="flex items-center gap-1.5 cursor-pointer">
                                  <input
                                    type="checkbox"
                                    checked={devCfg.quickSwitch}
                                    onChange={(e) =>
                                      updateDeviceConfig(devCfg.id, {
                                        quickSwitch: e.target.checked,
                                      })
                                    }
                                    className="accent-[var(--accent)]"
                                  />
                                  Quick Switch
                                </label>
                                <label className="flex items-center gap-1.5 cursor-pointer">
                                  <input
                                    type="checkbox"
                                    checked={devCfg.showInMixer}
                                    onChange={(e) =>
                                      updateDeviceConfig(devCfg.id, {
                                        showInMixer: e.target.checked,
                                      })
                                    }
                                    className="accent-[var(--accent)]"
                                  />
                                  Show in Mixer
                                </label>
                                <div className="flex items-center gap-1">
                                  <span className="text-[10.5px] text-[var(--fg-subtle)]">Badge:</span>
                                  <input
                                    type="text"
                                    maxLength={5}
                                    value={devCfg.badge}
                                    onChange={(e) =>
                                      updateDeviceConfig(devCfg.id, {
                                        badge: e.target.value.toUpperCase(),
                                      })
                                    }
                                    className="w-14 rounded-md border border-[var(--border)] bg-[var(--surface-elevated)] px-1.5 py-0.5 font-mono-tabular text-[10.5px] font-semibold text-[var(--fg)] outline-none focus:border-[var(--accent)]"
                                  />
                                </div>
                              </div>
                            </div>
                          </div>

                          <div className="flex shrink-0 items-center gap-1">
                            {connected && !isDefault && (
                              <button
                                type="button"
                                onClick={async () => {
                                  await api.setDefaultDevice(
                                    devCfg.id,
                                    devCfg.name,
                                    live?.kind ?? "speaker"
                                  );
                                  await refreshAudio();
                                }}
                                className="mr-1 rounded-lg bg-[var(--accent)] px-2.5 py-1 text-[11px] font-semibold text-white hover:opacity-90 cursor-pointer"
                              >
                                Set Default
                              </button>
                            )}
                            <button
                              type="button"
                              disabled={idx === 0}
                              onClick={() => moveDevice(idx, -1)}
                              title="Move up"
                              className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] text-[var(--fg-muted)] hover:text-[var(--fg)] disabled:opacity-35 cursor-pointer"
                            >
                              <ArrowUp size={13} weight="bold" />
                            </button>
                            <button
                              type="button"
                              disabled={idx === (config?.devices.length ?? 0) - 1}
                              onClick={() => moveDevice(idx, 1)}
                              title="Move down"
                              className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] text-[var(--fg-muted)] hover:text-[var(--fg)] disabled:opacity-35 cursor-pointer"
                            >
                              <ArrowDown size={13} weight="bold" />
                            </button>
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {tab === "mixer" && audio && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-[16px] font-bold text-[var(--fg)]">Live Volume Mixer</h2>
                  <p className="text-[12px] text-[var(--fg-muted)]">
                    Drag or scroll over any fader to adjust volume in real time.
                  </p>
                </div>

                <VolumeFader
                  label={audio.defaultDeviceName || "Master Output"}
                  sublabel="Master Volume"
                  volume={audio.masterVolume}
                  muted={audio.masterMuted}
                  peak={audio.masterPeak}
                  accent="primary"
                  scrollStep={scrollStep}
                  leadingIcon={
                    <DeviceIcon
                      kind={audio.defaultDeviceKind}
                      size={15}
                      className="text-[var(--accent)]"
                    />
                  }
                  onVolumeChange={(v) => {
                    setAudio((prev) => (prev ? { ...prev, masterVolume: v, masterMuted: false } : prev));
                    api.setMasterVolume(v);
                  }}
                  onToggleMute={() => {
                    const next = !audio.masterMuted;
                    setAudio((prev) => (prev ? { ...prev, masterMuted: next } : prev));
                    api.setMasterMute(next);
                  }}
                />

                <div className="space-y-2">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[var(--fg-subtle)]">
                    Active Applications ({audio.sessions.length})
                  </div>
                  {audio.sessions.length === 0 ? (
                    <div className="rounded-xl border border-dashed border-[var(--border)] py-8 text-center text-[12px] text-[var(--fg-subtle)]">
                      No active application audio sessions detected.
                    </div>
                  ) : (
                    audio.sessions.map((s) => (
                      <VolumeFader
                        key={s.key}
                        label={s.name}
                        sublabel={s.isSystem ? "System Sounds" : s.processName}
                        volume={s.volume}
                        muted={s.muted}
                        peak={s.peak}
                        accent="signal"
                        scrollStep={scrollStep}
                        onVolumeChange={(v) => {
                          setAudio((prev) =>
                            prev
                              ? {
                                  ...prev,
                                  sessions: prev.sessions.map((item) =>
                                    item.key === s.key ? { ...item, volume: v, muted: false } : item
                                  ),
                                }
                              : prev
                          );
                          api.setAppVolume(s.key, v);
                        }}
                        onToggleMute={() => {
                          const next = !s.muted;
                          setAudio((prev) =>
                            prev
                              ? {
                                  ...prev,
                                  sessions: prev.sessions.map((item) =>
                                    item.key === s.key ? { ...item, muted: next } : item
                                  ),
                                }
                              : prev
                          );
                          api.setAppMute(s.key, next);
                        }}
                      />
                    ))
                  )}
                </div>
              </div>
            )}

            {tab === "shortcuts" && config && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-[16px] font-bold text-[var(--fg)]">Global Shortcuts</h2>
                  <p className="text-[12px] text-[var(--fg-muted)]">
                    Control AudioSwitch from anywhere in Windows, even inside fullscreen apps.
                  </p>
                </div>

                <div className="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4">
                  <label className="flex items-center justify-between cursor-pointer">
                    <div>
                      <div className="text-[13px] font-semibold text-[var(--fg)]">
                        Enable Global Hotkeys
                      </div>
                      <div className="text-[11.5px] text-[var(--fg-muted)]">
                        Register system-wide keyboard shortcuts
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={config.enableHotkeys}
                      onChange={(e) =>
                        updateConfig(
                          (prev) => ({ ...prev, enableHotkeys: e.target.checked }),
                          "Shortcuts updated"
                        )
                      }
                      className="h-4 w-4 accent-[var(--accent)]"
                    />
                  </label>
                </div>

                <div className="grid gap-3">
                  {(
                    [
                      {
                        key: "quick" as const,
                        title: "Quick Switch Output",
                        desc: "Cycle to the next enabled playback device",
                        value: config.quickSwitchHotkey,
                        field: "quickSwitchHotkey" as const,
                      },
                      {
                        key: "mixer" as const,
                        title: "Toggle Volume Mixer",
                        desc: "Open or hide the tray volume mixer flyout",
                        value: config.mixerHotkey,
                        field: "mixerHotkey" as const,
                      },
                    ] as const
                  ).map((item) => {
                    const isRecording = recordingField === item.key;
                    return (
                      <div
                        key={item.key}
                        className="flex items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4"
                      >
                        <div>
                          <div className="text-[13px] font-semibold text-[var(--fg)]">{item.title}</div>
                          <div className="text-[11.5px] text-[var(--fg-muted)]">{item.desc}</div>
                        </div>
                        <button
                          type="button"
                          disabled={!config.enableHotkeys}
                          onClick={() => setRecordingField(isRecording ? null : item.key)}
                          onKeyDown={async (e) => {
                            if (!isRecording) return;
                            e.preventDefault();
                            if (e.key === "Escape") {
                              setRecordingField(null);
                              return;
                            }
                            const combo = formatShortcutEvent(e);
                            if (combo) {
                              setRecordingField(null);
                              await updateConfig(
                                (prev) => ({ ...prev, [item.field]: combo }),
                                `Saved ${combo}`
                              );
                            }
                          }}
                          className={`min-w-[148px] rounded-lg border px-3 py-1.5 font-mono-tabular text-[12px] font-semibold transition-all cursor-pointer disabled:opacity-45 ${
                            isRecording
                              ? "border-[var(--accent)] bg-[var(--accent-soft)] text-[var(--accent)]"
                              : "border-[var(--border-strong)] bg-[var(--surface-elevated)] text-[var(--fg)] hover:border-[var(--accent)]"
                          }`}
                        >
                          {isRecording ? "Press keys..." : item.value || "Unassigned"}
                        </button>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}

            {tab === "preferences" && config && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-[16px] font-bold text-[var(--fg)]">Preferences</h2>
                  <p className="text-[12px] text-[var(--fg-muted)]">
                    Customize appearance, startup behavior, and mixer feel.
                  </p>
                </div>

                {/* Theme */}
                <div className="flex items-center justify-between rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4">
                  <div>
                    <div className="text-[13px] font-semibold text-[var(--fg)]">Appearance</div>
                    <div className="text-[11.5px] text-[var(--fg-muted)]">
                      Switch between Obsidian Dark and Porcelain Light
                    </div>
                  </div>
                  <div className="flex rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] p-0.5">
                    <button
                      type="button"
                      onClick={() =>
                        updateConfig((prev) => ({ ...prev, theme: "dark" }), "Dark theme")
                      }
                      className={`flex items-center gap-1.5 rounded-md px-3 py-1 text-[12px] font-semibold transition-colors cursor-pointer ${
                        config.theme !== "light"
                          ? "bg-[var(--accent)] text-white"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]"
                      }`}
                    >
                      <Moon size={13} weight="bold" /> Dark
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        updateConfig((prev) => ({ ...prev, theme: "light" }), "Light theme")
                      }
                      className={`flex items-center gap-1.5 rounded-md px-3 py-1 text-[12px] font-semibold transition-colors cursor-pointer ${
                        config.theme === "light"
                          ? "bg-[var(--accent)] text-white"
                          : "text-[var(--fg-muted)] hover:text-[var(--fg)]"
                      }`}
                    >
                      <Sun size={13} weight="bold" /> Light
                    </button>
                  </div>
                </div>

                {/* Start with Windows */}
                <div className="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4">
                  <label className="flex items-center justify-between cursor-pointer">
                    <div>
                      <div className="text-[13px] font-semibold text-[var(--fg)]">
                        Start with Windows
                      </div>
                      <div className="text-[11.5px] text-[var(--fg-muted)]">
                        Launch minimized in the system tray when you sign in
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={config.startWithWindows}
                      onChange={(e) =>
                        updateConfig(
                          (prev) => ({ ...prev, startWithWindows: e.target.checked }),
                          "Startup updated"
                        )
                      }
                      className="h-4 w-4 accent-[var(--accent)]"
                    />
                  </label>
                </div>

                {/* OSD Duration */}
                <div className="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4 space-y-2">
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-[13px] font-semibold text-[var(--fg)]">OSD Duration</div>
                      <div className="text-[11.5px] text-[var(--fg-muted)]">
                        How long the output switch banner stays on screen
                      </div>
                    </div>
                    <span className="font-mono-tabular text-[12px] font-semibold text-[var(--fg)]">
                      {(config.osdDurationMs / 1000).toFixed(1)}s
                    </span>
                  </div>
                  <input
                    type="range"
                    min={800}
                    max={4000}
                    step={200}
                    value={config.osdDurationMs}
                    onChange={(e) =>
                      updateConfig((prev) => ({
                        ...prev,
                        osdDurationMs: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-[var(--accent)]"
                  />
                </div>

                {/* Scroll Wheel Step */}
                <div className="rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] p-4 space-y-2">
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-[13px] font-semibold text-[var(--fg)]">
                        Scroll Wheel Volume Step
                      </div>
                      <div className="text-[11.5px] text-[var(--fg-muted)]">
                        Volume change per mouse wheel notch over a fader
                      </div>
                    </div>
                    <span className="font-mono-tabular text-[12px] font-semibold text-[var(--fg)]">
                      {config.scrollStep}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={1}
                    max={10}
                    step={1}
                    value={config.scrollStep}
                    onChange={(e) =>
                      updateConfig((prev) => ({
                        ...prev,
                        scrollStep: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-[var(--accent)]"
                  />
                </div>
              </div>
            )}
          </main>
        </div>
      </div>
    </div>
  );
}
