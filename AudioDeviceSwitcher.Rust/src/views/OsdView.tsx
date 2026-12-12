import { useEffect, useRef, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { api } from "../lib/api";
import { DeviceIcon } from "../components/DeviceIcon";
import type { OsdPayload } from "../types";

export function OsdView() {
  const [payload, setPayload] = useState<OsdPayload | null>(null);
  const [visible, setVisible] = useState(false);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const showPayload = (next: OsdPayload) => {
      setPayload(next);
      setVisible(true);

      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
      const duration = Math.max(800, next.durationMs || 1600);
      timerRef.current = window.setTimeout(() => {
        setVisible(false);
        window.setTimeout(() => {
          api.hideOsd();
        }, 110);
      }, duration);
    };

    api.getPendingOsd().then((pending) => {
      if (pending) showPayload(pending);
    });

    api.listenEvent<OsdPayload>("osd-show", showPayload).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  return (
    <div className="flex h-full w-full items-center justify-center p-0.5">
      <AnimatePresence>
        {visible && payload && (
          <motion.div
            key={`${payload.subtitle}-${payload.volume ?? "none"}`}
            initial={{ opacity: 0, y: 8, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 6, scale: 0.97 }}
            transition={{ duration: 0.09, ease: [0.16, 1, 0.3, 1] }}
            className="relative flex w-full items-center gap-3 overflow-hidden rounded-2xl bg-[var(--surface)] px-4 py-3"
            style={{ boxShadow: "var(--shadow-shell)" }}
          >
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent)]">
              <DeviceIcon kind={payload.kind} size={20} weight="duotone" />
            </div>

            <div className="min-w-0 flex-1">
              <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--fg-subtle)]">
                {payload.title}
              </div>
              <div className="truncate text-[13.5px] font-bold text-[var(--fg)]">
                {payload.subtitle}
              </div>
            </div>

            {payload.volume !== null && (
              <div className="shrink-0 rounded-lg border border-[var(--border)] bg-[var(--surface-elevated)] px-2.5 py-1 font-mono-tabular text-[12px] font-semibold text-[var(--fg)]">
                {payload.volume}%
              </div>
            )}

            {/* Auto-dismiss progress bar */}
            <motion.div
              initial={{ scaleX: 1 }}
              animate={{ scaleX: 0 }}
              transition={{
                duration: (payload.durationMs || 1600) / 1000,
                ease: "linear",
              }}
              className="absolute bottom-0 left-0 right-0 h-[2px] origin-left bg-[var(--accent)]"
            />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
