## Project Snapshot

DV-Clipboard là ứng dụng khay hệ thống cho Windows và macOS, lưu lịch sử văn bản, ảnh và đường dẫn file trên máy.
React chạy trong WebView của Tauri 2. Rust theo dõi clipboard, quản lý SQLite và gửi thao tác paste tới ứng dụng đích.

## Essential Commands

Chạy từ thư mục gốc. Script npm nằm trong `package.json`, lệnh theo nền tảng và yêu cầu toolchain nằm trong `README.md`.

| Mục đích | Lệnh |
|---|---|
| Install | `npm ci` |
| Dev desktop | `npm run tauri -- dev` |
| Dev giao diện Vite | `npm run dev` (IPC cần Tauri) |
| Kiểm tra TypeScript và build giao diện | `npm run build` |
| Build Windows x64 portable | `npm run tauri -- build --target x86_64-pc-windows-msvc` |
| Build macOS app | `npm run tauri -- build --bundles app` |
| Test Rust | `cargo test --locked --manifest-path src-tauri/Cargo.toml` |
| Lint | [TBD / Chưa xác định] Chưa có script lint riêng. Các kiểm tra strict/unused nằm trong `tsconfig.json`. |

## Context Map

| Đọc khi | Tài liệu |
|---|---|
| Cần hiểu khởi động, luồng capture/paste/preview hoặc quyền OS | [ARCHITECTURE.md](docs/ai-context/ARCHITECTURE.md) |
| Cần tìm module sở hữu hành vi và các file liên quan | [MODULE_MAP.md](docs/ai-context/MODULE_MAP.md) |
| Thêm IPC, sửa state, xử lý lỗi hoặc viết test | [CONVENTIONS.md](docs/ai-context/CONVENTIONS.md) |
| Sửa schema, dedup, retention, focus, hotkey hoặc preview | [DECISIONS.md](docs/ai-context/DECISIONS.md) |

## Hard Rules

- Khi đổi IPC, đồng bộ command Rust, danh sách `generate_handler!`, wrapper TypeScript và kiểu dữ liệu qua biên.
- Khi sửa capture, giữ bộ lọc clipboard nhạy cảm, ignored apps và cơ chế bỏ qua sequence do app tự ghi.
- Bảo toàn bản ghi pin khi dọn tự động. Giữ tương thích hash ảnh cũ và settings đã lưu.
- Khi sửa paste, giữ đích đã capture trước khi popup lấy focus và hành vi copy-only cho đường dẫn file.
- Khi sửa preview, giữ bước sanitize Markdown và sandbox của iframe HTML. JavaScript cho HTML mặc định tắt.

## Living Context Protocol

> *"Sau khi hoàn thành bất kỳ thay đổi lớn nào về kiến trúc, thêm/xóa module, đổi data schema, thêm dependency quan trọng hoặc thay đổi quy ước code, AI Agent PHẢI chủ động đề xuất và cập nhật lại các file tương ứng trong `docs/ai-context/` trước khi kết thúc task."*
