import { lazy, Suspense, useEffect, useMemo } from "react";
import { listen } from "@tauri-apps/api/event";
import { PopupContainer } from "./components/popup/PopupContainer";
import { CapturePreviewWindow } from "./components/preview/CapturePreviewWindow";
import { SettingsPanel } from "./components/settings/SettingsPanel";
import { useSettingsStore } from "./stores/settingsStore";

const PreviewWindow = lazy(async () => ({
  default: (await import("./components/preview/PreviewWindow")).PreviewWindow,
}));

function applyTheme(theme: "system" | "light" | "dark" | undefined) {
  const root = document.documentElement;
  const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const isDark = theme === "dark" || (theme !== "light" && prefersDark);
  root.classList.toggle("dark", isDark);
}

function App() {
  const params = useMemo(() => new URLSearchParams(window.location.search), []);
  const windowType = params.get("window");
  const { settings, fetchSettings } = useSettingsStore();

  useEffect(() => {
    void fetchSettings();
    const unlisten = listen("settings-updated", () => {
      void fetchSettings();
    });
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [fetchSettings]);

  useEffect(() => {
    applyTheme(settings?.theme);
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => applyTheme(settings?.theme);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [settings?.theme]);

  if (windowType === "settings") {
    return <SettingsPanel />;
  }

  if (windowType === "capture-preview") {
    return <CapturePreviewWindow />;
  }

  if (windowType === "preview") {
    const requested = params.get("mode");
    const mode = requested === "html" || requested === "json" ? requested : "markdown";
    const recordId = Number(params.get("id") || "0");
    return (
      <Suspense fallback={null}>
        <PreviewWindow
          mode={mode}
          recordId={recordId}
          defaultHtmlPreviewJavascript={settings?.htmlPreviewJavascript === true}
        />
      </Suspense>
    );
  }

  return <PopupContainer />;
}

export default App;
