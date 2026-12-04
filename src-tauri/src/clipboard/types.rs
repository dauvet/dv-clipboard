use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    Text,
    Image,
    File,
}

impl ContentType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContentType::Text => "text",
            ContentType::Image => "image",
            ContentType::File => "file",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "image" => ContentType::Image,
            "file" => ContentType::File,
            _ => ContentType::Text,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NewClipboardRecord {
    pub content_type: ContentType,
    pub content_text: Option<String>,
    pub content_image_thumb: Option<Vec<u8>>,
    pub content_image_path: Option<String>,
    pub content_file_path: Option<String>,
    pub content_hash: String,
    pub source_app: Option<String>,
    pub content_size: i64,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardRecordDto {
    pub id: i64,
    pub content_type: ContentType,
    pub content_text: Option<String>,
    pub thumbnail_base64: Option<String>,
    pub content_image_path: Option<String>,
    pub content_file_path: Option<String>,
    pub source_app: Option<String>,
    pub content_size: i64,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub is_pinned: bool,
    pub is_secure: bool,
    pub pin_order: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
}
