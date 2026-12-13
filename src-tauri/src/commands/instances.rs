//! Command instance: Start / Cancel / Stop / Stop all, fokus jendela, trim RAM, prioritas.

use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::error::{AppError, AppResult};
use crate::launch::{pipeline, window_mode};
use crate::models::instance::RunningInstance;
use crate::models::target::Target;
use crate::state::AppState;
use crate::win::process::Process;
use crate::win::window;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancesSnapshot {
    pub running: Vec<RunningInstance>,
    pub launching: Vec<String>,
}

#[tauri::command]
pub fn list_running(state: State<'_, AppState>) -> AppResult<InstancesSnapshot> {
    let reg = state.launcher.registry()?;
    Ok(InstancesSnapshot {
        running: reg.list(),
        launching: reg.pending_ids(),
    })
}

/// Masukkan akun ke antrean launch. `target` opsional menimpa target tersimpan akun.
#[tauri::command]
pub fn start_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    target: Option<Target>,
) -> AppResult<()> {
    // Start manual mereset batas auto-relaunch akun ini.
    state.launcher.relaunch.lock()?.reset(&id);
    let goal = match target {
        Some(t) => pipeline::Goal::Exact(Some(t)),
        None => pipeline::Goal::Saved,
    };
    pipeline::start(&app, &id, goal)?;
    Ok(())
}

#[tauri::command]
pub fn cancel_launch(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    if state.launcher.registry()?.cancel(&id) {
        crate::launch::emit_exited(&app, &id, "cancelled");
    }
    Ok(())
}

#[tauri::command]
pub fn stop_account(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.launcher.stop(&app, &id)?;
    Ok(())
}

#[tauri::command]
pub fn stop_all(app: AppHandle, state: State<'_, AppState>) -> AppResult<usize> {
    state.launcher.stop_all(&app)
}

/// Headless on/off (`id = "all"` untuk semua). Jendela yang belum muncul akan
/// disembunyikan oleh thread window mode begitu terlihat.
#[tauri::command]
pub fn set_headless(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    on: bool,
) -> AppResult<usize> {
    let _ = &state;
    let target = (id != "all").then_some(id.as_str());
    window_mode::set_headless_for(&app, target, on)
}

fn process_of(state: &AppState, id: &str) -> AppResult<Arc<Process>> {
    state
        .launcher
        .registry()?
        .instance(id)
        .map(|i| i.process.clone())
        .ok_or_else(|| AppError::invalid("Akun tidak sedang berjalan"))
}

#[tauri::command]
pub fn focus_account(state: State<'_, AppState>, id: String) -> AppResult<()> {
    window::focus(process_of(&state, &id)?.pid)
}

/// Trim working set satu instance, atau semua bila `id` kosong.
#[tauri::command]
pub fn trim_memory(state: State<'_, AppState>, id: Option<String>) -> AppResult<()> {
    let procs: Vec<Arc<Process>> = match &id {
        Some(id) => vec![process_of(&state, id)?],
        None => state
            .launcher
            .registry()?
            .instances()
            .map(|(_, i)| i.process.clone())
            .collect(),
    };
    for p in procs {
        p.trim_working_set()?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_priority(state: State<'_, AppState>, id: String, level: String) -> AppResult<()> {
    process_of(&state, &id)?.set_priority(&level)
}
