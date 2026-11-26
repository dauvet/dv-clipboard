mod actions;
mod clipboard;
mod commands;
mod platform;
mod settings;
mod storage;

use actions::preview_html::PreviewHtmlAction;
use actions::preview_markdown::PreviewMarkdownAction;
use actions::registry::ActionRegistry;
use clipboard::monitor::{start_clipboard_monitor, ClipboardIgnoreFlag};
use commands::actions::ActionRegistryState;
use settings::manager::load_settings;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use storage::cleanup::enforce_limits;
use storage::database::Database;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, PhysicalPosition,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Pure helper to compute clamped popup position (in physical pixels) inside a target monitor.
pub fn compute_popup_position(
    cursor_x: f64,
    cursor_y: f64,
    win_width: f64,
    win_height: f64,
    mon_x: f64,
    mon_y: f64,
    mon_width: f64,
    mon_height: f64,
    scale_factor: f64,
) -> (f64, f64) {
    let margin = 10.0 * scale_factor;
    let offset = 12.0 * scale_factor;

    let min_x = mon_x + margin;
    let max_x = (mon_x + mon_width - win_width - margin).max(min_x);
    let target_x = (cursor_x - win_width / 2.0).clamp(min_x, max_x);

    let min_y = mon_y + margin;
    let max_y = (mon_y + mon_height - win_height - margin).max(min_y);

    let below_y = cursor_y + offset;
    let target_y = if below_y <= max_y {
        below_y.max(min_y)
    } else {
        // Not enough space below cursor: try above cursor, clamped within monitor
        (cursor_y - win_height - offset).clamp(min_y, max_y)
    };

    (target_x, target_y)
}

/// Positions the popup window near the mouse cursor on whichever monitor currently contains the cursor.
pub fn toggle_popup_at_cursor(app: &AppHandle, from_tray: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }

    // Capture the active app BEFORE our popup steals focus
    let bridge = platform::create_platform_bridge();
    bridge.capture_frontmost_app(from_tray);

    if let Ok(cursor_pos) = window.cursor_position() {
        // Find the monitor that actually contains the mouse cursor (supports multi-monitor setups)
        let target_monitor = window
            .available_monitors()
            .ok()
            .and_then(|monitors| {
                monitors.into_iter().find(|m| {
                    let pos = m.position();
                    let size = m.size();
                    let x0 = pos.x as f64;
                    let y0 = pos.y as f64;
                    let x1 = x0 + size.width as f64;
                    let y1 = y0 + size.height as f64;
                    cursor_pos.x >= x0 && cursor_pos.x < x1 && cursor_pos.y >= y0 && cursor_pos.y < y1
                })
            })
            .or_else(|| window.current_monitor().ok().flatten())
            .or_else(|| window.primary_monitor().ok().flatten());

        if let Some(monitor) = target_monitor {
            let work_area = monitor.work_area();
            let mon_pos = work_area.position;
            let mon_size = work_area.size;
            let target_scale = monitor.scale_factor();

            // Convert current window size to logical, then scale to target monitor's DPI
            let current_scale = window.scale_factor().unwrap_or(target_scale);
            let outer = window
                .outer_size()
                .unwrap_or(tauri::PhysicalSize::new((440.0 * current_scale) as u32, (540.0 * current_scale) as u32));
            let logical_w = outer.width as f64 / current_scale;
            let logical_h = outer.height as f64 / current_scale;

            let max_width = (mon_size.width as f64 - 20.0 * target_scale).max(1.0);
            let max_height = (mon_size.height as f64 - 20.0 * target_scale).max(1.0);
            let physical_width = logical_w * target_scale;
            let physical_height = logical_h * target_scale;
            let width = physical_width.min(max_width);
            let height = physical_height.min(max_height);
            if width < physical_width || height < physical_height {
                let _ = window.set_size(tauri::LogicalSize::new(width / target_scale, height / target_scale));
            }

            let (target_x, target_y) = compute_popup_position(
                cursor_pos.x,
                cursor_pos.y,
                width,
                height,
                mon_pos.x as f64,
                mon_pos.y as f64,
                mon_size.width as f64,
                mon_size.height as f64,
                target_scale,
            );

            let _ = window.set_position(PhysicalPosition::new(target_x, target_y));
        }
    }

    let _ = window.show();
    let _ = window.set_focus();
}

