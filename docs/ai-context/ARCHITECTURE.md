# Kiến trúc DV-Clipboard

## Phạm vi và runtime

- DV-Clipboard 0.1.1 là tiện ích desktop lưu lịch sử text, ảnh và đường dẫn file, tìm kiếm/lọc, ghim, copy hoặc paste về app trước đó. Popup `main` khởi tạo ẩn. Windows dùng single-instance, macOS dùng activation policy `Accessory`. Bridge chỉ có hai implementation. Xem `src-tauri/src/lib.rs`, `src-tauri/src/platform/mod.rs`, `src-tauri/tauri.conf.json`.
- Frontend dùng React 19, TypeScript 6, Vite 8, Tailwind CSS 4, Zustand 5. Native dùng Rust edition 2024, Tauri 2, arboard 3, rusqlite 0.32 với SQLite bundled. Nguồn phiên bản là `package.json` và `src-tauri/Cargo.toml`. Lockfile tương ứng là `package-lock.json` và `src-tauri/Cargo.lock`.

## Thành phần và khởi động

```mermaid
flowchart TD
    UI["React và Zustand"] -->|invoke| CMD["Tauri commands"]
    CMD --> DB["SQLite và thư mục images"]
    CMD --> OS["PlatformBridge"]
    OS --> MON["Clipboard monitor"]
    MON --> DB
    MON -->|clipboard-updated| UI
```

- Native: `src-tauri/src/main.rs` → `dv_clipboard_lib::run` trong `src-tauri/src/lib.rs` → khởi tạo DB/settings, dọn lịch sử, quản lý registry, `CapturePreviewState` và trạng thái ghi clipboard, đăng ký 4 hotkey, khởi động monitor/cleanup, tạo tray.
- WebView: `index.html` → `src/main.tsx` → `src/App.tsx`. Query `window=settings`, `window=preview` và `window=capture-preview` chọn màn hình tương ứng, mặc định là popup. Settings dùng chung qua SQLite và event `settings-updated`.

## Bốn luồng chính

1. **Ghi lịch sử.** `src-tauri/src/clipboard/monitor.rs` tách luồng capture và luồng lưu DB qua channel. Trên Windows, `ClipboardListener` chờ `WM_CLIPBOARDUPDATE` kèm timeout 250 ms (`MsgWaitForMultipleObjectsEx` + `PeekMessageW`) để bắt cả các sự kiện bị lỡ; trên macOS poll 450 ms. Monitor kiểm tra change count, sequence tự ghi, marker nhạy cảm và app bị bỏ qua. Đọc theo thứ tự file → text khác rỗng sau trim → ảnh. Mỗi file thành một record. Ảnh đầy đủ ghi PNG qua file tạm rồi rename, thumbnail PNG lưu trong SQLite. Upsert theo hash, áp giới hạn rồi emit `clipboard-updated`. `src/components/popup/PopupContainer.tsx` nhận event và yêu cầu đọc lại danh sách.
2. **Chọn và paste.** Hotkey/tray → `toggle_popup` capture app đích trước khi lấy focus → popup gọi store → `src/lib/tauri.ts` → `select_record` ở `src-tauri/src/commands/clipboard.rs`. Worker đọc record/settings rồi nhả khóa DB, ghi clipboard và đánh dấu sequence. Copy-only kết thúc sau khi ẩn popup. Paste dùng bridge khôi phục đích và gửi phím paste. Khi thành công, app ghi cặp đích/record nếu biết đích và đích ngoài danh sách bỏ qua.
3. **Preview.** UI gọi `execute_action` → `src-tauri/src/commands/actions.rs` và registry → action HTML/Markdown/JSON mở hoặc focus cửa sổ theo mode và record ID. `src/components/preview/PreviewWindow.tsx` gọi `get_record_by_id`. `ClipboardItem.tsx` dùng `looksLikeJson` cho text chưa bị che, kể cả JSON lỗi. `JsonPreview.tsx` tải CodeMirror 6 theo nhu cầu. `JSON.parse` kiểm tra cú pháp, `jsonc-parser` định vị lỗi đầu tiên. Edit giữ bản nháp trong cửa sổ, Original giữ nguồn. Formatted và Compact chỉ áp dụng khi bản nháp hợp lệ, giữ số lớn và khóa trùng. Copy lấy toàn bộ text theo chế độ, kể cả nhánh thu gọn. Chính sách render nằm trong [DECISIONS.md](DECISIONS.md).
4. **Đọc text tại con trỏ chuột (Screen Text Capture & OCR).** Hai hotkey (`captureCopyHotkey` và `capturePreviewHotkey`) gọi `trigger_capture_copy` hoặc `trigger_capture_preview` trong `src-tauri/src/commands/clipboard.rs` → `PlatformBridge::read_text_at_cursor`. Trên macOS, `src-tauri/src/platform/macos_capture.m` (compile qua `src-tauri/build.rs`, link `ApplicationServices`, `CoreGraphics`, `AppKit`, `Vision`, `ScreenCaptureKit`) bật `AXManualAccessibility` và `AXEnhancedUserInterface` trên app đích rồi gọi `AXUIElementCopyElementAtPosition` tại tọa độ chuột (`AXSelectedText` → `AXValue` → `AXTitle` → `AXDescription` → `AXHelp`, kiểm tra children/parent, bỏ qua `AXSecureTextField`). Nếu không có text Accessibility, fallback chụp vùng `480×180` pt quanh con trỏ qua `SCScreenshotManager` và nhận diện bằng `VNRecognizeTextRequest` (`Accurate`, `vi-VN`/`en-US`). `trigger_capture_copy` ghi clipboard qua `write_clipboard`, upsert vào SQLite và emit `clipboard-updated`; `trigger_capture_preview` lưu `CapturePreviewState`, mở/focus cửa sổ `capture-preview` (`src/components/preview/CapturePreviewWindow.tsx`) và emit `capture-preview-updated`. Windows hiện trả về thông báo chưa triển khai.

