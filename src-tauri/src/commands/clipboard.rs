use crate::clipboard::monitor::ClipboardIgnoreFlag;
use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use crate::platform::create_platform_bridge;
use crate::settings::manager::{load_settings, PasteMode};
use crate::storage::database::Database;
use crate::storage::repository;
use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn get_records(
    db: State<Database>,
    query: Option<String>,
    content_type: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardRecordDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    repository::get_records(
        &conn,
        query.as_deref(),
        content_type.as_deref(),
        limit.unwrap_or(200),
        offset.unwrap_or(0),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_record_by_id(db: State<Database>, id: i64) -> Result<Option<ClipboardRecordDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    repository::get_record_by_id(&conn, id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_records_count(db: State<Database>) -> Result<i64, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    repository::get_total_count(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_pin(
    app: AppHandle,
    db: State<Database>,
    id: i64,
) -> Result<bool, String> {
    let pinned = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        repository::toggle_pin(&conn, id).map_err(|e| e.to_string())?
    };
    let _ = app.emit("clipboard-updated", ());
    Ok(pinned)
}

#[tauri::command]
pub fn delete_record(app: AppHandle, db: State<Database>, id: i64) -> Result<(), String> {
    {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        repository::delete_record(&conn, id).map_err(|e| e.to_string())?;
    }
    let _ = app.emit("clipboard-updated", ());
    Ok(())
}

#[tauri::command]
pub fn clear_history(
    app: AppHandle,
    db: State<Database>,
    include_pinned: Option<bool>,
) -> Result<usize, String> {
    let count = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        repository::clear_history(&conn, include_pinned.unwrap_or(false))
            .map_err(|e| e.to_string())?
    };
    let _ = app.emit("clipboard-updated", ());
    Ok(count)
}

#[tauri::command]
pub fn select_record(
    app: AppHandle,
    db: State<Database>,
    ignore_flag: State<ClipboardIgnoreFlag>,
    id: i64,
    force_copy_only: Option<bool>,
) -> Result<(), String> {
    let (record, settings) = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        let record = repository::get_record_by_id(&conn, id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Record not found".to_string())?;
        let settings = load_settings(&conn).map_err(|e| e.to_string())?;
        (record, settings)
    };

    let should_paste = match force_copy_only {
        Some(true) => false,
        Some(false) => true,
        None => matches!(settings.paste_mode, PasteMode::Paste),
    };

    // Prevent monitor from re-recording our own write
    ignore_flag.0.store(true, Ordering::SeqCst);

    let bridge = create_platform_bridge();

    match record.content_type {
        ContentType::Text => {
            let text = record.content_text.unwrap_or_default();
            let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
            cb.set_text(text).map_err(|e| e.to_string())?;
        }
        ContentType::Image => {
            let path = record
                .content_image_path
                .ok_or_else(|| "Image path missing".to_string())?;
            let img = image::open(&path).map_err(|e| format!("Failed to open image: {}", e))?;
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
            cb.set_image(ImageData {
                width: w as usize,
                height: h as usize,
                bytes: Cow::Owned(rgba.into_raw()),
            })
            .map_err(|e| e.to_string())?;
        }
        ContentType::File => {
            let path = record
                .content_file_path
                .ok_or_else(|| "File path missing".to_string())?;
            if should_paste {
                bridge.write_file_path(&path)?;
            } else {
                let mut cb = Clipboard::new().map_err(|e| e.to_string())?;
                cb.set_text(path).map_err(|e| e.to_string())?;
            }
        }
    }

    // Hide the popup window and restore focus to the previous active application
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }

    if should_paste {
        bridge.restore_frontmost_app();
        // Wait for macOS to finish activating the target app before posting Cmd+V
        std::thread::sleep(std::time::Duration::from_millis(120));
        bridge.simulate_paste()?;
    }

    Ok(())
}

#[tauri::command]
pub fn check_accessibility_permission() -> bool {
    let bridge = create_platform_bridge();
    bridge.has_accessibility_permission()
}

#[tauri::command]
pub fn hide_popup(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}
