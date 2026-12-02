use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::Connection;

/// Buka (atau buat) database dan jalankan semua migrasi yang belum dijalankan.
/// Migrasi = file `migrations/NNNN_*.sql`, diurutkan berdasarkan nama file.
pub fn open(db_path: &Path) -> Result<Connection> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("membuat data dir {}", parent.display()))?;
    }
    let conn = Connection::open(db_path)
        .with_context(|| format!("membuka database {}", db_path.display()))?;
    conn.pragma_update(None, "journal_mode", "WAL").ok();
    conn.pragma_update(None, "foreign_keys", "ON").ok();
    migrate(&conn)?;
    Ok(conn)
}

/// Migrasi tertanam di binary (bekerja di Docker tanpa file terpisah).
/// Tambah migrasi baru = buat file SQL + daftarkan di sini (lihat AGENTS.md).
const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_social.sql", include_str!("../migrations/0001_social.sql")),
    ("0002_tasks.sql", include_str!("../migrations/0002_tasks.sql")),
    ("0003_office_config.sql", include_str!("../migrations/0003_office_config.sql")),
    ("0004_user_profile.sql", include_str!("../migrations/0004_user_profile.sql")),
    ("0005_agent_tokens.sql", include_str!("../migrations/0005_agent_tokens.sql")),
    ("0006_workspaces.sql", include_str!("../migrations/0006_workspaces.sql")),
];

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
            name TEXT PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;

    for (name, sql) in MIGRATIONS {
        let done: i64 = conn.query_row(
            "SELECT COUNT(*) FROM _migrations WHERE name = ?1",
            [name],
            |row| row.get(0),
        )?;
        if done > 0 {
            continue;
        }
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)
            .with_context(|| format!("menjalankan migrasi {name}"))?;
        tx.execute(
            "INSERT INTO _migrations (name, applied_at) VALUES (?1, ?2)",
            rusqlite::params![name, now()],
        )?;
        tx.commit()?;
        tracing::info!(migrasi = %name, "migrasi diterapkan");
    }
    Ok(())
}

/// Unix timestamp detik.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
