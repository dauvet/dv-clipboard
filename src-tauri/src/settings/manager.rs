use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};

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
    pub paste_mode: PasteMode,
    pub theme: String,
    pub show_source_app: bool,
    pub show_timestamp: bool,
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
            paste_mode: PasteMode::Paste,
            theme: "system".to_string(),
            show_source_app: true,
            show_timestamp: true,
            ignored_apps: Vec::new(),
            image_max_thumb_size: 200,
            cleanup_interval_minutes: 60,
        }
    }
}

const SETTINGS_KEY: &str = "app_settings";

pub fn load_settings(conn: &Connection) -> Result<AppSettings> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![SETTINGS_KEY],
            |r| r.get(0),
        )
        .optional()?;

    match raw {
        Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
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
