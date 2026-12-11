use crate::settings::manager::AppSettings;
use rusqlite::{params, Connection, Result};

/// Enforces max_records and max_age_days limits.
/// Pinned items are NEVER automatically deleted.
pub fn enforce_limits(conn: &Connection, settings: &AppSettings) -> Result<usize> {
    let mut total_deleted = 0usize;

    // 1. Time-based cleanup (TTL in days; 0 = unlimited)
    if settings.max_age_days > 0 {
        let modifier = format!("-{} days", settings.max_age_days);
        let mut stmt = conn.prepare(
            "SELECT content_image_path FROM clipboard_records
             WHERE is_pinned = 0
               AND updated_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)
               AND content_image_path IS NOT NULL",
        )?;
        let paths = stmt.query_map(params![modifier], |r| r.get::<_, String>(0))?;
        for p in paths.flatten() {
            super::database::remove_stored_image(conn, &p);
        }

        total_deleted += conn.execute(
            "DELETE FROM clipboard_records
             WHERE is_pinned = 0
               AND updated_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)",
            params![modifier],
        )?;
    }

    // 2. Count-based cleanup (max_records; 0 = unlimited)
    if settings.max_records > 0 {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM clipboard_records WHERE is_pinned = 0",
            [],
            |r| r.get(0),
        )?;

        if count > settings.max_records {
            let excess = count - settings.max_records;
            {
                let mut stmt = conn.prepare(
                    "SELECT content_image_path FROM clipboard_records
                     WHERE id IN (
                         SELECT id FROM clipboard_records
                         WHERE is_pinned = 0
                         ORDER BY updated_at ASC
                         LIMIT ?1
                     ) AND content_image_path IS NOT NULL",
                )?;
                let paths = stmt.query_map(params![excess], |r| r.get::<_, String>(0))?;
                for p in paths.flatten() {
                    super::database::remove_stored_image(conn, &p);
                }
            }

            total_deleted += conn.execute(
                "DELETE FROM clipboard_records WHERE id IN (
                    SELECT id FROM clipboard_records
                    WHERE is_pinned = 0
                    ORDER BY updated_at ASC
                    LIMIT ?1
                )",
                params![excess],
            )?;
        }
    }

    Ok(total_deleted)
}
