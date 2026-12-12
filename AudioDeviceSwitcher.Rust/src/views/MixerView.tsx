import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AppWindow,
  ArrowsLeftRight,
  CaretDown,
  CaretUp,
  Check,
  GearSix,
  SlidersHorizontal,
  SpeakerHigh,
  Waveform,
} from "@phosphor-icons/react";
import { api } from "../lib/api";
import { DeviceIcon } from "../components/DeviceIcon";
import { VolumeFader } from "../components/VolumeFader";
import type { AppConfig, AudioState } from "../types";

interface MixerViewProps {
  config: AppConfig | null;
}

export function MixerView({ config }: MixerViewProps) {
  const [audio, setAudio] = useState<AudioState | null>(null);
  const [switching, setSwitching] = useState(false);
  const [devicesExpanded, setDevicesExpanded] = useState(false);
  const [isOpen, setIsOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const contentRef = useRef<HTMLDivElement>(null);

  const refreshState = useCallback(async () => {
    try {
      const next = await api.getAudioState();
      setAudio(next);
      setError(null);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  useEffect(() => {
    refreshState();
  }, [refreshState]);

  // Listen for tray open/close & device changes
  useEffect(() => {
    let unlistenOpen: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    let unlistenDev: (() => void) | undefined;

    api.listenEvent("mixer-opened", () => {
      setIsOpen(true);
      setDevicesExpanded(false);
      const el = contentRef.current;
      if (el) {
        el.classList.remove("animate-mixer-pop");
        void el.offsetWidth;
        el.classList.add("animate-mixer-pop");
      }
      refreshState();
    }).then((fn) => {
      unlistenOpen = fn;
    });

    api.listenEvent("mixer-closed", () => {
      setIsOpen(false);
    }).then((fn) => {
      unlistenClose = fn;
    });

    api.listenEvent("audio-device-changed", () => {
      refreshState();
    }).then((fn) => {
      unlistenDev = fn;
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setIsOpen(false);
        api.hideMixer();
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      unlistenOpen?.();
      unlistenClose?.();
      unlistenDev?.();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [refreshState]);

  // Live VU meter polling ONLY while mixer is actually visible (zero idle CPU)
  useEffect(() => {
    if (!isOpen) return;
    const timer = window.setInterval(async () => {
      try {
        const meters = await api.getLiveMeters();
        setAudio((prev) => {
          if (!prev) return prev;
          const meterMap = new Map(meters.sessions.map((s) => [s.key, s]));
          return {
            ...prev,
            masterVolume: meters.masterVolume,
            masterMuted: meters.masterMuted,
            masterPeak: meters.masterPeak,
            sessions: prev.sessions.map((s) => {
              const m = meterMap.get(s.key);
              return m
                ? { ...s, volume: m.volume, muted: m.muted, peak: m.peak, active: m.active }
                : s;
            }),
          };
        });
      } catch {
        // Ignore transient COM polling errors
      }
    }, 160);
    return () => window.clearInterval(timer);
  }, [isOpen]);

  // Auto-fit window height to content
  useEffect(() => {
    const el = contentRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      const desired = Math.ceil(el.scrollHeight) + 8;
      api.resizeMixer(desired);
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const visibleDevices = useMemo(() => {
    if (!audio) return [];
    const cfgMap = new Map((config?.devices ?? []).map((d) => [d.id, d]));
    const filtered = audio.devices.filter((d) => {
      const c = cfgMap.get(d.id);
      return c ? c.showInMixer : true;
    });
    const list = filtered.length > 0 ? filtered : audio.devices;
    return [...list].sort((a, b) => {
      const oa = cfgMap.get(a.id)?.order ?? 999;
      const ob = cfgMap.get(b.id)?.order ?? 999;
      return oa - ob;
    });
  }, [audio, config]);

  const badgeFor = (id: string) =>
    config?.devices.find((d) => d.id === id)?.badge ?? "OUT";

  const handleQuickSwitch = async () => {
    if (switching) return;
    setSwitching(true);
    try {
      await api.quickSwitch();
      await refreshState();
    } catch (err) {
      setError(String(err));
    } finally {
      setSwitching(false);
    }
  };

  const handleSelectDevice = async (id: string, name: string, kind: string) => {
    if (audio?.defaultDeviceId === id) {
      setDevicesExpanded(false);
      return;
    }
    try {
      await api.setDefaultDevice(id, name, kind);
      await refreshState();
      setDevicesExpanded(false);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleMasterVolume = (next: number) => {
    setAudio((prev) => (prev ? { ...prev, masterVolume: next, masterMuted: false } : prev));
    api.setMasterVolume(next);
  };

  const handleMasterMute = () => {
    if (!audio) return;
    const next = !audio.masterMuted;
    setAudio((prev) => (prev ? { ...prev, masterMuted: next } : prev));
    api.setMasterMute(next);
  };

  const handleAppVolume = (key: string, next: number) => {
    setAudio((prev) =>
      prev
        ? {
            ...prev,
            sessions: prev.sessions.map((s) =>
              s.key === key ? { ...s, volume: next, muted: false } : s
            ),
          }
        : prev
    );
    api.setAppVolume(key, next);
  };

  const handleAppMute = (key: string, currentMuted: boolean) => {
    const next = !currentMuted;
    setAudio((prev) =>
      prev
        ? {
            ...prev,
            sessions: prev.sessions.map((s) =>
              s.key === key ? { ...s, muted: next } : s
            ),
          }
        : prev
    );
    api.setAppMute(key, next);
  };

  const scrollStep = config?.scrollStep ?? 4;

  return (
    <div className="h-full w-full p-0.5">
      <div
        ref={contentRef}
        className="animate-mixer-pop flex max-h-full flex-col overflow-hidden rounded-2xl bg-[var(--surface)]"
        style={{ boxShadow: "var(--shadow-shell)" }}
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[var(--border)] px-3.5 py-2.5">
          <div className="flex items-center gap-2">
            <div className="flex h-6 w-6 items-center justify-center rounded-lg bg-[var(--accent-soft)] text-[var(--accent)]">
              <SlidersHorizontal size={14} weight="bold" />
            </div>
            <span className="text-[13px] font-bold tracking-tight text-[var(--fg)]">
              AudioSwitch
            </span>
          </div>

          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={handleQuickSwitch}
              disabled={switching}
              title="Quick Switch Output"
              className="flex items-center gap-1.5 rounded-lg border border-[var(--border)] bg-[var(--surface-subtle)] px-2.5 py-1 text-[11px] font-semibold text-[var(--fg)] transition-colors hover:bg-[var(--surface-hover)] disabled:opacity-50 cursor-pointer"
            >
              <ArrowsLeftRight size={12} weight="bold" className="text-[var(--accent)]" />
              Switch
            </button>
            <button
              type="button"
              onClick={() => api.openSettings()}
              title="Open Settings"
              className="flex h-7 w-7 items-center justify-center rounded-lg text-[var(--fg-muted)] transition-colors hover:bg-[var(--surface-hover)] hover:text-[var(--fg)] cursor-pointer"
            >
              <GearSix size={15} weight="bold" />
            </button>
          </div>
        </div>

        {/* Scrollable Body */}
        <div className="studio-scroll flex-1 space-y-3 overflow-y-auto p-3">
          {error && (
            <div className="rounded-lg border border-[var(--danger)]/30 bg-[var(--danger-soft)] px-2.5 py-1.5 text-[11px] text-[var(--danger)]">
              {error}
            </div>
          )}

          {/* Master Output Fader */}
          {audio && (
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
                  size={14}
                  className="text-[var(--accent)]"
                />
              }
              onVolumeChange={handleMasterVolume}
              onToggleMute={handleMasterMute}
            />
          )}

          {/* Output Devices Collapsible Picker (minimized by default) */}
          {visibleDevices.length > 0 && (
            <div>
              <button
                type="button"
                onClick={() => setDevicesExpanded((v) => !v)}
                className="flex w-full items-center justify-between gap-2 rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] px-3 py-2 text-left transition-colors hover:bg-[var(--surface-hover)] cursor-pointer"
              >
                <div className="flex min-w-0 items-center gap-2">
                  <DeviceIcon
                    kind={audio?.defaultDeviceKind ?? "speaker"}
                    size={14}
                    className="shrink-0 text-[var(--accent)]"
                  />
                  <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--fg-subtle)]">
                    Output
                  </span>
                  <span className="truncate text-[12px] font-medium text-[var(--fg)]">
                    {audio?.defaultDeviceName || "Select Output"}
                  </span>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  {audio?.defaultDeviceId && (
                    <span className="rounded-md border border-[var(--border)] bg-[var(--surface-elevated)] px-1.5 py-0.5 font-mono-tabular text-[9.5px] font-semibold text-[var(--fg-subtle)]">
                      {badgeFor(audio.defaultDeviceId)}
                    </span>
                  )}
                  {devicesExpanded ? (
                    <CaretUp size={13} weight="bold" className="text-[var(--fg-muted)]" />
                  ) : (
                    <CaretDown size={13} weight="bold" className="text-[var(--fg-muted)]" />
                  )}
                </div>
              </button>

              {devicesExpanded && (
                <div className="mt-1.5 space-y-1">
                  {visibleDevices.map((dev) => {
                    const active = dev.id === audio?.defaultDeviceId;
                    return (
                      <button
                        key={dev.id}
                        type="button"
                        onClick={() => handleSelectDevice(dev.id, dev.name, dev.kind)}
                        className={`flex w-full items-center justify-between gap-2 rounded-xl border px-2.5 py-2 text-left transition-all cursor-pointer ${
                          active
                            ? "border-[var(--accent)]/45 bg-[var(--accent-soft)] text-[var(--fg)]"
                            : "border-transparent bg-[var(--surface-subtle)] text-[var(--fg-muted)] hover:border-[var(--border)] hover:bg-[var(--surface-hover)] hover:text-[var(--fg)]"
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-2">
                          <DeviceIcon
                            kind={dev.kind}
                            size={14}
                            className={active ? "text-[var(--accent)]" : "text-[var(--fg-subtle)]"}
                          />
                          <span className="truncate text-[12px] font-medium">{dev.name}</span>
                        </div>
                        <div className="flex shrink-0 items-center gap-1.5">
                          <span className="rounded-md border border-[var(--border)] bg-[var(--surface-elevated)] px-1.5 py-0.5 font-mono-tabular text-[9.5px] font-semibold text-[var(--fg-subtle)]">
                            {badgeFor(dev.id)}
                          </span>
                          {active && (
                            <Check size={13} weight="bold" className="text-[var(--accent)]" />
                          )}
                        </div>
                      </button>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {/* Per-App Audio Sessions */}
          <div>
            <div className="mb-1.5 flex items-center justify-between px-1">
              <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--fg-subtle)]">
                App Mixer
              </span>
              <span className="font-mono-tabular text-[10px] text-[var(--fg-subtle)]">
                {audio?.sessions.length ?? 0} active
              </span>
            </div>

            {!audio || audio.sessions.length === 0 ? (
              <div className="flex items-center justify-center gap-2 rounded-xl border border-dashed border-[var(--border)] py-4 text-[11.5px] text-[var(--fg-subtle)]">
                <Waveform size={15} />
                <span>No active app audio streams</span>
              </div>
            ) : (
              <div className="space-y-1.5">
                {audio.sessions.map((session) => (
                  <VolumeFader
                    key={session.key}
                    label={session.name}
                    sublabel={session.isSystem ? "System" : session.processName}
                    volume={session.volume}
                    muted={session.muted}
                    peak={session.peak}
                    accent="signal"
                    scrollStep={scrollStep}
                    compact
                    leadingIcon={
                      session.iconDataUrl ? (
                        <img
                          src={session.iconDataUrl}
                          alt=""
                          className="h-4 w-4 rounded-sm object-contain"
                          draggable={false}
                        />
                      ) : session.isSystem ? (
                        <SpeakerHigh size={13} weight="bold" className="text-[var(--signal)]" />
                      ) : (
                        <AppWindow size={13} weight="bold" className="text-[var(--fg-muted)]" />
                      )
                    }
                    onVolumeChange={(v) => handleAppVolume(session.key, v)}
                    onToggleMute={() => handleAppMute(session.key, session.muted)}
                  />
                ))}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
