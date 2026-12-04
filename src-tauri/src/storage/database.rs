use rusqlite::{Connection, Result};
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Database {
    pub conn: Mutex<Connection>,
    pub images_dir: PathBuf,
}

impl Database {
    pub fn init(app_data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&app_data_dir).ok();
        let images_dir = app_data_dir.join("images");
        std::fs::create_dir_all(&images_dir).ok();

        let db_path = app_data_dir.join("dv_clipboard.db");
        let conn = Connection::open(db_path)?;

        // Enable WAL mode for high-concurrency non-blocking reads/writes
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA temp_store = MEMORY;
            ",
        )?;

        Self::run_migrations(&conn)?;

        Ok(Self {
            conn: Mutex::new(conn),
            images_dir,
        })
    }

    pub(super) fn run_migrations(conn: &Connection) -> Result<()> {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS clipboard_records (
                id                  INTEGER PRIMARY KEY AUTOINCREMENT,
                content_type        TEXT NOT NULL CHECK(content_type IN ('text', 'image', 'file')),
                content_text        TEXT,
                content_image_thumb BLOB,
                content_image_path  TEXT,
                content_file_path   TEXT,
                content_hash        TEXT NOT NULL,
                source_app          TEXT,
                content_size        INTEGER NOT NULL DEFAULT 0,
                image_width         INTEGER,
                image_height        INTEGER,
                is_pinned           INTEGER NOT NULL DEFAULT 0,
                is_secure           INTEGER NOT NULL DEFAULT 0,
                pin_order           INTEGER,
                created_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
                updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_content_hash ON clipboard_records(content_hash);
            CREATE INDEX IF NOT EXISTS idx_source_app_updated ON clipboard_records(source_app, updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_updated_at ON clipboard_records(updated_at DESC);
            CREATE INDEX IF NOT EXISTS idx_content_type ON clipboard_records(content_type);
            CREATE INDEX IF NOT EXISTS idx_is_pinned ON clipboard_records(is_pinned);

            CREATE TABLE IF NOT EXISTS paste_apps (
                app TEXT NOT NULL,
                record_id INTEGER NOT NULL REFERENCES clipboard_records(id) ON DELETE CASCADE,
                PRIMARY KEY(app, record_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS idx_paste_record ON paste_apps(record_id);

            CREATE TABLE IF NOT EXISTS settings (
                key         TEXT PRIMARY KEY,
                value       TEXT NOT NULL,
                updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
            );
            ",
        )?;

        let mut stmt = conn.prepare("PRAGMA table_info(clipboard_records)")?;
        let has_is_secure = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .any(|name| name.map(|n| n == "is_secure").unwrap_or(false));
        if !has_is_secure {
            conn.execute(
                "ALTER TABLE clipboard_records ADD COLUMN is_secure INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }

        Ok(())
    }
}
