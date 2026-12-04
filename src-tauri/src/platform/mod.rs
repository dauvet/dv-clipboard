#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenCaptureResult {
    pub text: Option<String>,
    /// "accessibility" or "ocr"
    pub source: Option<String>,
    pub app_id: Option<String>,
    pub needs_accessibility: bool,
    pub needs_screen_recording: bool,
}

pub trait PlatformBridge: Send + Sync {
    /// Returns an OS-level change counter so we can skip reading clipboard data if unchanged.
    fn get_clipboard_change_count(&self) -> Option<i64>;

    /// Returns true if the current pasteboard contains transient/concealed/auto-generated markers
    /// (e.g., from password managers like 1Password, Bitwarden).
    /// None means that the clipboard was busy and the privacy check must be retried.
    #[cfg(target_os = "macos")]
    fn is_sensitive_clipboard(&self) -> Option<bool>;

    /// Reads copied file paths from the OS pasteboard (returns full paths).
    #[cfg(target_os = "macos")]
    fn read_file_paths(&self) -> Vec<String>;

    /// Writes a file path back to the OS pasteboard.
    fn write_file_path(&self, path: &str, app: &tauri::AppHandle) -> Result<(), String>;

    /// Returns the bundle ID / process name of the currently active frontmost application.
    fn get_active_app_id(&self) -> Option<String>;

    /// Returns the foreground process independently of the clipboard owner.
    fn foreground_app_pid(&self) -> Option<u32>;

    /// Captures the paste target and returns a point inside its monitor for Tauri's lookup.
    fn capture_frontmost_app(&self, from_tray: bool) -> Option<(f64, f64)>;

    fn paste_target_app_id(&self) -> Option<String>;

    /// Restores the captured application and sends the system paste keystroke.
    fn simulate_paste(&self, app: &tauri::AppHandle, expected_sequence: Option<i64>) -> Result<(), String>;

    /// Checks whether accessibility permissions are granted (macOS only; always true on Windows).
    fn has_accessibility_permission(&self) -> bool;

    /// Triggers the native OS accessibility permission prompt if not yet granted.
    fn request_accessibility_prompt(&self) -> bool;

    /// Checks whether screen recording permission is granted (macOS only; always true on Windows).
    fn has_screen_recording_permission(&self) -> bool;

    /// Requests screen recording permission (macOS only; always true on Windows).
    fn request_screen_recording_permission(&self) -> bool;

    /// Reads text at the current mouse cursor via Accessibility API, falling back to OCR.
    fn read_text_at_cursor(&self) -> Result<ScreenCaptureResult, String>;
}

pub fn create_platform_bridge() -> Box<dyn PlatformBridge> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOSBridge)
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsBridge)
    }
}
