import React, { useEffect, useMemo, useState } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";
import { Check, Code2, Copy, Eye, FileText } from "lucide-react";
import { api } from "../../lib/tauri";

interface PreviewWindowProps {
  mode: "html" | "markdown";
  recordId: number;
  defaultHtmlPreviewJavascript: boolean;
}

const SCRIPTED_PREVIEW_POLICY = [
  "default-src 'none'",
  "script-src 'unsafe-inline' https:",
  "style-src 'unsafe-inline' https:",
  "img-src https: data: blob:",
  "font-src https: data:",
  "media-src https: data: blob:",
  "connect-src https:",
  "base-uri 'none'",
  "form-action 'none'",
].join("; ");

export const PreviewWindow: React.FC<PreviewWindowProps> = ({ mode, recordId, defaultHtmlPreviewJavascript }) => {
  const [rawText, setRawText] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [showSource, setShowSource] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string>();
  const [javascriptOverride, setJavascriptOverride] = useState<boolean | null>(null);
  const htmlPreviewJavascript = javascriptOverride ?? defaultHtmlPreviewJavascript;

  useEffect(() => {
    let active = true;
    setLoading(true);
    setRawText(null);
    setError(undefined);
    void api.getRecordById(recordId)
      .then((rec) => {
        if (!active) return;
        if (rec?.contentText == null) setError("This clipboard item is no longer available.");
        else setRawText(rec.contentText);
      })
      .catch(() => { if (active) setError("Could not load this clipboard item."); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [recordId]);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(timer);
  }, [copied]);

  const previewHtml = useMemo(() => {
    if (!rawText) return "";
    if (mode === "markdown") {
      const rendered = marked.parse(rawText, { async: false }) as string;
      return DOMPurify.sanitize(rendered);
    }
    if (htmlPreviewJavascript) {
      // Apply the policy before parsing the clipboard HTML in the isolated iframe.
      return `<!doctype html><meta http-equiv="Content-Security-Policy" content="${SCRIPTED_PREVIEW_POLICY}"><meta name="referrer" content="no-referrer">${rawText}`;
    }
    // For HTML preview, sanitize while allowing style tags for proper visual rendering
    return DOMPurify.sanitize(rawText, {
      WHOLE_DOCUMENT: true,
      ADD_TAGS: ["style"],
    });
  }, [mode, rawText, htmlPreviewJavascript]);

  const handleCopy = async () => {
    if (rawText === null) return;
    setError(undefined);
    try {
      await api.copyText(rawText);
      setCopied(true);
    } catch (err) {
      setError(`Could not copy to the clipboard. ${String(err)}`);
    }
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-2 border-b border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900">
        <div className="flex items-center gap-2 text-xs font-medium text-slate-600 dark:text-slate-300">
          {mode === "html" ? (
            <Code2 className="w-4 h-4 text-indigo-500" />
          ) : (
            <FileText className="w-4 h-4 text-indigo-500" />
          )}
          <span>{mode === "html" ? "HTML Preview" : "Markdown Preview"}</span>
          <span className="text-slate-400">· #{recordId}</span>
        </div>

        <div className="flex items-center gap-2">
          {mode === "html" && (
            <button
              type="button"
              aria-label="JavaScript for this preview"
              aria-pressed={htmlPreviewJavascript}
              title="Run JavaScript in this preview only. Enable for HTML you trust."
              disabled={rawText === null}
              onClick={() => setJavascriptOverride(!htmlPreviewJavascript)}
              className={`rounded-md px-2.5 py-1 text-xs font-medium transition-colors disabled:opacity-50 ${
                htmlPreviewJavascript
                  ? "bg-indigo-100 text-indigo-800 hover:bg-indigo-200 dark:bg-indigo-900/70 dark:text-indigo-200 dark:hover:bg-indigo-900"
                  : "bg-slate-200/70 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700"
              }`}
            >
              JS {htmlPreviewJavascript ? "On" : "Off"}
            </button>
          )}
          <button
            disabled={rawText === null}
            onClick={() => setShowSource((v) => !v)}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium bg-slate-200/70 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition-colors disabled:opacity-50"
          >
            {showSource ? (
              <>
                <Eye className="w-3.5 h-3.5" /> Rendered
              </>
            ) : (
              <>
                <Code2 className="w-3.5 h-3.5" /> Source
              </>
            )}
          </button>

          <button
            disabled={rawText === null}
            onClick={() => void handleCopy()}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium bg-indigo-500 hover:bg-indigo-600 text-white transition-colors disabled:opacity-50"
          >
            {copied ? (
              <>
                <Check className="w-3.5 h-3.5" /> Copied
              </>
            ) : (
              <>
                <Copy className="w-3.5 h-3.5" /> Copy Text
              </>
            )}
          </button>
        </div>
      </div>

      {error && <p role="alert" className="px-4 py-2 text-sm bg-amber-500/15 text-amber-800 dark:text-amber-200">{error}</p>}

      {/* Content */}
      <div className="flex-1 min-h-0 overflow-auto">
        {loading ? (
          <div className="h-full flex items-center justify-center text-sm text-slate-400">
            Loading preview...
          </div>
        ) : rawText === null ? null : showSource ? (
          <pre className="p-4 text-xs font-mono whitespace-pre-wrap break-words text-slate-800 dark:text-slate-200 select-text">
            {rawText}
          </pre>
        ) : mode === "html" ? (
          <iframe
            key={htmlPreviewJavascript ? "scripted" : "static"}
            title="HTML Preview"
            sandbox={htmlPreviewJavascript ? "allow-scripts" : ""}
            srcDoc={previewHtml}
            className="w-full h-full border-0 bg-white"
          />
        ) : (
          <div
            className="markdown-body p-6 max-w-3xl mx-auto select-text"
            dangerouslySetInnerHTML={{ __html: previewHtml }}
          />
        )}
      </div>
    </div>
  );
};
