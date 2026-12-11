use super::PlatformBridge;
use core_foundation::{
    base::{CFType, TCFType},
    dictionary::CFDictionary,
    number::CFNumber,
};
use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGKeyCode};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::CGRect;
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer,
    kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
};
use objc2::{MainThreadMarker, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSApplicationActivationOptions, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL,
    NSPasteboardTypeString, NSRunningApplication, NSWindow, NSWindowCollectionBehavior, NSWorkspace,
};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::sync::atomic::{AtomicI32, Ordering};

pub struct MacOSBridge;

// Virtual keycode for 'V' on macOS US keyboard layout
const KVK_ANSI_V: CGKeyCode = 9;

// Stores the PID of the frontmost app before DV-Clipboard popup steals focus
static PREVIOUS_APP_PID: AtomicI32 = AtomicI32::new(0);

pub(crate) fn configure_popup_spaces(
    window: &tauri::WebviewWindow,
    _main_thread: MainThreadMarker,
) -> tauri::Result<()> {
    let native = window.ns_window()?.cast::<NSWindow>();
    // Tauri owns the live NSWindow and this setup runs before it is shown.
    unsafe {
        let window = &*native;
        let mut behavior = window.collectionBehavior();
        behavior.remove(
            NSWindowCollectionBehavior::MoveToActiveSpace
                | NSWindowCollectionBehavior::FullScreenPrimary
                | NSWindowCollectionBehavior::FullScreenNone,
        );
        behavior.insert(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        if objc2::available!(macos = 13.0) {
            behavior.remove(
                NSWindowCollectionBehavior::Primary | NSWindowCollectionBehavior::Auxiliary,
            );
            behavior.insert(NSWindowCollectionBehavior::CanJoinAllApplications);
        }
        window.setCollectionBehavior(behavior);
    }
    Ok(())
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

unsafe extern "C" {
    fn dv_has_screen_recording_permission() -> bool;
    fn dv_request_screen_recording_permission() -> bool;
    fn dv_request_accessibility_prompt() -> bool;
    fn dv_free_cstr(ptr: *mut std::ffi::c_char);
    fn dv_read_text_at_cursor(
        out_text: *mut *mut std::ffi::c_char,
        out_source: *mut *mut std::ffi::c_char,
        out_app_id: *mut *mut std::ffi::c_char,
        out_needs_accessibility: *mut bool,
        out_needs_screen_recording: *mut bool,
    );
}

unsafe fn take_cstr(ptr: *mut std::ffi::c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let s = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned();
    unsafe { dv_free_cstr(ptr) };
    Some(s)
}

fn front_window_monitor_point(pid: i32) -> Option<(f64, f64)> {
    let windows = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    let bounds = windows.iter().find_map(|window| {
        let window = unsafe { CFType::wrap_under_get_rule(*window) }.downcast::<CFDictionary>()?;
        let property = |key| {
            let value = window.find(key)?;
            Some(unsafe { CFType::wrap_under_get_rule(*value) })
        };
        let owner = property(unsafe { kCGWindowOwnerPID }.cast())?
            .downcast::<CFNumber>()?
            .to_i32()?;
        let layer = property(unsafe { kCGWindowLayer }.cast())?
            .downcast::<CFNumber>()?
            .to_i32()?;
        if owner != pid || layer != 0 {
            return None;
        }
        let bounds = property(unsafe { kCGWindowBounds }.cast())?.downcast::<CFDictionary>()?;
        CGRect::from_dict_representation(&bounds).filter(|bounds| !bounds.is_empty())
    })?;

    let (_, screen) = CGDisplay::active_displays()
        .ok()?
        .into_iter()
        .map(|id| CGDisplay::new(id).bounds())
        .filter_map(|screen| {
            let width = (bounds.origin.x + bounds.size.width)
                .min(screen.origin.x + screen.size.width)
                - bounds.origin.x.max(screen.origin.x);
            let height = (bounds.origin.y + bounds.size.height)
                .min(screen.origin.y + screen.size.height)
                - bounds.origin.y.max(screen.origin.y);
            (width > 0.0 && height > 0.0).then_some((width * height, screen))
        })
        .max_by(|(a, _), (b, _)| a.total_cmp(b))?;
    Some((
        screen.origin.x + screen.size.width / 2.0,
        screen.origin.y + screen.size.height / 2.0,
    ))
}

fn file_pasteboard_item(path: &str) -> Result<Retained<NSPasteboardItem>, String> {
    let item = NSPasteboardItem::new();
    let path = NSString::from_str(path);
    let string_type = unsafe { NSPasteboardTypeString };
    if !item.setString_forType(&path, string_type) {
        return Err("Failed to set plain-text file path".to_string());
    }

    let url = NSURL::fileURLWithPath(&path)
        .absoluteString()
        .ok_or_else(|| "Failed to create file URL".to_string())?;
    let file_url_type = unsafe { NSPasteboardTypeFileURL };
    if !item.setString_forType(&url, file_url_type) {
        return Err("Failed to set file URL".to_string());
    }

    Ok(item)
}

impl PlatformBridge for MacOSBridge {
    fn get_clipboard_change_count(&self) -> Option<i64> {
        let pasteboard = NSPasteboard::generalPasteboard();
        Some(pasteboard.changeCount() as i64)
    }

    fn is_sensitive_clipboard(&self) -> Option<bool> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let Some(types) = pasteboard.types() else {
            return Some(false);
        };

        let sensitive_markers = [
            "org.nspasteboard.TransientType",
            "org.nspasteboard.ConcealedType",
            "org.nspasteboard.AutoGeneratedType",
            "com.agilebits.onepassword",
        ];

        for marker in sensitive_markers {
            let ns_marker = NSString::from_str(marker);
            if types.containsObject(&ns_marker) {
                return Some(true);
            }
        }
        Some(false)
    }

    fn read_file_paths(&self) -> Vec<String> {
        let pasteboard = NSPasteboard::generalPasteboard();
        let mut paths = Vec::new();

        let Some(items) = pasteboard.pasteboardItems() else {
            return paths;
        };

        let file_url_type = unsafe { NSPasteboardTypeFileURL };
        for item in items.iter() {
            if let Some(url_str) = item.stringForType(file_url_type) {
                let s = url_str.to_string();
                if let Some(ns_url) = NSURL::URLWithString(&NSString::from_str(&s)) {
                    if let Some(path) = ns_url.path() {
                        paths.push(path.to_string());
                    }
                }
            }
        }

        paths
    }

    fn write_file_path(&self, path: &str, _app: &tauri::AppHandle) -> Result<(), String> {
        let item = file_pasteboard_item(path)?;
        let objects = NSArray::from_slice(&[ProtocolObject::from_ref(&*item)]);
        let pasteboard = NSPasteboard::generalPasteboard();
        pasteboard.clearContents();

        if pasteboard.writeObjects(&objects) {
            Ok(())
        } else {
            Err("Failed to write file item to NSPasteboard".to_string())
        }
    }

    fn get_active_app_id(&self) -> Option<String> {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        let bundle_id = app.bundleIdentifier()?;
        Some(bundle_id.to_string())
    }

    fn foreground_app_pid(&self) -> Option<u32> {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        u32::try_from(app.processIdentifier()).ok().filter(|&pid| pid != 0)
    }

    fn capture_frontmost_app(&self, _from_tray: bool) -> Option<(f64, f64)> {
        let pid = self.foreground_app_pid().unwrap_or_default() as i32;
        PREVIOUS_APP_PID.store(if pid == std::process::id() as i32 { 0 } else { pid }, Ordering::SeqCst);
        front_window_monitor_point(pid)
    }

    fn paste_target_app_id(&self) -> Option<String> {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(PREVIOUS_APP_PID.load(Ordering::SeqCst))?;
        Some(app.bundleIdentifier()?.to_string())
    }

    #[allow(deprecated)]
    fn simulate_paste(
        &self,
        _app: &tauri::AppHandle,
        expected_sequence: Option<i64>,
    ) -> Result<(), String> {
        if !self.has_accessibility_permission() {
            return Err("Accessibility permission is required to paste automatically. Please grant access in System Settings > Privacy & Security > Accessibility.".to_string());
        }

        let pid = PREVIOUS_APP_PID.load(Ordering::SeqCst);
        if pid > 0 {
            if let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid) {
                app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
        if self.get_clipboard_change_count() != expected_sequence {
            return Err(
                "Clipboard changed before pasting. Select the item again to paste it.".into(),
            );
        }

        if pid > 0 && NSWorkspace::sharedWorkspace().frontmostApplication()
            .is_none_or(|app| app.processIdentifier() != pid)
        {
            return Err("The paste target lost focus. Select the item again to paste it.".into());
        }
        let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
            .map_err(|_| "Failed to create CGEventSource".to_string())?;

        let key_down = CGEvent::new_keyboard_event(source.clone(), KVK_ANSI_V, true)
            .map_err(|_| "Failed to create key down event".to_string())?;
        key_down.set_flags(CGEventFlags::CGEventFlagCommand);

        let key_up = CGEvent::new_keyboard_event(source, KVK_ANSI_V, false)
            .map_err(|_| "Failed to create key up event".to_string())?;
        key_up.set_flags(CGEventFlags::CGEventFlagCommand);

        key_down.post(CGEventTapLocation::HID);
        std::thread::sleep(std::time::Duration::from_millis(15));
        key_up.post(CGEventTapLocation::HID);

        Ok(())
    }

    fn has_accessibility_permission(&self) -> bool {
        unsafe { AXIsProcessTrusted() }
    }

    fn request_accessibility_prompt(&self) -> bool {
        unsafe { dv_request_accessibility_prompt() }
    }

    fn has_screen_recording_permission(&self) -> bool {
        unsafe { dv_has_screen_recording_permission() }
    }

    fn request_screen_recording_permission(&self) -> bool {
        unsafe { dv_request_screen_recording_permission() }
    }

    fn read_text_at_cursor(&self) -> Result<super::ScreenCaptureResult, String> {
        let mut text_ptr: *mut std::ffi::c_char = std::ptr::null_mut();
        let mut source_ptr: *mut std::ffi::c_char = std::ptr::null_mut();
        let mut app_ptr: *mut std::ffi::c_char = std::ptr::null_mut();
        let mut needs_ax = false;
        let mut needs_sr = false;

        unsafe {
            dv_read_text_at_cursor(
                &mut text_ptr,
                &mut source_ptr,
                &mut app_ptr,
                &mut needs_ax,
                &mut needs_sr,
            );
        }

        Ok(super::ScreenCaptureResult {
            text: unsafe { take_cstr(text_ptr) },
            source: unsafe { take_cstr(source_ptr) },
            app_id: unsafe { take_cstr(app_ptr) },
            needs_accessibility: needs_ax,
            needs_screen_recording: needs_sr,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_item_keeps_full_path_as_plain_text_and_file_url() {
        let path = "/tmp/Báo cáo 100% #1.pdf";
        let item = file_pasteboard_item(path).unwrap();
        let string_type = unsafe { NSPasteboardTypeString };
        let file_url_type = unsafe { NSPasteboardTypeFileURL };

        assert_eq!(item.stringForType(string_type).unwrap().to_string(), path);
        let file_url = item.stringForType(file_url_type).unwrap();
        let file_url = NSURL::URLWithString(&file_url).unwrap();
        assert!(file_url.isFileURL());
        // Foundation can normalize Unicode while converting a filesystem path to a URL.
        let decoded_path = file_url.path().unwrap();
        assert_eq!(
            decoded_path
                .precomposedStringWithCanonicalMapping()
                .to_string(),
            path
        );
    }
}
