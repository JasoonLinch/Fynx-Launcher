//! Alur akun yang dipakai bersama oleh tempel cookie, login WebView, dan import.

use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};
use crate::models::account::{Account, CookieStatus};
use crate::models::validate::normalize_alias;
use crate::roblox::api::AuthUser;
use crate::state::AppState;
use crate::storage::accounts::NewAccount;

pub struct Added {
    pub account: Account,
    /// `false` bila akun sudah ada dan cookie-nya diperbarui (login ulang).
    pub created: bool,
}

/// Simpan akun yang identitasnya sudah divalidasi Roblox.
/// Bila user ID sudah ada → cookie diganti (login ulang) dan status kembali valid.
pub fn store_validated(
    state: &AppState,
    cookie: &str,
    user: &AuthUser,
    avatar_url: Option<&str>,
    alias: Option<String>,
) -> AppResult<Added> {
    let (blob, kind) = state.vault.encrypt(cookie)?;
    let db = state.db()?;
    match db.find_by_roblox_id(user.id)? {
        Some(id) => {
            db.replace_cookie(&id, &blob, kind)?;
            db.set_identity(&id, &user.name, &user.display_name, avatar_url)?;
            state.vault.forget(&id)?;
            Ok(Added {
                account: db.get_account(&id)?,
                created: false,
            })
        }
        None => {
            let new = NewAccount {
                roblox_user_id: user.id,
                username: user.name.clone(),
                display_name: user.display_name.clone(),
                avatar_url: avatar_url.map(str::to_owned),
                alias: normalize_alias(alias)?,
            };
            Ok(Added {
                account: db.insert_account(&new, &blob, kind)?,
                created: true,
            })
        }
    }
}

/// Validasi cookie ke Roblox lalu simpan terenkripsi.
pub async fn add_with_cookie(
    state: &AppState,
    cookie: Zeroizing<String>,
    alias: Option<String>,
) -> AppResult<Added> {
    // Cek kunci dulu agar tidak memanggil jaringan sia-sia.
    if state.vault.status()?.locked {
        return Err(AppError::Locked);
    }
    let user = match state.api.authenticated(&cookie).await {
        Err(AppError::Unauthorized) => {
            return Err(AppError::invalid(
                "Cookie ditolak Roblox — kedaluwarsa atau salah salin",
            ))
        }
        other => other?,
    };
    let avatar = state.api.headshot(user.id).await;
    store_validated(state, &cookie, &user, avatar.as_deref(), alias)
}

/// Hasil refresh: akun terbaru + apakah cookie baru saja terdeteksi kedaluwarsa.
pub struct Refreshed {
    pub account: Account,
    pub newly_expired: bool,
}

/// Perbarui nama/avatar dari Roblox; tandai "Login ulang" bila cookie ditolak.
pub async fn refresh(state: &AppState, id: &str) -> AppResult<Refreshed> {
    let cookie = state.cookie(id)?;
    match state.api.authenticated(&cookie).await {
        Ok(user) => {
            let avatar = state.api.headshot(user.id).await;
            let db = state.db()?;
            db.set_identity(id, &user.name, &user.display_name, avatar.as_deref())?;
            Ok(Refreshed {
                account: db.get_account(id)?,
                newly_expired: false,
            })
        }
        Err(AppError::Unauthorized) => {
            let db = state.db()?;
            let was_valid = db.get_account(id)?.cookie_status == CookieStatus::Valid;
            db.set_cookie_status(id, CookieStatus::Expired)?;
            Ok(Refreshed {
                account: db.get_account(id)?,
                newly_expired: was_valid,
            })
        }
        Err(e) => Err(e),
    }
}
