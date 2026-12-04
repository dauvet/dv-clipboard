import React, { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Check, Copy, Eye, ScanText, ShieldAlert, X } from "lucide-react";
import { api } from "../../lib/tauri";
import type { ScreenCaptureResult } from "../../lib/types";
import { formatAppName } from "../../lib/utils";

export const CapturePreviewWindow: React.FC = () => {
  const [data, setData] = useState<ScreenCaptureResult | null>(null);
  const [text, setText] = useState("");
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    void api.getCapturePreviewData().then((res) => {
      if (res) {
        setData(res);
        setText(res.text ?? "");
      }
    });

    const unlisten = listen<ScreenCaptureResult>("capture-preview-updated", ({ payload }) => {
      setData(payload);
      setText(payload.text ?? "");
      setCopied(false);
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void getCurrentWebviewWindow().close();
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
      void unlisten.then((fn) => fn());
    };
  }, []);

  const handleCopy = async () => {
    if (!text) return;
    await api.copyText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  const appName = formatAppName(data?.appId ?? null);

  return (
    <div className="h-screen w-screen flex flex-col bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100">
      <div className="flex items-center justify-between px-4 py-2.5 border-b border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900">
        <div className="flex items-center gap-2 text-xs font-medium">
          {data?.source === "ocr" ? (
            <ScanText className="w-4 h-4 text-amber-500" />
          ) : (
            <Eye className="w-4 h-4 text-indigo-500" />
          )}
          <span>Screen Text Capture</span>
          {data?.source && (
            <span className="px-1.5 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 text-[10px] uppercase tracking-wide text-slate-600 dark:text-slate-300">
              {data.source === "ocr" ? "Vision OCR" : data.source}
            </span>
          )}
          {appName && <span className="text-slate-400">· {appName}</span>}
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={() => void handleCopy()}
            disabled={!text}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium bg-indigo-500 hover:bg-indigo-600 text-white disabled:opacity-40 transition-colors"
          >
            {copied ? (
              <>
                <Check className="w-3.5 h-3.5" /> Copied
              </>
            ) : (
              <>
                <Copy className="w-3.5 h-3.5" /> Copy
              </>
            )}
          </button>
          <button
            onClick={() => void getCurrentWebviewWindow().close()}
            title="Close (Esc)"
            className="p-1 rounded-md text-slate-400 hover:text-slate-700 dark:hover:text-slate-200"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </div>

      {(data?.needsAccessibility || data?.needsScreenRecording) && (
        <div className="px-4 py-2.5 bg-amber-500/10 border-b border-amber-500/20 text-xs text-amber-700 dark:text-amber-300 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <ShieldAlert className="w-4 h-4 shrink-0" />
            <span>
              {data.needsAccessibility && data.needsScreenRecording
                ? "Grant Accessibility & Screen Recording permissions to read all UI text and OCR images."
                : data.needsAccessibility
                ? "Grant Accessibility permission to read UI elements directly."
                : "Grant Screen Recording permission for Vision OCR fallback on images/canvas."}
            </span>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            {data.needsAccessibility && (
              <button
                onClick={() => void api.openAccessibilitySettings()}
                className="px-2 py-1 rounded bg-amber-500/20 hover:bg-amber-500/30 font-medium"
              >
                Accessibility
              </button>
            )}
            {data.needsScreenRecording && (
              <button
                onClick={() => void api.openScreenRecordingSettings()}
                className="px-2 py-1 rounded bg-amber-500/20 hover:bg-amber-500/30 font-medium"
              >
                Screen Recording
              </button>
            )}
          </div>
        </div>
      )}

      <div className="flex-1 min-h-0 p-4 flex flex-col">
        {text ? (
          <textarea
            value={text}
            onChange={(e) => setText(e.target.value)}
            className="flex-1 w-full resize-none rounded-lg border border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/60 p-3 text-sm font-mono leading-relaxed outline-none focus:ring-2 focus:ring-indigo-500/40 select-text"
          />
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center text-slate-400 text-sm text-center">
            <ScanText className="w-8 h-8 mb-2 opacity-40" />
            <p>No readable text found at cursor position.</p>
          </div>
        )}
      </div>
    </div>
  );
};
