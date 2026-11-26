use super::registry::Action;
use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub struct PreviewHtmlAction;

impl Action for PreviewHtmlAction {
    fn id(&self) -> &'static str {
        "preview_html"
    }

    fn label(&self) -> &'static str {
        "Preview HTML"
    }

    fn icon(&self) -> &'static str {
        "code"
    }

    fn description(&self) -> &'static str {
        "Open a lightweight window rendering this text as HTML"
    }

    fn supports(&self, content_type: ContentType) -> bool {
        content_type == ContentType::Text
    }

    fn execute(&self, record: &ClipboardRecordDto, app: &AppHandle) -> Result<(), String> {
        let label = format!("preview-html-{}", record.id);

        if let Some(existing) = app.get_webview_window(&label) {
            let _ = existing.show();
            let _ = existing.set_focus();
            return Ok(());
        }

        let url = format!("index.html?window=preview&mode=html&id={}", record.id);
        WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
            .title(format!("HTML Preview — #{}", record.id))
            .inner_size(760.0, 560.0)
            .resizable(true)
            .center()
            .build()
            .map_err(|e| format!("Failed to open HTML preview window: {}", e))?;

        Ok(())
    }
}
