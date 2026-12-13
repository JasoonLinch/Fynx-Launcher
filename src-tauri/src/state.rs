//! State global aplikasi yang dibagikan ke command via `tauri::State`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use zeroize::Zeroizing;

use crate::crypto::vault::{Vault, VaultConfig};
use crate::error::{AppError, AppResult};
use crate::launch::settings::{LaunchSettings, SETTINGS_KEY as LAUNCH_SETTINGS};
use crate::launch::Launcher;
use crate::roblox::api::{AuthUser, RobloxApi};
use crate::storage::Db;
use crate::windows_ui::effects::WindowEffect;

/// Nama folder data di `%APPDATA%` (ubah bersama `src/config/app.ts` bila rename).
pub const DATA_DIR_NAME: &str = "FynxLauncher";
/// Folder data dari nama lama (Prism Manager); dipindah otomatis sekali.
const LEGACY_DATA_DIR_NAMES: &[&str] = &["PrismManager"];
const VAULT_SETTING: &str = "vault";

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

pub fn data_dir() -> AppResult<PathBuf> {
    let appdata = std::env::var_os("APPDATA")
        .ok_or_else(|| AppError::Db("%APPDATA% tidak ditemukan".into()))?;
    let base = PathBuf::from(appdata);
    let dir = base.join(DATA_DIR_NAME);
    migrate_legacy_dir(&base, &dir);
    Ok(dir)
}

const DB_FILE: &str = "fynx.db";
const LEGACY_DB_FILE: &str = "prism.db";

/// Ganti nama file DB lama (beserta -wal/-shm) bila DB baru belum ada.
fn migrate_legacy_db(dir: &std::path::Path) {
    let old = dir.join(LEGACY_DB_FILE);
    if dir.join(DB_FILE).exists() || !old.exists() {
        return;
    }
    for suffix in ["", "-wal", "-shm"] {
        let from = dir.join(format!("{LEGACY_DB_FILE}{suffix}"));
        if from.exists() {
            if let Err(err) = std::fs::rename(&from, dir.join(format!("{DB_FILE}{suffix}"))) {
                tracing::warn!(%err, "gagal mengganti nama database lama");
            }
        }
    }
}

/// Pindahkan folder data lama ke nama baru bila folder baru belum ada.
fn migrate_legacy_dir(base: &std::path::Path, dir: &std::path::Path) {
    if dir.exists() {
        return;
    }
    for name in LEGACY_DATA_DIR_NAMES {
        let old = base.join(name);
        if old.is_dir() {
            match std::fs::rename(&old, dir) {
                Ok(()) => tracing::info!(from = %old.display(), "folder data lama dipindahkan"),
                Err(err) => {
                    tracing::warn!(%err, from = %old.display(), "gagal memindahkan folder data lama")
                }
            }
            return;
        }
    }
}

/// Akun hasil preview import yang menunggu konfirmasi user (cookie tetap di backend).
pub struct PendingImport {
    pub cookie: Zeroizing<String>,
    pub user: AuthUser,
    pub avatar_url: Option<String>,
    pub created: Instant,
}

pub struct AppState {
    window_effect: Mutex<WindowEffect>,
    db: Mutex<Db>,
    pub vault: Vault,
    pub api: RobloxApi,
    /// Launch nyata: antrean, registry instance, singleton Multi Roblox.
    pub launcher: Launcher,
    /// Automation & window (Fase 7).
    pub automation: crate::automation::Automation,
    /// Tray, notifikasi, autostart, keluar (Fase 8).
    pub shell: crate::shell::Shell,
    pub imports: Mutex<HashMap<String, PendingImport>>,
    /// Pesan sekali tampil saat start (mis. DB rusak sudah di-backup).
    notices: Mutex<Vec<String>>,
}

/// Baca konfigurasi brankas. Bila rusak: backup DB dulu, lalu reset ke DPAPI
/// (verifier lama tetap ada di file backup — tidak dibuang diam-diam).
fn load_vault_config(db: &Db, notices: &mut Vec<String>) -> AppResult<VaultConfig> {
    match db.setting(VAULT_SETTING)? {
        None => {
            db.set_setting(
                VAULT_SETTING,
                &serde_json::to_string(&VaultConfig::Dpapi).unwrap_or_default(),
            )?;
            Ok(VaultConfig::Dpapi)
        }
        Some(raw) => match serde_json::from_str::<VaultConfig>(&raw) {
            Ok(c) => Ok(c),
            Err(_) => {
                let backup = db.backup_copy()?;
                db.set_setting(
                    VAULT_SETTING,
                    &serde_json::to_string(&VaultConfig::Dpapi).unwrap_or_default(),
                )?;
                tracing::warn!(backup = %backup.display(), "konfigurasi brankas rusak, di-reset ke DPAPI");
                notices.push(format!(
                    "Pengaturan keamanan rusak dan dikembalikan ke mode DPAPI. Backup: {}. Akun yang dilindungi passphrase perlu ditambah ulang.",
                    backup.display()
                ));
                Ok(VaultConfig::Dpapi)
            }
        },
    }
}

