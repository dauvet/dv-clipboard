# Quy ước quan sát trong repo

| Chủ đề | Mẫu đang dùng | Ví dụ trong repo |
|---|---|---|
| Naming | File component và tên component dùng PascalCase. Store đặt tên camelCase, hook có dạng `use…Store`. Rust dùng snake_case cho module/hàm, PascalCase cho struct/trait. | `src/components/popup/ClipboardItem.tsx`, `src/stores/clipboardStore.ts`, `src-tauri/src/platform/mod.rs` |
| Tổ chức | UI nhóm theo popup/settings/preview. Rust khai báo module qua `mod.rs`, ghép dependency tại `run()`, chọn bridge bằng `#[cfg(target_os = …)]`. | `src/App.tsx`, `src-tauri/src/lib.rs`, `src-tauri/src/platform/mod.rs` |
| Hợp đồng IPC | UI gọi wrapper camelCase như `api.getRecords`, wrapper invoke tên snake_case như `get_records`. DTO và settings dùng Serde camelCase, ContentType serialize thành `text/image/file`. | `src/lib/tauri.ts`, `src/lib/types.ts`, `src-tauri/src/clipboard/types.rs`, `src-tauri/src/commands/clipboard.rs` |
| State UI | Zustand giữ records, filter, selection và settings. Search debounce 100 ms, request ID loại phản hồi cũ, trang 60 mục và lấy dư một mục để biết còn trang. Re-fetch giữ selection theo record ID nếu còn. State riêng của preview dùng React hooks. | `src/stores/clipboardStore.ts`, `src/stores/settingsStore.ts`, `src/components/preview/PreviewWindow.tsx` |
| State native | Tauri managed state cho DB, registry và sequence tự ghi. Connection nằm sau mutex. `select_record` và `copy_text` dùng `spawn_blocking`. Mutex đánh dấu sequence bao quanh lần ghi clipboard. | `src-tauri/src/lib.rs`, `src-tauri/src/commands/clipboard.rs` |
| Settings | Một JSON dưới key `app_settings`. Khi thiếu key, tạo và lưu default. Deserialize lỗi thì dùng default. Field `html_preview_javascript` có `#[serde(default)]` để đọc JSON cũ. | `src-tauri/src/settings/manager.rs` |
| Lỗi và log | Repository trả `rusqlite::Result`. Command thường đổi lỗi thành `Result<T, String>` qua `map_err` và `?`. Init DB dùng `expect`. Monitor bỏ qua một số lỗi đọc hoặc ghi cảnh báo qua `log::warn!`. Hotkey startup lỗi dùng `log::error!`. | `src-tauri/src/storage/repository.rs`, `src-tauri/src/commands/clipboard.rs`, `src-tauri/src/clipboard/monitor.rs`, `src-tauri/src/lib.rs` |
| Lỗi UI | Clipboard store giữ `String(err)` cho thao tác người dùng. Tải danh sách action lỗi ghi `console.error`. Settings store reset `saving` rồi ném lại lỗi lưu. | `src/stores/clipboardStore.ts`, `src/stores/settingsStore.ts` |
| Test | Rust unit test cùng module trong `#[cfg(test)] mod tests`, tên mô tả hành vi. Có SQLite in-memory cho query, test hình học popup, settings cũ và registry. Test clipboard Windows `#[ignore]` cần desktop tương tác và thay nội dung clipboard. | `src-tauri/src/storage/repository.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/settings/manager.rs`, `src-tauri/src/actions/registry.rs`, `src-tauri/src/platform/windows.rs` |

Frontend test runner và lint command riêng: [TBD / Chưa xác định]. `package.json` có build chạy `tsc && vite build`. `README.md` có checklist kiểm thử thủ công theo OS.

Windows có regression test trong `src-tauri/src/clipboard/monitor/burst_test.rs`. Test mặc định giữ khóa SQLite trong lúc xếp hàng text. Test `windows_burst_reaches_sqlite_in_order` dùng clipboard của window station riêng, cần quyền tạo station và chạy riêng bằng `--ignored`.
