//! Window mode per akun (spec §9.3) + volume tersimpan, diterapkan setelah jendela muncul.
//! Jendela headless dicatat di DB agar dimunculkan lagi saat app ditutup / setelah crash.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::mixer;
use crate::models::account::WindowMode;
use crate::state::AppState;
use crate::storage::Db;
use crate::win::{audio, window};

const HEADLESS_KEY: &str = "headless_windows";
const WINDOW_TIMEOUT: Duration = Duration::from_secs(90);
const AUDIO_TIMEOUT: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct HeadlessWindow {
    pid: u32,
    hwnd: isize,
}

/// Masih instance yang sama (akun belum di-stop / diganti instance baru)?
fn still_running(app: &AppHandle, id: &str, pid: u32) -> bool {
    app.state::<AppState>()
        .launcher
        .registry()
        .ok()
        .and_then(|r| r.instance(id).map(|i| i.process.pid == pid))
        .unwrap_or(false)
}

fn is_headless(app: &AppHandle, id: &str) -> bool {
    app.state::<AppState>()
        .launcher
        .registry()
        .ok()
        .and_then(|r| r.instance(id).map(|i| i.headless))
        .unwrap_or(false)
}

/// Tunggu jendela utama lalu terapkan mode & volume (thread sendiri; tidak memblokir antrean).
pub fn attach(app: AppHandle, id: String, pid: u32, hwnd: Arc<AtomicIsize>, mode: WindowMode) {
    let spawned = std::thread::Builder::new()
        .name(format!("window-mode-{pid}"))
        .spawn(move || run(&app, &id, pid, &hwnd, mode));
    if let Err(err) = spawned {
        tracing::warn!(%err, "gagal membuat thread window mode");
    }
}

fn run(app: &AppHandle, id: &str, pid: u32, hwnd: &AtomicIsize, mode: WindowMode) {
    let start = Instant::now();
    let raw = loop {
        if !still_running(app, id, pid) || start.elapsed() > WINDOW_TIMEOUT {
            return;
        }
        if let Some(h) = window::main_window(pid) {
            break window::raw(h);
        }
        std::thread::sleep(POLL);
    };
    hwnd.store(raw, Ordering::SeqCst);

    let headless = is_headless(app, id);
    if headless {
        window::hide(raw, pid);
        persist_headless(app);
    } else {
        apply_mode(app, raw, pid, mode);
    }
    crate::automation::on_window_ready(app, id, pid, raw, headless);
    apply_saved_volume(app, id, pid);
}

fn apply_mode(app: &AppHandle, raw: isize, pid: u32, mode: WindowMode) {
    match mode {
        WindowMode::Default | WindowMode::Headless => {}
        WindowMode::Normal => {
            window::restore(raw, pid);
        }
        WindowMode::Minimized => {
            window::minimize(raw, pid);
        }
        WindowMode::Small => {
            let gs = app
                .state::<AppState>()
                .launcher
                .graphics()
                .unwrap_or_default();
            // Roblox bisa mengubah ukuran sendiri saat selesai memuat → ulangi beberapa kali.
            for delay in [0u64, 1500, 4000] {
                std::thread::sleep(Duration::from_millis(delay));
                if !window::resize(raw, pid, gs.small_width, gs.small_height) {
                    return;
                }
            }
        }
    }
}

/// Volume tersimpan diterapkan saat sesi audio proses muncul (bisa beberapa detik setelah start).
fn apply_saved_volume(app: &AppHandle, id: &str, pid: u32) {
    let saved = app
        .state::<AppState>()
        .db()
        .ok()
        .map(|db| mixer::load(&db))
        .and_then(|v| v.get(id).copied())
        .unwrap_or_default();
    if saved.is_default() {
        return;
    }
    let start = Instant::now();
    while start.elapsed() < AUDIO_TIMEOUT && still_running(app, id, pid) {
        match audio::set_volume(pid, saved.volume, saved.muted) {
            Ok(true) => return,
            Ok(false) => std::thread::sleep(Duration::from_secs(2)),
            Err(err) => {
                tracing::warn!(%err, pid, "gagal menerapkan volume tersimpan");
                return;
            }
        }
    }
}

/// Simpan daftar jendela headless saat ini ke DB.
pub fn persist_headless(app: &AppHandle) {
    let state = app.state::<AppState>();
    let list: Vec<HeadlessWindow> = state
        .launcher
        .registry()
        .map(|r| r.headless_windows())
        .unwrap_or_default()
        .into_iter()
        .map(|(pid, hwnd)| HeadlessWindow { pid, hwnd })
        .collect();
    let Ok(db) = state.db() else { return };
    if let Ok(json) = serde_json::to_string(&list) {
        if let Err(err) = db.set_setting(HEADLESS_KEY, &json) {
            tracing::warn!(%err, "gagal menyimpan daftar jendela headless");
        }
    }
}

/// Munculkan semua jendela headless milik instance yang sedang dikelola (app ditutup).
pub fn reveal_all(app: &AppHandle) {
    let state = app.state::<AppState>();
    let list = state
        .launcher
        .registry()
        .map(|r| r.headless_windows())
        .unwrap_or_default();
    for (pid, hwnd) in list {
        window::show(hwnd, pid);
    }
    let cleared = state.db().and_then(|db| db.set_setting(HEADLESS_KEY, "[]"));
    if let Err(err) = cleared {
        tracing::warn!(%err, "gagal mengosongkan daftar jendela headless");
    }
}

/// Crash-recovery: munculkan jendela headless dari run sebelumnya (bila masih ada).
pub fn recover(db: &Db) -> usize {
    let list: Vec<HeadlessWindow> = db
        .setting(HEADLESS_KEY)
        .ok()
        .flatten()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    let shown = list.iter().filter(|w| window::show(w.hwnd, w.pid)).count();
    if !list.is_empty() {
        let _ = db.set_setting(HEADLESS_KEY, "[]");
    }
    shown
}

/// Nyalakan/matikan headless untuk satu akun atau semua (`None`). Mengembalikan jumlah yang berubah.
pub fn set_headless_for(
    app: &AppHandle,
    target: Option<&str>,
    on: bool,
) -> crate::error::AppResult<usize> {
    let changed = app
        .state::<crate::state::AppState>()
        .launcher
        .registry()?
        .set_headless(target, on);
    for t in &changed {
        let raw = t.hwnd.load(std::sync::atomic::Ordering::SeqCst);
        if raw != 0 {
            if on {
                window::hide(raw, t.pid);
            } else {
                window::show(raw, t.pid);
            }
        }
    }
    persist_headless(app);
    Ok(changed.len())
}
