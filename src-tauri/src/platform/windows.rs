use super::PlatformBridge;
use clipboard_win::{Clipboard, formats, options::NoClear, raw};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::{LazyLock, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use tauri::Manager;
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    System::{
        DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener},
        Ole::DROPEFFECT_COPY,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
    },
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
            SendInput, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, DispatchMessageW, EVENT_SYSTEM_FOREGROUND,
            GetClassNameW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
            HWND_MESSAGE, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos,
            WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_CLIPBOARDUPDATE,
        },
    },
};
use windows_sys::core::w;

pub struct WindowsBridge;

// An HWND can be reused. Keep the owning PID alongside it and verify it before pasting.
#[derive(Clone, Copy)]
struct PasteTarget {
    handle: usize,
    pid: u32,
}

static PASTE_TARGET: Mutex<Option<PasteTarget>> = Mutex::new(None);
static LAST_APP: Mutex<Option<PasteTarget>> = Mutex::new(None);
static COPY_EFFECT_FORMAT: LazyLock<Option<u32>> =
    LazyLock::new(|| raw::register_format("Preferred DropEffect").map(|id| id.get()));
static PRIVACY_FORMATS: LazyLock<(Option<u32>, Option<u32>)> = LazyLock::new(|| {
    (
        raw::register_format("ExcludeClipboardContentFromMonitorProcessing").map(|id| id.get()),
        raw::register_format("CanIncludeInClipboardHistory").map(|id| id.get()),
    )
});

unsafe extern "system" fn foreground_changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    if let Some(target) = external_window(window) {
        if let Ok(mut last) = LAST_APP.lock() {
            *last = Some(target);
        }
    }
}

fn process_name(pid: u32) -> Option<String> {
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

pub struct ClipboardListener {
    window: HWND,
    foreground_hook: HWINEVENTHOOK,
}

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

        let mut listener = Self {
            window,
            foreground_hook: null_mut(),
        };
        if unsafe { AddClipboardFormatListener(window) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        listener.foreground_hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(foreground_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if let Ok(mut last) = LAST_APP.lock() {
            *last = external_window(unsafe { GetForegroundWindow() });
        }
        Ok(listener)
    }

    pub fn wait(&self) -> bool {
        let mut message = MSG::default();
        // The foreground hook and clipboard notifications share this thread's message queue.
        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
            if message.hwnd == self.window && message.message == WM_CLIPBOARDUPDATE {
                return true;
            }
            unsafe { DispatchMessageW(&message) };
        }
        false
    }
}

impl Drop for ClipboardListener {
    fn drop(&mut self) {
        unsafe {
            if !self.foreground_hook.is_null() {
                UnhookWinEvent(self.foreground_hook);
            }
            RemoveClipboardFormatListener(self.window);
            DestroyWindow(self.window);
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
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
    )
}

fn external_window(window: HWND) -> Option<PasteTarget> {
    let pid = window_pid(window)?;
    (pid != std::process::id() && !is_taskbar(window)).then_some(PasteTarget {
        handle: window as usize,
        pid,
    })
}

fn window_monitor_point(window: HWND) -> Option<(f64, f64)> {
    let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let bounds = info.rcMonitor;
    Some((
        (f64::from(bounds.left) + f64::from(bounds.right)) / 2.0,
        (f64::from(bounds.top) + f64::from(bounds.bottom)) / 2.0,
    ))
}

pub(crate) fn set_popup_outer_bounds(
    window: &tauri::WebviewWindow,
    position: tauri::PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
) -> bool {
    let Ok(hwnd) = window.hwnd() else {
        return false;
    };
    // Set the complete outer rectangle, including the invisible border of a shadowed window.
    unsafe {
        SetWindowPos(
            hwnd.0,
            null_mut(),
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) != 0
    }
}

impl PasteTarget {
    fn activate(self) -> bool {
        let window = self.handle as HWND;
        if window_pid(window) != Some(self.pid) {
            return false;
        }
        let foreground = unsafe { GetForegroundWindow() };
        if foreground == window {
            return true;
        }
        if window_pid(foreground) != Some(std::process::id()) {
            return false;
        }
        unsafe { SetForegroundWindow(window) != 0 || GetForegroundWindow() == window }
    }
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

fn write_explorer_clipboard(path: &str, owner: HWND) -> Result<(), String> {
    let effect_format = (*COPY_EFFECT_FORMAT).ok_or("Could not register Explorer's copy format")?;
    let _clipboard = Clipboard::new_attempts_for(owner, 8).map_err(|err| err.to_string())?;
    raw::empty().map_err(|err| err.to_string())?;

    // One clipboard write gives text fields the full path and Explorer a file to copy.
    raw::set_string_with(path, NoClear).map_err(|err| err.to_string())?;
    raw::set_file_list(&[path]).map_err(|err| err.to_string())?;
    raw::set_without_clear(effect_format, &DROPEFFECT_COPY.to_le_bytes())
        .map_err(|err| err.to_string())
}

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
        write_explorer_clipboard(path, hwnd.0)
    }

