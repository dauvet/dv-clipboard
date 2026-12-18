use super::registry::Action;
use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub struct PreviewJsonAction;

impl Action for PreviewJsonAction {
    fn id(&self) -> &'static str {
        "preview_json"
    }

    fn label(&self) -> &'static str {
        "Preview JSON"
    }

    fn icon(&self) -> &'static str {
        "braces"
    }

    fn description(&self) -> &'static str {
        "Open a lightweight window rendering this text as JSON"
    }

    fn supports(&self, content_type: ContentType) -> bool {
        content_type == ContentType::Text
    }

    fn execute(&self, record: &ClipboardRecordDto, app: &AppHandle) -> Result<(), String> {
        let label = format!("preview-json-{}", record.id);

        if let Some(existing) = app.get_webview_window(&label) {
            let _ = existing.show();
            let _ = existing.set_focus();
            return Ok(());
        }

        let url = format!("index.html?window=preview&mode=json&id={}", record.id);
        WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
            .title(format!("JSON Preview — #{}", record.id))
            .inner_size(940.0, 680.0)
            .min_inner_size(480.0, 360.0)
            .resizable(true)
            .center()
            .build()
            .map_err(|e| format!("Failed to open JSON preview window: {}", e))?;

        Ok(())
    }
}
