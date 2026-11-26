use crate::register_popup_hotkey;
use crate::settings::manager::{load_settings, save_settings, AppSettings};
use crate::storage::cleanup::enforce_limits;
use crate::storage::database::Database;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

#[tauri::command]
pub fn get_settings(db: State<Database>) -> Result<AppSettings, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    load_settings(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    db: State<Database>,
    new_settings: AppSettings,
) -> Result<AppSettings, String> {
    let old_hotkey = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        let old = load_settings(&conn).map_err(|e| e.to_string())?;
        save_settings(&conn, &new_settings).map_err(|e| e.to_string())?;
        let _ = enforce_limits(&conn, &new_settings);
        old.hotkey
    };

    if old_hotkey != new_settings.hotkey {
        let _ = app.global_shortcut().unregister_all();
        if let Err(err) = register_popup_hotkey(&app, &new_settings.hotkey) {
            // Rollback to old hotkey if new hotkey failed to register
            let _ = register_popup_hotkey(&app, &old_hotkey);
            let mut rollback = new_settings;
            rollback.hotkey = old_hotkey;
            if let Ok(conn) = db.conn.lock() {
                let _ = save_settings(&conn, &rollback);
            }
            return Err(err);
        }
    }

    let _ = app.emit("settings-updated", &new_settings);
    let _ = app.emit("clipboard-updated", ());
    Ok(new_settings)
}

#[tauri::command]
pub fn open_settings_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("settings") {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(
        &app,
        "settings",
        WebviewUrl::App("index.html?window=settings".into()),
    )
    .title("DV-Clipboard Settings")
    .inner_size(620.0, 520.0)
    .resizable(true)
    .center()
    .build()
    .map_err(|e| format!("Failed to open settings window: {}", e))?;

    Ok(())
}
