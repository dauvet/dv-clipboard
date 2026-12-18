mod actions;
mod clipboard;
mod commands;
mod platform;
mod settings;
mod storage;

use actions::preview_html::PreviewHtmlAction;
use actions::preview_json::PreviewJsonAction;
use actions::preview_markdown::PreviewMarkdownAction;
use actions::registry::ActionRegistry;
use clipboard::monitor::{start_clipboard_monitor, ClipboardIgnoreFlag};
use settings::manager::load_settings;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use storage::cleanup::enforce_limits;
use storage::database::Database;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

fn place_popup_axis(
    pointer: Option<f64>,
    requested_size: f64,
    start: f64,
    available: f64,
    scale: f64,
) -> (f64, f64) {
    // Leave a margin when there is room, even if the window needs to shrink.
    let margin = (10.0 * scale).min((available - 1.0).max(0.0) / 2.0);
    let size = requested_size.min(available - 2.0 * margin);
    let first = start + margin;
    let last = start + available - margin - size;

    let position = if let Some(pointer) = pointer {
        // Project pointers on another display onto the nearest edge of this work area.
        let anchor = pointer.clamp(start, start + available);
        let gap = 8.0 * scale;
        let after = anchor + gap;
        let before = anchor - gap - size;
        if after <= last || (before < first && anchor <= start + available / 2.0) {
            after
        } else {
            before
        }
    } else {
        start + (available - size) / 2.0
    };

    (position.clamp(first, last.max(first)), size)
}

fn layout_popup(
    cursor: Option<(f64, f64)>,
    (width, height): (f64, f64),
    (area_x, area_y, area_width, area_height): (f64, f64, f64, f64),
    scale: f64,
) -> ((f64, f64), (f64, f64)) {
    let (x, width) = place_popup_axis(cursor.map(|(x, _)| x), width, area_x, area_width, scale);
    let (y, height) = place_popup_axis(cursor.map(|(_, y)| y), height, area_y, area_height, scale);
    ((x, y), (width, height))
}

static FILTER_POPUP_BY_APP: AtomicBool = AtomicBool::new(true);
struct PopupHotkeys(Mutex<[Option<Shortcut>; 4]>);

/// Opens the popup on the focused application's display, or the cursor display if focus is unavailable.
pub fn toggle_popup(app: &AppHandle, from_tray: bool, filter_by_app: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }

    let bridge = platform::create_platform_bridge();
    let focused_point = bridge.capture_frontmost_app(from_tray);
    FILTER_POPUP_BY_APP.store(filter_by_app, Ordering::Release);
    let primary_monitor = || window.primary_monitor().ok().flatten();

    // Tao reports the macOS cursor in pixels at the primary display's scale,
    // while monitor lookup and window positioning use global AppKit points.
    let cursor_scale = if cfg!(target_os = "macos") {
        primary_monitor().map_or(1.0, |monitor| monitor.scale_factor())
    } else {
        1.0
    };
    let cursor = window.cursor_position().ok()
        .map(|position| (position.x / cursor_scale, position.y / cursor_scale));
    let monitor_at = |(x, y)| window.monitor_from_point(x, y).ok().flatten();

    let target_monitor = focused_point.and_then(monitor_at)
        .or_else(|| cursor.and_then(monitor_at))
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(primary_monitor);

    if let Some(monitor) = target_monitor {
        let target_scale = monitor.scale_factor();
        let current_scale = window.scale_factor().unwrap_or(target_scale);
        let size = window.outer_size().ok().map_or(
            tauri::LogicalSize::new(440.0, 540.0),
            |size| size.to_logical::<f64>(current_scale),
        );
        let work_area = monitor.work_area();
        let position_scale = if cfg!(target_os = "macos") { 1.0 } else { target_scale };
        let area_scale = position_scale / target_scale;
        let area = (
            f64::from(work_area.position.x) * area_scale,
            f64::from(work_area.position.y) * area_scale,
            f64::from(work_area.size.width) * area_scale,
            f64::from(work_area.size.height) * area_scale,
        );
        let desired_size = (size.width * position_scale, size.height * position_scale);
        let ((x, y), (width, height)) = layout_popup(cursor, desired_size, area, position_scale);
        let needs_resize = (width, height) != desired_size;

        #[cfg(target_os = "macos")]
        {
            if needs_resize {
                let _ = window.set_size(tauri::LogicalSize::new(width, height));
            }
            let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        }
        #[cfg(target_os = "windows")]
        {
            let position = tauri::PhysicalPosition::new(x.round() as i32, y.round() as i32);
            let _ = window.set_position(position);
            if needs_resize || current_scale != target_scale {
                let size = tauri::PhysicalSize::new(width.floor() as u32, height.floor() as u32);
                if !platform::windows::set_popup_outer_bounds(&window, position, size) {
                    let _ = window.set_size(size);
                    let _ = window.set_position(position);
                }
            }
        }
    }

    let _ = window.show();
    let _ = window.set_focus();
}

