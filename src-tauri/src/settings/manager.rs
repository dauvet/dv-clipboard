use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::{Deserialize, Serialize};
use tauri_plugin_global_shortcut::Shortcut;

const ALL_APPS_HOTKEY: &str = "CmdOrCtrl+Alt+V";
#[cfg(target_os = "macos")]
const DEFAULT_CAPTURE_COPY_HOTKEY: &str = "CmdOrCtrl+Control+Shift+G";
#[cfg(not(target_os = "macos"))]
const DEFAULT_CAPTURE_COPY_HOTKEY: &str = "CmdOrCtrl+Alt+Shift+G";

#[cfg(target_os = "macos")]
const DEFAULT_CAPTURE_PREVIEW_HOTKEY: &str = "CmdOrCtrl+Shift+G";
#[cfg(not(target_os = "macos"))]
const DEFAULT_CAPTURE_PREVIEW_HOTKEY: &str = "Alt+Shift+G";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PasteMode {
    Paste,
    Copy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub max_records: i64,
    pub max_age_days: i64,
    pub hotkey: String,
    #[serde(default)]
    pub all_apps_hotkey: String,
    #[serde(default)]
    pub capture_copy_hotkey: String,
    #[serde(default)]
    pub capture_preview_hotkey: String,
    pub paste_mode: PasteMode,
    pub theme: String,
    pub show_source_app: bool,
    pub show_timestamp: bool,
    #[serde(default)]
    pub html_preview_javascript: bool,
    #[serde(default)]
    pub remember_scroll_position: bool,
    pub ignored_apps: Vec<String>,
    pub image_max_thumb_size: u32,
    pub cleanup_interval_minutes: u64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            max_records: 500,
            max_age_days: 30,
            hotkey: "CmdOrCtrl+Shift+V".to_string(),
            all_apps_hotkey: ALL_APPS_HOTKEY.into(),
            capture_copy_hotkey: DEFAULT_CAPTURE_COPY_HOTKEY.into(),
            capture_preview_hotkey: DEFAULT_CAPTURE_PREVIEW_HOTKEY.into(),
            paste_mode: PasteMode::Paste,
            theme: "system".to_string(),
            show_source_app: true,
            show_timestamp: true,
            html_preview_javascript: false,
            remember_scroll_position: false,
            ignored_apps: Vec::new(),
            image_max_thumb_size: 200,
            cleanup_interval_minutes: 60,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_settings_keep_their_values_and_default_preview_javascript_to_off() {
        let original = AppSettings {
            hotkey: "CmdOrCtrl+Alt+V".into(),
            max_records: 200,
            ..AppSettings::default()
        };
        let mut json = serde_json::to_value(&original).unwrap();
        json.as_object_mut()
            .unwrap()
            .remove("htmlPreviewJavascript");
        json.as_object_mut()
            .unwrap()
            .remove("rememberScrollPosition");
        json.as_object_mut().unwrap().remove("allAppsHotkey");

        let settings = settings_from_json(&json.to_string());
        assert!(!settings.html_preview_javascript);
        assert!(!settings.remember_scroll_position);
        assert_eq!(settings.hotkey, original.hotkey);
        assert_eq!(settings.max_records, original.max_records);
        assert_ne!(
            settings.hotkey.parse::<Shortcut>().unwrap().id(),
            settings.all_apps_hotkey.parse::<Shortcut>().unwrap().id(),
        );

        let settings = AppSettings::default();
        let saved = settings_from_json(&serde_json::to_string(&settings).unwrap());
        assert_eq!(saved.hotkey, settings.hotkey);
        assert_eq!(saved.all_apps_hotkey, settings.all_apps_hotkey);
    }
}

const SETTINGS_KEY: &str = "app_settings";

fn settings_from_json(json: &str) -> AppSettings {
    let mut settings: AppSettings = serde_json::from_str(json).unwrap_or_default();
    if settings.all_apps_hotkey.is_empty() {
        let default = ALL_APPS_HOTKEY.parse::<Shortcut>().ok();
        settings.all_apps_hotkey = if settings.hotkey.parse::<Shortcut>().ok() == default {
            "CmdOrCtrl+Alt+Shift+V".into()
        } else {
            ALL_APPS_HOTKEY.into()
        };
    }
    if settings.capture_copy_hotkey.is_empty() {
        settings.capture_copy_hotkey = DEFAULT_CAPTURE_COPY_HOTKEY.into();
    }
    if settings.capture_preview_hotkey.is_empty() {
        settings.capture_preview_hotkey = DEFAULT_CAPTURE_PREVIEW_HOTKEY.into();
    }
    settings
}

pub fn load_settings(conn: &Connection) -> Result<AppSettings> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![SETTINGS_KEY],
            |r| r.get(0),
        )
        .optional()?;

    match raw {
        Some(json) => Ok(settings_from_json(&json)),
        None => {
            let defaults = AppSettings::default();
            save_settings(conn, &defaults)?;
            Ok(defaults)
        }
    }
}

pub fn save_settings(conn: &Connection, settings: &AppSettings) -> Result<()> {
    let json = serde_json::to_string(settings).unwrap_or_else(|_| "{}".to_string());
    conn.execute(
        "INSERT INTO settings (key, value, updated_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         ON CONFLICT(key) DO UPDATE SET
            value = excluded.value,
            updated_at = excluded.updated_at",
        params![SETTINGS_KEY, json],
    )?;
    Ok(())
}
