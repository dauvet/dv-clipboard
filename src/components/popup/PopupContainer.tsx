import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AlertTriangle,
  Clipboard,
  Search,
  Settings,
  X,
} from "lucide-react";
import { defaultAllAppsHotkey, defaultHotkey, formatHotkey, isWindows, primaryModifier } from "../../lib/platform";
import { api } from "../../lib/tauri";
import type { ActionInfo, ContentType } from "../../lib/types";
import { useClipboardStore } from "../../stores/clipboardStore";
import { useSettingsStore } from "../../stores/settingsStore";
import { ClipboardItem } from "./ClipboardItem";

import { formatAppName } from "../../lib/utils";
import { SourceAppFilter } from "./SourceAppFilter";

const FILTER_TABS: { label: string; value: ContentType | "all" }[] = [
  { label: "All", value: "all" },
  { label: "Text", value: "text" },
  { label: "Images", value: "image" },
  { label: "Files", value: "file" },
];
const NO_ACTIONS: ActionInfo[] = [];
const SCROLL_ANCHORS_STORAGE_KEY = "dv_clipboard_scroll_anchors";
const MAX_SAVED_SCROLL_APPS = 50;

function loadScrollAnchors(): Map<string, number> {
  try {
    const raw = window.localStorage.getItem(SCROLL_ANCHORS_STORAGE_KEY);
    if (!raw) return new Map();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Map();
    const entries: [string, number][] = [];
    for (const item of parsed) {
      if (
        Array.isArray(item) &&
        typeof item[0] === "string" &&
        typeof item[1] === "number" &&
        Number.isFinite(item[1])
      ) {
        entries.push([item[0], item[1]]);
      }
    }
    return new Map(entries);
  } catch {
    return new Map();
  }
}

function saveScrollAnchors(anchors: Map<string, number>) {
  try {
    const entries = Array.from(anchors.entries()).slice(-MAX_SAVED_SCROLL_APPS);
    window.localStorage.setItem(SCROLL_ANCHORS_STORAGE_KEY, JSON.stringify(entries));
  } catch {
    // Ignore storage quota or serialization errors
  }
}

