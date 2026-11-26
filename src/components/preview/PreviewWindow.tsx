import React, { useEffect, useMemo, useState } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";
import { Check, Code2, Copy, Eye, FileText } from "lucide-react";
import { api } from "../../lib/tauri";

interface PreviewWindowProps {
  mode: "html" | "markdown";
  recordId: number;
}

export const PreviewWindow: React.FC<PreviewWindowProps> = ({ mode, recordId }) => {
  const [rawText, setRawText] = useState<string>("");
  const [loading, setLoading] = useState(true);
  const [showSource, setShowSource] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    void api.getRecordById(recordId).then((rec) => {
      setRawText(rec?.contentText ?? "");
      setLoading(false);
    });
  }, [recordId]);

  const sanitizedHtml = useMemo(() => {
    if (!rawText) return "";
    if (mode === "markdown") {
      const rendered = marked.parse(rawText, { async: false }) as string;
      return DOMPurify.sanitize(rendered);
    }
    // For HTML preview, sanitize while allowing style tags for proper visual rendering
    return DOMPurify.sanitize(rawText, {
      WHOLE_DOCUMENT: true,
      ADD_TAGS: ["style"],
    });
  }, [mode, rawText]);

  const handleCopy = async () => {
    await navigator.clipboard.writeText(rawText);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="h-screen w-screen flex flex-col bg-white dark:bg-slate-950 text-slate-900 dark:text-slate-100">
      {/* Toolbar */}
      <div className="flex items-center justify-between px-4 py-2 border-b border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900">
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
          <button
            onClick={() => setShowSource((v) => !v)}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium bg-slate-200/70 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition-colors"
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
            onClick={() => void handleCopy()}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-medium bg-indigo-500 hover:bg-indigo-600 text-white transition-colors"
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

      {/* Content */}
      <div className="flex-1 min-h-0 overflow-auto">
        {loading ? (
          <div className="h-full flex items-center justify-center text-sm text-slate-400">
            Loading preview...
          </div>
        ) : showSource ? (
          <pre className="p-4 text-xs font-mono whitespace-pre-wrap break-words text-slate-800 dark:text-slate-200 select-text">
            {rawText}
          </pre>
        ) : mode === "html" ? (
          <iframe
            title="HTML Preview"
            sandbox=""
            srcDoc={sanitizedHtml}
            className="w-full h-full border-0 bg-white"
          />
        ) : (
          <div
            className="markdown-body p-6 max-w-3xl mx-auto select-text"
            dangerouslySetInnerHTML={{ __html: sanitizedHtml }}
          />
        )}
      </div>
    </div>
  );
};
