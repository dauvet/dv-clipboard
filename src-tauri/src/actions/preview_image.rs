use super::registry::Action;
use crate::clipboard::types::{ClipboardRecordDto, ContentType};
use crate::storage::database::Database;
use std::{fs::File, io, path::Path, process::Command};
use tauri::{AppHandle, Manager};

pub struct PreviewImageAction;

impl Action for PreviewImageAction {
    fn id(&self) -> &'static str {
        "preview_image"
    }

    fn label(&self) -> &'static str {
        "Preview"
    }

    fn icon(&self) -> &'static str {
        "pencil"
    }

    fn description(&self) -> &'static str {
        "Open an editable copy in the system image editor"
    }

    fn supports(&self, content_type: ContentType) -> bool {
        content_type == ContentType::Image
    }

    fn execute(&self, record: &ClipboardRecordDto, app: &AppHandle) -> Result<(), String> {
        let source = record
            .content_image_path
            .as_ref()
            .ok_or("Image path missing")?;
        let mut source = File::open(app.state::<Database>().resolve_image_path(source))
            .map_err(|e| format!("Could not read clipboard image: {e}"))?;
        let mut copy = tempfile::Builder::new()
            .prefix("DV-Clipboard-")
            .suffix(".png")
            .tempfile()
            .map_err(|e| e.to_string())?;
        io::copy(&mut source, copy.as_file_mut()).map_err(|e| e.to_string())?;
        // Close the writable handle before the external editor opens the PNG.
        let path = copy.into_temp_path().keep().map_err(|e| e.to_string())?;
        if let Err(error) = open_editor(&path) {
            let _ = std::fs::remove_file(path);
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn open_editor(path: &Path) -> Result<(), String> {
    let output = Command::new("/usr/bin/open")
        .args(["-b", "com.apple.Preview"])
        .arg(path)
        .output()
        .map_err(|e| format!("Could not start Preview: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Could not open image in Preview: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn open_editor(path: &Path) -> Result<(), String> {
    let windows = std::env::var_os("SystemRoot").ok_or("Windows system directory missing")?;
    Command::new(Path::new(&windows).join("System32").join("mspaint.exe"))
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open image in Microsoft Paint: {e}"))
}
