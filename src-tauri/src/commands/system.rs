//! Command sistem/aplikasi.

use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};

use crate::error::AppResult;
use crate::state::AppState;
use crate::windows_ui::effects::{self, WindowEffect};

#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

/// Efek jendela yang berhasil diterapkan saat startup (untuk menyesuaikan latar CSS).
#[tauri::command]
pub fn get_window_effect(state: State<'_, AppState>) -> AppResult<WindowEffect> {
    state.window_effect()
}

/// Nama & versi aplikasi (halaman Tentang).
#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    let info = app.package_info();
    AppInfo {
        name: info.name.clone(),
        version: info.version.to_string(),
    }
}

/// Sesuaikan Mica/Acrylic dengan mode gelap/terang aplikasi.
#[tauri::command]
pub fn set_window_theme(
    window: WebviewWindow,
    state: State<'_, AppState>,
    dark: bool,
) -> AppResult<()> {
    effects::apply_theme(&window, state.window_effect()?, dark);
    Ok(())
}
