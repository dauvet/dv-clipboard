use super::PlatformBridge;

/// Placeholder Windows implementation for future cross-platform Phase 7.
pub struct WindowsBridge;

impl PlatformBridge for WindowsBridge {
    fn get_clipboard_change_count(&self) -> Option<i64> {
        None
    }

    fn is_sensitive_clipboard(&self) -> bool {
        false
    }

    fn read_file_paths(&self) -> Vec<String> {
        Vec::new()
    }

    fn write_file_path(&self, _path: &str) -> Result<(), String> {
        Err("Windows file paste not yet implemented".to_string())
    }

    fn get_active_app_id(&self) -> Option<String> {
        None
    }

    fn capture_frontmost_app(&self) {}

    fn restore_frontmost_app(&self) {}

    fn simulate_paste(&self) -> Result<(), String> {
        Err("Windows paste simulation not yet implemented".to_string())
    }

    fn has_accessibility_permission(&self) -> bool {
        true
    }
}
