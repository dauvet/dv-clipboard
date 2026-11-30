use crate::clipboard::dedup::{hash_bytes, hash_text};
use crate::clipboard::types::{ContentType, NewClipboardRecord};
#[cfg(target_os = "macos")]
use crate::platform::create_platform_bridge;
use crate::settings::manager::load_settings;
use crate::storage::cleanup::enforce_limits;
use crate::storage::database::Database;
use crate::storage::repository::{image_content_hash, upsert_record};
#[cfg(target_os = "macos")]
use arboard::Clipboard;
use image::{ImageBuffer, ImageEncoder, Rgba};
use std::io::Cursor;
use std::sync::{
    Arc, Mutex,
    mpsc::{SyncSender, sync_channel},
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Last clipboard sequence written by this app, guarded across clipboard writes.
pub struct ClipboardIgnoreFlag(pub Arc<Mutex<Option<i64>>>);

pub struct IgnoredApps(pub Mutex<Vec<String>>);

#[cfg(all(test, target_os = "windows"))]
mod burst_test;

pub(crate) enum Payload {
    Files(Vec<String>),
    Text(String),
    Image(arboard::ImageData<'static>),
}

pub(crate) struct Capture {
    pub sequence: Option<i64>,
    pub source: Option<String>,
    pub payload: Payload,
}

pub fn start_clipboard_monitor(app: AppHandle, own_write: Arc<Mutex<Option<i64>>>) {
    let (tx, rx) = sync_channel::<Capture>(16);
    let handle = app.clone();
    std::thread::spawn(move || {
        persist_captures(&handle.state::<Database>(), rx, || {
            let _ = handle.emit("clipboard-updated", ());
        });
    });
    std::thread::spawn(move || capture_loop(app, own_write, tx));
}

fn persist_captures(
    db_state: &Database,
    rx: std::sync::mpsc::Receiver<Capture>,
    notify: impl Fn(),
) {
    let mut last_fallback_hash: Option<String> = None;
    for Capture {
        sequence,
        source: active_app,
        payload,
    } in rx
    {
        let settings = {
            let Ok(conn) = db_state.conn.lock() else {
                break;
            };
            let Ok(settings) = load_settings(&conn) else {
                continue;
            };
            settings
        };
        // 1. Check for copied files FIRST (store full path only!)
        if let Payload::Files(file_paths) = payload {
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
                    match upsert_record(&conn, &record) {
                        Ok(_) => changed = true,
                        Err(err) => log::warn!("Could not save clipboard file record: {err}"),
                    }
                }
            }
            if changed {
                if let Ok(conn) = db_state.conn.lock() {
                    let _ = enforce_limits(&conn, &settings);
                }
                notify();
            }
            continue;
        }

        if let Payload::Text(text) = payload {
            let hash = hash_text("text", &text);
            if sequence.is_none() && last_fallback_hash.as_ref() == Some(&hash) {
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
                match upsert_record(&conn, &record) {
                    Ok(_) => {
                        let _ = enforce_limits(&conn, &settings);
                        notify();
                    }
                    Err(err) => log::warn!("Could not save clipboard text record: {err}"),
                }
            }
            continue;
        }

        // Check image
        if let Payload::Image(img_data) = payload {
            let width = img_data.width as u32;
            let height = img_data.height as u32;
            let raw_bytes = img_data.bytes.into_owned();
            let content_size = raw_bytes.len() as i64;
            let pixels_hash = hash_bytes(&raw_bytes);
            let hash = {
                let Ok(conn) = db_state.conn.lock() else {
                    continue;
                };
                match image_content_hash(&conn, &pixels_hash, width, height) {
                    Ok(hash) => hash,
                    Err(err) => {
                        log::warn!("Could not identify clipboard image: {err}");
                        continue;
                    }
                }
            };

            if sequence.is_none() && last_fallback_hash.as_ref() == Some(&hash) {
                continue;
            }
            if let Some(rgba_img) =
                ImageBuffer::<Rgba<u8>, Vec<u8>>::from_raw(width, height, raw_bytes)
            {
                let full_path = db_state.images_dir.join(format!("{}.png", hash));
                if !full_path.is_file() {
                    let temporary_path =
                        full_path.with_extension(format!("{}.tmp", std::process::id()));
                    let saved = rgba_img
                        .save_with_format(&temporary_path, image::ImageFormat::Png)
                        .and_then(|()| {
                            std::fs::rename(&temporary_path, &full_path)
                                .map_err(image::ImageError::IoError)
                        });
                    if let Err(err) = saved {
                        let _ = std::fs::remove_file(&temporary_path);
                        log::warn!("Could not save clipboard image: {err}");
                        continue;
                    }
                }

                // Generate compressed thumbnail
                let max_dim = settings.image_max_thumb_size.max(64);
                let thumb_img =
                    image::DynamicImage::ImageRgba8(rgba_img).thumbnail(max_dim, max_dim);
                let mut thumb_buf = Cursor::new(Vec::new());
                let encoder = image::codecs::png::PngEncoder::new(&mut thumb_buf);
                let thumb_rgba = thumb_img.to_rgba8();
                let thumbnail = encoder
                    .write_image(
                        thumb_rgba.as_raw(),
                        thumb_rgba.width(),
                        thumb_rgba.height(),
                        image::ExtendedColorType::Rgba8,
                    )
                    .ok()
                    .map(|()| thumb_buf.into_inner());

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
                    if full_path.is_file() {
                        match upsert_record(&conn, &record) {
                            Ok(_) => {
                                last_fallback_hash = Some(hash);
                                let _ = enforce_limits(&conn, &settings);
                                notify();
                            }
                            Err(err) => log::warn!("Could not save clipboard image record: {err}"),
                        }
                    }
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn retry_backoff(attempt: u32) -> Duration {
    Duration::from_millis(match attempt {
        1..=5 => 10,
        6..=12 => 25,
        _ => 50,
    })
}

#[cfg(target_os = "windows")]
fn capture_loop(app: AppHandle, own_write: Arc<Mutex<Option<i64>>>, tx: SyncSender<Capture>) {
    watch_windows(&own_write, &app.state::<IgnoredApps>(), tx);
}

#[cfg(target_os = "windows")]
fn watch_windows(own_write: &Mutex<Option<i64>>, ignored: &IgnoredApps, tx: SyncSender<Capture>) {
    use crate::platform::{
        PlatformBridge,
        windows::{CaptureAttempt, ClipboardListener, WindowsBridge, read_capture},
    };
    const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(250);

    let mut previous = WindowsBridge.get_clipboard_change_count();
    let mut listener = match ClipboardListener::new() {
        Ok(listener) => Some(listener),
        Err(err) => {
            log::warn!("Clipboard listener unavailable, using polling fallback: {err}");
            None
        }
    };
    let mut retry_sequence: Option<i64> = None;
    let mut retry_count: u32 = 0;

    loop {
        match read_capture(&mut previous, own_write, ignored) {
            CaptureAttempt::Captured(item) => {
                retry_sequence = None;
                retry_count = 0;
                if tx.send(item).is_err() {
                    break;
                }
            }
            CaptureAttempt::Idle => {
                retry_sequence = None;
                retry_count = 0;
            }
            CaptureAttempt::Retry(seq) => {
                if retry_sequence == seq && seq.is_some() {
                    retry_count = retry_count.saturating_add(1);
                } else {
                    retry_sequence = seq;
                    retry_count = 1;
                }

                // A clipboard owner can hold or delay rendering the same sequence for seconds.
                // Keep it pending until readable, excluded or superseded.
                let backoff = retry_backoff(retry_count);
                if let Some(active) = &listener {
                    if !active.wait(backoff) {
                        log::warn!(
                            "Clipboard listener stopped during retry, switching to polling fallback"
                        );
                        listener = None;
                    }
                } else {
                    std::thread::sleep(backoff);
                }
                continue;
            }
        }

        if let Some(active) = &listener {
            if !active.wait(IDLE_POLL_INTERVAL) {
                log::warn!("Clipboard listener stopped, switching to polling fallback");
                listener = None;
            }
        } else {
            std::thread::sleep(Duration::from_millis(15));
        }
    }
}

#[cfg(target_os = "macos")]
fn capture_loop(app: AppHandle, own_write: Arc<Mutex<Option<i64>>>, tx: SyncSender<Capture>) {
    let bridge = create_platform_bridge();
    let mut previous = bridge.get_clipboard_change_count();
    loop {
        std::thread::sleep(Duration::from_millis(450));
        let Ok(mut own) = own_write.lock() else { break };
        let sequence = bridge.get_clipboard_change_count();
        if sequence.is_some() && sequence == previous {
            continue;
        }
        previous = sequence;
        if sequence.is_some() && own.take() == sequence {
            continue;
        }
        drop(own);
        if bridge.is_sensitive_clipboard() != Some(false) {
            continue;
        }
        let source = bridge.get_active_app_id();
        let ignored = app.state::<IgnoredApps>();
        let Ok(apps) = ignored.0.lock() else { break };
        if source.as_ref().is_some_and(|id| apps.contains(id)) {
            continue;
        }
        drop(apps);
        let paths = bridge.read_file_paths();
        let payload = if !paths.is_empty() {
            Payload::Files(paths)
        } else {
            let Ok(mut clipboard) = Clipboard::new() else {
                continue;
            };
            if let Some(text) = clipboard
                .get_text()
                .ok()
                .filter(|text| !text.trim().is_empty())
            {
                Payload::Text(text)
            } else if let Ok(image) = clipboard.get_image() {
                Payload::Image(image)
            } else {
                continue;
            }
        };
        if tx
            .send(Capture {
                sequence,
                source,
                payload,
            })
            .is_err()
        {
            break;
        }
    }
}
