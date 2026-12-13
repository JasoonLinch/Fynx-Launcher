//! Command Groups (spec §13): CRUD, launch & kill group.

use tauri::{AppHandle, State};

use crate::error::AppResult;
use crate::launch::group;
use crate::models::{Group, GroupInput};
use crate::state::AppState;

#[tauri::command]
pub fn list_groups(state: State<'_, AppState>) -> AppResult<Vec<Group>> {
    state.db()?.list_groups()
}

#[tauri::command]
pub fn save_group(state: State<'_, AppState>, group: GroupInput) -> AppResult<Group> {
    state.db()?.save_group(&group)
}

#[tauri::command]
pub fn delete_group(state: State<'_, AppState>, id: String) -> AppResult<()> {
    if let Some(t) = state.launcher.group_runs.lock()?.remove(&id) {
        t.cancel();
    }
    state.db()?.delete_group(&id)
}

/// Luncurkan anggota group sesuai join mode. Mengembalikan jumlah akun yang diantrekan.
#[tauri::command]
pub fn launch_group(app: AppHandle, id: String) -> AppResult<usize> {
    group::launch(&app, &id)
}

/// Batalkan launch group yang berjalan dan hentikan semua anggotanya.
#[tauri::command]
pub fn kill_group(app: AppHandle, id: String) -> AppResult<usize> {
    group::kill(&app, &id)
}

#[tauri::command]
pub fn launching_groups(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    group::active_groups(&state)
}
