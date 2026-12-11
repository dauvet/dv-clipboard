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
pub fn toggle_secure(
    app: AppHandle,
    db: State<Database>,
    id: i64,
) -> Result<bool, String> {
    let secure = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        repository::toggle_secure(&conn, id).map_err(|e| e.to_string())?
    };
    let _ = app.emit("clipboard-updated", ());
    Ok(secure)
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
            let stored_path = record.content_image_path.ok_or("Image path missing")?;
            let path = db.resolve_image_path(&stored_path);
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

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn open_screen_recording_settings() -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        .status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err("Could not open Screen Recording settings.".into()) }
}

#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub fn open_screen_recording_settings() -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn check_accessibility_permission() -> bool {
    let bridge = create_platform_bridge();
    bridge.has_accessibility_permission()
}

#[tauri::command]
pub fn request_accessibility_prompt() -> bool {
    create_platform_bridge().request_accessibility_prompt()
}

#[tauri::command]
pub fn check_screen_recording_permission() -> bool {
    create_platform_bridge().has_screen_recording_permission()
}

#[tauri::command]
pub fn request_screen_recording_permission() -> bool {
    create_platform_bridge().request_screen_recording_permission()
}

pub struct CapturePreviewState(pub std::sync::Mutex<Option<crate::platform::ScreenCaptureResult>>);

#[tauri::command]
pub fn get_capture_preview_data(
    state: State<CapturePreviewState>,
) -> Result<Option<crate::platform::ScreenCaptureResult>, String> {
    let guard = state.0.lock().map_err(|e| e.to_string())?;
    Ok(guard.clone())
}

fn open_or_update_capture_preview(
    app: &AppHandle,
    result: crate::platform::ScreenCaptureResult,
) -> Result<(), String> {
    {
        let state = app.state::<CapturePreviewState>();
        let mut guard = state.0.lock().map_err(|e| e.to_string())?;
        *guard = Some(result.clone());
    }

    if let Some(existing) = app.get_webview_window("capture-preview") {
        let _ = existing.show();
        let _ = existing.set_focus();
        let _ = app.emit_to("capture-preview", "capture-preview-updated", &result);
        return Ok(());
    }

    tauri::WebviewWindowBuilder::new(
        app,
        "capture-preview",
        tauri::WebviewUrl::App("index.html?window=capture-preview".into()),
    )
    .title("Screen Text Capture")
    .inner_size(520.0, 360.0)
    .resizable(true)
    .always_on_top(true)
    .center()
    .build()
    .map_err(|e| format!("Failed to open capture preview window: {}", e))?;

    Ok(())
}

pub fn trigger_capture_copy(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let bridge = create_platform_bridge();
        let Ok(result) = bridge.read_text_at_cursor() else {
            return;
        };

        if let Some(ref text) = result.text {
            let _ = write_clipboard(&app, &*bridge, || set_text(text.clone()));
            let db = app.state::<Database>();
            let hash = crate::clipboard::dedup::hash_text("text", text);
            let record = crate::clipboard::types::NewClipboardRecord {
                content_type: ContentType::Text,
                content_text: Some(text.clone()),
                content_image_thumb: None,
                content_image_path: None,
                content_file_path: None,
                content_hash: hash,
                source_app: result.app_id.clone(),
                content_size: text.len() as i64,
                image_width: None,
                image_height: None,
            };
            if let Ok(conn) = db.conn.lock() {
                if repository::upsert_record(&conn, &record).is_ok() {
                    if let Ok(settings) = load_settings(&conn) {
                        let _ = crate::storage::cleanup::enforce_limits(&conn, &settings);
                    }
                    let _ = app.emit("clipboard-updated", ());
                }
            }
        } else if result.needs_accessibility || result.needs_screen_recording {
            if result.needs_accessibility {
                let _ = bridge.request_accessibility_prompt();
            }
            if result.needs_screen_recording {
                let _ = bridge.request_screen_recording_permission();
            }
            let _ = open_or_update_capture_preview(&app, result);
        }
    });
}

pub fn trigger_capture_preview(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let bridge = create_platform_bridge();
        match bridge.read_text_at_cursor() {
            Ok(result) => {
                if result.needs_accessibility {
                    let _ = bridge.request_accessibility_prompt();
                }
                if result.needs_screen_recording {
                    let _ = bridge.request_screen_recording_permission();
                }
                if let Err(err) = open_or_update_capture_preview(&app, result) {
                    log::error!("Capture preview failed: {err}");
                }
            }
            Err(err) => {
                let _ = open_or_update_capture_preview(
                    &app,
                    crate::platform::ScreenCaptureResult {
                        text: Some(err),
                        source: Some("error".into()),
                        app_id: None,
                        needs_accessibility: false,
                        needs_screen_recording: false,
                    },
                );
            }
        }
    });
}

#[tauri::command]
pub fn hide_popup(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}
