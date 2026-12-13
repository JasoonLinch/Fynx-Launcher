//! Command halaman Performance (spec §8, §13): Governor, preset, affinity, bandwidth.

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::launch::bandwidth::{self, BandwidthStatus};
use crate::launch::governor::settings::{GovernorPatch, GovernorSettings, Preset, SETTINGS_KEY};
use crate::state::{now_ms, AppState};

fn save(state: &AppState, s: GovernorSettings) -> AppResult<GovernorSettings> {
    let json = serde_json::to_string(&s).map_err(|e| AppError::Db(e.to_string()))?;
    state.db()?.set_setting(SETTINGS_KEY, &json)?;
    // Governor menerapkan perubahan di tick berikutnya (≤ 2 dtk).
    state.launcher.governor.set_settings(s.clone())?;
    Ok(s)
}

#[tauri::command]
pub fn get_governor(state: State<'_, AppState>) -> AppResult<GovernorSettings> {
    state.launcher.governor.settings()
}

#[tauri::command]
pub fn set_governor(
    state: State<'_, AppState>,
    patch: GovernorPatch,
) -> AppResult<GovernorSettings> {
    let mut s = state.launcher.governor.settings()?;
    s.apply(patch)?;
    save(&state, s)
}

#[tauri::command]
pub fn apply_preset(state: State<'_, AppState>, name: Preset) -> AppResult<GovernorSettings> {
    let mut s = state.launcher.governor.settings()?;
    s.apply_preset(name);
    save(&state, s)
}

/// Affinity manual untuk satu instance berjalan; `null`/0 = kembali ke Governor.
#[tauri::command]
pub fn set_affinity(state: State<'_, AppState>, id: String, mask: Option<u64>) -> AppResult<()> {
    if !state.launcher.registry()?.is_running(&id) {
        return Err(AppError::invalid("Akun ini tidak sedang berjalan"));
    }
    state.launcher.governor.set_manual_affinity(&id, mask)
}

#[tauri::command]
pub fn get_bandwidth(state: State<'_, AppState>) -> AppResult<BandwidthStatus> {
    let db = state.db()?;
    Ok(bandwidth::status(&db, now_ms()))
}

/// Pasang/hapus batas upload (meminta izin administrator lewat UAC).
#[tauri::command]
pub async fn set_bandwidth_limit(
    app: tauri::AppHandle,
    kbps: Option<u32>,
) -> AppResult<BandwidthStatus> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        // UAC bisa lama menunggu pengguna: jangan pegang kunci DB selama itu.
        let script_ok = bandwidth::apply(kbps);
        let db = state.db()?;
        bandwidth::record(&db, script_ok?, now_ms())
    })
    .await
    .map_err(|e| AppError::invalid(e.to_string()))?
}
