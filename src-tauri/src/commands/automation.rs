//! Command Automation & window (spec §13): layout, Anti-AFK, tracking, scheduler.

use tauri::{AppHandle, State};

use crate::automation::settings::{AutomationSettings, SETTINGS_KEY};
use crate::automation::{clients, layout, thumbs, tracking};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::schedules::{Schedule, ScheduleInput};
use crate::win::window::{self, MonitorArea};

#[tauri::command]
pub fn get_automation(state: State<'_, AppState>) -> AppResult<AutomationSettings> {
    state.automation.settings()
}

/// Simpan pengaturan. Efek samping langsung: judul jendela diganti/dikembalikan.
#[tauri::command]
pub fn set_automation(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AutomationSettings,
) -> AppResult<AutomationSettings> {
    let next = settings.normalized();
    next.validate()?;
    let prev = state.automation.settings()?;
    let json = serde_json::to_string(&next).map_err(|e| AppError::Db(e.to_string()))?;
    state.db()?.set_setting(SETTINGS_KEY, &json)?;
    state.automation.set_settings(next.clone())?;
    if prev.rename_windows != next.rename_windows {
        layout::apply_titles(&app, next.rename_windows);
    }
    if prev.anti_afk != next.anti_afk {
        tracing::info!(on = next.anti_afk, "Anti-AFK diubah");
    }
    Ok(next)
}

#[tauri::command]
pub fn list_monitors() -> Vec<MonitorArea> {
    window::monitors()
}

/// Susun jendela sekarang sesuai pengaturan layout tersimpan.
#[tauri::command]
pub fn auto_layout(app: AppHandle) -> AppResult<usize> {
    layout::apply(&app)
}

#[tauri::command]
pub fn restore_layout(app: AppHandle) -> AppResult<usize> {
    layout::restore(&app)
}

#[tauri::command]
pub fn minimize_all_except_main(app: AppHandle) -> AppResult<usize> {
    layout::minimize_except_main(&app)
}

/// Kirim pesan uji ke webhook (URL dari form, belum tentu tersimpan).
#[tauri::command]
pub async fn test_webhook(url: String) -> AppResult<()> {
    tracking::send(&url, "Fynx Launcher terhubung ke webhook ini.", None).await
}

/// Screenshot jendela akun yang berjalan untuk editor crop (data URL, tidak disimpan).
#[tauri::command]
pub async fn capture_preview(app: AppHandle, account_id: String) -> AppResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = clients(&app)
            .into_iter()
            .find(|c| c.account_id == account_id)
            .ok_or_else(|| {
                AppError::invalid("Akun tidak sedang berjalan atau jendelanya belum muncul")
            })?;
        let jpeg = tracking::shoot(&c, None)?;
        Ok(thumbs::to_data_url(&jpeg))
    })
    .await
    .map_err(|e| AppError::invalid(e.to_string()))?
}

#[tauri::command]
pub fn list_schedules(state: State<'_, AppState>) -> AppResult<Vec<Schedule>> {
    state.db()?.list_schedules()
}

#[tauri::command]
pub fn save_schedule(state: State<'_, AppState>, schedule: ScheduleInput) -> AppResult<Schedule> {
    state.db()?.save_schedule(&schedule)
}

#[tauri::command]
pub fn delete_schedule(state: State<'_, AppState>, id: String) -> AppResult<()> {
    state.db()?.delete_schedule(&id)
}
