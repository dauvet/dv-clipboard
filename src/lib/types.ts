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

export interface AppSettings {
  maxRecords: number;
  maxAgeDays: number;
  hotkey: string;
  allAppsHotkey: string;
  pasteMode: PasteMode;
  theme: "system" | "light" | "dark";
  showSourceApp: boolean;
  showTimestamp: boolean;
  htmlPreviewJavascript: boolean;
  ignoredApps: string[];
  imageMaxThumbSize: number;
  cleanupIntervalMinutes: number;
}
