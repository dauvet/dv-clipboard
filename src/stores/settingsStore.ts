import { create } from "zustand";
import { api } from "../lib/tauri";
import type { AppSettings } from "../lib/types";

interface SettingsState {
  settings: AppSettings | null;
  saving: boolean;
  fetchSettings: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<void>;
}

export const useSettingsStore = create<SettingsState>((set) => ({
  settings: null,
  saving: false,

  fetchSettings: async () => {
    const settings = await api.getSettings();
    set({ settings });
  },

  updateSettings: async (next) => {
    set({ saving: true });
    try {
      const saved = await api.updateSettings(next);
      set({ settings: saved, saving: false });
    } catch (err) {
      set({ saving: false });
      throw err;
    }
  },
}));