pub fn register_popup_hotkey(app: &AppHandle, hotkey_str: &str) -> Result<(), String> {
    let shortcut: Shortcut = hotkey_str
        .parse()
        .map_err(|e| format!("Invalid hotkey '{}': {:?}", hotkey_str, e))?;

    app.global_shortcut()
        .on_shortcut(shortcut, |app_handle, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_popup_at_cursor(app_handle, false);
            }
        })
        .map_err(|e| format!("Failed to register hotkey '{}': {}", hotkey_str, e))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
        if let Some(window) = app.get_webview_window("main").filter(|win| win.is_visible().unwrap_or(false)) {
            let _ = window.set_focus();
        } else {
            toggle_popup_at_cursor(app, false);
        }
    }));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            // Keep app out of macOS Dock (menu bar utility mode)
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data dir");
            let db = Database::init(app_data_dir).expect("Failed to initialize SQLite database");

            let initial_settings = {
                let conn = db.conn.lock().expect("DB lock failed");
                let s = load_settings(&conn).unwrap_or_default();
                let _ = enforce_limits(&conn, &s);
                s
            };

            app.manage(db);

            let ignore_flag = Arc::new(Mutex::new(None));
            app.manage(ClipboardIgnoreFlag(ignore_flag.clone()));

            // Register extensible actions
            let mut registry = ActionRegistry::new();
            registry.register(Box::new(PreviewHtmlAction));
            registry.register(Box::new(PreviewMarkdownAction));
            app.manage(ActionRegistryState(Mutex::new(registry)));

            // Register global hotkey (default: CmdOrCtrl+Shift+V)
            if let Err(e) = register_popup_hotkey(app.handle(), &initial_settings.hotkey) {
                log::error!("Hotkey registration failed: {}", e);
            }

            // Start clipboard monitor thread
            start_clipboard_monitor(app.handle().clone(), ignore_flag);

            // Start periodic TTL cleanup thread
            let cleanup_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(60 * 15));
                let db = cleanup_handle.state::<Database>();
                if let Ok(conn) = db.conn.lock() {
                    if let Ok(s) = load_settings(&conn) {
                        let _ = enforce_limits(&conn, &s);
                    }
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
                        toggle_popup_at_cursor(tray.app_handle(), true);
                    }
                })
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => toggle_popup_at_cursor(app, true),
                    "settings" => {
                        let _ = commands::settings::open_settings_window(app.clone());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::clipboard::get_records,
            commands::clipboard::get_record_by_id,
            commands::clipboard::get_records_count,
            commands::clipboard::toggle_pin,
            commands::clipboard::delete_record,
            commands::clipboard::clear_history,
            commands::clipboard::select_record,
            commands::clipboard::copy_text,
            commands::clipboard::check_accessibility_permission,
            commands::clipboard::hide_popup,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::open_settings_window,
            commands::actions::get_actions_for_type,
            commands::actions::execute_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::compute_popup_position;

    #[test]
    fn popup_stays_within_primary_monitor_edges() {
        // Cursor near bottom-right corner of a 1920x1080 monitor (scale 1.0)
        let (x, y) = compute_popup_position(1900.0, 1060.0, 440.0, 540.0, 0.0, 0.0, 1920.0, 1080.0, 1.0);
        assert!(x >= 10.0 && x + 440.0 <= 1910.0, "x={x} overflowed");
        assert!(y >= 10.0 && y + 540.0 <= 1070.0, "y={y} overflowed");
    }

    #[test]
    fn popup_positions_on_second_monitor_with_negative_or_positive_offset() {
        // Second monitor to the right (x: 1920..3840, y: 0..1080)
        let (x, y) = compute_popup_position(2500.0, 300.0, 440.0, 540.0, 1920.0, 0.0, 1920.0, 1080.0, 1.0);
        assert!(x >= 1930.0 && x + 440.0 <= 3830.0, "x={x} not on monitor 2");
        assert!(y >= 10.0 && y + 540.0 <= 1070.0, "y={y} overflowed monitor 2");

        // Second monitor to the left (x: -1920..0, y: 0..1080)
        let (lx, ly) = compute_popup_position(-1890.0, 20.0, 440.0, 540.0, -1920.0, 0.0, 1920.0, 1080.0, 1.0);
        assert!(lx >= -1910.0 && lx + 440.0 <= -10.0, "lx={lx} overflowed left monitor");
        assert!(ly >= 10.0 && ly + 540.0 <= 1070.0, "ly={ly} overflowed top");
    }

    #[test]
    fn popup_uses_the_work_area_on_a_scaled_monitor() {
        // The left 72 px and bottom 60 px are outside the usable desktop.
        let (x, y) = compute_popup_position(34.0, 1040.0, 660.0, 810.0, 72.0, 0.0, 1848.0, 1020.0, 1.5);
        assert!(x >= 87.0 && x + 660.0 <= 1905.0);
        assert!(y >= 15.0 && y + 810.0 <= 1005.0);
    }
}
