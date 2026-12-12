import React, { useCallback, useRef, useState } from "react";
import { SpeakerHigh, SpeakerLow, SpeakerSimpleX } from "@phosphor-icons/react";

interface VolumeFaderProps {
  label: string;
  sublabel?: string;
  volume: number; // 0.0 - 1.0
  muted: boolean;
  peak?: number; // 0.0 - 1.0
  accent?: "primary" | "signal";
  scrollStep?: number; // percentage, e.g. 4
  compact?: boolean;
  leadingIcon?: React.ReactNode;
  onVolumeChange: (next: number) => void;
  onToggleMute: () => void;
}

export function VolumeFader({
  label,
  sublabel,
  volume,
  muted,
  peak = 0,
  accent = "primary",
  scrollStep = 4,
  compact = false,
  leadingIcon,
  onVolumeChange,
  onToggleMute,
}: VolumeFaderProps) {
  const trackRef = useRef<HTMLDivElement>(null);
  const [dragging, setDragging] = useState(false);

  const clamp = (v: number) => Math.max(0, Math.min(1, v));
  const pct = Math.round(clamp(volume) * 100);
  const peakPct = Math.min(100, Math.round(clamp(peak) * 100));

  const updateFromClientX = useCallback(
    (clientX: number) => {
      const rect = trackRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0) return;
      const ratio = clamp((clientX - rect.left) / rect.width);
      onVolumeChange(Math.round(ratio * 100) / 100);
    },
    [onVolumeChange]
  );

  const handlePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDragging(true);
    updateFromClientX(e.clientX);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    updateFromClientX(e.clientX);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!dragging) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    setDragging(false);
  };

  const handleWheel = (e: React.WheelEvent<HTMLDivElement>) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? scrollStep / 100 : -(scrollStep / 100);
    const next = clamp(Math.round((volume + delta) * 100) / 100);
    onVolumeChange(next);
  };

  const MuteIcon = muted || pct === 0
    ? SpeakerSimpleX
    : pct < 45
    ? SpeakerLow
    : SpeakerHigh;

  const fillColor = muted
    ? "var(--fg-subtle)"
    : accent === "signal"
    ? "var(--signal)"
    : "var(--accent)";

  return (
    <div
      onWheel={handleWheel}
      className={`group rounded-xl border border-[var(--border)] bg-[var(--surface-subtle)] transition-colors hover:bg-[var(--surface-hover)] ${
        compact ? "px-3 py-2" : "px-3.5 py-2.5"
      }`}
    >
      <div className="mb-1.5 flex items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          {leadingIcon && (
            <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-[var(--surface-elevated)] border border-[var(--border)] text-[var(--fg-muted)]">
              {leadingIcon}
            </div>
          )}
          <div className="min-w-0">
            <div className="truncate text-[12.5px] font-semibold leading-tight text-[var(--fg)]">
              {label}
            </div>
            {sublabel && (
              <div className="truncate text-[10.5px] text-[var(--fg-subtle)]">
                {sublabel}
              </div>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <span
            className={`font-mono-tabular text-[11.5px] font-medium w-8 text-right ${
              muted ? "text-[var(--danger)]" : "text-[var(--fg-muted)]"
            }`}
          >
            {muted ? "MUTE" : `${pct}%`}
          </span>
          <button
            type="button"
            onClick={onToggleMute}
            title={muted ? "Unmute" : "Mute"}
            className={`flex h-6 w-6 items-center justify-center rounded-md border transition-all cursor-pointer ${
              muted
                ? "border-[var(--danger)]/35 bg-[var(--danger-soft)] text-[var(--danger)]"
                : "border-transparent bg-transparent text-[var(--fg-muted)] hover:border-[var(--border)] hover:bg-[var(--surface-elevated)] hover:text-[var(--fg)]"
            }`}
          >
            <MuteIcon size={14} weight="bold" />
          </button>
        </div>
      </div>

      {/* Precision Fader Track with live VU peak underlay */}
      <div
        ref={trackRef}
        role="slider"
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct}
        tabIndex={0}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight" || e.key === "ArrowUp") {
            e.preventDefault();
            onVolumeChange(clamp(Math.round((volume + 0.02) * 100) / 100));
          } else if (e.key === "ArrowLeft" || e.key === "ArrowDown") {
            e.preventDefault();
            onVolumeChange(clamp(Math.round((volume - 0.02) * 100) / 100));
          }
        }}
        className="relative flex h-5 cursor-pointer items-center touch-none outline-none"
      >
        <div className="relative h-1.5 w-full overflow-hidden rounded-full bg-[var(--track)]">
          {/* Real-time peak meter */}
          {!muted && peakPct > 0 && (
            <div
              className="absolute inset-y-0 left-0 rounded-full transition-[width] duration-75"
              style={{
                width: `${peakPct}%`,
                backgroundColor: "var(--peak)",
              }}
            />
          )}
          {/* Volume fill */}
          <div
            className="absolute inset-y-0 left-0 rounded-full"
            style={{
              width: `${pct}%`,
              backgroundColor: fillColor,
              opacity: muted ? 0.45 : 1,
            }}
          />
        </div>

        {/* Thumb */}
        <div
          className={`pointer-events-none absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rounded-full border-2 bg-[var(--surface-elevated)] shadow-sm transition-transform ${
            dragging ? "h-3.5 w-3.5 scale-110" : "h-3 w-3 group-hover:scale-110"
          }`}
          style={{
            left: `${pct}%`,
            borderColor: fillColor,
          }}
        />
      </div>
    </div>
  );
}