#[cfg(target_os = "windows")]
fn portable_data_dir() -> Option<std::path::PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let data_dir = exe_dir.join("data");
    // Portable distributions ship an adjacent data directory. Existing installs
    // and development runs continue using their normal per-user storage.
    tempfile::NamedTempFile::new_in(&data_dir).ok()?;
    Some(data_dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "windows")]
    let portable_data = portable_data_dir();
    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
        if let Some(data_dir) = &portable_data {
            let webview_dir = data_dir.join("webview");
            if std::fs::create_dir_all(&webview_dir).is_ok() {
                // SAFETY: called once at startup before spawning worker threads or WebView2.
                unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &webview_dir); }
            }
        }
    }

    let builder = tauri::Builder::default();
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
        if args.iter().any(|arg| arg == "--run-at-login") {
            return;
        }
        if let Some(window) = app.get_webview_window("main").filter(|win| win.is_visible().unwrap_or(false)) {
            let _ = window.set_focus();
        } else {
            toggle_popup(app, false, true);
        }
    }));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--run-at-login"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let hotkeys = app.state::<PopupHotkeys>();
            let bindings = *hotkeys.0.lock().unwrap_or_else(|err| err.into_inner());
            let Some(index) = bindings.iter().position(|key| *key == Some(*shortcut)) else {
                return;
            };
            let Some(pid) = platform::create_platform_bridge().foreground_app_pid() else {
                return;
            };
            if pid != std::process::id() {
                match index {
                    0 => toggle_popup(app, false, true),
                    1 => toggle_popup(app, false, false),
                    2 => commands::clipboard::trigger_capture_copy(app.clone()),
                    3 => commands::clipboard::trigger_capture_preview(app.clone()),
                    _ => {}
                }
            } else if let Some(settings) = app.get_webview_window("settings")
                && settings.is_focused().unwrap_or(false)
            {
                // Registered shortcuts may reach this callback instead of WebView keydown.
                let field = match index {
                    0 => "hotkey",
                    1 => "allAppsHotkey",
                    2 => "captureCopyHotkey",
                    3 => "capturePreviewHotkey",
                    _ => return,
                };
                let _ = app.emit_to("settings", "settings-shortcut-pressed", field);
            }
        }).build())
        .setup(move |app| {
            // Keep app out of macOS Dock (menu bar utility mode)
            #[cfg(target_os = "macos")]
            {
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                if let Some(popup) = app.get_webview_window("main") {
                    let main_thread = objc2::MainThreadMarker::new()
                        .expect("Tauri setup must run on the main thread");
                    platform::macos::configure_popup_spaces(&popup, main_thread)?;
                }
            }

            #[cfg(target_os = "windows")]
            let app_data_dir = portable_data.clone().unwrap_or_else(|| {
                app.path()
                    .app_data_dir()
                    .expect("Failed to resolve app data dir")
            });
            #[cfg(not(target_os = "windows"))]
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data dir");
            let db = Database::init(app_data_dir).expect("Failed to initialize SQLite database");

            let initial_settings = {
                let conn = db.conn.lock().expect("DB lock failed");
                load_settings(&conn).unwrap_or_default()
            };

            app.manage(db);
            app.manage(clipboard::monitor::IgnoredApps(Mutex::new(initial_settings.ignored_apps.clone())));

            let ignore_flag = Arc::new(Mutex::new(None));
            app.manage(ClipboardIgnoreFlag(ignore_flag.clone()));

            // Register extensible actions
            let mut registry = ActionRegistry::new();
            registry.register(Box::new(PreviewHtmlAction));
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            registry.register(Box::new(actions::preview_image::PreviewImageAction));
            registry.register(Box::new(PreviewMarkdownAction));
            registry.register(Box::new(PreviewJsonAction));
            app.manage(registry);

            app.manage(commands::clipboard::CapturePreviewState(Mutex::new(None)));

            app.manage(PopupHotkeys(Mutex::new([
                initial_settings.hotkey.parse().ok(),
                initial_settings.all_apps_hotkey.parse().ok(),
                initial_settings.capture_copy_hotkey.parse().ok(),
                initial_settings.capture_preview_hotkey.parse().ok(),
            ])));
            for key in [
                &initial_settings.hotkey,
                &initial_settings.all_apps_hotkey,
                &initial_settings.capture_copy_hotkey,
                &initial_settings.capture_preview_hotkey,
            ] {
                if let Err(err) = app.global_shortcut().register(key.as_str()) {
                    log::error!("Could not register shortcut {key}: {err}");
                }
            }

            // Start clipboard monitor thread
            start_clipboard_monitor(app.handle().clone(), ignore_flag);

            // Start periodic TTL cleanup thread (initial pass deferred slightly so startup stays instant)
            let cleanup_handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                loop {
                    let db = cleanup_handle.state::<Database>();
                    if let Ok(conn) = db.conn.lock() {
                        if let Ok(s) = load_settings(&conn) {
                            let _ = enforce_limits(&conn, &s);
                        }
                    }
                    std::thread::sleep(Duration::from_secs(60 * 15));
                }
            });

            // Setup System Tray
            let show_item = MenuItem::with_id(app, "show", "Open Clipboard", true, None::<&str>)?;
            let settings_item = MenuItem::with_id(app, "settings", "Settings...", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit DV-Clipboard", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &settings_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .tooltip(format!("DV-Clipboard {}", app.package_info().version))
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_popup(tray.app_handle(), true, true);
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => toggle_popup(app, true, true),
                    "settings" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(err) = commands::settings::open_settings_window(app).await {
                                log::warn!("Could not open Settings: {err}");
                            }
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::clipboard::get_records,
            commands::clipboard::get_source_apps,
            commands::clipboard::get_record_by_id,
            commands::clipboard::get_records_count,
            commands::clipboard::toggle_pin,
            commands::clipboard::toggle_secure,
            commands::clipboard::delete_record,
            commands::clipboard::clear_history,
            commands::clipboard::select_record,
            commands::clipboard::copy_text,
            commands::clipboard::get_popup_context,
            #[cfg(target_os = "macos")]
            commands::clipboard::open_accessibility_settings,
            commands::clipboard::open_screen_recording_settings,
            commands::clipboard::check_accessibility_permission,
            commands::clipboard::request_accessibility_prompt,
            commands::clipboard::check_screen_recording_permission,
            commands::clipboard::request_screen_recording_permission,
            commands::clipboard::get_capture_preview_data,
            commands::clipboard::hide_popup,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::open_settings_window,
            commands::settings::get_run_at_login,
            commands::settings::set_run_at_login,
            commands::actions::get_actions_for_type,
            commands::actions::execute_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::layout_popup;

    #[test]
    fn popup_opens_just_below_and_right_of_the_pointer() {
        let (position, size) = layout_popup(
            Some((300.0, 200.0)),
            (440.0, 540.0),
            (0.0, 0.0, 1920.0, 1080.0),
            1.0,
        );
        assert_eq!(position, (308.0, 208.0));
        assert_eq!(size, (440.0, 540.0));
    }

    #[test]
    fn popup_flips_at_the_right_and_bottom_edges() {
        let (position, _) = layout_popup(
            Some((1900.0, 1060.0)),
            (440.0, 540.0),
            (0.0, 0.0, 1920.0, 1080.0),
            1.0,
        );
        assert_eq!(position, (1452.0, 512.0));
    }

    #[test]
    fn pointer_on_another_display_anchors_to_the_focused_display_edge() {
        let (position, _) = layout_popup(
            Some((100.0, -210.0)),
            (660.0, 810.0),
            (-1920.0, -300.0, 1920.0, 1000.0),
            1.5,
        );
        assert_eq!(position, (-675.0, -198.0));
    }

    #[test]
    fn popup_shrinks_and_stays_within_a_small_work_area() {
        let area = (72.0, 40.0, 640.0, 460.0);
        let (position, size) = layout_popup(
            Some((680.0, 520.0)),
            (660.0, 810.0),
            area,
            1.5,
        );
        assert_eq!(position, (87.0, 55.0));
        assert_eq!(size, (610.0, 430.0));
    }

    #[test]
    fn popup_stays_in_bounds_near_every_corner_at_different_scales() {
        let (x, y, width, height) = (-1280.0, -800.0, 1280.0, 775.0);
        for scale in [1.0, 1.25, 2.0] {
            for px in [x - 50.0, x, x + width / 2.0, x + width, x + width + 50.0] {
                for py in [y - 50.0, y, y + height / 2.0, y + height, y + height + 50.0] {
                    let ((left, top), (w, h)) =
                        layout_popup(Some((px, py)), (440.0 * scale, 540.0 * scale), (x, y, width, height), scale);
                    assert!(left >= x && left + w <= x + width);
                    assert!(top >= y && top + h <= y + height);
                }
            }
        }
    }

    #[test]
    fn popup_centers_when_the_pointer_is_unavailable() {
        let (position, _) = layout_popup(None, (440.0, 540.0), (100.0, 200.0, 1920.0, 1000.0), 1.0);
        assert_eq!(position, (840.0, 430.0));
    }
}
