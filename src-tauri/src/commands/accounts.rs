//! Command akun & group (data nyata dari SQLite sejak Fase 2).

use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::error::AppResult;
use crate::models::account::{Account, AccountPatch};
use crate::models::target::Target;
use crate::models::SessionSummary;
use crate::roblox::cookie;
use crate::roblox::target_parse::parse_target;
use crate::services;
use crate::state::AppState;

pub const EVT_ACCOUNT_ADDED: &str = "account:added";
pub const EVT_INVALID_COOKIE: &str = "account:invalid_cookie";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountAddedEvent {
    pub account: Account,
    pub created: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvalidCookieEvent {
    pub account_id: String,
}

pub fn emit_added(app: &AppHandle, added: &services::Added) {
    let payload = AccountAddedEvent {
        account: added.account.clone(),
        created: added.created,
    };
    if let Err(err) = app.emit(EVT_ACCOUNT_ADDED, payload) {
        tracing::warn!(%err, "gagal emit account:added");
    }
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<Account>> {
    state.db()?.list_accounts()
}

#[tauri::command]
pub fn update_account(
    state: State<'_, AppState>,
    id: String,
    patch: AccountPatch,
) -> AppResult<Account> {
    state.db()?.update_account(&id, patch)
}

/// Hapus akun (cookie terenkripsi ikut terhapus); instance yang berjalan dihentikan.
#[tauri::command]
pub fn delete_account(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    // Hentikan dulu (membatalkan juga launch yang masih antre), baru hapus data.
    state.launcher.stop(&app, &id)?;
    state.db()?.delete_account(&id)?;
    state.vault.forget(&id)?;
    Ok(())
}

#[tauri::command]
pub fn reorder_accounts(state: State<'_, AppState>, ids: Vec<String>) -> AppResult<()> {
    state.db()?.reorder_accounts(&ids)
}

/// Cek cookie ke Roblox: perbarui nama/avatar, atau tandai "Login ulang".
#[tauri::command]
pub async fn refresh_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Account> {
    let r = services::refresh(&state, &id).await?;
    if r.newly_expired {
        let _ = app.emit(EVT_INVALID_COOKIE, InvalidCookieEvent { account_id: id });
    }
    Ok(r.account)
}

/// Tambah akun dengan menempel cookie. Cookie langsung dinormalisasi, divalidasi,
/// lalu dienkripsi; tidak pernah dikembalikan ke frontend.
#[tauri::command]
pub async fn add_account_by_cookie(
    app: AppHandle,
    state: State<'_, AppState>,
    cookie: String,
    alias: Option<String>,
) -> AppResult<Account> {
    let cookie_value = cookie::normalize(&cookie)?;
    // Salinan dari IPC dihapus secepatnya.
    drop(zeroize::Zeroizing::new(cookie));
    let added = services::add_with_cookie(&state, cookie_value, alias).await?;
    emit_added(&app, &added);
    Ok(added.account)
}

#[tauri::command]
pub fn list_sessions(
    state: State<'_, AppState>,
    account_id: String,
) -> AppResult<Vec<SessionSummary>> {
    state.db()?.list_sessions(&account_id, 20)
}

/// Parse input target (Place ID / URL / private server / job / share link).
#[tauri::command]
pub fn resolve_target(input: String) -> AppResult<Target> {
    parse_target(&input)
}
