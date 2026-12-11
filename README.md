# DV-Clipboard

DV-Clipboard is a Windows and macOS clipboard utility that keeps a local history of copied text, images, and file paths. The popup opens next to the pointer, within the work area of the focused app's display. If the pointer is on a different display, the popup opens near the closest edge of the focused display.

## Quick start

1. Launch DV-Clipboard and look for its icon in the Windows notification area or the macOS menu bar.
2. Copy text, an image, or one or more files. When you copy multiple files, each path appears as a separate history item.
3. Press **Ctrl+Shift+V** on Windows or **⌘⇧V** on macOS, or click the tray/menu bar icon. Type to search, or filter by **Text**, **Images**, or **Files**.
4. Select an item and press **Enter**. By default, DV-Clipboard returns to the previous app and sends the platform paste shortcut. In **Settings → On Item Selection**, choose **Copy to clipboard only** if you prefer to paste manually.

On Windows, an elevated app can block automatic paste. Press **Ctrl+V** manually if DV-Clipboard reports that it copied the item to the clipboard. On macOS, automatic paste requires Accessibility permission. Click **Open Accessibility Settings** in DV-Clipboard, then enable the app. If it is missing, click **+** and select **DV-Clipboard** from Applications. Returning to the app’s Settings window refreshes the status.

### Filter by source app

Choose **All apps** in the popup or click the app name on a history item. The picker lists the three most recent sources first and lets you search the full history by app name or identifier. Tab to **All apps** and press **Enter** to open the picker. Type to narrow the list, use the arrow keys and press **Enter** to apply, or **Escape** to cancel.

The app filter works together with text search and the content type tabs. Click **×** beside the app name to clear only that filter. When you open the popup with the Focused app shortcut or tray, **For [app]** is active by default if DV-Clipboard can identify the previously focused app. The list shows items copied from that app or previously pasted into it with DV-Clipboard. Click **For [app]** again to show all apps. The All apps shortcut opens the full history directly. Change either shortcut in **Settings → Shortcut & Behavior**. If DV-Clipboard cannot identify the app, the popup opens on all apps. Destination history starts with this version and stays on this device. Copy-only actions, manual pastes, and pastes into ignored apps do not add destinations. Deleting an item removes its destination history. When identical content has been copied more than once, its source is the most recently identified app.

### Update or troubleshoot Windows

If you see **Windows paste simulation not yet implemented**, quit DV-Clipboard from the notification area, close any running development copy, and launch the current portable x64 executable. Check that **Settings** shows version **0.1.1** or later. Your clipboard history and settings remain in the same app data directory when upgrading.

### Keyboard shortcuts

| Windows | macOS | Action |
| --- | --- | --- |
| **Ctrl+Shift+V** | **⌘⇧V** | Open focused app history from another app. |
| **Ctrl+Alt+V** | **⌘⌥V** | Open all-app history from another app. |
| **Ctrl+Alt+Shift+G** | **⌘⌃⇧G** | Capture text at cursor (Accessibility or OCR) and copy to clipboard. |
| **Alt+Shift+G** | **⌘⇧G** | Capture text at cursor and open preview window. |
| **↑ / ↓** | **↑ / ↓** | Move through the current results. |
| **Enter** | **Enter** | Use the selected item according to the current paste mode. |
| **Ctrl+Enter** or **Alt+Enter** | **⌘Enter** or **⌥Enter** | Copy the selected item to the clipboard. |
| **Ctrl+P** | **⌘P** | Pin or unpin the selected item. |
| **Ctrl+Shift+Backspace** | **⌘Backspace** | Delete the selected item. |
| **Escape** | **Escape** | Clear the search, or hide the popup when search is empty. |

### Use a copied file path in a text field

Select the file and click **Copy full path**, or press **Ctrl+Enter** on Windows or **⌘Enter** on macOS. Then paste into the text field. The clipboard contains the absolute path, including the filename and extension, such as `C:\Users\alex\Documents\Quarterly report.pdf` on Windows. In automatic paste mode, DV-Clipboard supplies both the plain-text path and the native file format accepted by Explorer or Finder.

On an image item, click the pencil button **Preview** to edit a full-size temporary PNG in Preview on macOS or Microsoft Paint on Windows. Save a copy to your preferred folder to keep your edits.

Text items also have **Preview HTML** and **Preview Markdown** actions. Each opens a separate window with rendered and source views.

