use crate::clipboard::dedup::hash_text;
use crate::clipboard::types::{ClipboardRecordDto, ContentType, NewClipboardRecord};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rusqlite::{params, Connection, OptionalExtension, Result, Row};

fn map_row(row: &Row) -> Result<ClipboardRecordDto> {
    let type_str: String = row.get("content_type")?;
    let thumb_blob: Option<Vec<u8>> = row.get("content_image_thumb")?;
    let thumbnail_base64 = thumb_blob.map(|b| format!("data:image/png;base64,{}", BASE64.encode(b)));

    Ok(ClipboardRecordDto {
        id: row.get("id")?,
        content_type: ContentType::from_str(&type_str),
        content_text: row.get("content_text")?,
        thumbnail_base64,
        content_image_path: row.get("content_image_path")?,
        content_file_path: row.get("content_file_path")?,
        source_app: row.get("source_app")?,
        content_size: row.get("content_size")?,
        image_width: row.get("image_width")?,
        image_height: row.get("image_height")?,
        is_pinned: row.get::<_, i64>("is_pinned")? != 0,
        pin_order: row.get("pin_order")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn image_content_hash(conn: &Connection, pixels_hash: &str, width: u32, height: u32) -> Result<String> {
    // Reuse the old hash only when it describes the same image shape.
    let legacy_match: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM clipboard_records
         WHERE content_hash = ?1 AND content_type = 'image' AND image_width = ?2 AND image_height = ?3)",
        params![pixels_hash, width, height],
        |row| row.get(0),
    )?;
    Ok(if legacy_match {
        pixels_hash.to_owned()
    } else {
        hash_text("image", &format!("{width}x{height}:{pixels_hash}"))
    })
}

/// Inserts a new record or promotes an existing duplicate (matching content_hash) to the top.
/// Returns the record ID.
pub fn upsert_record(conn: &Connection, record: &NewClipboardRecord) -> Result<i64> {
    let existing_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM clipboard_records WHERE content_hash = ?1",
            params![record.content_hash],
            |r| r.get(0),
        )
        .optional()?;

    if let Some(id) = existing_id {
        conn.execute(
            "UPDATE clipboard_records
             SET updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
                 source_app = COALESCE(?1, source_app)
             WHERE id = ?2",
            params![record.source_app, id],
        )?;
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO clipboard_records (
            content_type, content_text, content_image_thumb, content_image_path,
            content_file_path, content_hash, source_app, content_size,
            image_width, image_height
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            record.content_type.as_str(),
            record.content_text,
            record.content_image_thumb,
            record.content_image_path,
            record.content_file_path,
            record.content_hash,
            record.source_app,
            record.content_size,
            record.image_width,
            record.image_height,
        ],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn get_records(
    conn: &Connection,
    query: Option<&str>,
    content_type: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ClipboardRecordDto>> {
    let q = query.map(|s| s.trim()).filter(|s| !s.is_empty());
    let ct = content_type.map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "all");

    let mut sql = String::from(
        "SELECT id, content_type, content_text, content_image_thumb, content_image_path,
                content_file_path, source_app, content_size, image_width, image_height,
                is_pinned, pin_order, created_at, updated_at
         FROM clipboard_records WHERE 1=1",
    );

    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    let mut idx = 1;

    if let Some(t) = ct {
        sql.push_str(&format!(" AND content_type = ?{}", idx));
        params_vec.push(Box::new(t.to_string()));
        idx += 1;
    }

    if let Some(search) = q {
        let like_pattern = format!("%{}%", search);
        sql.push_str(&format!(
            " AND (content_text LIKE ?{0} OR content_file_path LIKE ?{0} OR source_app LIKE ?{0})",
            idx
        ));
        params_vec.push(Box::new(like_pattern));
        idx += 1;
    }

    sql.push_str(&format!(
        " ORDER BY is_pinned DESC, COALESCE(pin_order, 0) ASC, updated_at DESC, id DESC LIMIT ?{} OFFSET ?{}",
        idx,
        idx + 1
    ));
    params_vec.push(Box::new(limit));
    params_vec.push(Box::new(offset));

    let param_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(param_refs.as_slice(), map_row)?;

    let mut result = Vec::new();
    for r in rows {
        result.push(r?);
    }
    Ok(result)
}

pub fn get_record_by_id(conn: &Connection, id: i64) -> Result<Option<ClipboardRecordDto>> {
    conn.query_row(
        "SELECT id, content_type, content_text, content_image_thumb, content_image_path,
                content_file_path, source_app, content_size, image_width, image_height,
                is_pinned, pin_order, created_at, updated_at
         FROM clipboard_records WHERE id = ?1",
        params![id],
        map_row,
    )
    .optional()
}

pub fn toggle_pin(conn: &Connection, id: i64) -> Result<bool> {
    let current: i64 = conn.query_row(
        "SELECT is_pinned FROM clipboard_records WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    let next = if current == 0 { 1 } else { 0 };
    conn.execute(
        "UPDATE clipboard_records SET is_pinned = ?1 WHERE id = ?2",
        params![next, id],
    )?;
    Ok(next != 0)
}

pub fn delete_record(conn: &Connection, id: i64) -> Result<()> {
    let image_path: Option<String> = conn
        .query_row(
            "SELECT content_image_path FROM clipboard_records WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();

    conn.execute("DELETE FROM clipboard_records WHERE id = ?1", params![id])?;

    if let Some(path) = image_path {
        std::fs::remove_file(path).ok();
    }
    Ok(())
}

pub fn clear_history(conn: &Connection, include_pinned: bool) -> Result<usize> {
    let query_paths = if include_pinned {
        "SELECT content_image_path FROM clipboard_records WHERE content_image_path IS NOT NULL"
    } else {
        "SELECT content_image_path FROM clipboard_records WHERE is_pinned = 0 AND content_image_path IS NOT NULL"
    };

    {
        let mut stmt = conn.prepare(query_paths)?;
        let paths = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for p in paths.flatten() {
            std::fs::remove_file(p).ok();
        }
    }

    let deleted = if include_pinned {
        conn.execute("DELETE FROM clipboard_records", [])?
    } else {
        conn.execute("DELETE FROM clipboard_records WHERE is_pinned = 0", [])?
    };

    Ok(deleted)
}

pub fn get_total_count(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM clipboard_records", [], |r| r.get(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::manager::AppSettings;
    use crate::storage::cleanup::enforce_limits;

    fn setup_mem_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE clipboard_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                content_type TEXT NOT NULL,
                content_text TEXT,
                content_image_thumb BLOB,
                content_image_path TEXT,
                content_file_path TEXT,
                content_hash TEXT NOT NULL,
                source_app TEXT,
                content_size INTEGER NOT NULL DEFAULT 0,
                image_width INTEGER,
                image_height INTEGER,
                is_pinned INTEGER NOT NULL DEFAULT 0,
                pin_order INTEGER,
                created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
            );
            CREATE UNIQUE INDEX idx_content_hash ON clipboard_records(content_hash);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn image_identity_preserves_matching_legacy_records_and_distinguishes_dimensions() {
        let conn = setup_mem_db();
        let pixels_hash = "legacy-pixel-digest";
        conn.execute(
            "INSERT INTO clipboard_records (content_type, content_hash, image_width, image_height)
             VALUES ('image', ?1, 1, 2)",
            [pixels_hash],
        ).unwrap();

        assert_eq!(image_content_hash(&conn, pixels_hash, 1, 2).unwrap(), pixels_hash);
        assert_ne!(image_content_hash(&conn, pixels_hash, 2, 1).unwrap(), pixels_hash);
        assert_ne!(image_content_hash(&conn, pixels_hash, 2, 1).unwrap(), image_content_hash(&conn, pixels_hash, 1, 3).unwrap());
    }

    #[test]
    fn dedup_promotes_existing_record_without_duplicate() {
        let conn = setup_mem_db();
        let rec = NewClipboardRecord {
            content_type: ContentType::Text,
            content_text: Some("hello".into()),
            content_image_thumb: None,
            content_image_path: None,
            content_file_path: None,
            content_hash: hash_text("text", "hello"),
            source_app: Some("com.apple.Terminal".into()),
            content_size: 5,
            image_width: None,
            image_height: None,
        };
        let id1 = upsert_record(&conn, &rec).unwrap();
        let id2 = upsert_record(&conn, &rec).unwrap();
        assert_eq!(id1, id2);
        assert_eq!(get_total_count(&conn).unwrap(), 1);
    }

    #[test]
    fn cleanup_respects_max_records_and_preserves_pinned() {
        let conn = setup_mem_db();
        for i in 0..5 {
            let text = format!("item-{i}");
            let id = upsert_record(
                &conn,
                &NewClipboardRecord {
                    content_type: ContentType::Text,
                    content_text: Some(text.clone()),
                    content_image_thumb: None,
                    content_image_path: None,
                    content_file_path: None,
                    content_hash: hash_text("text", &text),
                    source_app: None,
                    content_size: text.len() as i64,
                    image_width: None,
                    image_height: None,
                },
            )
            .unwrap();
            if i == 0 {
                toggle_pin(&conn, id).unwrap();
            }
        }

        let mut settings = AppSettings::default();
        settings.max_records = 2;
        settings.max_age_days = 0;
        enforce_limits(&conn, &settings).unwrap();

        // 1 pinned + 2 unpinned = 3 total
        assert_eq!(get_total_count(&conn).unwrap(), 3);
    }
}
