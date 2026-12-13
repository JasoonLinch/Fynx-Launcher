//! Brankas cookie: status, buka/kunci, dan atur passphrase (spec §6.2).

use std::time::Duration;

use tauri::State;
use zeroize::Zeroizing;

use crate::crypto::vault::VaultStatus;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

const VAULT_SETTING: &str = "vault";

#[tauri::command]
pub fn vault_status(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    state.vault.status()
}

/// Pesan sekali tampil dari proses start (DB/settings rusak yang sudah di-backup).
#[tauri::command]
pub fn take_startup_notices(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    state.take_notices()
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, pass: String) -> AppResult<VaultStatus> {
    let pass = Zeroizing::new(pass);
    match state.vault.unlock(&pass) {
        Err(AppError::WrongPassphrase) => {
            // Perlambat tebakan beruntun.
            tokio::time::sleep(Duration::from_millis(600)).await;
            Err(AppError::WrongPassphrase)
        }
        other => other.and_then(|_| state.vault.status()),
    }
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> AppResult<VaultStatus> {
    state.vault.lock()?;
    state.vault.status()
}

/// Atur / ubah / hapus passphrase. Semua cookie dienkripsi ulang dalam satu transaksi;
/// konfigurasi brankas baru disimpan hanya bila transaksi berhasil.
/// - `old`: passphrase saat ini (wajib bila mode passphrase aktif)
/// - `next`: passphrase baru, atau `null` untuk kembali ke DPAPI
#[tauri::command]
pub async fn set_passphrase(
    state: State<'_, AppState>,
    old: Option<String>,
    next: Option<String>,
) -> AppResult<VaultStatus> {
    let old = old.map(Zeroizing::new);
    let next = next.map(Zeroizing::new);
    let rekey = match state.vault.prepare_change(
        old.as_deref().map(String::as_str),
        next.as_deref().map(String::as_str),
    ) {
        Err(AppError::WrongPassphrase) => {
            tokio::time::sleep(Duration::from_millis(600)).await;
            return Err(AppError::WrongPassphrase);
        }
        other => other?,
    };
    let config_json =
        serde_json::to_string(&rekey.config).map_err(|e| AppError::Db(e.to_string()))?;
    {
        let mut db = state.db()?;
        db.rekey_cookies(
            |blob, kind| rekey.reencrypt(blob, kind),
            (VAULT_SETTING, &config_json),
        )?;
    }
    state.vault.commit(rekey)?;
    tracing::info!(passphrase = next.is_some(), "mode brankas diubah");
    state.vault.status()
}
