import React, { useEffect, useRef } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AlertTriangle,
  Clipboard,
  Search,
  Settings,
  X,
} from "lucide-react";
import { api } from "../../lib/tauri";
import type { ActionInfo, ContentType } from "../../lib/types";
import { useClipboardStore } from "../../stores/clipboardStore";
import { useSettingsStore } from "../../stores/settingsStore";
import { ClipboardItem } from "./ClipboardItem";

const FILTER_TABS: { label: string; value: ContentType | "all" }[] = [
  { label: "All", value: "all" },
  { label: "Text", value: "text" },
  { label: "Images", value: "image" },
  { label: "Files", value: "file" },
];
const NO_ACTIONS: ActionInfo[] = [];

export const PopupContainer: React.FC = () => {
  const {
    records,
    totalCount,
    searchQuery,
    filterType,
    selectedIndex,
    actionsByType,
    error,
    setSearchQuery,
    setFilterType,
    setSelectedIndex,
    fetchRecords,
    fetchActions,
    togglePin,
    deleteRecord,
    selectRecord,
    executeAction,
    clearError,
  } = useClipboardStore();

  const { settings, fetchSettings } = useSettingsStore();
  const searchInputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  // Initial load + event subscriptions
  useEffect(() => {
    void fetchSettings();
    void fetchRecords();
    void fetchActions();

    const unlistenClipboard = listen("clipboard-updated", () => {
      void fetchRecords();
    });

    const unlistenSettings = listen("settings-updated", () => {
      void fetchSettings();
    });

    const appWindow = getCurrentWebviewWindow();
    const unlistenFocus = appWindow.onFocusChanged(({ payload: focused }) => {
      if (focused) {
        setTimeout(() => {
          searchInputRef.current?.focus();
          searchInputRef.current?.select();
        }, 20);
        void fetchRecords();
      } else {
        void api.hidePopup();
      }
    });

    return () => {
      void unlistenClipboard.then((fn) => fn());
      void unlistenSettings.then((fn) => fn());
      void unlistenFocus.then((fn) => fn());
    };
  }, [fetchActions, fetchRecords, fetchSettings]);

  // Keyboard navigation
  const handleKeyDown = (e: React.KeyboardEvent) => {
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
      e.preventDefault();
      // Option/Alt+Enter or Cmd+Enter forces copy-only when in paste mode
      const forceCopyOnly = e.altKey || e.metaKey ? true : undefined;
      void selectRecord(current.id, forceCopyOnly);
      return;
    }

    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "p") {
      e.preventDefault();
      void togglePin(current.id);
      return;
    }

    if ((e.metaKey || e.ctrlKey) && e.key === "Backspace") {
      e.preventDefault();
      void deleteRecord(current.id);
    }
  };

  const pasteModeLabel = settings?.pasteMode === "copy" ? "Copy" : "Paste";

  return (
    <div
      onKeyDown={handleKeyDown}
      className="h-screen w-screen flex flex-col rounded-xl overflow-hidden bg-white/95 dark:bg-slate-900/95 backdrop-blur-xl border border-slate-200/80 dark:border-slate-700/80 shadow-2xl text-slate-900 dark:text-slate-100"
    >
      {/* Search Header */}
      <div className="flex items-center gap-2 px-3 py-2.5 border-b border-slate-200/80 dark:border-slate-800">
        <Search className="w-4 h-4 text-slate-400 shrink-0" />
        <input
          ref={searchInputRef}
          type="text"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          placeholder="Search clipboard history..."
          autoFocus
          className="flex-1 bg-transparent text-sm outline-none placeholder:text-slate-400 dark:placeholder:text-slate-500"
        />
        {searchQuery && (
          <button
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
      <div className="flex items-center justify-between px-3 py-1.5 border-b border-slate-200/60 dark:border-slate-800/80 bg-slate-50/70 dark:bg-slate-900/50">
        <div className="flex items-center gap-1">
          {FILTER_TABS.map((tab) => (
            <button
              key={tab.value}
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
        <span className="text-[11px] text-slate-400 dark:text-slate-500">
          {totalCount} items
        </span>
      </div>

      {/* Error Banner */}
      {error && (
        <div className="flex items-center justify-between gap-2 px-3 py-1.5 bg-amber-500/15 text-amber-700 dark:text-amber-300 text-xs border-b border-amber-500/20">
          <div className="flex items-center gap-1.5 truncate">
            <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate">{error}</span>
          </div>
          <button onClick={clearError} className="shrink-0 hover:opacity-75">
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
              {searchQuery ? "No matching records" : "Clipboard history is empty"}
            </p>
            <p className="text-xs mt-1 opacity-75">
              Copy text, images, or files to see them here
            </p>
          </div>
        ) : (
          <div ref={listRef} className="h-full overflow-y-auto overscroll-y-none py-1">
            {records.map((record, index) => (
              <ClipboardItem
                key={record.id}
                record={record}
                index={index}
                isSelected={index === selectedIndex}
                actions={actionsByType[record.contentType] ?? NO_ACTIONS}
                showSourceApp={settings?.showSourceApp ?? true}
                showTimestamp={settings?.showTimestamp ?? true}
                onSelect={selectRecord}
                onHover={setSelectedIndex}
                onTogglePin={togglePin}
                onDelete={deleteRecord}
                onExecuteAction={executeAction}
              />
            ))}
          </div>
        )}
      </div>

      {/* Footer Shortcut Bar */}
      <div className="flex items-center justify-between px-3 py-1.5 border-t border-slate-200/80 dark:border-slate-800 bg-slate-50/90 dark:bg-slate-900/90 text-[11px] text-slate-500 dark:text-slate-400">
        <div className="flex items-center gap-3">
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              ↵
            </kbd>{" "}
            {pasteModeLabel}
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              ⌘↵
            </kbd>{" "}
            Copy
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              ⌘P
            </kbd>{" "}
            Pin
          </span>
          <span>
            <kbd className="px-1 py-0.5 rounded bg-slate-200/80 dark:bg-slate-800 font-mono text-[10px]">
              ⌘⌫
            </kbd>{" "}
            Del
          </span>
        </div>
        <span className="font-mono text-[10px] opacity-75">
          {settings?.hotkey ?? "CmdOrCtrl+Shift+V"}
        </span>
      </div>
    </div>
  );
};
