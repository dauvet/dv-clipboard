use crate::clipboard::dedup::{hash_bytes, hash_text};
use crate::clipboard::types::{ContentType, NewClipboardRecord};
use crate::platform::create_platform_bridge;
use crate::settings::manager::load_settings;
use crate::storage::cleanup::enforce_limits;
use crate::storage::database::Database;
use crate::storage::repository::{image_content_hash, upsert_record};
use arboard::Clipboard;
use image::{ImageBuffer, ImageEncoder, Rgba};
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Last clipboard sequence written by this app, guarded across clipboard writes.
pub struct ClipboardIgnoreFlag(pub Arc<Mutex<Option<i64>>>);

pub fn start_clipboard_monitor(app_handle: AppHandle, own_write: Arc<Mutex<Option<i64>>>) {
    std::thread::spawn(move || {
        let bridge = create_platform_bridge();
        #[cfg(target_os = "windows")]
        let mut listener = match crate::platform::windows::ClipboardListener::new() {
            Ok(listener) => Some(listener),
            Err(err) => {
                log::warn!("Clipboard listener unavailable: {err}");
                None
            }
        };
        let mut last_change_count = bridge.get_clipboard_change_count();
        let mut last_fallback_hash: Option<String> = None;

        loop {
            #[cfg(target_os = "macos")]
            std::thread::sleep(Duration::from_millis(450));
            #[cfg(target_os = "windows")]
            if let Some(active_listener) = &listener {
                if !active_listener.wait() {
                    listener = None;
                    continue;
                }
            } else {
                std::thread::sleep(Duration::from_millis(150));
            }

            let Ok(mut own_write) = own_write.lock() else {
                continue;
            };
            if let Some(current_count) = bridge.get_clipboard_change_count() {
                if Some(current_count) == last_change_count {
                    continue;
                }
                last_change_count = Some(current_count);
                if own_write.take() == Some(current_count) {
                    continue;
                }
            }
            drop(own_write);

            if bridge.is_sensitive_clipboard() {
                continue;
            }

            let db_state = app_handle.state::<Database>();
            let active_app = bridge.get_active_app_id();

            // Check ignored apps setting
            let settings = {
                let Ok(conn) = db_state.conn.lock() else {
                    continue;
                };
                load_settings(&conn).unwrap_or_default()
            };

            if let Some(ref app_id) = active_app {
                if settings.ignored_apps.iter().any(|ignored| {
                    if cfg!(target_os = "windows") {
                        ignored.eq_ignore_ascii_case(app_id)
                    } else {
                        ignored == app_id
                    }
                }) {
                    continue;
                }
            }

            // 1. Check for copied files FIRST (store full path only!)
            let file_paths = bridge.read_file_paths();
            if !file_paths.is_empty() {
                let mut changed = false;
                for path in file_paths {
                    let hash = hash_text("file", &path);
                    let size = path.len() as i64;
                    let record = NewClipboardRecord {
                        content_type: ContentType::File,
                        content_text: None,
                        content_image_thumb: None,
                        content_image_path: None,
                        content_file_path: Some(path),
                        content_hash: hash,
                        source_app: active_app.clone(),
                        content_size: size,
                        image_width: None,
                        image_height: None,
                    };
                    if let Ok(conn) = db_state.conn.lock() {
                        if upsert_record(&conn, &record).is_ok() {
                            changed = true;
                        }
                    }
                }
                if changed {
                    if let Ok(conn) = db_state.conn.lock() {
                        let _ = enforce_limits(&conn, &settings);
                    }
                    let _ = app_handle.emit("clipboard-updated", ());
                }
                continue;
            }

            // 2. Try reading text or image via arboard
            let Ok(mut clipboard) = Clipboard::new() else {
                continue;
            };

            // Check text
            if let Ok(text) = clipboard.get_text() {
                if !text.trim().is_empty() {
                    let hash = hash_text("text", &text);
                    if last_change_count.is_none() && last_fallback_hash.as_ref() == Some(&hash) {
                        continue;
                    }
                    last_fallback_hash = Some(hash.clone());

                    let size = text.len() as i64;
                    let record = NewClipboardRecord {
                        content_type: ContentType::Text,
                        content_text: Some(text),
                        content_image_thumb: None,
                        content_image_path: None,
                        content_file_path: None,
                        content_hash: hash,
                        source_app: active_app.clone(),
                        content_size: size,
                        image_width: None,
                        image_height: None,
                    };

                    if let Ok(conn) = db_state.conn.lock() {
                        if upsert_record(&conn, &record).is_ok() {
                            let _ = enforce_limits(&conn, &settings);
                            let _ = app_handle.emit("clipboard-updated", ());
                        }
                    }
                    continue;
                }
            }

            // Check image
            if let Ok(img_data) = clipboard.get_image() {
                let width = img_data.width as u32;
                let height = img_data.height as u32;
                let raw_bytes = img_data.bytes.into_owned();
                let content_size = raw_bytes.len() as i64;
                let pixels_hash = hash_bytes(&raw_bytes);
                let hash = {
                    let Ok(conn) = db_state.conn.lock() else { continue; };
                    match image_content_hash(&conn, &pixels_hash, width, height) {
                        Ok(hash) => hash,
                        Err(err) => {
                            log::warn!("Could not identify clipboard image: {err}");
                            continue;
                        }
                    }
                };

                if last_change_count.is_none() && last_fallback_hash.as_ref() == Some(&hash) {
                    continue;
                }
                if let Some(rgba_img) =
                    ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_bytes)
                {
                    let full_path = db_state.images_dir.join(format!("{}.png", hash));
                    if !full_path.is_file() {
                        let temporary_path = full_path.with_extension(format!("{}.tmp", std::process::id()));
                        let saved = rgba_img.save_with_format(&temporary_path, image::ImageFormat::Png)
                            .and_then(|()| std::fs::rename(&temporary_path, &full_path).map_err(image::ImageError::IoError));
                        if let Err(err) = saved {
                            let _ = std::fs::remove_file(&temporary_path);
                            log::warn!("Could not save clipboard image: {err}");
                            continue;
                        }
                    }

                    // Generate compressed thumbnail
                    let max_dim = settings.image_max_thumb_size.max(64);
                    let thumb_img = image::DynamicImage::ImageRgba8(rgba_img)
                        .thumbnail(max_dim, max_dim);
                    let mut thumb_buf = Cursor::new(Vec::new());
                    let encoder = image::codecs::png::PngEncoder::new(&mut thumb_buf);
                    let thumb_rgba = thumb_img.to_rgba8();
                    let thumbnail = encoder.write_image(
                        thumb_rgba.as_raw(),
                        thumb_rgba.width(),
                        thumb_rgba.height(),
                        image::ExtendedColorType::Rgba8,
                    ).ok().map(|()| thumb_buf.into_inner());

                    let record = NewClipboardRecord {
                        content_type: ContentType::Image,
                        content_text: None,
                        content_image_thumb: thumbnail,
                        content_image_path: Some(full_path.to_string_lossy().to_string()),
                        content_file_path: None,
                        content_hash: hash.clone(),
                        source_app: active_app.clone(),
                        content_size,
                        image_width: Some(width),
                        image_height: Some(height),
                    };

                    if let Ok(conn) = db_state.conn.lock() {
                        if full_path.is_file() && upsert_record(&conn, &record).is_ok() {
                            last_fallback_hash = Some(hash);
                            let _ = enforce_limits(&conn, &settings);
                            let _ = app_handle.emit("clipboard-updated", ());
                        }
                    }
                }
            }
        }
    });
}