## Storage, IPC và quyền

- Khi popup nhận focus, UI gọi `get_popup_context` để lấy app đã capture trước khi mở. Phím Focused app và tray bật lọc theo app này, gồm mục copy từ app hoặc từng paste vào app bằng DV-Clipboard. Phím All apps hoặc khi thiếu ID sẽ hiện lịch sử mọi app.

- Settings mở qua command async từ popup hoặc task async từ menu tray. Worker tạo hoặc focus cửa sổ `settings` để UI thread tiếp tục xử lý message trong lúc WebView2 khởi tạo.
- **Run at login** đọc và cập nhật đăng ký khởi động của hệ điều hành ngay khi đổi. Tauri Autostart dùng registry theo user trên Windows và LaunchAgent trên macOS. Trạng thái này nằm ngoài SQLite.
- Bốn phím tắt toàn cục chỉ kích hoạt khi PID đang focus thuộc ứng dụng khác. Handler kiểm tra PID trước khi đổi cửa sổ, capture màn hình hoặc cập nhật đích paste.
- Khi Settings đang focus, callback phím tắt đã đăng ký gửi `settings-shortcut-pressed` riêng tới cửa sổ Settings kèm tên field (`hotkey`, `allAppsHotkey`, `captureCopyHotkey`, `capturePreviewHotkey`). UI chỉ nhận tổ hợp vào ô đang ghi. Tổ hợp chưa đăng ký vẫn đi qua `keydown`.

- Windows đọc text/file và marker riêng tư trong cùng lần mở clipboard. Worker lưu theo FIFO (tối đa 16 mục chờ). Nếu clipboard bận, monitor tiếp tục thử mỗi 10–50 ms và kiểm tra lại sequence. Khi listener không hoạt động, poll 15 ms. Popup gộp các event đến trong một lần tải thành một lượt tải tiếp theo.

- `src-tauri/src/storage/database.rs` opens `dv_clipboard.db` with WAL and foreign keys. Windows portable packages use the writable `data/` folder beside the executable for SQLite, images and WebView2 (unless its profile is overridden). Standalone Windows and macOS use per-user app data. Preview and paste resolve images in the active storage directory first.
- `src-tauri/capabilities/default.json` cấp quyền cho `main`, `settings`, `preview-*`, `capture-preview`, gồm thao tác window/webview, opener và global shortcut. Command ứng dụng được đăng ký trong `lib.rs`.
- `src-tauri/src/platform/macos.rs` cùng `src-tauri/src/platform/macos_capture.m` dùng NSPasteboard, NSWorkspace, Core Graphics, Accessibility (`AXIsProcessTrusted` / `AXIsProcessTrustedWithOptions` / `AXUIElement`) và Screen Recording (`CGPreflightScreenCaptureAccess` / `CGRequestScreenCaptureAccess` / `ScreenCaptureKit` + `Vision`). `src-tauri/src/platform/windows.rs` dùng Win32 để nhận thay đổi clipboard, xác định cửa sổ đích và gửi input. Paste vào app quyền cao có thể thất bại.
- Luồng lịch sử đọc/ghi cục bộ. Nội dung preview có thể tham chiếu tài nguyên ngoài. Policy HTML khi bật JS cho phép HTTPS, gồm cả `connect-src` (`src/components/preview/PreviewWindow.tsx`).
