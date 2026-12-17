use crate::PopupHotkeys;
use crate::settings::manager::{AppSettings, load_settings, save_settings};
use crate::storage::cleanup::enforce_limits;
use crate::storage::database::Database;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

#[tauri::command]
pub async fn get_run_at_login(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.autolaunch().is_enabled().map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub async fn set_run_at_login(app: AppHandle, enabled: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let startup = app.autolaunch();
        if enabled {
            startup.enable()
        } else {
            startup.disable()
        }
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
pub fn get_settings(db: State<Database>) -> Result<AppSettings, String> {
    let conn = db.conn.lock().map_err(|e| e.to_string())?;
    load_settings(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    new_settings: AppSettings,
) -> Result<AppSettings, String> {
    tauri::async_runtime::spawn_blocking(move || save_and_register(&app, new_settings))
        .await
        .map_err(|err| err.to_string())?
}

fn save_and_register(app: &AppHandle, new_settings: AppSettings) -> Result<AppSettings, String> {
    static UPDATE_SETTINGS: Mutex<()> = Mutex::new(());
    let _update = UPDATE_SETTINGS.lock().map_err(|err| err.to_string())?;
    let db = app.state::<Database>();
    let bindings = app.state::<PopupHotkeys>();
    let old = *bindings.0.lock().unwrap_or_else(|err| err.into_inner());
    let desired = [
        new_settings
            .hotkey
            .parse::<Shortcut>()
            .map_err(|err| format!("Invalid Focused app shortcut: {err}"))?,
        new_settings
            .all_apps_hotkey
            .parse::<Shortcut>()
            .map_err(|err| format!("Invalid All apps shortcut: {err}"))?,
        new_settings
            .capture_copy_hotkey
            .parse::<Shortcut>()
            .map_err(|err| format!("Invalid Capture & Copy shortcut: {err}"))?,
        new_settings
            .capture_preview_hotkey
            .parse::<Shortcut>()
            .map_err(|err| format!("Invalid Capture & Preview shortcut: {err}"))?,
    ];
    for i in 0..desired.len() {
        for j in (i + 1)..desired.len() {
            if desired[i].id() == desired[j].id() {
                return Err("All global shortcuts must be unique.".into());
            }
        }
    }

    let shortcuts = app.global_shortcut();
    let mut added = Vec::new();
    let saved = (|| {
        for shortcut in desired {
            if !shortcuts.is_registered(shortcut) {
                shortcuts
                    .register(shortcut)
                    .map_err(|err| format!("Could not register {shortcut}: {err}"))?;
                added.push(shortcut);
            }
        }
        let conn = db.conn.lock().map_err(|err| err.to_string())?;
        let ignored = app.state::<crate::clipboard::monitor::IgnoredApps>();
        let mut apps = ignored.0.lock().map_err(|err| err.to_string())?;
        save_settings(&conn, &new_settings).map_err(|err| err.to_string())?;
        apps.clone_from(&new_settings.ignored_apps);
        drop(apps);
        *bindings.0.lock().unwrap_or_else(|err| err.into_inner()) = desired.map(Some);
        if let Err(err) = enforce_limits(&conn, &new_settings) {
            log::warn!("Could not enforce clipboard history limits: {err}");
        }
        Ok::<(), String>(())
    })();
    if let Err(err) = saved {
        for shortcut in added {
            let _ = shortcuts.unregister(shortcut);
        }
        return Err(err);
    }
    for shortcut in old.into_iter().flatten() {
        if !desired.contains(&shortcut) && shortcuts.is_registered(shortcut) {
            if let Err(err) = shortcuts.unregister(shortcut) {
                log::warn!("Could not unregister {shortcut}: {err}");
            }
        }
    }

    let _ = app.emit("settings-updated", &new_settings);
    let _ = app.emit("clipboard-updated", ());
    Ok(new_settings)
}

#[tauri::command]
pub async fn open_settings_window(app: AppHandle) -> Result<(), String> {
    // WebView2 creation needs the Windows UI thread to keep pumping messages.
    tauri::async_runtime::spawn_blocking(move || show_settings_window(&app))
        .await
        .map_err(|err| err.to_string())?
}

fn show_settings_window(app: &AppHandle) -> Result<(), String> {
    static OPEN_SETTINGS: Mutex<()> = Mutex::new(());
    let _open = OPEN_SETTINGS.lock().map_err(|err| err.to_string())?;
    if let Some(existing) = app.get_webview_window("settings") {
        existing.show().map_err(|err| err.to_string())?;
        return existing.set_focus().map_err(|err| err.to_string());
    }

    WebviewWindowBuilder::new(
        app,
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
