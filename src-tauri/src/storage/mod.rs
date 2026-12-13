//! Penyimpanan SQLite (`%APPDATA%\FynxLauncher\fynx.db`, WAL).
//! Semua tulis lewat satu `Db` di balik `Mutex` (satu writer).

pub mod accounts;
pub mod codec;
pub mod groups;
pub mod migrations;
pub mod schedules;
pub mod stats;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::models::SessionSummary;

pub struct Db {
    conn: Connection,
}

/// Hasil membuka DB. `recovered_from` terisi bila file lama rusak dan sudah
/// dipindahkan ke file backup sebelum DB baru dibuat.
pub struct Opened {
    pub db: Db,
    pub recovered_from: Option<PathBuf>,
}

fn configure(conn: &Connection) -> AppResult<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// `true` bila file bisa dibuka sebagai SQLite dan lolos `quick_check`.
fn healthy(conn: &Connection) -> bool {
    conn.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))
        .is_ok_and(|s| s == "ok")
}

impl Db {
    pub fn open(path: &Path) -> AppResult<Opened> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| AppError::Db(format!("Gagal membuat folder data: {e}")))?;
        }
        let mut recovered_from = None;
        // Koneksi ke file rusak harus ditutup dulu: di Windows file yang terbuka tidak bisa di-rename.
        let existing = Connection::open(path).ok().filter(healthy);
        let conn = match existing {
            Some(c) => c,
            None => {
                // Rusak: pindahkan (bukan hapus) ke backup, lalu mulai baru.
                let backup = backup_path(path);
                move_with_sidecars(path, &backup)?;
                tracing::warn!(backup = %backup.display(), "database rusak, dipindahkan ke backup");
                recovered_from = Some(backup);
                Connection::open(path)?
            }
        };
        configure(&conn)?;
        let mut db = Db { conn };
        migrations::migrate(&mut db.conn)?;
        Ok(Opened { db, recovered_from })
    }

    #[cfg(test)]
    pub fn open_in_memory() -> AppResult<Db> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut db = Db { conn };
        migrations::migrate(&mut db.conn)?;
        Ok(db)
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.conn
            .path()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    }

    /// Salin DB ke file backup (dipakai bila settings rusak sebelum di-reset).
    pub fn backup_copy(&self) -> AppResult<PathBuf> {
        let src = self
            .path()
            .ok_or_else(|| AppError::Db("DB tanpa file".into()))?;
        let dst = backup_path(&src);
        let dst_str = dst.to_string_lossy().replace('\'', "''");
        self.conn
            .execute_batch(&format!("VACUUM INTO '{dst_str}'"))?;
        Ok(dst)
    }

    // ---- settings ----

    pub fn setting(&self, key: &str) -> AppResult<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, value],
        )?;
        Ok(())
    }

    // ---- groups, games, sessions ----

    pub fn game_name(&self, place_id: u64) -> AppResult<Option<String>> {
        let id =
            i64::try_from(place_id).map_err(|_| AppError::invalid("Place ID terlalu besar"))?;
        Ok(self
            .conn
            .query_row("SELECT name FROM games WHERE place_id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Catat sesi baru saat instance mulai berjalan.
    pub fn insert_session(
        &self,
        account_id: &str,
        place_id: Option<u64>,
        job_id: Option<&str>,
        pid: u32,
    ) -> AppResult<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let place = place_id
            .map(i64::try_from)
            .transpose()
            .map_err(|_| AppError::invalid("Place ID terlalu besar"))?;
        let now = codec::now_iso();
        self.conn.execute(
            "INSERT INTO sessions (id, account_id, place_id, job_id, pid, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![id, account_id, place, job_id, pid, now],
        )?;
        self.conn.execute(
            "UPDATE accounts SET last_used_at = ?1 WHERE id = ?2",
            rusqlite::params![now, account_id],
        )?;
        Ok(id)
    }

    pub fn end_session(&self, id: &str, reason: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE sessions SET ended_at = ?1, end_reason = ?2 WHERE id = ?3 AND ended_at IS NULL",
            rusqlite::params![codec::now_iso(), reason, id],
        )?;
        Ok(())
    }

    /// Simpan rata-rata/peak metrik sesi (dari MetricsLoop) saat sesi berakhir.
    pub fn save_session_stats(
        &self,
        id: &str,
        avg_cpu: f64,
        avg_ram_mb: f64,
        peak_ram_mb: f64,
        avg_gpu: Option<f64>,
    ) -> AppResult<()> {
        self.conn.execute(
            "UPDATE sessions SET avg_cpu = ?1, avg_ram_mb = ?2, peak_ram_mb = ?3, avg_gpu = ?4 WHERE id = ?5",
            rusqlite::params![avg_cpu, avg_ram_mb, peak_ram_mb, avg_gpu, id],
        )?;
        Ok(())
    }

    /// Sesi yang masih "terbuka" dari run sebelumnya (app ditutup saat Roblox jalan).
    pub fn close_orphan_sessions(&self) -> AppResult<usize> {
        Ok(self.conn.execute(
            "UPDATE sessions SET ended_at = ?1, end_reason = 'untracked' WHERE ended_at IS NULL",
            [codec::now_iso()],
        )?)
    }

    pub fn list_sessions(&self, account_id: &str, limit: u32) -> AppResult<Vec<SessionSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.account_id, g.name, s.started_at, s.ended_at, s.end_reason,
                    s.avg_cpu, s.avg_ram_mb, s.peak_ram_mb
             FROM sessions s LEFT JOIN games g ON g.place_id = s.place_id
             WHERE s.account_id = ?1 ORDER BY s.started_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(rusqlite::params![account_id, limit], |r| {
            Ok(SessionSummary {
                id: r.get(0)?,
                account_id: r.get(1)?,
                game_name: r.get(2)?,
                started_at: r.get(3)?,
                ended_at: r.get(4)?,
                end_reason: r.get(5)?,
                avg_cpu: r.get(6)?,
                avg_ram_mb: r.get(7)?,
                peak_ram_mb: r.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let ts = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "prism".into());
    path.with_file_name(format!("{name}.backup-{ts}.db"))
}

/// Pindahkan file DB beserta `-wal`/`-shm` bila ada.
fn move_with_sidecars(src: &Path, dst: &Path) -> AppResult<()> {
    if src.exists() {
        std::fs::rename(src, dst)
            .map_err(|e| AppError::Db(format!("Gagal membuat backup DB: {e}")))?;
    }
    for suffix in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{suffix}", src.display()));
        if side.exists() {
            let _ = std::fs::rename(&side, PathBuf::from(format!("{}{suffix}", dst.display())));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("prism-test-{tag}-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn session_lifecycle() {
        let Ok(db) = Db::open_in_memory() else {
            panic!("db")
        };
        let new = crate::storage::accounts::NewAccount {
            roblox_user_id: 1,
            username: "a".into(),
            display_name: "a".into(),
            avatar_url: None,
            alias: None,
        };
        let Ok(acc) = db.insert_account(&new, b"x", crate::crypto::vault::EncKind::Dpapi) else {
            panic!("acc")
        };
        let Ok(sid) = db.insert_session(&acc.id, Some(1818), None, 42) else {
            panic!("session")
        };
        assert!(db
            .get_account(&acc.id)
            .is_ok_and(|a| a.last_used_at.is_some()));
        assert!(db.end_session(&sid, "closed").is_ok());
        let list = db.list_sessions(&acc.id, 10).unwrap_or_default();
        assert_eq!(
            list.first().and_then(|s| s.end_reason.as_deref()),
            Some("closed")
        );
        // Sesi yang sudah berakhir tidak ditimpa.
        assert!(db.end_session(&sid, "crash").is_ok());
        assert_eq!(db.close_orphan_sessions().ok(), Some(0));
        let _ = db.insert_session(&acc.id, None, Some("job"), 43);
        assert_eq!(db.close_orphan_sessions().ok(), Some(1));
    }

    #[test]
    fn settings_roundtrip() {
        let Ok(db) = Db::open_in_memory() else {
            panic!("db")
        };
        assert!(matches!(db.setting("x"), Ok(None)));
        assert!(db.set_setting("x", "1").is_ok());
        assert!(db.set_setting("x", "2").is_ok());
        assert_eq!(db.setting("x").ok().flatten().as_deref(), Some("2"));
    }

    #[test]
    fn corrupt_file_is_backed_up_not_deleted() {
        let dir = temp_dir("corrupt");
        let path = dir.join("prism.db");
        let _ = std::fs::write(
            &path,
            b"ini bukan database sqlite sama sekali, hanya teks acak",
        );
        let Ok(opened) = Db::open(&path) else {
            panic!("open gagal")
        };
        let backup = opened.recovered_from.clone().unwrap_or_default();
        assert!(backup.exists(), "backup harus ada");
        let kept = std::fs::read(&backup).unwrap_or_default();
        assert!(kept.starts_with(b"ini bukan database"));
        assert!(opened.db.list_groups().is_ok());
        drop(opened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reopen_keeps_data() {
        let dir = temp_dir("reopen");
        let path = dir.join("prism.db");
        if let Ok(o) = Db::open(&path) {
            assert!(o.recovered_from.is_none());
            assert!(o.db.set_setting("k", "v").is_ok());
        }
        let Ok(o) = Db::open(&path) else {
            panic!("open ulang gagal")
        };
        assert_eq!(o.db.setting("k").ok().flatten().as_deref(), Some("v"));
        drop(o);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
