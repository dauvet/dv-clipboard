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

- Native: `src-tauri/src/main.rs` → `dv_clipboard_lib::run` trong `src-tauri/src/lib.rs` → khởi tạo DB/settings, dọn lịch sử, quản lý registry và trạng thái ghi clipboard, đăng ký hotkey, khởi động monitor/cleanup, tạo tray.
- WebView: `index.html` → `src/main.tsx` → `src/App.tsx`. Query `window=settings` và `window=preview` chọn màn hình tương ứng, mặc định là popup. Settings dùng chung qua SQLite và event `settings-updated`.

## Ba luồng chính

1. **Ghi lịch sử.** `src-tauri/src/clipboard/monitor.rs` chờ notification trên Windows (fallback poll 150 ms), poll 450 ms trên macOS. Monitor kiểm tra change count, sequence tự ghi, marker nhạy cảm và app bị bỏ qua. Đọc theo thứ tự file → text khác rỗng sau trim → ảnh. Mỗi file thành một record. Ảnh đầy đủ ghi PNG qua file tạm rồi rename, thumbnail PNG lưu trong SQLite. Upsert theo hash, áp giới hạn rồi emit `clipboard-updated`. `src/components/popup/PopupContainer.tsx` nhận event và yêu cầu đọc lại danh sách.
2. **Chọn và paste.** Hotkey/tray → `toggle_popup` capture app đích trước khi lấy focus → popup gọi store → `src/lib/tauri.ts` → `select_record` ở `src-tauri/src/commands/clipboard.rs`. Worker đọc record/settings rồi nhả khóa DB, ghi clipboard và đánh dấu sequence. Copy-only kết thúc sau khi ẩn popup. Paste dùng bridge khôi phục đích và gửi phím paste. Khi thành công, app ghi cặp đích/record nếu biết đích và đích ngoài danh sách bỏ qua.
3. **Preview.** UI gọi `execute_action` → `src-tauri/src/commands/actions.rs` và registry → action HTML/Markdown mở hoặc focus cửa sổ theo mode và record ID. `src/components/preview/PreviewWindow.tsx` gọi `get_record_by_id` để lấy nội dung, cho xem source hoặc render. Chính sách render nằm trong [DECISIONS.md](DECISIONS.md).

## Storage, IPC và quyền

- `src-tauri/src/storage/database.rs` mở `app_data_dir()/dv_clipboard.db` và tạo `images/` bên cạnh. SQLite bật WAL, foreign keys. Ba bảng gồm `clipboard_records` (nội dung và metadata), `paste_apps` (liên kết đích), `settings` (key/value). DTO trả thumbnail dưới dạng data URL base64.
- `src-tauri/capabilities/default.json` cấp quyền cho `main`, `settings`, `preview-*`, gồm thao tác window/webview, opener và global shortcut. Command ứng dụng được đăng ký trong `lib.rs`.
- `src-tauri/src/platform/macos.rs` dùng NSPasteboard, NSWorkspace, Core Graphics và kiểm tra Accessibility bằng `AXIsProcessTrusted` cho paste. `src-tauri/src/platform/windows.rs` dùng Win32 để nhận thay đổi clipboard, xác định cửa sổ đích và gửi input. Paste vào app quyền cao có thể thất bại.
- Luồng lịch sử đọc/ghi cục bộ. Nội dung preview có thể tham chiếu tài nguyên ngoài. Policy HTML khi bật JS cho phép HTTPS, gồm cả `connect-src` (`src/components/preview/PreviewWindow.tsx`).
