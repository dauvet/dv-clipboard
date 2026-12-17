import React, { useCallback, useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import { Check, Keyboard, ShieldAlert, ShieldCheck, Trash2 } from "lucide-react";
import { formatHotkey, isWindows } from "../../lib/platform";
import { api } from "../../lib/tauri";
import type { AppSettings, PasteMode } from "../../lib/types";
import { useSettingsStore } from "../../stores/settingsStore";

type ShortcutField = "hotkey" | "allAppsHotkey" | "captureCopyHotkey" | "capturePreviewHotkey";

export const SettingsPanel: React.FC = () => {
  const { settings, saving, fetchSettings, updateSettings } = useSettingsStore();
  const [draft, setDraft] = useState<AppSettings | null>(null);
  const [recordingKey, setRecordingKey] = useState<ShortcutField | null>(null);
  const recordingField = useRef<ShortcutField | null>(null);
  const [shortcutListenerReady, setShortcutListenerReady] = useState(false);
  const [hasAccessibility, setHasAccessibility] = useState<boolean | null>(null);
  const [hasScreenRecording, setHasScreenRecording] = useState<boolean | null>(null);
  const [savedNotice, setSavedNotice] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [ignoredInput, setIgnoredInput] = useState("");
  const [version, setVersion] = useState<string>();
  const [runAtLogin, setRunAtLogin] = useState<boolean | null>(null);
  const [changingRunAtLogin, setChangingRunAtLogin] = useState(false);
  const [runAtLoginError, setRunAtLoginError] = useState<string | null>(null);

  useEffect(() => {
    let disposed = false;
    void api.getRunAtLogin().then((enabled) => {
      if (!disposed) setRunAtLogin(enabled);
    }).catch((err) => {
      if (!disposed) setRunAtLoginError(String(err));
    });
    return () => { disposed = true; };
  }, []);

  const changeRunAtLogin = async (enabled: boolean) => {
    setChangingRunAtLogin(true);
    setRunAtLoginError(null);
    try {
      await api.setRunAtLogin(enabled);
      setRunAtLogin(enabled);
    } catch (err) {
      setRunAtLoginError(String(err));
    } finally {
      setChangingRunAtLogin(false);
    }
  };

  const changeRecordingField = useCallback((field: ShortcutField | null) => {
    recordingField.current = field;
    setRecordingKey(field);
  }, []);

  const recordShortcut = useCallback((shortcut: string) => {
    const field = recordingField.current;
    if (!field) return;
    setDraft((prev) => prev ? { ...prev, [field]: shortcut } : prev);
    changeRecordingField(null);
  }, [changeRecordingField]);

  useEffect(() => {
    let disposed = false;
    const cancelRecording = () => changeRecordingField(null);
    const listener = listen<ShortcutField>("settings-shortcut-pressed", ({ payload }) => {
      if (disposed) return;
      const shortcut = useSettingsStore.getState().settings?.[payload];
      if (shortcut) recordShortcut(shortcut);
    }, { target: { kind: "WebviewWindow", label: "settings" } });
    void listener.then(() => {
      if (!disposed) setShortcutListenerReady(true);
    }).catch((err) => {
      if (!disposed) setSaveError(String(err));
    });
    window.addEventListener("blur", cancelRecording);
    return () => {
      disposed = true;
      window.removeEventListener("blur", cancelRecording);
      void listener.then((unlisten) => unlisten()).catch(() => {});
    };
  }, [changeRecordingField, recordShortcut]);

  useEffect(() => {
    void fetchSettings();
    if (isWindows) return;
    let mounted = true;
    const refresh = () => {
      void api.checkAccessibilityPermission().then((allowed) => {
        if (mounted) setHasAccessibility(allowed);
      }).catch((err) => { if (mounted) setSaveError(String(err)); });
      void api.checkScreenRecordingPermission().then((allowed) => {
        if (mounted) setHasScreenRecording(allowed);
      }).catch(() => {});
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      mounted = false;
      window.removeEventListener("focus", refresh);
    };
  }, [fetchSettings]);

  useEffect(() => {
    void getVersion().then(setVersion).catch(() => {});
  }, []);

  useEffect(() => {
    if (settings && !draft) {
      setDraft(settings);
      setIgnoredInput(settings.ignoredApps.join(", "));
    }
  }, [settings, draft]);

  // Capture keydown at window level when recording a new global hotkey
  useEffect(() => {
    if (!recordingKey) return;

    const mapCodeToKey = (code: string, fallbackKey: string): string | null => {
      if (code.startsWith("Key") && code.length === 4) return code.slice(3);
      if (code.startsWith("Digit") && code.length === 6) return code.slice(5);
      if (code.startsWith("F") && /^F\d+$/.test(code)) return code;
      const specialMap: Record<string, string> = {
        Space: "Space",
        Minus: "-",
        Equal: "=",
        BracketLeft: "[",
        BracketRight: "]",
        Backslash: "\\",
        Semicolon: ";",
        Quote: "'",
        Comma: ",",
        Period: ".",
        Slash: "/",
        Backquote: "`",
        Tab: "Tab",
        Enter: "Enter",
      };
      if (specialMap[code]) return specialMap[code];
      if (fallbackKey.length === 1 && /[a-zA-Z0-9]/.test(fallbackKey)) {
        return fallbackKey.toUpperCase();
      }
      return null;
    };

    const onKeyDown = (e: KeyboardEvent) => {
      if (!recordingField.current) return;
      e.preventDefault();
      e.stopPropagation();

      if (e.key === "Escape") {
        changeRecordingField(null);
        return;
      }

      if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;

      const parts: string[] = [];
      if (e.metaKey) parts.push(isWindows ? "Super" : "CmdOrCtrl");
      if (e.ctrlKey) parts.push(isWindows ? "CmdOrCtrl" : "Control");
      if (e.altKey) parts.push("Alt");
      if (e.shiftKey) parts.push("Shift");

      if (parts.length === 0) return;

      const mappedKey = mapCodeToKey(e.code, e.key);
      if (!mappedKey) return;

      parts.push(mappedKey);
      recordShortcut(parts.join("+"));
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recordingKey, changeRecordingField, recordShortcut]);

  const handleSave = async () => {
    if (!draft) return;
    setSaveError(null);
    const ignoredApps = ignoredInput
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    try {
      await updateSettings({ ...draft, ignoredApps });
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 1800);
    } catch (err) {
      setSaveError(String(err));
    }
  };

  const handleClearHistory = async () => {
    await api.clearHistory(false);
  };

  if (!draft) {
    return (
      <div className="h-screen flex items-center justify-center bg-slate-50 dark:bg-slate-950 text-slate-400 text-sm">
        Loading settings...
      </div>
    );
  }

  return (
    <div className="min-h-screen w-full flex flex-col bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100">
      <div className="sticky top-0 z-10 px-6 py-4 border-b border-slate-200 dark:border-slate-800 bg-white/95 dark:bg-slate-900/95 backdrop-blur-md flex items-center justify-between">
        <div>
          <h1 className="text-base font-semibold">
            DV-Clipboard Settings {version && <span className="text-xs font-normal text-slate-500">v{version}</span>}
          </h1>
          <p className="text-xs text-slate-500 dark:text-slate-400">
            Configure history limits, shortcuts, and paste behavior
          </p>
        </div>

        <button
          onClick={() => void handleSave()}
          disabled={saving}
          className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg text-xs font-medium bg-indigo-500 hover:bg-indigo-600 text-white disabled:opacity-50 transition-colors"
        >
          {savedNotice ? (
            <>
              <Check className="w-3.5 h-3.5" /> Saved
            </>
          ) : saving ? (
            "Saving..."
          ) : (
            "Save Changes"
          )}
        </button>
      </div>

      <div className="flex-1 p-6 pb-10 space-y-6">
        {saveError && (
          <div className="p-3 rounded-xl border border-rose-500/30 bg-rose-500/10 text-rose-600 dark:text-rose-400 text-xs">
            {saveError}
          </div>
        )}
        {!isWindows && hasAccessibility !== null && (
          <div
            className={`flex items-center justify-between p-3.5 rounded-xl border text-xs ${
              hasAccessibility
                ? "bg-emerald-500/10 border-emerald-500/25 text-emerald-700 dark:text-emerald-300"
                : "bg-amber-500/10 border-amber-500/25 text-amber-700 dark:text-amber-300"
            }`}
          >
            <div className="flex items-center gap-2.5">
              {hasAccessibility ? (
                <ShieldCheck className="w-4 h-4 shrink-0" />
              ) : (
                <ShieldAlert className="w-4 h-4 shrink-0" />
              )}
              <div>
                <p className="font-medium">
                  {hasAccessibility
                    ? "macOS Accessibility Permission Granted"
                    : "macOS Accessibility Permission Required"}
                </p>
                <p className="opacity-80 mt-0.5">
                  {hasAccessibility
                    ? "Auto-paste (Cmd+V simulation) is active."
                    : "Enable DV-Clipboard for auto-paste. If it is missing, click + and select DV-Clipboard in Applications."}
                </p>
              </div>
            </div>
            <button
              onClick={() => void (hasAccessibility
                ? api.checkAccessibilityPermission().then(setHasAccessibility)
                : api.openAccessibilitySettings()).catch((err) => setSaveError(String(err)))}
              className="px-2.5 py-1 rounded-md bg-white/60 dark:bg-slate-800/60 hover:bg-white dark:hover:bg-slate-800 font-medium"
            >
              {hasAccessibility ? "Recheck" : "Open Accessibility Settings"}
            </button>
          </div>
        )}

        {!isWindows && hasScreenRecording !== null && (
          <div
            className={`flex items-center justify-between p-3.5 rounded-xl border text-xs ${
              hasScreenRecording
                ? "bg-emerald-500/10 border-emerald-500/25 text-emerald-700 dark:text-emerald-300"
                : "bg-amber-500/10 border-amber-500/25 text-amber-700 dark:text-amber-300"
            }`}
          >
            <div className="flex items-center gap-2.5">
              {hasScreenRecording ? (
                <ShieldCheck className="w-4 h-4 shrink-0" />
              ) : (
                <ShieldAlert className="w-4 h-4 shrink-0" />
              )}
              <div>
                <p className="font-medium">
                  {hasScreenRecording
                    ? "macOS Screen Recording Permission Granted"
                    : "macOS Screen Recording Permission (OCR Fallback)"}
                </p>
                <p className="opacity-80 mt-0.5">
                  {hasScreenRecording
                    ? "Vision OCR fallback is active for images, canvas, and non-accessibility text."
                    : "Enable Screen Recording so DV-Clipboard can OCR text from images when Accessibility has no text."}
                </p>
              </div>
            </div>
            <button
              onClick={() => void (hasScreenRecording
                ? api.checkScreenRecordingPermission().then(setHasScreenRecording)
                : api.requestScreenRecordingPermission().then((ok) => {
                    setHasScreenRecording(ok);
                    if (!ok) void api.openScreenRecordingSettings();
                  })).catch((err) => setSaveError(String(err)))}
              className="px-2.5 py-1 rounded-md bg-white/60 dark:bg-slate-800/60 hover:bg-white dark:hover:bg-slate-800 font-medium shrink-0"
            >
              {hasScreenRecording ? "Recheck" : "Enable Screen Recording"}
            </button>
          </div>
        )}

        <section className="bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-800 p-4">
          <label className="flex items-center justify-between gap-4">
            <span>
              <span className="block text-sm font-medium">Run at login</span>
              <span className="block text-xs text-slate-500">Start DV-Clipboard in the background when you sign in.</span>
            </span>
            <input
              type="checkbox"
              aria-label="Run at login"
              checked={runAtLogin === true}
              disabled={runAtLogin === null || changingRunAtLogin}
              onChange={(event) => void changeRunAtLogin(event.currentTarget.checked)}
              className="h-4 w-4 shrink-0 accent-indigo-600"
            />
          </label>
          {runAtLoginError && (
            <p role="alert" className="mt-2 text-xs text-rose-600 dark:text-rose-400">{runAtLoginError}</p>
          )}
        </section>

        {/* Shortcut & Behavior */}
        <section className="bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-800 p-4 space-y-4">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Shortcut & Behavior
          </h2>

          {([
            ["hotkey", "Focused app shortcut", "Open history for the app you are using"],
            ["allAppsHotkey", "All apps shortcut", "Open the full clipboard history"],
            ["captureCopyHotkey", "Capture text at cursor → Clipboard", "Read element text or OCR at cursor and copy to clipboard"],
            ["capturePreviewHotkey", "Capture text at cursor → Preview", "Read element text or OCR at cursor and open preview window"],
          ] as const).map(([field, label, description]) => (
            <div key={field} className="flex items-center justify-between gap-3">
              <div>
                <p className="text-sm font-medium">{label}</p>
                <p className="text-xs text-slate-500">{description}</p>
              </div>
              <button
                type="button"
                aria-label={`${label}: ${formatHotkey(draft[field])}`}
                aria-pressed={recordingKey === field}
                disabled={!shortcutListenerReady}
                onClick={() => changeRecordingField(recordingField.current === field ? null : field)}
                onBlur={() => changeRecordingField(null)}
                className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-lg border text-xs font-mono transition-colors ${
                  recordingKey === field
                    ? "border-indigo-500 bg-indigo-500/10 text-indigo-600 dark:text-indigo-400"
                    : "border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-800"
                }`}
              >
                <Keyboard className="w-3.5 h-3.5" />
                {recordingKey === field ? "Press shortcut (Esc to cancel)..." : formatHotkey(draft[field])}
              </button>
            </div>
          ))}

          <div className="flex items-center justify-between pt-2 border-t border-slate-100 dark:border-slate-800">
            <div>
              <p className="text-sm font-medium">On Item Selection</p>
              <p className="text-xs text-slate-500">
                Choose whether Enter pastes directly or only copies to clipboard
              </p>
            </div>
            <select
              value={draft.pasteMode}
              onChange={(e) =>
                setDraft({ ...draft, pasteMode: e.target.value as PasteMode })
              }
              className="px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs"
            >
              <option value="paste">Paste directly into app</option>
              <option value="copy">Copy to clipboard only</option>
            </select>
          </div>

          <label className="flex items-center justify-between gap-4 pt-2 border-t border-slate-100 dark:border-slate-800">
            <div>
              <span className="text-sm font-medium">Remember Scroll Position Per App</span>
              <p className="text-xs text-slate-500">
                Restore the last visible item for each app when reopening the popup (off = always scroll to top)
              </p>
            </div>
            <input
              type="checkbox"
              checked={draft.rememberScrollPosition ?? false}
              onChange={(e) => setDraft({ ...draft, rememberScrollPosition: e.target.checked })}
              className="w-4 h-4 shrink-0 accent-indigo-500"
            />
          </label>
        </section>

        {/* Storage & Retention Limits */}
        <section className="bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-800 p-4 space-y-4">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Storage & Retention
          </h2>

          <div className="flex items-center justify-between">
            <div>
              <p className="text-sm font-medium">Max Records</p>
              <p className="text-xs text-slate-500">
                Maximum unpinned records kept (0 = unlimited)
              </p>
            </div>
            <input
              type="number"
              min={0}
              max={10000}
              value={draft.maxRecords}
              onChange={(e) =>
                setDraft({ ...draft, maxRecords: Math.max(0, Number(e.target.value)) })
              }
              className="w-24 px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-right"
            />
          </div>

          <div className="flex items-center justify-between pt-2 border-t border-slate-100 dark:border-slate-800">
            <div>
              <p className="text-sm font-medium">Retention Period (Days)</p>
              <p className="text-xs text-slate-500">
                Auto-delete unpinned records older than N days (0 = unlimited)
              </p>
            </div>
            <input
              type="number"
              min={0}
              max={365}
              value={draft.maxAgeDays}
              onChange={(e) =>
                setDraft({ ...draft, maxAgeDays: Math.max(0, Number(e.target.value)) })
              }
              className="w-24 px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs text-right"
            />
          </div>
        </section>

        <section className="bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-800 p-4 space-y-4">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">HTML Preview</h2>
          <label className="flex items-center justify-between gap-4">
            <div>
              <span className="text-sm font-medium">Allow JavaScript</span>
              <p className="text-xs text-slate-500">Enable this for HTML you trust.</p>
            </div>
            <input
              type="checkbox"
              checked={draft.htmlPreviewJavascript ?? false}
              onChange={(e) => setDraft({ ...draft, htmlPreviewJavascript: e.target.checked })}
              className="w-4 h-4 shrink-0 accent-indigo-500"
            />
          </label>
        </section>

        {/* Appearance & Privacy */}
        <section className="bg-white dark:bg-slate-900 rounded-xl border border-slate-200 dark:border-slate-800 p-4 space-y-4">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Appearance & Privacy
          </h2>

          <div className="flex items-center justify-between">
            <span className="text-sm font-medium">Show Source App</span>
            <input
              type="checkbox"
              checked={draft.showSourceApp}
              onChange={(e) => setDraft({ ...draft, showSourceApp: e.target.checked })}
              className="w-4 h-4 accent-indigo-500"
            />
          </div>

          <div className="flex items-center justify-between pt-2 border-t border-slate-100 dark:border-slate-800">
            <span className="text-sm font-medium">Show Relative Timestamp</span>
            <input
              type="checkbox"
              checked={draft.showTimestamp}
              onChange={(e) => setDraft({ ...draft, showTimestamp: e.target.checked })}
              className="w-4 h-4 accent-indigo-500"
            />
          </div>

          <div className="pt-2 border-t border-slate-100 dark:border-slate-800">
            <p className="text-sm font-medium mb-1">{isWindows ? "Ignored Apps (Executable Names)" : "Ignored Apps (Bundle IDs)"}</p>
            <p className="text-xs text-slate-500 mb-2">
              {isWindows ? "Comma-separated executable names (e.g. KeePass.exe, Bitwarden.exe)" : "Comma-separated bundle IDs (e.g. com.1password.1password, com.bitwarden.desktop)"}
            </p>
            <input
              type="text"
              value={ignoredInput}
              onChange={(e) => setIgnoredInput(e.target.value)}
              placeholder={isWindows ? "KeePass.exe" : "com.1password.1password"}
              className="w-full px-3 py-1.5 rounded-lg border border-slate-300 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-xs font-mono"
            />
          </div>

          <div className="flex items-center justify-between pt-2 border-t border-slate-100 dark:border-slate-800">
            <div>
              <p className="text-sm font-medium text-rose-600 dark:text-rose-400">
                Clear Unpinned History
              </p>
              <p className="text-xs text-slate-500">
                Permanently remove all unpinned clipboard items
              </p>
            </div>
            <button
              onClick={() => void handleClearHistory()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-rose-500/10 hover:bg-rose-500/20 text-rose-600 dark:text-rose-400 text-xs font-medium transition-colors"
            >
              <Trash2 className="w-3.5 h-3.5" /> Clear History
            </button>
          </div>
        </section>
      </div>
    </div>
  );
};