impl AppState {
    pub fn init(dir: &Path) -> AppResult<Self> {
        migrate_legacy_db(dir);
        let opened = Db::open(&dir.join(DB_FILE))?;
        let mut notices = Vec::new();
        if let Some(backup) = &opened.recovered_from {
            notices.push(format!(
                "Database rusak dan sudah dipindahkan ke {}. Fynx Launcher mulai dengan database baru.",
                backup.display()
            ));
        }
        let config = load_vault_config(&opened.db, &mut notices)?;
        let closed = opened.db.close_orphan_sessions()?;
        if closed > 0 {
            tracing::info!(closed, "sesi dari run sebelumnya ditutup (untracked)");
        }
        let launch = LaunchSettings::from_json(opened.db.setting(LAUNCH_SETTINGS)?.as_deref());
        let launcher = Launcher::new(launch, &opened.db);
        let automation = crate::automation::Automation::load(&opened.db);
        let shell = crate::shell::Shell::load(&opened.db);
        let pruned = opened.db.prune_schedules()?;
        if pruned > 0 {
            tracing::info!(pruned, "jadwal tanpa target dihapus");
        }
        Ok(Self {
            window_effect: Mutex::new(WindowEffect::None),
            db: Mutex::new(opened.db),
            vault: Vault::new(config),
            api: RobloxApi::new()?,
            launcher,
            automation,
            shell,
            imports: Mutex::new(HashMap::new()),
            notices: Mutex::new(notices),
        })
    }

    pub fn window_effect(&self) -> AppResult<WindowEffect> {
        Ok(*self.window_effect.lock()?)
    }

    pub fn set_window_effect(&self, effect: WindowEffect) -> AppResult<()> {
        *self.window_effect.lock()? = effect;
        Ok(())
    }

    pub fn db(&self) -> AppResult<MutexGuard<'_, Db>> {
        Ok(self.db.lock()?)
    }

    pub fn take_notices(&self) -> AppResult<Vec<String>> {
        Ok(std::mem::take(&mut *self.notices.lock()?))
    }

    /// Cookie terdekripsi akun (cache brankas). Guard DB dilepas sebelum kembali.
    pub fn cookie(&self, id: &str) -> AppResult<Zeroizing<String>> {
        let db = self.db()?;
        self.vault.cookie(id, || db.cookie_blob(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_data_is_migrated_once() {
        let base = temp_dir();
        let old = base.join("PrismManager");
        let _ = std::fs::create_dir_all(&old);
        let _ = std::fs::write(old.join("prism.db"), b"db");
        let _ = std::fs::write(old.join("prism.db-wal"), b"wal");
        let dir = base.join(DATA_DIR_NAME);
        migrate_legacy_dir(&base, &dir);
        migrate_legacy_db(&dir);
        assert!(!old.exists());
        assert_eq!(
            std::fs::read(dir.join("fynx.db")).ok(),
            Some(b"db".to_vec())
        );
        assert_eq!(
            std::fs::read(dir.join("fynx.db-wal")).ok(),
            Some(b"wal".to_vec())
        );
        // Folder baru sudah ada → tidak disentuh lagi.
        let _ = std::fs::create_dir_all(&old);
        migrate_legacy_dir(&base, &dir);
        assert!(old.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("fynx-state-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn init_creates_db_and_dpapi_vault() {
        let dir = temp_dir();
        let Ok(state) = AppState::init(&dir) else {
            panic!("init gagal")
        };
        assert!(matches!(state.vault.status(), Ok(s) if !s.passphrase && !s.locked));
        assert!(state.take_notices().is_ok_and(|n| n.is_empty()));
        assert!(matches!(state.window_effect(), Ok(WindowEffect::None)));
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_vault_setting_is_backed_up_and_reset() {
        let dir = temp_dir();
        if let Ok(s) = AppState::init(&dir) {
            let _ = s.db().map(|db| db.set_setting(VAULT_SETTING, "{rusak"));
        }
        let Ok(state) = AppState::init(&dir) else {
            panic!("init ulang gagal")
        };
        let notices = state.take_notices().unwrap_or_default();
        assert_eq!(notices.len(), 1);
        let backups = std::fs::read_dir(&dir)
            .map(|it| {
                it.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().contains("backup"))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(backups, 1);
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