export const PopupContainer: React.FC = () => {
  const {
    records: storedRecords,
    hasMore,
    loading: loadingRecords,
    searchQuery,
    filterType,
    sourceApp,
    relatedApp,
    setSourceApp,
    selectedIndex,
    actionsByType,
    error,
    setSearchQuery,
    setFilterType,
    setSelectedIndex,
    fetchRecords,
    fetchActions,
    fetchMore,
    togglePin,
    toggleSecure,
    deleteRecord,
    selectRecord,
    executeAction,
    clearError,
  } = useClipboardStore();

  const { settings, fetchSettings } = useSettingsStore();
  const searchInputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  const [targetApp, setTargetApp] = useState<string | null>(null);
  const [filterByApp, setFilterByApp] = useState(true);
  const [resolvingTarget, setResolvingTarget] = useState(false);
  const records = resolvingTarget ? [] : storedRecords;
  const loading = resolvingTarget || loadingRecords;
  const [appsOpen, setAppsOpen] = useState(false);
  const quickFilterRef = useRef<HTMLButtonElement>(null);
  const appTriggerRef = useRef<HTMLButtonElement>(null);
  const rememberScrollPosition = settings?.rememberScrollPosition ?? false;
  const activeAppKey = relatedApp ?? sourceApp ?? "__all__";

  const scrollAnchorsRef = useRef<Map<string, number>>(loadScrollAnchors());
  const pendingScrollRestoreRef = useRef(true);
  const isRestoringScrollRef = useRef(false);
  const activeAppKeyRef = useRef(activeAppKey);
  activeAppKeyRef.current = activeAppKey;
  const rememberScrollRef = useRef(rememberScrollPosition);
  rememberScrollRef.current = rememberScrollPosition;
  const searchQueryRef = useRef(searchQuery);
  searchQueryRef.current = searchQuery;

  const captureCurrentScrollAnchor = useCallback((appKey: string) => {
    if (!rememberScrollRef.current || searchQueryRef.current) return;
    const container = listRef.current;
    if (!container) return;

    if (container.scrollTop <= 2) {
      if (scrollAnchorsRef.current.delete(appKey)) {
        saveScrollAnchors(scrollAnchorsRef.current);
      }
      return;
    }

    const containerTop = container.getBoundingClientRect().top;
    const items = container.querySelectorAll<HTMLElement>("[data-record-id]");
    for (const el of items) {
      const rect = el.getBoundingClientRect();
      if (rect.bottom > containerTop + 4) {
        const recordId = Number(el.dataset.recordId);
        if (Number.isFinite(recordId)) {
          scrollAnchorsRef.current.delete(appKey);
          scrollAnchorsRef.current.set(appKey, recordId);
          saveScrollAnchors(scrollAnchorsRef.current);
        }
        return;
      }
    }
  }, []);

  const handleListScroll = useCallback(() => {
    if (isRestoringScrollRef.current || pendingScrollRestoreRef.current || resolvingTarget || loading) {
      return;
    }
    captureCurrentScrollAnchor(activeAppKeyRef.current);
  }, [captureCurrentScrollAnchor, loading, resolvingTarget]);

  const chooseApp = useCallback((app: string | null, related = false) => {
    captureCurrentScrollAnchor(activeAppKeyRef.current);
    pendingScrollRestoreRef.current = true;
    setAppsOpen(false);
    setSourceApp(app, related);
    searchInputRef.current?.focus();
  }, [captureCurrentScrollAnchor, setSourceApp]);

  // Initial load + event subscriptions
  useEffect(() => {
    void fetchSettings();
    void fetchRecords();
    void fetchActions();

    let disposed = false;
    let refreshing = false;
    let dirty = false;
    const unlistenClipboard = listen("clipboard-updated", async () => {
      dirty = true;
      if (refreshing || disposed) return;
      refreshing = true;
      try {
        while (dirty && !disposed) {
          dirty = false;
          await fetchRecords();
        }
      } finally {
        refreshing = false;
      }
    });

    const unlistenSettings = listen("settings-updated", () => {
      void fetchSettings();
    });

    let targetRequest = 0;
    const applyDefaultAppFilter = async () => {
      const request = ++targetRequest;
      setTargetApp(null);
      setResolvingTarget(true);
      const context = await api.getPopupContext().catch(() => null);
      if (request !== targetRequest) return;
      const scoped = context?.filterByApp ?? true;
      setFilterByApp(scoped);
      setTargetApp(context?.targetApp ?? null);
      setSourceApp(scoped ? context?.targetApp ?? null : null, true);
      setResolvingTarget(false);
    };
    const appWindow = getCurrentWebviewWindow();
    const unlistenFocus = appWindow.onFocusChanged(({ payload: focused }) => {
      if (focused) {
        pendingScrollRestoreRef.current = true;
        setTimeout(() => {
          searchInputRef.current?.focus();
          searchInputRef.current?.select();
        }, 20);
        void applyDefaultAppFilter();
      } else {
        captureCurrentScrollAnchor(activeAppKeyRef.current);
        targetRequest++;
        setTargetApp(null);
        setAppsOpen(false);
        void api.hidePopup();
      }
    });

    return () => {
      disposed = true;
      targetRequest++;
      void unlistenClipboard.then((fn) => fn());
      void unlistenSettings.then((fn) => fn());
      void unlistenFocus.then((fn) => fn());
    };
  }, [captureCurrentScrollAnchor, fetchActions, fetchRecords, fetchSettings, setSourceApp]);

  useLayoutEffect(() => {
    if (!pendingScrollRestoreRef.current || resolvingTarget || loading) return;
    pendingScrollRestoreRef.current = false;

    const container = listRef.current;
    if (!container) return;

    isRestoringScrollRef.current = true;
    const finishRestore = () => {
      requestAnimationFrame(() => {
        isRestoringScrollRef.current = false;
      });
    };

    if (!rememberScrollPosition || records.length === 0) {
      container.scrollTop = 0;
      setSelectedIndex(0);
      finishRestore();
      return;
    }

    const savedId = scrollAnchorsRef.current.get(activeAppKey);
    if (savedId === undefined) {
      container.scrollTop = 0;
      setSelectedIndex(0);
      finishRestore();
      return;
    }

    const targetIndex = records.findIndex((record) => record.id === savedId);
    if (targetIndex < 0) {
      container.scrollTop = 0;
      setSelectedIndex(0);
      finishRestore();
      return;
    }

    const targetEl = container.querySelector<HTMLElement>(`[data-record-id="${savedId}"]`);
    if (targetEl) {
      const containerTop = container.getBoundingClientRect().top;
      const itemTop = targetEl.getBoundingClientRect().top;
      container.scrollTop = Math.max(0, container.scrollTop + (itemTop - containerTop));
    } else {
      container.scrollTop = 0;
    }
    setSelectedIndex(targetIndex);
    finishRestore();
  }, [activeAppKey, loading, records, rememberScrollPosition, resolvingTarget, setSelectedIndex]);

  // Keyboard navigation
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;

    if (e.key === "Escape") {
      e.preventDefault();
      if (searchQuery) {
        setSearchQuery("");
      } else {
        void api.hidePopup();
      }
      return;
    }

    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (records.length === 0) return;
      if (e.key === "ArrowDown" && selectedIndex === records.length - 1 && hasMore) {
        void fetchMore();
        return;
      }

      const next = e.key === "ArrowDown"
        ? Math.min(records.length - 1, selectedIndex + 1)
        : Math.max(0, selectedIndex - 1);
      setSelectedIndex(next);
      listRef.current?.children.item(next)?.scrollIntoView({
        block: "nearest",
        inline: "nearest",
      });
      return;
    }

    const current = records[selectedIndex];
    if (!current) return;

    if (e.key === "Enter") {
      if (e.target instanceof HTMLButtonElement || e.repeat) return;
      e.preventDefault();
      const forceCopyOnly = e.altKey || (isWindows ? e.ctrlKey : e.metaKey) ? true : undefined;
      void selectRecord(current.id, forceCopyOnly);
      return;
    }

    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "p") {
      e.preventDefault();
      void togglePin(current.id);
      return;
    }

    const deleteShortcut = isWindows ? e.ctrlKey && e.shiftKey : e.metaKey || e.ctrlKey;
    if (deleteShortcut && e.key === "Backspace") {
      e.preventDefault();
      void deleteRecord(current.id);
    }
  };

  const pasteModeLabel = settings?.pasteMode === "copy" ? "Copy" : "Paste";

  return (
    <div
      onKeyDown={handleKeyDown}
      className={`h-screen w-screen flex flex-col overflow-hidden border border-slate-200/80 dark:border-slate-700/80 text-slate-900 dark:text-slate-100 ${
        isWindows ? "bg-white dark:bg-slate-900 [font-family:'Segoe_UI',sans-serif]" : "rounded-xl bg-white/95 dark:bg-slate-900/95 backdrop-blur-xl shadow-2xl"
      }`}
    >
      {/* Search Header */}
      <div className="flex items-center gap-2 px-3 py-2.5 border-b border-slate-200/80 dark:border-slate-800">
        <Search className="w-4 h-4 text-slate-400 shrink-0" />
        <input
          ref={searchInputRef}
          onKeyDown={(e) => {
            if (e.key === "Tab" && !e.shiftKey) {
              e.preventDefault();
              (quickFilterRef.current ?? appTriggerRef.current)?.focus();
            }
          }}
          type="text"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          aria-label="Search clipboard history"
          placeholder="Search clipboard history..."
          autoFocus
          className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-slate-400 dark:placeholder:text-slate-500"
        />
        {searchQuery && (
          <button
            aria-label="Clear search"
            onClick={() => setSearchQuery("")}
            className="p-0.5 rounded text-slate-400 hover:text-slate-600 dark:hover:text-slate-200"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        )}
        <button
          title="Settings"
          onClick={() => void api.openSettingsWindow()}
          className="p-1.5 rounded-md text-slate-400 hover:text-slate-700 hover:bg-slate-100 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
        >
          <Settings className="w-4 h-4" />
        </button>
      </div>

      {/* Filter Tabs */}
      <div className="flex flex-wrap items-center justify-between gap-1 px-3 py-1.5 border-b border-slate-200/60 dark:border-slate-800/80 bg-slate-50/70 dark:bg-slate-900/50">
        <div className="flex flex-wrap items-center gap-1">
          {FILTER_TABS.map((tab) => (
            <button
              key={tab.value}
              aria-pressed={filterType === tab.value}
              onClick={() => setFilterType(tab.value)}
              className={`px-2 py-0.5 rounded-md text-[11px] font-medium transition-colors ${
                filterType === tab.value
                  ? "bg-indigo-500 text-white shadow-xs"
                  : "text-slate-500 hover:text-slate-800 hover:bg-slate-200/60 dark:text-slate-400 dark:hover:text-slate-200 dark:hover:bg-slate-800"
              }`}
            >
              {tab.label}
            </button>
          ))}
        </div>
        {targetApp && <button ref={quickFilterRef} type="button" aria-pressed={relatedApp === targetApp}
          title={`Items copied from or pasted into ${formatAppName(targetApp)}`}
          onClick={() => chooseApp(relatedApp === targetApp ? null : targetApp, true)}
          className={`max-w-28 truncate rounded px-1.5 py-0.5 text-[11px] font-medium ${relatedApp === targetApp ? "bg-indigo-500 text-white" : "bg-indigo-500/10 text-indigo-700 dark:text-indigo-300"}`}>
          For {formatAppName(targetApp)}
        </button>}
        <SourceAppFilter value={sourceApp} open={appsOpen} setOpen={setAppsOpen} onChoose={chooseApp} triggerRef={appTriggerRef} />
        <span className="text-[11px] text-slate-400 dark:text-slate-500">
          {!resolvingTarget && `${records.length}${hasMore ? "+" : ""} items`}
        </span>
      </div>

      {/* Error Banner */}
      {error && (
        <div role="status" className="flex items-center justify-between gap-2 px-3 py-1.5 bg-amber-500/15 text-amber-700 dark:text-amber-300 text-xs border-b border-amber-500/20">
          <div className="flex items-center gap-1.5">
            <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
            <span>{error}</span>
          </div>
          <button aria-label="Dismiss error" onClick={clearError} className="shrink-0 hover:opacity-75">
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* Clipboard List */}
      <div className="flex-1 min-h-0">
        {records.length === 0 ? (
          <div className="h-full flex flex-col items-center justify-center text-slate-400 dark:text-slate-500 p-6 text-center">
            <Clipboard className="w-10 h-10 mb-2 opacity-40" />
            <p className="text-sm font-medium">
              {loading ? "Loading history…" : searchQuery || sourceApp || relatedApp || filterType !== "all" ? "No matching items" : "Clipboard history is empty"}
            </p>
            {!loading && (sourceApp || relatedApp) && <button className="mt-2 text-xs text-indigo-600 dark:text-indigo-300" onClick={() => chooseApp(null)}>Search all apps</button>}
            {!loading && !relatedApp && !sourceApp && !searchQuery && filterType === "all" && (
              <p className="text-xs mt-1 opacity-75">Copy text, images, or files to see them here</p>
            )}
          </div>
        ) : (
          <div ref={listRef} onScroll={handleListScroll} className="h-full overflow-y-auto overscroll-y-none py-1">
            {records.map((record, index) => (
              <ClipboardItem
                key={record.id}
                record={record}
                index={index}
                isSelected={index === selectedIndex}
                actions={actionsByType[record.contentType] ?? NO_ACTIONS}
                showSourceApp={settings?.showSourceApp ?? true}
                showTimestamp={settings?.showTimestamp ?? true}
                onFilterApp={chooseApp}
                onSelect={selectRecord}
                onHover={setSelectedIndex}
                onTogglePin={togglePin}
                onToggleSecure={toggleSecure}
                onDelete={deleteRecord}
                onExecuteAction={executeAction}
              />
            ))}
            {hasMore && (
              <div className="flex justify-center p-2">
                <button
                  type="button"
                  disabled={loading}
                  onClick={() => void fetchMore()}
                  className="rounded-md px-3 py-1.5 text-xs font-medium text-indigo-700 hover:bg-indigo-50 disabled:opacity-50 dark:text-indigo-300 dark:hover:bg-slate-800"
                >
                  {loading ? "Loading…" : "Load more"}
                </button>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Footer Shortcut Bar */}
      <div className="flex items-center justify-between gap-2 px-3 py-1.5 border-t border-slate-200/80 dark:border-slate-800 bg-slate-50/90 dark:bg-slate-900/90 text-[11px] text-slate-500 dark:text-slate-400">
        <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              ↵
            </kbd>{" "}
            {pasteModeLabel}
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              {primaryModifier}↵
            </kbd>{" "}
            {records[selectedIndex]?.contentType === "file" ? "Copy path" : "Copy"}
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              {primaryModifier}P
            </kbd>{" "}
            Pin
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              {isWindows ? "Ctrl+Shift+⌫" : "⌘⌫"}
            </kbd>{" "}
            Del
          </span>
        </div>
        <span className="shrink-0 font-mono text-[10px] opacity-75">
          {formatHotkey(filterByApp
            ? settings?.hotkey ?? defaultHotkey
            : settings?.allAppsHotkey ?? defaultAllAppsHotkey)}
        </span>
      </div>
    </div>
  );
};
