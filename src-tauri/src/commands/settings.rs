use crate::register_popup_hotkey;
use crate::settings::manager::{load_settings, save_settings, AppSettings};
use crate::storage::cleanup::enforce_limits;
use crate::storage::database::Database;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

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
    let old_hotkey = get_settings(db.clone())?.hotkey;
    let old_shortcut = old_hotkey.parse::<Shortcut>().ok();
    let new_shortcut = new_settings.hotkey.parse::<Shortcut>()
        .map_err(|err| format!("Invalid shortcut: {err}"))?;
    let shortcuts = app.global_shortcut();
    let already_registered = old_shortcut.is_some_and(|old| {
        old.id() == new_shortcut.id() && shortcuts.is_registered(old)
    });
    if !already_registered {
        register_popup_hotkey(&app, &new_settings.hotkey)?;
    }

    let saved = (|| {
        let conn = db.conn.lock().map_err(|err| err.to_string())?;
        save_settings(&conn, &new_settings).map_err(|err| err.to_string())?;
        if let Err(err) = enforce_limits(&conn, &new_settings) {
            log::warn!("Could not enforce clipboard history limits: {err}");
        }
        Ok::<(), String>(())
    })();
    if let Err(err) = saved {
        if !already_registered {
            let _ = shortcuts.unregister(new_shortcut);
        }
        return Err(err);
    }
    if let Some(old) = old_shortcut.filter(|old| old.id() != new_shortcut.id()) {
        let _ = shortcuts.unregister(old);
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
