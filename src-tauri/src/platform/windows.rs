use super::PlatformBridge;
use clipboard_win::{Clipboard, formats, options::NoClear, raw};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::{LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tauri::Manager;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::{
        DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener},
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    },
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
            SendInput, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClassNameW, GetForegroundWindow, GetMessageW,
            GetWindowThreadProcessId, HWND_MESSAGE, MSG, SetForegroundWindow, WM_CLIPBOARDUPDATE,
        },
    },
};
use windows_sys::core::w;

pub struct WindowsBridge;

// An HWND can be reused. Keep the owning PID alongside it and verify it before pasting.
static PASTE_TARGET: Mutex<Option<(usize, u32)>> = Mutex::new(None);
static PRIVACY_FORMATS: LazyLock<(Option<u32>, Option<u32>)> = LazyLock::new(|| {
    (
        raw::register_format("ExcludeClipboardContentFromMonitorProcessing").map(|id| id.get()),
        raw::register_format("CanIncludeInClipboardHistory").map(|id| id.get()),
    )
});

pub struct ClipboardListener(HWND);

impl ClipboardListener {
    pub fn new() -> std::io::Result<Self> {
        // A message-only window receives clipboard notifications without a visible window.
        let window = unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(std::io::Error::last_os_error());
        }

        let listener = Self(window);
        if unsafe { AddClipboardFormatListener(window) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(listener)
    }

    pub fn wait(&self) -> bool {
        let mut message = MSG::default();
        unsafe { GetMessageW(&mut message, self.0, WM_CLIPBOARDUPDATE, WM_CLIPBOARDUPDATE) > 0 }
    }
}

impl Drop for ClipboardListener {
    fn drop(&mut self) {
        unsafe {
            RemoveClipboardFormatListener(self.0);
            DestroyWindow(self.0);
        }
    }
}

fn window_pid(window: HWND) -> Option<u32> {
    if window.is_null() {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    (pid != 0).then_some(pid)
}

fn is_taskbar(window: HWND) -> bool {
    let mut class = [0u16; 64];
    let len = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) };
    matches!(
        String::from_utf16_lossy(&class[..len.max(0) as usize]).as_str(),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow"
    )
}

fn paste_key(key: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

const MANUAL_PASTE: &str = "Copied to clipboard. Switch to your target and press Ctrl+V to paste.";

impl PlatformBridge for WindowsBridge {
    fn get_clipboard_change_count(&self) -> Option<i64> {
        raw::seq_num().map(|number| i64::from(number.get()))
    }

    fn is_sensitive_clipboard(&self) -> bool {
        let (excluded, history) = *PRIVACY_FORMATS;
        if excluded.is_some_and(raw::is_format_avail) {
            return true;
        }
        let Some(history) = history.filter(|format| raw::is_format_avail(*format)) else {
            return false;
        };

        // Fail closed if an application supplied an explicit history marker we cannot read.
        let Ok(_clipboard) = Clipboard::new_attempts(5) else {
            return true;
        };
        let mut value = [0u8; 4];
        raw::get(history, &mut value).ok() != Some(4) || u32::from_le_bytes(value) == 0
    }

    fn read_file_paths(&self) -> Vec<String> {
        if !raw::is_format_avail(formats::CF_HDROP) {
            return Vec::new();
        }
        let Ok(_clipboard) = Clipboard::new_attempts(5) else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        let _ = raw::get_file_list(&mut paths);
        paths
    }

    fn write_file_path(&self, path: &str, app: &tauri::AppHandle) -> Result<(), String> {
        let window = app
            .get_webview_window("main")
            .ok_or("Clipboard window unavailable")?;
        let hwnd = window.hwnd().map_err(|err| err.to_string())?;
        let _clipboard = Clipboard::new_attempts_for(hwnd.0, 8).map_err(|err| err.to_string())?;
        raw::empty().map_err(|err| err.to_string())?;

        // Text fields can use Unicode text and Explorer can paste the same entry as a file.
        raw::set_string_with(path, NoClear).map_err(|err| err.to_string())?;
        raw::set_file_list(&[path]).map_err(|err| err.to_string())
    }

    fn get_active_app_id(&self) -> Option<String> {
        let owner = raw::get_owner().map_or(null_mut(), |owner| owner.as_ptr());
        let pid = window_pid(owner).or_else(|| window_pid(unsafe { GetForegroundWindow() }))?;
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return None;
        }

        let mut path = [0u16; 1024];
        let mut length = path.len() as u32;
        let success = unsafe {
            let success = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
            CloseHandle(process);
            success
        };
        if success == 0 {
            return None;
        }

        let path = String::from_utf16_lossy(&path[..length as usize]);
        Path::new(&path).file_name()?.to_str().map(str::to_owned)
    }

    fn capture_frontmost_app(&self) {
        let window = unsafe { GetForegroundWindow() };
        let target = window_pid(window)
            .filter(|pid| *pid != std::process::id() && !is_taskbar(window))
            .map(|pid| (window as usize, pid));
        *PASTE_TARGET.lock().unwrap_or_else(|err| err.into_inner()) = target;
    }

    fn simulate_paste(&self) -> Result<(), String> {
        let (window, pid) = PASTE_TARGET
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
            .ok_or(MANUAL_PASTE)?;
        let window = window as HWND;
        if window_pid(window) != Some(pid) {
            return Err(MANUAL_PASTE.into());
        }

        let foreground = unsafe { GetForegroundWindow() };
        if foreground != window {
            if window_pid(foreground) != Some(std::process::id())
                || unsafe { SetForegroundWindow(window) } == 0
            {
                return Err(MANUAL_PASTE.into());
            }
        }

        let deadline = Instant::now() + Duration::from_millis(350);
        let modifiers = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
        let mut target_received_focus = false;
        loop {
            let focused = unsafe { GetForegroundWindow() } == window;
            if target_received_focus && !focused {
                return Err(MANUAL_PASTE.into());
            }
            target_received_focus = focused;
            if focused
                && modifiers
                    .iter()
                    .all(|&key| unsafe { GetAsyncKeyState(i32::from(key)) >= 0 })
            {
                break;
            }
            if Instant::now() >= deadline {
                return Err(MANUAL_PASTE.into());
            }
            thread::sleep(Duration::from_millis(10));
        }

        if unsafe { GetForegroundWindow() } != window || window_pid(window) != Some(pid) {
            return Err(MANUAL_PASTE.into());
        }

        let inputs = [
            paste_key(VK_CONTROL, 0),
            paste_key(b'V' as u16, 0),
            paste_key(b'V' as u16, KEYEVENTF_KEYUP),
            paste_key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        let count = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        if count != inputs.len() as u32 {
            return Err(MANUAL_PASTE.into());
        }
        Ok(())
    }

    fn has_accessibility_permission(&self) -> bool {
        true
    }
}
