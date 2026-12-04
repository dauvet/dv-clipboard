import { useEffect, useMemo } from "react";
import { listen } from "@tauri-apps/api/event";
import { PopupContainer } from "./components/popup/PopupContainer";
import { CapturePreviewWindow } from "./components/preview/CapturePreviewWindow";
import { PreviewWindow } from "./components/preview/PreviewWindow";
import { SettingsPanel } from "./components/settings/SettingsPanel";
import { useSettingsStore } from "./stores/settingsStore";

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
    const mode = params.get("mode") === "html" ? "html" : "markdown";
    const recordId = Number(params.get("id") || "0");
    return (
      <PreviewWindow
        mode={mode}
        recordId={recordId}
        defaultHtmlPreviewJavascript={settings?.htmlPreviewJavascript === true}
      />
    );
  }

  return <PopupContainer />;
}

export default App;
