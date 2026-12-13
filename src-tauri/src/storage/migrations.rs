//! Migrasi skema berurutan. Versi tersimpan di tabel `schema_version`.

use rusqlite::{Connection, OptionalExtension};

use crate::error::{AppError, AppResult};

/// Skema v1 = spec §5, ditambah:
/// - `accounts.cookie_status` (badge "Login ulang" bertahan setelah restart)
/// - `accounts.advanced_graphics` (JSON grafik lanjutan per akun dari modal edit)
const V1: &str = r#"
CREATE TABLE accounts (
  id TEXT PRIMARY KEY,
  roblox_user_id INTEGER NOT NULL UNIQUE,
  username TEXT NOT NULL,
  display_name TEXT NOT NULL,
  alias TEXT,
  avatar_url TEXT,
  cookie_enc BLOB NOT NULL,
  enc_kind TEXT NOT NULL DEFAULT 'dpapi',
  cookie_status TEXT NOT NULL DEFAULT 'valid',
  is_main INTEGER NOT NULL DEFAULT 0,
  target_kind TEXT,
  target_value TEXT,
  fps_cap INTEGER,
  graphics_level INTEGER,
  window_mode TEXT NOT NULL DEFAULT 'default',
  ram_limit_mb INTEGER,
  cpu_profile TEXT NOT NULL DEFAULT 'balanced',
  custom_cpu_cap INTEGER, custom_affinity INTEGER,
  advanced_graphics TEXT,
  auto_relaunch INTEGER NOT NULL DEFAULT 0,
  tracking_enabled INTEGER NOT NULL DEFAULT 0,
  tracking_crop TEXT,
  tags TEXT, sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, last_used_at TEXT
);

CREATE TABLE groups (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, color TEXT,
  place_id INTEGER,
  join_mode TEXT NOT NULL DEFAULT 'same',
  launch_delay_ms INTEGER NOT NULL DEFAULT 4000,
  sort_order INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE group_members (
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  PRIMARY KEY(group_id, account_id)
);

CREATE TABLE games (place_id INTEGER PRIMARY KEY, universe_id INTEGER, name TEXT NOT NULL, icon_url TEXT, favorite INTEGER NOT NULL DEFAULT 0, last_played_at TEXT);

CREATE TABLE sessions (
  id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  place_id INTEGER, job_id TEXT, pid INTEGER,
  started_at TEXT NOT NULL, ended_at TEXT,
  end_reason TEXT,
  avg_cpu REAL, avg_ram_mb REAL, peak_ram_mb REAL, avg_gpu REAL
);
CREATE INDEX sessions_account ON sessions(account_id, started_at DESC);

CREATE TABLE activity_log (id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL, level TEXT NOT NULL, account_id TEXT, message TEXT NOT NULL);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
"#;

/// v2 (Fase 7): jadwal start/stop akun atau group.
const V2: &str = r#"
CREATE TABLE schedules (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  action TEXT NOT NULL,
  target_kind TEXT NOT NULL,
  target_id TEXT NOT NULL,
  time TEXT NOT NULL,
  days INTEGER NOT NULL DEFAULT 127,
  enabled INTEGER NOT NULL DEFAULT 1,
  last_run TEXT
);
"#;

const MIGRATIONS: &[&str] = &[V1, V2];

pub fn current_version(conn: &Connection) -> AppResult<u32> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (v INTEGER NOT NULL);")?;
    let v: Option<u32> = conn
        .query_row("SELECT v FROM schema_version LIMIT 1", [], |r| r.get(0))
        .optional()?;
    Ok(v.unwrap_or(0))
}

/// Jalankan migrasi yang belum diterapkan, masing-masing dalam satu transaksi.
pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    let mut version = current_version(conn)?;
    let latest = MIGRATIONS.len() as u32;
    if version > latest {
        return Err(AppError::Db(format!(
            "Database dibuat oleh versi Fynx Launcher yang lebih baru (skema v{version}). Perbarui aplikasi."
        )));
    }
    while version < latest {
        let sql = MIGRATIONS
            .get(version as usize)
            .ok_or_else(|| AppError::Db("migrasi hilang".into()))?;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute("DELETE FROM schema_version", [])?;
        tx.execute("INSERT INTO schema_version (v) VALUES (?1)", [version + 1])?;
        tx.commit()?;
        version += 1;
        tracing::info!(version, "migrasi database diterapkan");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_fresh_db_and_is_idempotent() {
        let Ok(mut conn) = Connection::open_in_memory() else {
            panic!("sqlite memory");
        };
        assert!(migrate(&mut conn).is_ok());
        assert_eq!(current_version(&conn).ok(), Some(MIGRATIONS.len() as u32));
        assert!(migrate(&mut conn).is_ok());
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('accounts','groups','settings','sessions')",
                [],
                |r| r.get(0),
            )
            .unwrap_or_default();
        assert_eq!(tables, 4);
    }

    #[test]
    fn refuses_newer_schema() {
        let Ok(mut conn) = Connection::open_in_memory() else {
            panic!("sqlite memory");
        };
        assert!(migrate(&mut conn).is_ok());
        let _ = conn.execute("UPDATE schema_version SET v = 99", []);
        assert!(migrate(&mut conn).is_err());
    }
}
