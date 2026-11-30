use crate::clipboard::monitor::ClipboardIgnoreFlag;
use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use crate::platform::{PlatformBridge, create_platform_bridge};
use crate::settings::manager::{load_settings, PasteMode};
use crate::storage::database::Database;
use crate::storage::repository;
use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use tauri::{AppHandle, Emitter, Manager, State};

#[tauri::command]
pub fn get_records(
    db: State<Database>,
    query: Option<String>,
    content_type: Option<String>,
    source_app: Option<String>,
    related_app: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ClipboardRecordDto>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    repository::get_records(
        &conn,
        query.as_deref(),
        content_type.as_deref(),
        source_app.as_deref(),
        related_app.as_deref(),
        limit.unwrap_or(200),
        offset.unwrap_or(0),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_source_apps(db: State<Database>) -> Result<Vec<String>, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    repository::get_source_apps(&conn).map_err(|e| e.to_string())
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
pub async fn select_record(
    app: AppHandle,
    id: i64,
    force_copy_only: Option<bool>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || select_record_blocking(app, id, force_copy_only))
        .await
        .map_err(|err| err.to_string())?
}

fn write_clipboard(
    app: &AppHandle,
    bridge: &dyn PlatformBridge,
    write: impl FnOnce() -> Result<(), String>,
) -> Result<Option<i64>, String> {
    let state = app.state::<ClipboardIgnoreFlag>();
    let mut own_write = state.0.lock().map_err(|err| err.to_string())?;
    let previous_sequence = bridge.get_clipboard_change_count();
    let result = write();
    let current_sequence = bridge.get_clipboard_change_count();
    if current_sequence != previous_sequence {
        *own_write = current_sequence;
    }
    result.map(|()| current_sequence)
}

fn set_text(text: String) -> Result<(), String> {
    Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bridge = create_platform_bridge();
        write_clipboard(&app, &*bridge, || set_text(text)).map(|_| ())
    })
    .await
    .map_err(|err| err.to_string())?
}

fn select_record_blocking(app: AppHandle, id: i64, force_copy_only: Option<bool>) -> Result<(), String> {
    let db = app.state::<Database>();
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

    let bridge = create_platform_bridge();
    let clipboard_sequence = match record.content_type {
        ContentType::Text => write_clipboard(&app, &*bridge, || {
            set_text(record.content_text.unwrap_or_default())
        })?,
        ContentType::Image => {
            let path = record.content_image_path.ok_or("Image path missing")?;
            let rgba = image::open(&path)
                .map_err(|err| format!("Failed to open image: {err}"))?
                .into_rgba8();
            let (width, height) = rgba.dimensions();
            write_clipboard(&app, &*bridge, || {
                Clipboard::new()
                    .and_then(|mut clipboard| clipboard.set_image(ImageData {
                        width: width as usize,
                        height: height as usize,
                        bytes: Cow::Owned(rgba.into_raw()),
                    }))
                    .map_err(|err| err.to_string())
            })?
        }
        ContentType::File => {
            let path = record.content_file_path.ok_or("File path missing")?;
            write_clipboard(&app, &*bridge, || {
                if should_paste {
                    bridge.write_file_path(&path, &app)
                } else {
                    set_text(path)
                }
            })?
        }
    };

    let popup = app.get_webview_window("main");
    // On Windows, restoring focus is more reliable while our popup owns it.
    if cfg!(target_os = "macos") || !should_paste {
        if let Some(win) = &popup {
            let _ = win.hide();
        }
    }

    if should_paste {
        let target = bridge.paste_target_app_id();
        if let Err(err) = bridge.simulate_paste(&app, clipboard_sequence) {
            if cfg!(target_os = "macos") {
                if let Some(win) = popup {
                    let _ = win.show();
                    let _ = win.set_focus();
                }
            }
            return Err(err);
        }
        if let Some(target) = target.filter(|app| !settings.ignored_apps.iter().any(|id| id.eq_ignore_ascii_case(app))) {
            if let Ok(conn) = db.conn.lock() {
                if let Err(err) = conn.execute(
                    "INSERT OR IGNORE INTO paste_apps(app, record_id) SELECT ?1, id FROM clipboard_records WHERE id = ?2",
                    rusqlite::params![target, id],
                ) {
                    log::warn!("Could not save paste destination: {err}");
                }
            }
        }
        if cfg!(target_os = "windows") {
            if let Some(win) = popup {
                let _ = win.hide();
            }
        }
    }

    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopupContext {
    target_app: Option<String>,
    filter_by_app: bool,
}

#[tauri::command]
pub fn get_popup_context() -> PopupContext {
    PopupContext {
        target_app: create_platform_bridge().paste_target_app_id(),
        filter_by_app: crate::FILTER_POPUP_BY_APP.load(std::sync::atomic::Ordering::Acquire),
    }
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("Could not open Accessibility settings.".into()) }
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
