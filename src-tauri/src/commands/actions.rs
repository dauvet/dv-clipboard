use crate::actions::registry::{ActionInfo, ActionRegistry};
use crate::clipboard::types::ContentType;
use crate::storage::database::Database;
use crate::storage::repository;
use std::sync::Mutex;
use tauri::{AppHandle, State};

pub struct ActionRegistryState(pub Mutex<ActionRegistry>);

#[tauri::command]
pub fn get_actions_for_type(
    registry: State<ActionRegistryState>,
    content_type: ContentType,
) -> Result<Vec<ActionInfo>, String> {
    let reg = registry.0.lock().map_err(|e| e.to_string())?;
    Ok(reg.get_actions_for(content_type))
}

#[tauri::command]
pub fn execute_action(
    app: AppHandle,
    db: State<Database>,
    registry: State<ActionRegistryState>,
    action_id: String,
    record_id: i64,
) -> Result<(), String> {
    let record = {
        let conn = db.conn.lock().map_err(|e| e.to_string())?;
        repository::get_record_by_id(&conn, record_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Record not found".to_string())?
    };

    let reg = registry.0.lock().map_err(|e| e.to_string())?;
    reg.execute(&action_id, &record, &app)
}
