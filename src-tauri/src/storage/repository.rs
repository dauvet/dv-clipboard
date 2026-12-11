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
        is_secure: row.get::<_, i64>("is_secure")? != 0,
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

pub fn get_source_apps(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT source_app FROM clipboard_records WHERE source_app IS NOT NULL AND source_app != ''
         GROUP BY source_app ORDER BY MAX(updated_at) DESC, source_app",
    )?;
    let rows = stmt.query_map([], |row| row.get(0))?;
    rows.collect()
}

pub fn get_records(
    conn: &Connection,
    query: Option<&str>,
    content_type: Option<&str>,
    source_app: Option<&str>,
    related_app: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ClipboardRecordDto>> {
    let q = query.map(|s| s.trim()).filter(|s| !s.is_empty());
    let ct = content_type.map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "all");

    let mut sql = String::from(
        "SELECT id, content_type, content_text, content_image_thumb, content_image_path,
                content_file_path, source_app, content_size, image_width, image_height,
                is_pinned, is_secure, pin_order, created_at, updated_at
         FROM clipboard_records WHERE 1=1",
    );

    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    let mut idx = 1;

    if let Some(t) = ct {
        sql.push_str(&format!(" AND content_type = ?{}", idx));
        params_vec.push(Box::new(t.to_string()));
        idx += 1;
    }

    if let Some(app) = source_app {
        sql.push_str(&format!(" AND source_app = ?{}", idx));
        params_vec.push(Box::new(app.to_owned()));
        idx += 1;
    }

    if let Some(app) = related_app {
        sql.push_str(&format!(" AND (source_app = ?{idx} OR id IN (SELECT record_id FROM paste_apps WHERE app = ?{idx}))"));
        params_vec.push(Box::new(app.to_owned()));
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
                is_pinned, is_secure, pin_order, created_at, updated_at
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
        "UPDATE clipboard_records
         SET is_pinned = ?1,
             is_secure = CASE WHEN ?1 = 0 THEN 0 ELSE is_secure END
         WHERE id = ?2",
        params![next, id],
    )?;
    Ok(next != 0)
}

pub fn toggle_secure(conn: &Connection, id: i64) -> Result<bool> {
    let (is_pinned, is_secure): (i64, i64) = conn.query_row(
        "SELECT is_pinned, is_secure FROM clipboard_records WHERE id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if is_pinned == 0 {
        return Ok(false);
    }
    let next = if is_secure == 0 { 1 } else { 0 };
    conn.execute(
        "UPDATE clipboard_records SET is_secure = ?1 WHERE id = ?2",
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
        super::database::remove_stored_image(conn, &path);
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
            super::database::remove_stored_image(conn, &p);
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
                is_secure INTEGER NOT NULL DEFAULT 0,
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
    fn source_filter_composes_with_search_type_and_pagination() {
        let conn = setup_mem_db();
        conn.execute_batch(
            "INSERT INTO clipboard_records (source_app, content_type, content_text, content_hash, updated_at)
             VALUES ('Chrome', 'text', 'link one', 'a', '1'), ('Chrome', 'text', 'link two', 'b', '2'),
                    ('Chrome Beta', 'text', 'link three', 'c', '3'), ('Chrome', 'image', NULL, 'd', '4'),
                    (NULL, 'text', 'link four', 'e', '5')",
        ).unwrap();
        assert_eq!(get_source_apps(&conn).unwrap(), ["Chrome", "Chrome Beta"]);
        let page = get_records(&conn, Some("link"), Some("text"), Some("Chrome"), None, 1, 1).unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].content_text.as_deref(), Some("link one"));
    }

    #[test]
    fn related_app_finds_sources_and_destinations_and_cleans_up_deleted_items() {
        let conn = setup_mem_db();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        super::super::database::Database::run_migrations(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO clipboard_records (content_type, content_hash, source_app) VALUES
                ('text', 'a', 'Slack'), ('text', 'b', 'Chrome'), ('text', 'c', 'Mail');
             INSERT INTO paste_apps VALUES ('Slack', 1), ('Slack', 2), ('Mail', 2);"
        ).unwrap();
        let rows = get_records(&conn, None, None, None, Some("Slack"), 60, 0).unwrap();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| [1, 2].contains(&r.id)));
        conn.execute("DELETE FROM clipboard_records WHERE id = 2", []).unwrap();
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM paste_apps", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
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

    #[test]
    fn toggle_secure_requires_pinned_and_resets_on_unpin() {
        let conn = setup_mem_db();
        let id = upsert_record(
            &conn,
            &NewClipboardRecord {
                content_type: ContentType::Text,
                content_text: Some("sk-secret-token-1234".into()),
                content_image_thumb: None,
                content_image_path: None,
                content_file_path: None,
                content_hash: hash_text("text", "sk-secret-token-1234"),
                source_app: None,
                content_size: 20,
                image_width: None,
                image_height: None,
            },
        )
        .unwrap();

        // Unpinned item cannot be secured
        assert!(!toggle_secure(&conn, id).unwrap());
        assert!(!get_record_by_id(&conn, id).unwrap().unwrap().is_secure);

        // Pin then toggle secure on and off
        assert!(toggle_pin(&conn, id).unwrap());
        assert!(toggle_secure(&conn, id).unwrap());
        assert!(get_record_by_id(&conn, id).unwrap().unwrap().is_secure);

        // Unpinning resets is_secure
        assert!(!toggle_pin(&conn, id).unwrap());
        assert!(!get_record_by_id(&conn, id).unwrap().unwrap().is_secure);
    }

    #[test]
    fn migration_adds_is_secure_to_legacy_table() {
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
            INSERT INTO clipboard_records (content_type, content_text, content_hash, is_pinned)
            VALUES ('text', 'legacy-secret', 'legacy-hash', 1);",
        )
        .unwrap();

        super::super::database::Database::run_migrations(&conn).unwrap();

        let rec = get_record_by_id(&conn, 1).unwrap().unwrap();
        assert!(rec.is_pinned);
        assert!(!rec.is_secure);
        assert!(toggle_secure(&conn, 1).unwrap());
        assert!(get_record_by_id(&conn, 1).unwrap().unwrap().is_secure);
    }
}
