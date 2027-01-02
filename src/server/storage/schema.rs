// Storage schema and path: SQLite layout, connection settings, and default database location. A version mismatch drops and rebuilds; there is no migration.

use std::path::PathBuf;

use anyhow::{Context, Result};
use rusqlite::Connection;

// The sessions database's file name.
pub const DB_FILE: &str = "history.db";

// Layout version. A mismatch wipes the database and rebuilds it.
pub const SCHEMA_VERSION: i64 = 20;

// Where the sessions database lives by default: the platform's data directory plus `DB_FILE`.
pub fn default_path() -> PathBuf {
    crate::platform::env::data_dir().join(DB_FILE)
}

// Open (or create) the database and make sure its layout is current.
pub fn prepare(path: &std::path::Path) -> Result<Connection> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("cannot create data directory {}", dir.display()))?;
    }
    let conn = Connection::open(path)
        .with_context(|| format!("cannot open database {}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "cache_size", -4000)?;
    conn.set_prepared_statement_cache_capacity(32);
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != SCHEMA_VERSION {
        conn.pragma_update(None, "foreign_keys", "OFF")?;
        conn.execute_batch(
            "DROP TABLE IF EXISTS aliases;
             DROP TABLE IF EXISTS memos;
             DROP TABLE IF EXISTS artifacts;
             DROP TABLE IF EXISTS cwd_history;
             DROP TABLE IF EXISTS session_turns;
             DROP TABLE IF EXISTS turns;
             DROP TABLE IF EXISTS request_meta;
             DROP TABLE IF EXISTS blocks;
             DROP TABLE IF EXISTS session_stats;
             DROP TABLE IF EXISTS sessions;",
        )?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    }
    conn.execute_batch(include_str!("schema.sql"))?;
    Ok(conn)
}
