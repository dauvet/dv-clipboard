# Bản đồ module

| Đường dẫn | Trách nhiệm chính | File phụ thuộc quan trọng (nếu có) |
|---|---|---|
| `package.json` | Script npm và dependency frontend/CLI. | `package-lock.json` |
| `vite.config.ts` | Plugin React/Tailwind và dev server cổng 1420. | `src-tauri/tauri.conf.json` |
| `src-tauri/Cargo.toml` | Crate native, dependency theo OS, profile release. | `src-tauri/Cargo.lock` |
| `src-tauri/tauri.conf.json` | Cửa sổ main, dev/build hook và bundle. | `src-tauri/tauri.windows.conf.json` |
| `src-tauri/capabilities/default.json` | Quyền Tauri theo label cửa sổ. | `src-tauri/tauri.conf.json` |
| `src-tauri/build.rs` | Compile `macos_capture.m` trên macOS và link framework hệ thống (`Vision`, `ScreenCaptureKit`, `ApplicationServices`, `CoreGraphics`, `AppKit`). | `src-tauri/Cargo.toml`, `src-tauri/src/platform/macos_capture.m` |
| `src-tauri/src/main.rs` | Entry point native gọi run(). | `src-tauri/src/lib.rs` |
| `src-tauri/src/lib.rs` | Ghép DB, tray, 4 hotkey, worker, registry, `CapturePreviewState` và IPC handler. | `src-tauri/src/platform/mod.rs` |
| `src/main.tsx` | Mount React vào root của WebView. | `index.html`, `src/App.tsx` |
| `src/App.tsx` | Chọn popup/settings/preview/capture-preview và áp theme. | `src/stores/settingsStore.ts` |
| `src/components/popup/PopupContainer.tsx` | Điều khiển danh sách, phím tắt và refresh từ event. | `src/components/popup/ClipboardItem.tsx`, `src/components/popup/SourceAppFilter.tsx`, `src/stores/clipboardStore.ts` |
| `src/components/settings/SettingsPanel.tsx` | Hiển thị, chỉnh settings (4 shortcut) và trạng thái quyền Accessibility/Screen Recording. | `src/stores/settingsStore.ts`, `src/lib/tauri.ts` |
| `src/components/preview/PreviewWindow.tsx` | Tải record theo ID, chọn HTML, Markdown hoặc JSON. | `src/lib/tauri.ts`, `src/components/preview/MarkdownPreview.tsx` |
| `src-tauri/src/actions/preview_json.rs` | Mở hoặc focus cửa sổ JSON theo ID. | `src-tauri/src/actions/registry.rs` |
| `src/components/preview/JsonPreview.tsx` | Xem JSON, sửa bản nháp, tìm kiếm, thu gọn và copy theo chế độ hiển thị. | `src/components/preview/jsonEditor.ts`, `src/lib/json.ts`, `src/components/preview/json.css` |
| `src/lib/jsonValidation.ts` | Kiểm tra JSON nghiêm ngặt, trả vị trí và thông báo lỗi đầu tiên trên văn bản đã chuẩn hóa LF. | `src/components/preview/JsonPreview.tsx`, `scripts/json-preview.test.mjs` |
| `src/components/preview/MarkdownPreview.tsx` | Parse và sanitize Markdown, nhận diện mã Mermaid đứng riêng hoặc trong block, hiển thị sơ đồ dưới dạng ảnh SVG. | marked, DOMPurify, Mermaid |
| `src/lib/mermaidElk.ts` | Tính bố cục ELK qua Web Worker dùng chung trong mỗi cửa sổ preview. | elkjs, `vite.config.ts` |
| `build/mermaid-grammar.ts` | Tách bảng cú pháp tĩnh của Mermaid khỏi chunk parser trong production build. | TypeScript, `vite.config.ts` |
| `src/components/preview/CapturePreviewWindow.tsx` | Hiển thị/sửa text đọc từ con trỏ chuột (AXUIElement/Vision OCR), copy và nhắc quyền OS. | `src/lib/tauri.ts`, `src/lib/types.ts` |
| `src/stores/clipboardStore.ts` | State danh sách, phân trang, filter và thao tác chọn. | `src/lib/tauri.ts`, `src/lib/types.ts` |
| `src/stores/settingsStore.ts` | Đọc/lưu settings và theo dõi trạng thái saving. | `src/lib/tauri.ts` |
| `src/lib/tauri.ts` | Wrapper invoke có kiểu cho các command. | `src/lib/types.ts`, `src-tauri/src/lib.rs` |
| `src-tauri/src/clipboard/monitor.rs` | Phát hiện thay đổi, lọc, phân loại và lưu clipboard. | `src-tauri/src/clipboard/dedup.rs`, `src-tauri/src/clipboard/types.rs`, `src-tauri/src/storage/repository.rs` |
| `src-tauri/src/platform/mod.rs` | Khai báo PlatformBridge, `ScreenCaptureResult` và factory theo OS. | `src-tauri/src/platform/windows.rs`, `src-tauri/src/platform/macos.rs` |
| `src-tauri/src/platform/macos_capture.m` | Đọc text tại con trỏ chuột trên macOS bằng `AXUIElement` (`AXManualAccessibility`) và fallback `ScreenCaptureKit` + `Vision` OCR. | `src-tauri/src/platform/macos.rs`, `src-tauri/build.rs` |
| `src-tauri/src/commands/clipboard.rs` | IPC đọc lịch sử, pin, xóa, ghi clipboard, paste, đọc text tại con trỏ và kiểm tra/mở quyền OS. | `src-tauri/src/platform/mod.rs`, `src-tauri/src/storage/repository.rs` |
| `src-tauri/src/storage/database.rs` | Khởi tạo database, bảng, index và thư mục ảnh. | `src-tauri/src/lib.rs` |
| `src-tauri/src/storage/repository.rs` | Upsert, truy vấn, pin và xóa record. | `src-tauri/src/clipboard/types.rs`, `src-tauri/src/clipboard/dedup.rs` |
| `src-tauri/src/storage/cleanup.rs` | Dọn record và ảnh theo tuổi/số lượng. | `src-tauri/src/settings/manager.rs` |
| `src-tauri/src/settings/manager.rs` | Kiểu settings, giá trị mặc định và JSON trong SQLite. | `src-tauri/src/storage/database.rs` |
| `src-tauri/src/commands/settings.rs` | Mở settings, đổi shortcut, lưu và phát event. | `src-tauri/src/settings/manager.rs`, `src-tauri/src/storage/cleanup.rs` |
| `src-tauri/src/commands/actions.rs` | Tra cứu và thực thi action theo record. | `src-tauri/src/actions/registry.rs` |
| `src-tauri/src/actions/registry.rs` | Định nghĩa trait Action và danh mục action theo loại. | `src-tauri/src/actions/preview_html.rs`, `src-tauri/src/actions/preview_markdown.rs` |

Action `preview_image` trong `src-tauri/src/actions/preview_image.rs` mở bản sao PNG kích thước gốc trong thư mục tạm bằng Preview (macOS) hoặc Paint (Windows). Bản sao có tên riêng mỗi lần mở để người dùng chỉnh sửa độc lập với ảnh lưu trong lịch sử.
