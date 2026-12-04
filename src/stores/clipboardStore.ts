import { create } from "zustand";
import { api } from "../lib/tauri";
import type { ActionInfo, ClipboardRecord, ContentType } from "../lib/types";

interface ClipboardState {
  records: ClipboardRecord[];
  hasMore: boolean;
  searchQuery: string;
  sourceApp: string | null;
  relatedApp: string | null;
  setSourceApp: (app: string | null, related?: boolean) => void;
  filterType: ContentType | "all";
  selectedIndex: number;
  loading: boolean;
  actionsByType: Partial<Record<ContentType, ActionInfo[]>>;
  error: string | null;

  setSearchQuery: (query: string) => void;
  setFilterType: (type: ContentType | "all") => void;
  setSelectedIndex: (index: number) => void;
  fetchRecords: () => Promise<void>;
  fetchMore: () => Promise<void>;
  fetchActions: () => Promise<void>;
  togglePin: (id: number) => Promise<void>;
  toggleSecure: (id: number) => Promise<void>;
  deleteRecord: (id: number) => Promise<void>;
  selectRecord: (id: number, forceCopyOnly?: boolean) => Promise<void>;
  executeAction: (actionId: string, recordId: number) => Promise<void>;
  clearError: () => void;
}

const PAGE_SIZE = 60;
let latestRequest = 0;
let searchTimer: ReturnType<typeof setTimeout> | undefined;
let selecting = false;

export const useClipboardStore = create<ClipboardState>((set, get) => ({
  records: [],
  hasMore: false,
  searchQuery: "",
  sourceApp: null,
  relatedApp: null,
  setSourceApp: (app, related = false) => {
    set({ sourceApp: related ? null : app, relatedApp: related ? app : null, records: [], hasMore: false, selectedIndex: 0 });
    void get().fetchRecords();
  },
  filterType: "all",
  selectedIndex: 0,
  loading: false,
  actionsByType: {},
  error: null,

  setSearchQuery: (searchQuery) => {
    latestRequest += 1;
    clearTimeout(searchTimer);
    set({ searchQuery, records: [], hasMore: false, selectedIndex: 0, loading: true });
    searchTimer = setTimeout(() => void get().fetchRecords(), 100);
  },

  setFilterType: (filterType) => {
    set({ filterType, records: [], hasMore: false, selectedIndex: 0 });
    void get().fetchRecords();
  },

  setSelectedIndex: (selectedIndex) => set({ selectedIndex }),

  fetchRecords: async () => {
    clearTimeout(searchTimer);
    const request = ++latestRequest;
    const { searchQuery, filterType, sourceApp, relatedApp, records } = get();
    const limit = Math.max(PAGE_SIZE, records.length);
    set({ loading: true });
    try {
      const result = await api.getRecords({
        sourceApp: sourceApp ?? undefined,
        relatedApp: relatedApp ?? undefined,
        query: searchQuery || undefined,
        contentType: filterType === "all" ? undefined : filterType,
        limit: limit + 1,
      });
      if (request !== latestRequest) return;
      const next = result.slice(0, limit);
      set((state) => {
        const selectedId = state.records[state.selectedIndex]?.id;
        const selected = next.findIndex((record) => record.id === selectedId);
        return {
          records: next,
          hasMore: result.length > limit,
          selectedIndex: selected >= 0 ? selected : Math.min(state.selectedIndex, Math.max(0, next.length - 1)),
          loading: false,
        };
      });
    } catch (err) {
      if (request === latestRequest) set({ error: String(err), loading: false });
    }
  },

  fetchMore: async () => {
    const { records, hasMore, loading, searchQuery, filterType, sourceApp, relatedApp } = get();
    if (!hasMore || loading) return;
    const request = ++latestRequest;
    set({ loading: true });
    try {
      const page = await api.getRecords({
        sourceApp: sourceApp ?? undefined,
        relatedApp: relatedApp ?? undefined,
        query: searchQuery || undefined,
        contentType: filterType === "all" ? undefined : filterType,
        offset: records.length,
        limit: PAGE_SIZE + 1,
      });
      if (request !== latestRequest) return;
      const existing = new Set(records.map((record) => record.id));
      set({
        records: [...records, ...page.slice(0, PAGE_SIZE).filter((record) => !existing.has(record.id))],
        hasMore: page.length > PAGE_SIZE,
        loading: false,
      });
    } catch (err) {
      if (request === latestRequest) set({ error: String(err), loading: false });
    }
  },

  fetchActions: async () => {
    try {
      const [textActions, imageActions, fileActions] = await Promise.all([
        api.getActionsForType("text"),
        api.getActionsForType("image"),
        api.getActionsForType("file"),
      ]);
      set({
        actionsByType: {
          text: textActions,
          image: imageActions,
          file: fileActions,
        },
      });
    } catch (err) {
      console.error("Failed to fetch actions:", err);
    }
  },

  togglePin: async (id) => {
    try {
      await api.togglePin(id);
    } catch (err) {
      set({ error: String(err) });
    }
  },

  toggleSecure: async (id) => {
    try {
      await api.toggleSecure(id);
    } catch (err) {
      set({ error: String(err) });
    }
  },

  deleteRecord: async (id) => {
    try {
      await api.deleteRecord(id);
    } catch (err) {
      set({ error: String(err) });
    }
  },

  selectRecord: async (id, forceCopyOnly) => {
    if (selecting) return;
    selecting = true;
    set({ error: null });
    try {
      await api.selectRecord(id, forceCopyOnly);
    } catch (err) {
      set({ error: String(err) });
    } finally {
      selecting = false;
    }
  },

  executeAction: async (actionId, recordId) => {
    try {
      await api.executeAction(actionId, recordId);
    } catch (err) {
      set({ error: String(err) });
    }
  },

  clearError: () => set({ error: null }),
}));
