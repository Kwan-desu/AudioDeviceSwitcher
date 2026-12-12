import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, isTauri } from "./lib/api";
import type { AppConfig } from "./types";

const MixerView = lazy(() =>
  import("./views/MixerView").then((m) => ({ default: m.MixerView }))
);
const OsdView = lazy(() =>
  import("./views/OsdView").then((m) => ({ default: m.OsdView }))
);
const SettingsView = lazy(() =>
  import("./views/SettingsView").then((m) => ({ default: m.SettingsView }))
);

type Route = "mixer" | "osd" | "settings";

function parseRoute(): Route {
  if (isTauri()) {
    try {
      const label = getCurrentWindow().label.toLowerCase();
      if (label === "mixer") return "mixer";
      if (label === "osd") return "osd";
      return "settings";
    } catch {
      // Fallback to hash
    }
  }
  const hash = window.location.hash.replace(/^#\/?/, "").toLowerCase();
  if (hash === "mixer") return "mixer";
  if (hash === "osd") return "osd";
  return "settings";
}

export function App() {
  const [route, setRoute] = useState<Route>(parseRoute);
  const [config, setConfig] = useState<AppConfig | null>(null);

  const applyTheme = useCallback((theme: string) => {
    const isDark = theme !== "light";
    document.documentElement.classList.toggle("dark", isDark);
  }, []);

  useEffect(() => {
    const onHash = () => setRoute(parseRoute());
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  useEffect(() => {
    api.getConfig().then((cfg) => {
      setConfig(cfg);
      applyTheme(cfg.theme);
    });

    let unlisten: (() => void) | undefined;
    api.listenEvent<AppConfig>("config-updated", (next) => {
      setConfig(next);
      applyTheme(next.theme);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => unlisten?.();
  }, [applyTheme]);

  const handleConfigChange = useCallback(
    async (next: AppConfig, persist = true) => {
      setConfig(next);
      applyTheme(next.theme);
      if (persist) {
        await api.saveConfig(next);
      }
    },
    [applyTheme]
  );

  return (
    <Suspense fallback={null}>
      {route === "mixer" ? (
        <MixerView config={config} />
      ) : route === "osd" ? (
        <OsdView />
      ) : (
        <SettingsView config={config} onConfigChange={handleConfigChange} />
      )}
    </Suspense>
  );
}
