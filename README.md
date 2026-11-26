# DV-Clipboard

DV-Clipboard is a macOS menu bar utility that keeps a local history of copied text, images, and file paths. Open the history next to your cursor, find an earlier item, and paste it into the app you were using.

## Quick start

1. Launch DV-Clipboard and look for its icon in the macOS menu bar.
2. Copy text, an image, or one or more files. When you copy multiple files, each path appears as a separate history item.
3. Press **⌘⇧V** or click the menu bar icon. Type to search, or filter by **Text**, **Images**, or **Files**.
4. Select an item and press **Enter**. By default, DV-Clipboard returns to the previous app and sends **⌘V**. In **Settings → On Item Selection**, choose **Copy to clipboard only** if you prefer to paste manually.

Automatic paste requires Accessibility permission. In **System Settings → Privacy & Security → Accessibility**, enable DV-Clipboard, then recheck the permission in the app's Settings window.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| **⌘⇧V** | Open or hide the popup. The global shortcut is configurable. |
| **↑ / ↓** | Move through the current results. |
| **Enter** | Use the selected item according to the current paste mode. |
| **⌘Enter** or **⌥Enter** | Copy the selected item to the clipboard. |
| **⌘P** | Pin or unpin the selected item. |
| **⌘Backspace** | Delete the selected item. |
| **Escape** | Clear the search, or hide the popup when search is empty. |

### Use a copied file path in a text field

Select the file in DV-Clipboard and click **Copy full path** or press **⌘Enter**. Then paste into the text field with **⌘V**. The clipboard contains the full path, including the filename and extension, such as `/Users/alex/Documents/Quarterly report.pdf`. In automatic paste mode, DV-Clipboard provides both the plain-text path and a macOS file URL so the receiving app can choose the format it accepts.

Text items also have **Preview HTML** and **Preview Markdown** actions. Each opens a separate window with rendered and source views.

## History and privacy

- History and settings are stored locally in `~/Library/Application Support/com.dvclipboard.app/dv_clipboard.db`. The database contains text, thumbnails, file paths, and related metadata. Full-size PNGs are stored in the adjacent `images/` directory. File history references the original path.
- By default, DV-Clipboard keeps up to 500 unpinned items and removes unpinned items 30 days after their last update. You can change either limit in Settings or set it to `0` to disable that limit. Pinned items are protected from automatic cleanup and **Clear Unpinned History**.
- On macOS, DV-Clipboard skips clipboard entries with recognized sensitive markers. You can also enter comma-separated macOS bundle IDs in **Settings → Ignored Apps**. The app matches these IDs against the foreground app when it detects the clipboard change.
- Clipboard history is stored without application-level encryption. Previewed content can reference external resources, such as images.

## Build from source

### Prerequisites

- macOS with Xcode Command Line Tools. Install them with `xcode-select --install` if needed.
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

For a manual check, copy text, an image, and a file, then confirm each appears in the popup. Check that **Copy full path** pastes the complete file path into a text field. With Accessibility permission enabled, check that **Enter** sends a paste to the previously active app.

## Project layout

| Path | Responsibility |
| --- | --- |
| `src/components/` | History popup, Settings, and preview windows |
| `src/stores/` and `src/lib/tauri.ts` | Zustand state and typed calls into Tauri |
| `src-tauri/src/clipboard/` | Clipboard monitoring, content detection, and deduplication |
| `src-tauri/src/storage/` | SQLite schema, queries, and retention |
| `src-tauri/src/platform/` | Native clipboard and paste integration |
| `src-tauri/src/actions/` | Action registry and preview window commands |

The desktop shell uses Tauri 2 and Rust. The frontend uses React, TypeScript, Vite, Tailwind CSS, and Zustand. macOS is the supported platform for the complete workflow. The Windows bridge is partial and lacks native file clipboard support and automatic paste. Linux currently has no platform bridge.
