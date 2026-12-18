use crate::actions::registry::{ActionInfo, ActionRegistry};
use crate::clipboard::types::ContentType;
use crate::storage::database::Database;
use crate::storage::repository;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub fn get_actions_for_type(
    registry: State<ActionRegistry>,
    content_type: ContentType,
) -> Result<Vec<ActionInfo>, String> {
    Ok(registry.get_actions_for(content_type))
}

#[tauri::command]
pub async fn execute_action(
    app: AppHandle,
    action_id: String,
    record_id: i64,
) -> Result<(), String> {
    // WebView2 needs the UI thread to pump messages while a window is created.
    tauri::async_runtime::spawn_blocking(move || {
        let record = {
            let db = app.state::<Database>();
            let conn = db.conn.lock().map_err(|e| e.to_string())?;
            repository::get_record_by_id(&conn, record_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Record not found".to_string())?
        };

        // Serialize lookup + creation on workers only, including rapid double clicks.
        static EXECUTE: Mutex<()> = Mutex::new(());
        let _guard = EXECUTE.lock().map_err(|e| e.to_string())?;
        app.state::<ActionRegistry>()
            .execute(&action_id, &record, &app)
    })
    .await
    .map_err(|e| e.to_string())?
}
