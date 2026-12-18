use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionInfo {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub description: String,
}

pub trait Action: Send + Sync {
    fn id(&self) -> &'static str;
    fn label(&self) -> &'static str;
    fn icon(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn supports(&self, content_type: ContentType) -> bool;
    fn execute(&self, record: &ClipboardRecordDto, app: &AppHandle) -> Result<(), String>;
}

pub struct ActionRegistry {
    actions: HashMap<String, Box<dyn Action>>,
    order: Vec<String>,
}

impl ActionRegistry {
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub fn register(&mut self, action: Box<dyn Action>) {
        let id = action.id().to_string();
        if !self.actions.contains_key(&id) {
            self.order.push(id.clone());
        }
        self.actions.insert(id, action);
    }

    pub fn get_actions_for(&self, content_type: ContentType) -> Vec<ActionInfo> {
        self.order
            .iter()
            .filter_map(|id| self.actions.get(id))
            .filter(|a| a.supports(content_type))
            .map(|a| ActionInfo {
                id: a.id().to_string(),
                label: a.label().to_string(),
                icon: a.icon().to_string(),
                description: a.description().to_string(),
            })
            .collect()
    }

    pub fn execute(
        &self,
        action_id: &str,
        record: &ClipboardRecordDto,
        app: &AppHandle,
    ) -> Result<(), String> {
        let action = self
            .actions
            .get(action_id)
            .ok_or_else(|| format!("Unknown action: {}", action_id))?;

        if !action.supports(record.content_type) {
            return Err(format!(
                "Action '{}' does not support {:?}",
                action_id, record.content_type
            ));
        }

        action.execute(record, app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::preview_html::PreviewHtmlAction;
    use crate::actions::preview_json::PreviewJsonAction;
    use crate::actions::preview_markdown::PreviewMarkdownAction;

    #[test]
    fn preview_actions_only_support_text() {
        let mut reg = ActionRegistry::new();
        reg.register(Box::new(PreviewHtmlAction));
        reg.register(Box::new(PreviewMarkdownAction));
        reg.register(Box::new(PreviewJsonAction));

        let text_actions = reg.get_actions_for(ContentType::Text);
        assert_eq!(text_actions.len(), 3);
        assert_eq!(text_actions[0].id, "preview_html");
        assert_eq!(text_actions[1].id, "preview_markdown");
        assert_eq!(text_actions[2].id, "preview_json");

        assert!(reg.get_actions_for(ContentType::Image).is_empty());
        assert!(reg.get_actions_for(ContentType::File).is_empty());
    }
}
