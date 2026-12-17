import { invoke } from "@tauri-apps/api/core";
import type { ActionInfo, AppSettings, ClipboardRecord, ContentType, ScreenCaptureResult } from "./types";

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

  toggleSecure: (id: number) => invoke<boolean>("toggle_secure", { id }),

  deleteRecord: (id: number) => invoke<void>("delete_record", { id }),

  clearHistory: (includePinned = false) =>
    invoke<number>("clear_history", { includePinned }),

  selectRecord: (id: number, forceCopyOnly?: boolean) =>
    invoke<void>("select_record", { id, forceCopyOnly }),

  copyText: (text: string) => invoke<void>("copy_text", { text }),

  getPopupContext: () => invoke<{ targetApp: string | null; filterByApp: boolean }>("get_popup_context"),
  openAccessibilitySettings: () => invoke<void>("open_accessibility_settings"),
  openScreenRecordingSettings: () => invoke<void>("open_screen_recording_settings"),

  checkAccessibilityPermission: () =>
    invoke<boolean>("check_accessibility_permission"),
  requestAccessibilityPrompt: () =>
    invoke<boolean>("request_accessibility_prompt"),
  checkScreenRecordingPermission: () =>
    invoke<boolean>("check_screen_recording_permission"),
  requestScreenRecordingPermission: () =>
    invoke<boolean>("request_screen_recording_permission"),
  getCapturePreviewData: () =>
    invoke<ScreenCaptureResult | null>("get_capture_preview_data"),

  hidePopup: () => invoke<void>("hide_popup"),

  getSettings: () => invoke<AppSettings>("get_settings"),

  updateSettings: (newSettings: AppSettings) =>
    invoke<AppSettings>("update_settings", { newSettings }),

  openSettingsWindow: () => invoke<void>("open_settings_window"),
  getRunAtLogin: () => invoke<boolean>("get_run_at_login"),
  setRunAtLogin: (enabled: boolean) => invoke<void>("set_run_at_login", { enabled }),

  getActionsForType: (contentType: ContentType) =>
    invoke<ActionInfo[]>("get_actions_for_type", { contentType }),

  executeAction: (actionId: string, recordId: number) =>
    invoke<void>("execute_action", { actionId, recordId }),
};
