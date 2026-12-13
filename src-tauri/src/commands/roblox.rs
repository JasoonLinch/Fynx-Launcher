//! Command Settings → Roblox: install, Multi Roblox, pengaturan launch.

use std::collections::HashSet;

use serde::Serialize;
use tauri::State;

use crate::error::{AppError, AppResult};
use crate::launch::pipeline::refresh_installs;
use crate::launch::settings::{LaunchSettings, LaunchSettingsPatch, SETTINGS_KEY};
use crate::roblox::install::RobloxInstall;
use crate::state::AppState;
use crate::win::process::{pids_named, Process, ROBLOX_EXE};
use crate::win::registry::roblox_run_entry;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxProcess {
    pub pid: u32,
    pub path: Option<String>,
    /// Build Microsoft Store/GDK (mis. ikon tray yang autostart).
    pub store: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiRobloxStatus {
    pub enabled: bool,
    /// Fynx sedang memegang objek singleton.
    pub holding: bool,
    /// Proses Roblox di luar Fynx yang menghalangi.
    pub blockers: Vec<RobloxProcess>,
    /// Roblox diset autostart ke tray (Run key `RobloxPlayerBeta`).
    pub tray_autostart: bool,
}

fn save(state: &AppState, s: &LaunchSettings) -> AppResult<()> {
    let json = serde_json::to_string(s).map_err(|e| AppError::Db(e.to_string()))?;
    state.db()?.set_setting(SETTINGS_KEY, &json)?;
    state.launcher.set_settings(s.clone())
}

/// Proses RobloxPlayerBeta yang tidak dikelola Fynx.
fn foreign_roblox(state: &AppState) -> AppResult<Vec<RobloxProcess>> {
    let ours: HashSet<u32> = state
        .launcher
        .registry()?
        .claimed_pids()
        .into_iter()
        .collect();
    Ok(pids_named(ROBLOX_EXE)?
        .into_iter()
        .filter(|p| !ours.contains(p))
        .map(|pid| {
            let path = Process::open(pid)
                .ok()
                .and_then(|p| p.image_path())
                .map(|p| p.to_string_lossy().into_owned());
            let store = path
                .as_deref()
                .is_some_and(|p| p.to_ascii_lowercase().contains("\\windowsapps\\"));
            RobloxProcess { pid, path, store }
        })
        .collect())
}

fn status(state: &AppState) -> AppResult<MultiRobloxStatus> {
    let enabled = state.launcher.settings()?.multi_roblox;
    let holding = state.launcher.holding_singleton();
    Ok(MultiRobloxStatus {
        enabled,
        holding,
        blockers: if enabled && !holding {
            foreign_roblox(state)?
        } else {
            Vec::new()
        },
        tray_autostart: roblox_run_entry().is_some_and(|v| v.contains("--launch-to-tray")),
    })
}

#[tauri::command]
pub async fn list_roblox_installs(state: State<'_, AppState>) -> AppResult<Vec<RobloxInstall>> {
    refresh_installs(&state).await
}

#[tauri::command]
pub fn get_launch_settings(state: State<'_, AppState>) -> AppResult<LaunchSettings> {
    state.launcher.settings()
}

#[tauri::command]
pub fn update_launch_settings(
    state: State<'_, AppState>,
    patch: LaunchSettingsPatch,
) -> AppResult<LaunchSettings> {
    let mut s = state.launcher.settings()?;
    s.apply(patch);
    save(&state, &s)?;
    Ok(s)
}

/// `root = "auto"` untuk pemilihan otomatis.
#[tauri::command]
pub fn select_roblox_install(
    state: State<'_, AppState>,
    root: String,
) -> AppResult<LaunchSettings> {
    let mut s = state.launcher.settings()?;
    if root == "auto" {
        s.install_root = None;
    } else {
        let known = state
            .launcher
            .installs()?
            .iter()
            .any(|i| i.root.eq_ignore_ascii_case(&root));
        if !known {
            return Err(AppError::invalid(
                "Install Roblox tidak dikenal — pindai ulang dulu",
            ));
        }
        s.install_root = Some(root);
    }
    save(&state, &s)?;
    Ok(s)
}

#[tauri::command]
pub fn get_multi_roblox_status(state: State<'_, AppState>) -> AppResult<MultiRobloxStatus> {
    status(&state)
}

/// Nyalakan (coba pegang singleton lagi — juga dipakai tombol "Coba lagi") atau matikan.
#[tauri::command]
pub fn set_multi_roblox(state: State<'_, AppState>, enabled: bool) -> AppResult<MultiRobloxStatus> {
    let mut s = state.launcher.settings()?;
    s.multi_roblox = enabled;
    save(&state, &s)?;
    if enabled {
        state.launcher.try_hold_singleton()?;
    } else {
        state.launcher.release_singleton()?;
    }
    status(&state)
}

/// Tutup semua Roblox di luar Fynx (termasuk tray). UI wajib meminta konfirmasi dulu.
#[tauri::command]
pub fn close_foreign_roblox(state: State<'_, AppState>) -> AppResult<usize> {
    let mut n = 0;
    for p in foreign_roblox(&state)? {
        match Process::open(p.pid).and_then(|h| h.terminate()) {
            Ok(()) => n += 1,
            Err(err) => tracing::warn!(%err, pid = p.pid, "gagal menutup Roblox"),
        }
    }
    Ok(n)
}
