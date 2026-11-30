export const isWindows = /Windows/i.test(navigator.userAgent);
export const primaryModifier = isWindows ? "Ctrl+" : "⌘";
export const defaultHotkey = "CmdOrCtrl+Shift+V";
export const defaultAllAppsHotkey = "CmdOrCtrl+Alt+V";

export function formatHotkey(hotkey: string): string {
  const windowsLabels: Record<string, string> = {
    CmdOrCtrl: "Ctrl", CommandOrControl: "Ctrl", Control: "Ctrl", Super: "Win",
  };
  const macLabels: Record<string, string> = {
    CmdOrCtrl: "⌘", CommandOrControl: "⌘", Super: "⌘",
    Shift: "⇧", Alt: "⌥", Control: "⌃",
  };
  const labels = isWindows ? windowsLabels : macLabels;
  return hotkey.split("+").map((part) => labels[part] ?? part).join(isWindows ? "+" : "");
}