HTML Preview blocks JavaScript by default. For HTML you trust, click **JS Off** in the preview toolbar to enable scripts for that window. Click **JS On** to stop scripts and reload the preview. Use **Settings → HTML Preview → Allow JavaScript** to change the default for previews without a window-specific choice. The isolated preview can run inline scripts and load HTTPS scripts. Markdown previews continue to render without executing scripts.

### Capture text at cursor (macOS)

Press **⌘⌃⇧G** to read text directly under the pointer and copy it to the clipboard (and DV-Clipboard history), or **⌘⇧G** to open a lightweight preview window with the captured text. DV-Clipboard reads UI elements via macOS Accessibility (including `AXManualAccessibility` for Chromium/Electron apps, while skipping password fields) and automatically falls back to fast **Vision OCR** on a compact region around the pointer when no accessibility text is available. Grant **Accessibility** and **Screen Recording** permissions in **Settings** for full coverage.

## History and privacy

- History and settings are stored locally in `%APPDATA%\com.dvclipboard.app\dv_clipboard.db` on Windows or `~/Library/Application Support/com.dvclipboard.app/dv_clipboard.db` on macOS. The database contains text, thumbnails, file paths, and related metadata. Full-size PNGs are stored in the adjacent `images/` directory. File history references the original path.
- By default, DV-Clipboard keeps up to 500 unpinned items and removes unpinned items 30 days after their last update. You can change either limit in Settings or set it to `0` to disable that limit. Pinned items are protected from automatic cleanup and **Clear Unpinned History**.
- DV-Clipboard honors recognized macOS sensitive markers and Windows clipboard history opt-out formats. In **Settings → Ignored Apps**, enter comma-separated executable names on Windows (such as `KeePass.exe`) or bundle IDs on macOS (such as `com.bitwarden.desktop`).
- Clipboard history is stored without application-level encryption. Previewed content can reference external resources, such as images.

## Build from source

### Prerequisites

- On Windows, install the Microsoft C++ Build Tools with the **Desktop development with C++** workload. The app uses the Microsoft Edge WebView2 Runtime. Windows 11 normally includes this runtime.
- On macOS, install Xcode Command Line Tools with `xcode-select --install` if needed.
- Node.js 22.12 or later from a supported release line, with npm.
- A current stable Rust toolchain with Cargo.

### Run the desktop app

```sh
git clone https://github.com/dauvet/dv-clipboard.git
cd dv-clipboard
npm ci
npm run tauri -- dev
```

The Tauri command starts Vite on port 1420 and launches the desktop app. Native clipboard, tray, and shortcut features require the Tauri runtime.

### Build the portable Windows app

On Windows x64, run from the repository root after `npm ci`:

```powershell
npm run tauri -- build --target x86_64-pc-windows-msvc
```

Copy `src-tauri/target/x86_64-pc-windows-msvc/release/dv-clipboard.exe` to the Windows 11 x64 PC and double-click it. Look for the notification area icon or press **Ctrl+Shift+V**. Windows builds produce a standalone executable by default. History and settings use the current Windows user's app data directory, even when the executable is moved.

### Build a macOS application bundle

```sh
npm run tauri -- build --bundles app
```

With the default Cargo target directory, the app bundle is generated at `src-tauri/target/release/bundle/macos/DV-Clipboard.app`.

### Run checks

```sh
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

For a manual check, copy text, an image, and a file, then confirm each appears in the popup. Check that **Copy full path** pastes the complete file path into a text field. Check that **Enter** pastes into the previously active app. On Windows, test both the global shortcut and the notification area icon from Notepad. Paste a file into a different Explorer folder and verify the original stays in place. Open the popup on monitors with different display scales.

The Windows native clipboard integration test replaces the current clipboard. To run it explicitly in an interactive Windows session:

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml explorer_clipboard_preserves_unicode_path_and_requests_copy -- --ignored
```

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/components/` | History popup, Settings, and preview windows |
| `src/stores/` and `src/lib/tauri.ts` | Zustand state and typed calls into Tauri |
| `src-tauri/src/clipboard/` | Clipboard monitoring, content detection, and deduplication |
| `src-tauri/src/storage/` | SQLite schema, queries, and retention |
| `src-tauri/src/platform/` | Native clipboard and paste integration |
| `src-tauri/src/actions/` | Action registry and preview window commands |

The desktop shell uses Tauri 2 and Rust. The frontend uses React, TypeScript, Vite, Tailwind CSS, and Zustand. Windows uses native clipboard change notifications and Win32 input, while macOS uses the system pasteboard and Accessibility services. Linux currently has no platform bridge.
