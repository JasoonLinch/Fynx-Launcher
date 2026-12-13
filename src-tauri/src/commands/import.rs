//! Import dari Vanta Manager / MultiRoblox: preview dulu, user memilih, lalu impor.
//! Cookie hasil preview disimpan sementara di backend (maks 10 menit), tidak ke frontend.

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::accounts::emit_added;
use crate::error::{AppError, AppResult};
use crate::import::vanta::{self, VantaCookie};
use crate::services;
use crate::state::{AppState, PendingImport};

const PENDING_TTL: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewStatus {
    /// Cookie valid, akun belum ada.
    Ready,
    /// Cookie valid, akun sudah ada → impor akan memperbarui cookie-nya.
    Exists,
    /// Cookie ditolak Roblox.
    Invalid,
    /// Terkunci passphrase Vanta.
    Locked,
    /// Tidak bisa dibaca / gagal dicek.
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    /// ID sementara untuk `import_vanta` (hanya untuk status ready/exists).
    pub id: Option<String>,
    pub index: usize,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub user_id: Option<u64>,
    pub avatar_url: Option<String>,
    pub status: PreviewStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: usize,
    pub updated: usize,
    pub failed: Vec<String>,
}

fn row(
    index: usize,
    hint: Option<String>,
    status: PreviewStatus,
    message: Option<String>,
) -> ImportPreview {
    ImportPreview {
        id: None,
        index,
        username: hint,
        display_name: None,
        user_id: None,
        avatar_url: None,
        status,
        message,
    }
}

#[tauri::command]
pub async fn preview_vanta_import(state: State<'_, AppState>) -> AppResult<Vec<ImportPreview>> {
    if state.vault.status()?.locked {
        return Err(AppError::Locked);
    }
    let text = vanta::read_file(&vanta::default_path()?)?;
    let entries = vanta::parse(&text)?;
    state.imports.lock()?.clear();

    let mut out = Vec::with_capacity(entries.len());
    for e in entries {
        let cookie = match e.cookie {
            VantaCookie::Ready(c) => c,
            VantaCookie::Locked => {
                out.push(row(
                    e.index,
                    e.hint,
                    PreviewStatus::Locked,
                    Some("Matikan passphrase di Vanta Manager dulu, lalu import ulang.".into()),
                ));
                continue;
            }
            VantaCookie::Unreadable(msg) => {
                out.push(row(e.index, e.hint, PreviewStatus::Error, Some(msg)));
                continue;
            }
        };
        let user = match state.api.authenticated(&cookie).await {
            Ok(u) => u,
            Err(AppError::Unauthorized) => {
                out.push(row(
                    e.index,
                    e.hint,
                    PreviewStatus::Invalid,
                    Some("Cookie kedaluwarsa".into()),
                ));
                continue;
            }
            Err(err) => {
                out.push(row(
                    e.index,
                    e.hint,
                    PreviewStatus::Error,
                    Some(err.to_string()),
                ));
                continue;
            }
        };
        let avatar_url = state.api.headshot(user.id).await;
        let exists = state.db()?.find_by_roblox_id(user.id)?.is_some();
        let id = uuid::Uuid::new_v4().to_string();
        out.push(ImportPreview {
            id: Some(id.clone()),
            index: e.index,
            username: Some(user.name.clone()),
            display_name: Some(user.display_name.clone()),
            user_id: Some(user.id),
            avatar_url: avatar_url.clone(),
            status: if exists {
                PreviewStatus::Exists
            } else {
                PreviewStatus::Ready
            },
            message: None,
        });
        state.imports.lock()?.insert(
            id,
            PendingImport {
                cookie,
                user,
                avatar_url,
                created: Instant::now(),
            },
        );
    }
    Ok(out)
}

#[tauri::command]
pub fn import_vanta(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<ImportResult> {
    let mut pending = std::mem::take(&mut *state.imports.lock()?);
    pending.retain(|_, p| p.created.elapsed() < PENDING_TTL);
    let mut result = ImportResult {
        imported: 0,
        updated: 0,
        failed: Vec::new(),
    };
    for id in ids {
        let Some(p) = pending.remove(&id) else {
            result
                .failed
                .push("Preview kedaluwarsa — buka ulang import".into());
            continue;
        };
        match services::store_validated(&state, &p.cookie, &p.user, p.avatar_url.as_deref(), None) {
            Ok(added) => {
                if added.created {
                    result.imported += 1;
                } else {
                    result.updated += 1;
                }
                emit_added(&app, &added);
            }
            Err(err) => result.failed.push(format!("{}: {err}", p.user.name)),
        }
    }
    // Sisa cookie yang tidak dipilih dibuang (Zeroizing menghapus isinya).
    drop(pending);
    Ok(result)
}

/// Buang preview yang belum diimpor (modal ditutup).
#[tauri::command]
pub fn cancel_vanta_import(state: State<'_, AppState>) -> AppResult<()> {
    state.imports.lock()?.clear();
    Ok(())
}
