//! Command grafik global (Settings → Grafik) dan Mixer (spec §9, §13).

use std::collections::BTreeMap;

use serde_json::Value;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::launch::graphics::{GraphicsPatch, GraphicsSettings, SETTINGS_KEY};
use crate::launch::mixer::{self, MixerDraftItem, MixerItem, Volume};
use crate::models::account::AccountPatch;
use crate::roblox::fflags::{self, FlagDef, ALLOWLIST};
use crate::state::AppState;
use crate::win::audio;

fn save(state: &AppState, g: GraphicsSettings) -> AppResult<GraphicsSettings> {
    let json = serde_json::to_string(&g).map_err(|e| AppError::Db(e.to_string()))?;
    let db = state.db()?;
    db.set_setting(SETTINGS_KEY, &json)?;
    state.launcher.set_graphics(g.clone())?;
    // Nilai global langsung berlaku di file Roblox (kecuali sedang ada launch/SETTLE).
    state.launcher.sync_global_files(&db);
    Ok(g)
}

#[tauri::command]
pub fn get_graphics_settings(state: State<'_, AppState>) -> AppResult<GraphicsSettings> {
    state.launcher.graphics()
}

#[tauri::command]
pub fn update_graphics_settings(
    state: State<'_, AppState>,
    patch: GraphicsPatch,
) -> AppResult<GraphicsSettings> {
    let mut g = state.launcher.graphics()?;
    g.apply(patch);
    save(&state, g)
}

/// FPS global (`null` = biarkan Roblox, 0 = unlimited) + FPS Guard.
#[tauri::command]
pub fn set_global_fps(
    state: State<'_, AppState>,
    fps: Option<u32>,
    guard: bool,
) -> AppResult<GraphicsSettings> {
    let mut g = state.launcher.graphics()?;
    g.apply(GraphicsPatch {
        fps_cap: Some(fps),
        fps_guard: Some(guard),
        ..Default::default()
    });
    save(&state, g)
}

#[tauri::command]
pub fn get_fflag_allowlist() -> Vec<FlagDef> {
    ALLOWLIST.to_vec()
}

/// Ganti seluruh custom FFlags; flag di luar allowlist ditolak dengan penjelasan.
#[tauri::command]
pub fn set_custom_fflags(
    state: State<'_, AppState>,
    flags: BTreeMap<String, Value>,
) -> AppResult<GraphicsSettings> {
    let mut g = state.launcher.graphics()?;
    g.custom_fflags = fflags::validate(&flags)?;
    save(&state, g)
}

/// Semua instance berjalan + volume tersimpan + profil FPS/grafik akun.
#[tauri::command]
pub async fn get_mixer(state: State<'_, AppState>) -> AppResult<Vec<MixerItem>> {
    let running: Vec<(String, u32)> = state
        .launcher
        .registry()?
        .instances()
        .map(|(id, i)| (id.clone(), i.process.pid))
        .collect();
    let pids: Vec<u32> = running.iter().map(|r| r.1).collect();
    let live = tauri::async_runtime::spawn_blocking(move || {
        pids.into_iter()
            .map(|p| audio::get_volume(p).ok().flatten())
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| AppError::invalid("Gagal membaca audio"))?;

    let db = state.db()?;
    let saved = mixer::load(&db);
    let mut out = Vec::new();
    for ((id, pid), live) in running.into_iter().zip(live) {
        let Ok(acc) = db.get_account(&id) else {
            continue;
        };
        let v = saved.get(&id).copied().unwrap_or_default();
        out.push(MixerItem {
            account_id: id,
            pid,
            volume: v.volume,
            muted: v.muted,
            audio_active: live.is_some(),
            fps_cap: acc.profile.fps_cap,
            graphics_level: acc.profile.graphics_level,
        });
    }
    out.sort_by_key(|i| i.pid);
    Ok(out)
}

/// "Apply & Save": volume langsung berlaku; FPS/grafik disimpan ke profil akun
/// (berlaku saat launch berikutnya karena Roblox membacanya saat start).
#[tauri::command]
pub async fn apply_mixer(
    state: State<'_, AppState>,
    draft: Vec<MixerDraftItem>,
) -> AppResult<Vec<MixerItem>> {
    let mut live = Vec::new();
    {
        let mut db = state.db()?;
        let mut saved = mixer::load(&db);
        for item in &draft {
            let v = Volume {
                volume: item.volume,
                muted: item.muted,
            }
            .clamped();
            saved.insert(item.account_id.clone(), v);
            let acc = db.get_account(&item.account_id)?;
            let mut profile = acc.profile.clone();
            profile.fps_cap = item.fps_cap;
            profile.graphics_level = item.graphics_level;
            if profile != acc.profile {
                db.update_account(
                    &item.account_id,
                    AccountPatch {
                        profile: Some(profile),
                        ..Default::default()
                    },
                )?;
            }
            let pid = state
                .launcher
                .registry()?
                .instance(&item.account_id)
                .map(|i| i.process.pid);
            if let Some(pid) = pid {
                live.push((pid, v));
            }
        }
        mixer::save(&db, &saved)?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        for (pid, v) in live {
            if let Err(err) = audio::set_volume(pid, v.volume, v.muted) {
                tracing::warn!(%err, pid, "gagal mengubah volume");
            }
        }
    })
    .await
    .map_err(|_| AppError::invalid("Gagal mengubah audio"))?;
    get_mixer(state).await
}