    fn get_active_app_id(&self) -> Option<String> {
        let owner = raw::get_owner().map_or(null_mut(), |owner| owner.as_ptr());
        let pid = window_pid(owner).or_else(|| window_pid(unsafe { GetForegroundWindow() }))?;
        process_name(pid)
    }

    fn paste_target_app_id(&self) -> Option<String> {
        let target = (*PASTE_TARGET.lock().ok()?)?;
        if window_pid(target.handle as HWND) != Some(target.pid) {
            return None;
        }
        process_name(target.pid)
    }

    fn capture_frontmost_app(&self, from_tray: bool) -> Option<(f64, f64)> {
        let window = unsafe { GetForegroundWindow() };
        let target = external_window(window).or_else(|| {
            if from_tray {
                *LAST_APP.lock().unwrap_or_else(|err| err.into_inner())
            } else {
                None
            }
        });
        *PASTE_TARGET.lock().unwrap_or_else(|err| err.into_inner()) = target;

        // A tray interaction can put the taskbar in the foreground. Use the tracked app in that case.
        if let Some(target) = target {
            let target_window = target.handle as HWND;
            if window_pid(target_window) == Some(target.pid) {
                return window_monitor_point(target_window);
            }
        }
        if window_pid(window) == Some(std::process::id()) {
            return window_monitor_point(window);
        }
        None
    }

    fn simulate_paste(
        &self,
        app: &tauri::AppHandle,
        expected_sequence: Option<i64>,
    ) -> Result<(), String> {
        let target = PASTE_TARGET
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .take()
            .ok_or(MANUAL_PASTE)?;
        let window = target.handle as HWND;

        let deadline = Instant::now() + Duration::from_millis(500);
        let (send, receive) = mpsc::sync_channel(1);
        app.run_on_main_thread(move || {
            let activated = Instant::now() < deadline && target.activate();
            let _ = send.send(activated);
        })
        .map_err(|_| MANUAL_PASTE)?;
        if receive.recv_timeout(deadline.saturating_duration_since(Instant::now())) != Ok(true) {
            return Err(MANUAL_PASTE.into());
        }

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

        if unsafe { GetForegroundWindow() } != window || window_pid(window) != Some(target.pid) {
            return Err(MANUAL_PASTE.into());
        }
        if self.get_clipboard_change_count() != expected_sequence {
            return Err(
                "Clipboard changed before pasting. Select the item again to paste it.".into(),
            );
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
            // If Windows accepted a prefix of the sequence, release only the injected keys still down.
            let release = match count {
                1 | 3 => &inputs[3..],
                2 => &inputs[2..],
                _ => &[],
            };
            if !release.is_empty() {
                unsafe {
                    SendInput(
                        release.len() as u32,
                        release.as_ptr(),
                        size_of::<INPUT>() as i32,
                    )
                };
            }
            return Err(MANUAL_PASTE.into());
        }
        Ok(())
    }

    fn has_accessibility_permission(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an interactive Windows desktop and replaces its clipboard"]
    fn explorer_clipboard_preserves_unicode_path_and_requests_copy() {
        let owner = ClipboardListener::new().unwrap();
        let path = r"C:\Users\Test\Báo cáo 100% #1.pdf";
        write_explorer_clipboard(path, owner.window).unwrap();

        let _clipboard = Clipboard::new_attempts(8).unwrap();
        let mut text = Vec::new();
        raw::get_string(&mut text).unwrap();
        assert_eq!(String::from_utf8(text).unwrap(), path);

        let mut files = Vec::new();
        raw::get_file_list(&mut files).unwrap();
        assert_eq!(files, vec![path]);

        let mut effect = [0; 4];
        assert_eq!(
            raw::get((*COPY_EFFECT_FORMAT).unwrap(), &mut effect).unwrap(),
            4
        );
        assert_eq!(u32::from_le_bytes(effect), DROPEFFECT_COPY);
    }
}
