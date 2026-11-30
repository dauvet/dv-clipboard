import { invoke } from "@tauri-apps/api/core";
import type { ActionInfo, AppSettings, ClipboardRecord, ContentType } from "./types";

export const api = {
  getRecords: (params?: {
    query?: string;
    contentType?: string;
    sourceApp?: string;
    relatedApp?: string;
    limit?: number;
    offset?: number;
  }) => invoke<ClipboardRecord[]>("get_records", params ?? {}),

  getSourceApps: () => invoke<string[]>("get_source_apps"),

  getRecordById: (id: number) =>
    invoke<ClipboardRecord | null>("get_record_by_id", { id }),

  getRecordsCount: () => invoke<number>("get_records_count"),

  togglePin: (id: number) => invoke<boolean>("toggle_pin", { id }),

  deleteRecord: (id: number) => invoke<void>("delete_record", { id }),

  clearHistory: (includePinned = false) =>
    invoke<number>("clear_history", { includePinned }),

  selectRecord: (id: number, forceCopyOnly?: boolean) =>
    invoke<void>("select_record", { id, forceCopyOnly }),

  copyText: (text: string) => invoke<void>("copy_text", { text }),

  getPopupContext: () => invoke<{ targetApp: string | null; filterByApp: boolean }>("get_popup_context"),
  openAccessibilitySettings: () => invoke<void>("open_accessibility_settings"),

  checkAccessibilityPermission: () =>
    invoke<boolean>("check_accessibility_permission"),

  hidePopup: () => invoke<void>("hide_popup"),

  getSettings: () => invoke<AppSettings>("get_settings"),

  updateSettings: (newSettings: AppSettings) =>
    invoke<AppSettings>("update_settings", { newSettings }),

  openSettingsWindow: () => invoke<void>("open_settings_window"),

  getActionsForType: (contentType: ContentType) =>
    invoke<ActionInfo[]>("get_actions_for_type", { contentType }),

  executeAction: (actionId: string, recordId: number) =>
    invoke<void>("execute_action", { actionId, recordId }),
};
