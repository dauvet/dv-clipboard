import { useEffect, useRef, useState } from "react";
import { Check, ChevronDown, X } from "lucide-react";
import { api } from "../../lib/tauri";
import { formatAppName } from "../../lib/utils";

interface Props {
  value: string | null;
  onChoose: (app: string | null) => void;
  open: boolean;
  setOpen: (open: boolean) => void;
  triggerRef: React.RefObject<HTMLButtonElement | null>;
}

export function SourceAppFilter({ value, onChoose, open, setOpen, triggerRef }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const [apps, setApps] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const [status, setStatus] = useState("");

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setApps([]);
    setQuery("");
    setActive(0);
    setStatus("Loading apps…");
    api.getSourceApps().then((items) => {
      if (!cancelled) {
        setApps(items);
        setStatus("");
      }
    }).catch(() => {
      if (!cancelled) setStatus("Couldn’t load apps. Reopen to retry.");
    });
    const dismiss = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", dismiss);
    return () => {
      cancelled = true;
      document.removeEventListener("pointerdown", dismiss);
    };
  }, [open, setOpen]);

  const label = (id: string) => formatAppName(id) || id;
  const term = query.trim().toLowerCase();
  const matches = (id: string) => (label(id) + " " + id).toLowerCase().includes(term);
  const recent = apps.slice(0, 3).filter(matches);
  const more = apps.slice(3).filter(matches).sort((a, b) => label(a).localeCompare(label(b)));
  const options = [...(term ? [] : [null]), ...recent, ...more];
  useEffect(() => {
    if (open) document.getElementById("source-option-" + active)?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  return (
    <div ref={root} className="relative flex min-w-0 items-center" onBlur={(e) => {
      if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false);
    }}>
      <button ref={triggerRef} aria-label={'Filter by source app: ' + (formatAppName(value) || 'All apps')}
        aria-expanded={open} aria-haspopup="listbox" onClick={() => setOpen(!open)}
        className={'inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium hover:bg-indigo-500/10 ' + (value ? 'text-indigo-600 dark:text-indigo-300' : '')}>
        <span className="max-w-24 truncate">{formatAppName(value) || "All apps"}</span><ChevronDown size={12} />
      </button>
      {value && <button aria-label="Clear app filter" onClick={() => onChoose(null)} className="rounded p-1 hover:bg-indigo-500/10"><X size={12} /></button>}
      {open && <div className="absolute top-full right-0 z-20 mt-1 w-52 rounded-lg border border-slate-300 bg-white p-1 shadow-lg dark:border-slate-700 dark:bg-slate-900"
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Escape") {
            e.preventDefault();
            setOpen(false);
            triggerRef.current?.focus();
          } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setActive(Math.max(0, Math.min(options.length - 1, active + (e.key === "ArrowDown" ? 1 : -1))));
          } else if (e.key === "Enter") {
            e.preventDefault();
            if (active < options.length) onChoose(options[active]);
          }
        }}>
        <input autoFocus role="combobox" aria-label="Find an app" aria-controls="source-options" aria-expanded
          aria-autocomplete="list" aria-activedescendant={options.length ? "source-option-" + active : undefined}
          value={query} onChange={(e) => { setQuery(e.target.value); setActive(0); }}
          placeholder="Find an app…" className="w-full rounded border border-slate-300 bg-transparent px-2 py-1 text-xs dark:border-slate-600" />
        <div role="listbox" aria-label="Source apps" id="source-options" className="mt-1 max-h-[min(14rem,50vh)] overflow-auto">
          {options.map((app, i) => <div key={app ?? "all-apps-option"}>
            {app && !term && (app === recent[0] || app === more[0]) &&
              <div className="px-2 pt-1 text-[10px] text-slate-500">{app === recent[0] ? "Recent apps" : "Other apps"}</div>}
            <div role="option" aria-selected={value === app} id={"source-option-" + i} title={app ?? undefined}
              onMouseDown={(e) => e.preventDefault()} onClick={() => onChoose(app)}
              className={'flex cursor-pointer items-center justify-between gap-1 rounded px-2 py-1 text-xs hover:bg-indigo-500/15 ' + (active === i ? 'bg-indigo-500/15' : '')}>
              <span className="truncate">{app ? label(app) : "All apps"}</span>{value === app && <Check size={12} />}
            </div>
          </div>)}
        </div>
        {(status || !options.length) && <div role="status" className="p-2 text-xs text-slate-500">{status || "No matching apps"}</div>}
      </div>}
    </div>
  );
}
