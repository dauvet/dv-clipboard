import { useEffect, useMemo, useRef, useState } from "react";
import { EditorView } from "@codemirror/view";
import { foldAll, unfoldAll } from "@codemirror/language";
import { openSearchPanel } from "@codemirror/search";
import { setDiagnostics } from "@codemirror/lint";
import { Braces, Check, Copy, FoldVertical, Search, UnfoldVertical, WrapText } from "lucide-react";
import { api } from "../../lib/tauri";
import { formatBytes } from "../../lib/utils";
import { formatJson } from "../../lib/json";
import { firstJsonProblem } from "../../lib/jsonValidation";
import { createJsonEditor, wrapping } from "./jsonEditor";
import "./json.css";

const modes = ["Formatted", "Compact", "Original", "Edit"] as const;
type Mode = typeof modes[number];

export default function JsonPreview({ source }: { source: string }) {
  const original = useMemo(() => source.replace(/\r\n?/g, "\n"), [source]);
  const originalProblem = useMemo(() => firstJsonProblem(original), [original]);
  const [draft, setDraft] = useState(original);
  const latestDraft = useRef(original);
  const draftProblem = useMemo(() => draft === original ? originalProblem : firstJsonProblem(draft),
    [draft, original, originalProblem]);
  const [mode, setMode] = useState<Mode>(originalProblem ? "Edit" : "Formatted");
  const problem = mode === "Original" ? originalProblem : draftProblem;
  const editing = mode === "Edit";
  const [indent, setIndent] = useState(2);
  const [wrap, setWrap] = useState(true);
  const [status, setStatus] = useState("");
  const host = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const display = useMemo(() => editing ? null : mode === "Original" ? source :
    formatJson(draft, mode === "Compact" ? 0 : indent), [source, mode, indent, draft, editing]);
  const text = display ?? draft;
  const location = useMemo(() => {
    if (!problem) return "";
    const before = (mode === "Original" ? original : draft).slice(0, problem.from);
    return `Line ${before.split("\n").length}, column ${before.length - before.lastIndexOf("\n")}`;
  }, [problem, mode, original, draft]);
  const size = useMemo(() => formatBytes(new Blob([text]).size), [text]);
  const lines = useMemo(() => text.split(/\r\n?|\n/).length, [text]);

  useEffect(() => {
    function find(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f" && !event.defaultPrevented && editor.current) {
        event.preventDefault();
        openSearchPanel(editor.current);
      }
    }
    window.addEventListener("keydown", find);
    return () => window.removeEventListener("keydown", find);
  }, []);

  useEffect(() => {
    // Keep the same view, cursor and undo history while typing.
    const view = createJsonEditor(host.current!, display ?? latestDraft.current, editing ? value => {
      latestDraft.current = value;
      setDraft(value);
    } : undefined);
    editor.current = view;
    setStatus("");
    return () => { view.destroy(); editor.current = null; };
  }, [display, editing]);

  useEffect(() => {
    const view = editor.current;
    if (!view) return;
    view.dispatch(setDiagnostics(view.state, problem ? [{ ...problem, severity: "error" }] : []));
  }, [problem, display]);

  function goToProblem() {
    const view = editor.current;
    if (!view || !problem) return;
    unfoldAll(view);
    view.dispatch({
      selection: { anchor: problem.from },
      effects: EditorView.scrollIntoView(problem.from, { y: "center" }),
    });
    view.focus();
  }

  useEffect(() => {
    editor.current?.dispatch({ effects: wrapping.reconfigure(wrap ? EditorView.lineWrapping : []) });
  }, [display, wrap]);

  useEffect(() => {
    if (!status) return;
    const timeout = setTimeout(() => setStatus(""), 2000);
    return () => clearTimeout(timeout);
  }, [status]);

  async function copy() {
    try {
      await api.copyText(text);
      setStatus("Copied");
    } catch {
      setStatus("Copy failed");
    }
  }

  return (
    <section className="json-preview flex h-screen flex-col bg-white text-slate-700 dark:bg-slate-950 dark:text-slate-200 text-xs">
      <header className="flex flex-wrap items-center gap-3 px-4 py-3 border-b border-slate-200 dark:border-slate-800">
        <div className="flex items-center gap-2 mr-auto">
          <Braces className="size-8 rounded-lg bg-indigo-500/10 p-1.5 text-indigo-600 dark:text-indigo-300" />
          <h1 className="text-sm font-semibold">JSON Preview</h1>
        </div>
        <div className="flex rounded-lg bg-slate-100 p-1 dark:bg-slate-800 max-sm:order-last max-sm:w-full max-sm:*:flex-1">
          {modes.map(name => (
            <button key={name} aria-pressed={mode === name}
              disabled={!!draftProblem && (name === "Formatted" || name === "Compact")}
              className="rounded-md px-3 py-1.5 font-medium hover:text-indigo-500 aria-pressed:bg-white aria-pressed:text-indigo-700 aria-pressed:shadow-sm dark:aria-pressed:bg-slate-700 dark:aria-pressed:text-indigo-200"
              onClick={() => setMode(name)}>{name}</button>
          ))}
        </div>
        <button onClick={copy} aria-label="Copy JSON" title={"Copy " + mode.toLowerCase() + " JSON, including collapsed values"}
          className="flex items-center justify-center gap-2 rounded-lg px-3 py-2 font-medium bg-indigo-600 hover:bg-indigo-500 text-white min-w-28">
          {status === "Copied" ? <Check size={15} /> : <Copy size={15} />}
          <span role="status">{status || "Copy JSON"}</span>
        </button>
      </header>
      <div className="json-tools flex flex-wrap items-center gap-1 px-3 py-1.5 bg-slate-50 dark:bg-slate-900 border-b border-slate-200 dark:border-slate-800">
        <button disabled={lines < 2} onClick={() => editor.current && foldAll(editor.current)}>
          <FoldVertical /> Collapse all
        </button>
        <button disabled={lines < 2} onClick={() => editor.current && unfoldAll(editor.current)}>
          <UnfoldVertical /> Expand all
        </button>
        {mode === "Formatted" && (
          <select aria-label="Indentation" value={indent} onChange={e => setIndent(Number(e.target.value))}
            className="rounded border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 py-1 px-1.5">
            <option value={2}>2 spaces</option>
            <option value={4}>4 spaces</option>
          </select>
        )}
        <button className="ml-auto" aria-pressed={wrap} onClick={() => setWrap(!wrap)}><WrapText /> Wrap</button>
        <button title="Find (Ctrl / Cmd + F)" onClick={() => editor.current && openSearchPanel(editor.current)}>
          <Search /> Find
        </button>
      </div>
      {problem && (
        <div className="flex items-center justify-between gap-3 px-4 py-2 bg-rose-50 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200">
          <div role="alert" className="select-text">
            <strong>{location}</strong> · {problem.message}
          </div>
          <button className="shrink-0 rounded border border-current px-2 py-1 font-medium" onClick={goToProblem}>
            Go to error
          </button>
        </div>
      )}
      <div ref={host} className="min-h-0 flex-1 select-text" />
      <footer className="flex items-center gap-4 border-t border-slate-200 dark:border-slate-800 px-4 py-2 text-slate-500 dark:text-slate-400 tabular-nums">
        {!problem ? <span className="flex items-center gap-1.5 text-emerald-700 dark:text-emerald-400"><Check size={14} /> Valid JSON</span>
          : <span className="text-rose-600 dark:text-rose-300">Invalid JSON</span>}
        <span className="ml-auto">{lines.toLocaleString()} {lines === 1 ? "line" : "lines"}</span>
        <span>{size}</span>
        <span>{editing ? "Draft · Copy to keep" : "Read only"}</span>
      </footer>
    </section>
  );
}
