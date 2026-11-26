import { create } from "zustand";
import { api } from "../lib/tauri";
import type { ActionInfo, ClipboardRecord, ContentType } from "../lib/types";

interface ClipboardState {
  records: ClipboardRecord[];
  totalCount: number;
  searchQuery: string;
  filterType: ContentType | "all";
  selectedIndex: number;
  loading: boolean;
  actionsByType: Partial<Record<ContentType, ActionInfo[]>>;
  error: string | null;

  setSearchQuery: (query: string) => void;
  setFilterType: (type: ContentType | "all") => void;
  setSelectedIndex: (index: number) => void;
  fetchRecords: () => Promise<void>;
  fetchActions: () => Promise<void>;
  togglePin: (id: number) => Promise<void>;
  deleteRecord: (id: number) => Promise<void>;
  selectRecord: (id: number, forceCopyOnly?: boolean) => Promise<void>;
  executeAction: (actionId: string, recordId: number) => Promise<void>;
  clearError: () => void;
}

export const useClipboardStore = create<ClipboardState>((set, get) => ({
  records: [],
  totalCount: 0,
  searchQuery: "",
  filterType: "all",
  selectedIndex: 0,
  loading: false,
  actionsByType: {},
  error: null,

  setSearchQuery: (searchQuery) => {
    set({ searchQuery, selectedIndex: 0 });
    void get().fetchRecords();
  },

  setFilterType: (filterType) => {
    set({ filterType, selectedIndex: 0 });
    void get().fetchRecords();
  },

  setSelectedIndex: (selectedIndex) => set({ selectedIndex }),

  fetchRecords: async () => {
    const { searchQuery, filterType } = get();
    try {
      const [records, totalCount] = await Promise.all([
        api.getRecords({
          query: searchQuery || undefined,
          contentType: filterType === "all" ? undefined : filterType,
          limit: 300,
          offset: 0,
        }),
        api.getRecordsCount(),
      ]);
      set((state) => ({
        records,
        totalCount,
        selectedIndex: Math.min(state.selectedIndex, Math.max(0, records.length - 1)),
      }));
    } catch (err) {
      set({ error: String(err) });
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
    await api.togglePin(id);
    await get().fetchRecords();
  },

  deleteRecord: async (id) => {
    await api.deleteRecord(id);
    await get().fetchRecords();
  },

  selectRecord: async (id, forceCopyOnly) => {
    try {
      await api.selectRecord(id, forceCopyOnly);
    } catch (err) {
      set({ error: String(err) });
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
