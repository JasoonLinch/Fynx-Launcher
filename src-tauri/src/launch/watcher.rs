//! ExitWatcher berbasis event (spec §4): satu thread per instance menunggu handle proses
//! (`WaitForSingleObject`) — keluar terdeteksi seketika, tanpa polling.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::pipeline::{account_event, start, Goal};
use super::{emit, emit_exited, EVT_RELAUNCHING, EVT_RELAUNCH_STOPPED};
use crate::state::AppState;
use crate::win::process::Process;

pub fn watch(app: AppHandle, id: String, process: Arc<Process>) {
    let spawned = std::thread::Builder::new()
        .name(format!("exit-watch-{}", process.pid))
        .spawn(move || {
            let code = process.wait_exit();
            on_exit(&app, &id, process.pid, code);
        });
    if let Err(err) = spawned {
        tracing::error!(%err, "gagal membuat thread ExitWatcher");
    }
}

/// Notifikasi Windows "<nama akun> <teks>" (hanya saat Fynx tidak di depan).
fn notify_account(app: &AppHandle, id: &str, text_id: &str, text_en: &str) {
    let name = app
        .state::<AppState>()
        .db()
        .and_then(|db| db.get_account(id))
        .map(|a| a.alias.unwrap_or(a.username))
        .unwrap_or_else(|_| "Roblox".into());
    let text = crate::shell::tr(app, text_id, text_en);
    crate::shell::os_notify(app, "Fynx Launcher", &format!("{name} {text}"));
}

/// Alasan keluar dari flag Stop & exit code.
pub fn exit_reason(user_stop: bool, code: Option<u32>) -> &'static str {
    match (user_stop, code) {
        (true, _) => "user_stop",
        (false, Some(0)) => "closed",
        _ => "crash",
    }
}

fn on_exit(app: &AppHandle, id: &str, pid: u32, code: Option<u32>) {
    let state = app.state::<AppState>();
    let Some(inst) = state
        .launcher
        .registry()
        .ok()
        .and_then(|mut r| r.remove_exited(id, pid))
    else {
        return;
    };
    let governor_restart = state.launcher.governor.take_restart(pid);
    let reason = if governor_restart {
        "governor_restart"
    } else {
        exit_reason(inst.user_stop.load(Ordering::SeqCst), code)
    };
    tracing::info!(account = %id, pid, ?code, reason, "Roblox keluar");
    let stats = state
        .launcher
        .stats
        .lock()
        .ok()
        .and_then(|mut s| s.remove(&pid));
    if let Ok(db) = state.db() {
        if let Err(err) = db.end_session(&inst.session_id, reason) {
            tracing::warn!(%err, "gagal menutup sesi");
        }
        if let Some((cpu, ram, peak, gpu)) = stats.and_then(|s| s.summary()) {
            if let Err(err) = db.save_session_stats(&inst.session_id, cpu, ram, peak, gpu) {
                tracing::warn!(%err, "gagal menyimpan metrik sesi");
            }
        }
    }
    emit_exited(app, id, reason);
    if inst.headless {
        super::window_mode::persist_headless(app);
    }
    // Roblox menulis ulang file setting saat keluar → kembalikan nilai global/baseline.
    if let Ok(db) = state.db() {
        state.launcher.sync_global_files(&db);
    }

    if reason == "user_stop" {
        return;
    }
    if reason == "crash" {
        notify_account(app, id, "crash / disconnect", "crashed / disconnected");
    }
    // Restart karena memori tinggi: selalu kembali ke game yang sama (cooldown di Governor).
    if governor_restart {
        emit(app, EVT_RELAUNCHING, account_event(id));
        if let Err(err) = start(app, id, Goal::Exact(inst.join.to_target())) {
            tracing::warn!(%err, account = %id, "restart Governor gagal dimulai");
        }
        return;
    }
    let auto = state
        .db()
        .ok()
        .and_then(|db| db.get_account(id).ok())
        .is_some_and(|a| a.auto_relaunch);
    if !auto {
        return;
    }
    let allowed = state
        .launcher
        .relaunch
        .lock()
        .map(|mut l| l.try_acquire(id, Instant::now()))
        .unwrap_or(false);
    if !allowed {
        emit(app, EVT_RELAUNCH_STOPPED, account_event(id));
        notify_account(
            app,
            id,
            "berhenti di-relaunch (terlalu sering crash)",
            "auto-relaunch stopped (crashing too often)",
        );
        return;
    }
    emit(app, EVT_RELAUNCHING, account_event(id));
    if let Err(err) = start(app, id, Goal::Exact(inst.join.to_target())) {
        tracing::warn!(%err, account = %id, "auto-relaunch gagal dimulai");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons() {
        assert_eq!(exit_reason(true, Some(0)), "user_stop");
        assert_eq!(exit_reason(true, Some(1)), "user_stop");
        assert_eq!(exit_reason(false, Some(0)), "closed");
        assert_eq!(exit_reason(false, Some(3221225477)), "crash");
        assert_eq!(exit_reason(false, None), "crash");
    }
}
