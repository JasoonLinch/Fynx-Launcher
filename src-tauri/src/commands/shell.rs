//! Command Fase 8: pengaturan umum (tray, autostart, notifikasi), keluar, log, statistik.

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::error::{AppError, AppResult};
use crate::shell::logs::{self, LogEntry, LogFilter};
use crate::shell::{self, GeneralSettings};
use crate::state::AppState;
use crate::storage::stats::{StatsRange, StatsSummary};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralView {
    #[serde(flatten)]
    pub settings: GeneralSettings,
    /// Status nyata dari registry Windows (Run key), bukan dari DB.
    pub autostart: bool,
    pub data_dir: String,
}

fn view(app: &AppHandle, state: &AppState) -> GeneralView {
    GeneralView {
        settings: state.shell.settings(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        data_dir: crate::state::data_dir()
            .map(|d| d.display().to_string())
            .unwrap_or_default(),
    }
}

fn save(state: &AppState, s: &GeneralSettings) -> AppResult<()> {
    let json = serde_json::to_string(s).map_err(|e| AppError::Db(e.to_string()))?;
    state.db()?.set_setting(shell::SETTINGS_KEY, &json)?;
    state.shell.set_settings(s.clone())
}

#[tauri::command]
pub fn get_general(app: AppHandle, state: State<'_, AppState>) -> GeneralView {
    view(&app, &state)
}

#[tauri::command]
pub fn set_general(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: GeneralSettings,
    autostart: bool,
) -> AppResult<GeneralView> {
    let mut next = settings.normalized();
    // Bahasa dikelola lewat `set_ui_lang`.
    next.lang = state.shell.settings().lang;
    save(&state, &next)?;
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) != autostart {
        let res = if autostart {
            auto.enable()
        } else {
            auto.disable()
        };
        res.map_err(|e| AppError::invalid(format!("Autostart gagal diubah: {e}")))?;
        tracing::info!(on = autostart, "autostart diubah");
    }
    Ok(view(&app, &state))
}

/// Bahasa UI dipakai juga untuk menu tray & notifikasi.
#[tauri::command]
pub fn set_ui_lang(app: AppHandle, state: State<'_, AppState>, lang: String) -> AppResult<()> {
    let mut s = state.shell.settings();
    if s.lang == lang {
        return Ok(());
    }
    s.lang = lang;
    save(&state, &s.normalized())?;
    shell::tray::refresh(&app);
    Ok(())
}

/// Tombol "Keluar" di UI: sama dengan Keluar di tray (konfirmasi bila ada client).
#[tauri::command]
pub fn request_quit(app: AppHandle) {
    shell::request_quit(&app);
}

/// Keluar setelah user mengonfirmasi.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    tracing::info!("keluar atas konfirmasi user");
    app.exit(0);
}

#[tauri::command]
pub fn get_logs(filter: LogFilter) -> Vec<LogEntry> {
    logs::query(&filter)
}

fn reveal_in_explorer(path: &Path) -> AppResult<()> {
    // `explorer /select,<path>` menyorot file di Explorer; exit code explorer tidak bermakna.
    std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::invalid(e.to_string()))
}

/// Ekspor log (sesuai filter) ke folder Downloads lalu sorot di Explorer.
#[tauri::command]
pub fn export_logs(app: AppHandle, filter: LogFilter) -> AppResult<String> {
    let entries = logs::query(&LogFilter {
        limit: Some(usize::MAX),
        ..filter
    });
    let dir = app
        .path()
        .download_dir()
        .map_err(|e| AppError::invalid(e.to_string()))?;
    let name = format!(
        "fynx-logs-{}.txt",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    let path = dir.join(name);
    let text: String = entries
        .iter()
        .map(|e| logs::format_line(e) + "\r\n")
        .collect();
    std::fs::write(&path, text).map_err(|e| AppError::invalid(e.to_string()))?;
    tracing::info!(n = entries.len(), "log diekspor");
    reveal_in_explorer(&path)?;
    Ok(path.display().to_string())
}

/// Buka folder log/data di Explorer.
#[tauri::command]
pub fn open_data_folder(which: String) -> AppResult<()> {
    let dir = match which.as_str() {
        "logs" => logs::log_dir().ok_or_else(|| AppError::invalid("Folder log belum siap"))?,
        _ => crate::state::data_dir()?,
    };
    std::process::Command::new("explorer")
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::invalid(e.to_string()))
}

#[tauri::command]
pub fn get_stats(state: State<'_, AppState>, range: StatsRange) -> AppResult<StatsSummary> {
    state.db()?.stats(range)
}
