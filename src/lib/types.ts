export type ContentType = "text" | "image" | "file";

export type PasteMode = "paste" | "copy";

export interface ClipboardRecord {
  id: number;
  contentType: ContentType;
  contentText: string | null;
  thumbnailBase64: string | null;
  contentImagePath: string | null;
  contentFilePath: string | null;
  sourceApp: string | null;
  contentSize: number;
  imageWidth: number | null;
  imageHeight: number | null;
  isPinned: boolean;
  isSecure: boolean;
  pinOrder: number | null;
  createdAt: string;
  updatedAt: string;
}

export interface ActionInfo {
  id: string;
  label: string;
  icon: string;
  description: string;
}

export interface ScreenCaptureResult {
  text: string | null;
  source: "accessibility" | "ocr" | "error" | null;
  appId: string | null;
  needsAccessibility: boolean;
  needsScreenRecording: boolean;
}

export interface AppSettings {
  maxRecords: number;
  maxAgeDays: number;
  hotkey: string;
  allAppsHotkey: string;
  captureCopyHotkey: string;
  capturePreviewHotkey: string;
  pasteMode: PasteMode;
  theme: "system" | "light" | "dark";
  showSourceApp: boolean;
  showTimestamp: boolean;
  htmlPreviewJavascript: boolean;
  rememberScrollPosition: boolean;
  ignoredApps: string[];
  imageMaxThumbSize: number;
  cleanupIntervalMinutes: number;
}
