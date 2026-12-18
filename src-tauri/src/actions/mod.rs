pub mod preview_html;
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub mod preview_image;
pub mod preview_json;
pub mod preview_markdown;
pub mod registry;
