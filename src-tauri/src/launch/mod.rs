//! Launch Roblox nyata (spec §7.5–7.8): antrean satu-per-satu, cancel token per launch,
//! mapping PID, ExitWatcher berbasis event, Stop, auto-relaunch.

pub mod bandwidth;
pub mod governor;
pub mod graphics;
pub mod group;
pub mod metrics;
pub mod mixer;
pub mod pipeline;
pub mod profile;
pub mod registry;
pub mod relaunch;
pub mod settings;
pub mod watcher;
pub mod window_mode;

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::error::AppResult;
use crate::models::instance::ExitedEvent;
use crate::roblox::install::RobloxInstall;
use crate::storage::Db;
use crate::win::singleton::{self, Acquire, SingletonGuard};
use governor::Governor;
use graphics::GraphicsSettings;
use metrics::SessionAcc;
use profile::ProfileFiles;
use registry::Registry;
use relaunch::RelaunchLimiter;
use settings::LaunchSettings;

pub const EVT_LAUNCHING: &str = "instance:launching";
pub const EVT_STARTED: &str = "instance:started";
pub const EVT_EXITED: &str = "instance:exited";
pub const EVT_RELAUNCHING: &str = "instance:relaunching";
pub const EVT_LAUNCH_FAILED: &str = "instance:launch_failed";
pub const EVT_RELAUNCH_STOPPED: &str = "instance:relaunch_stopped";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchFailed {
    pub account_id: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountEvent {
    pub account_id: String,
}

pub fn emit<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    if let Err(err) = app.emit(event, payload) {
        tracing::warn!(%err, event, "gagal mengirim event");
    }
}

pub fn emit_exited(app: &AppHandle, id: &str, reason: &str) {
    emit(
        app,
        EVT_EXITED,
        ExitedEvent {
            account_id: id.to_string(),
            reason: reason.to_string(),
        },
    );
}

#[derive(Default)]
pub struct Launcher {
    registry: Mutex<Registry>,
    /// Satu launch pada satu waktu; isi = kapan launch terakhir selesai.
    pub queue: tokio::sync::Mutex<Option<Instant>>,
    settings: Mutex<LaunchSettings>,
    singleton: Mutex<Option<SingletonGuard>>,
    pub relaunch: Mutex<RelaunchLimiter>,
    installs: Mutex<Vec<RobloxInstall>>,
    graphics: Mutex<GraphicsSettings>,
    /// Status file setting Roblox (baseline, SETTLE, flag milik Fynx).
    pub files: ProfileFiles,
    /// Resource Governor (spec §8).
    pub governor: Governor,
    /// Akumulasi metrik per PID untuk rata-rata/peak sesi.
    pub stats: Mutex<HashMap<u32, SessionAcc>>,
    /// Group launch yang sedang berjalan (id group → token batal).
    pub group_runs: Mutex<HashMap<String, registry::CancelToken>>,
}

impl Launcher {
    pub fn new(settings: LaunchSettings, db: &Db) -> Self {
        let graphics = GraphicsSettings::from_json(
            db.setting(graphics::SETTINGS_KEY).ok().flatten().as_deref(),
        );
        let l = Self {
            settings: Mutex::new(settings),
            graphics: Mutex::new(graphics),
            files: ProfileFiles::load(db),
            governor: Governor::load(db),
            ..Default::default()
        };
        if l.settings().map(|s| s.multi_roblox).unwrap_or(false) {
            if let Err(err) = l.try_hold_singleton() {
                tracing::warn!(%err, "gagal memegang singleton Roblox");
            }
        }
        l
    }

    pub fn graphics(&self) -> AppResult<GraphicsSettings> {
        Ok(self.graphics.lock()?.clone())
    }

    pub fn set_graphics(&self, g: GraphicsSettings) -> AppResult<()> {
        *self.graphics.lock()? = g;
        Ok(())
    }

    /// exe install terpilih dari cache (tanpa memindai ulang).
    pub fn chosen_exe(&self) -> Option<std::path::PathBuf> {
        let installs = self.installs().ok()?;
        let selected = self.settings().ok()?.install_root;
        crate::roblox::install::choose(&installs, selected.as_deref())
            .map(|i| std::path::PathBuf::from(&i.exe_path))
    }

    /// Kembalikan nilai grafik global ke file Roblox bila tidak ada launch/SETTLE berjalan.
    pub fn sync_global_files(&self, db: &Db) {
        let Ok(_slot) = self.queue.try_lock() else {
            return;
        };
        if self.files.pending_settle().is_some() {
            return;
        }
        let Ok(gs) = self.graphics() else { return };
        if let Err(err) = self
            .files
            .restore(db, &gs, self.chosen_exe().as_deref(), None)
        {
            tracing::warn!(%err, "gagal menerapkan setting grafik global");
        }
    }

    pub fn registry(&self) -> AppResult<MutexGuard<'_, Registry>> {
        Ok(self.registry.lock()?)
    }

    pub fn settings(&self) -> AppResult<LaunchSettings> {
        Ok(self.settings.lock()?.clone())
    }

    pub fn set_settings(&self, s: LaunchSettings) -> AppResult<()> {
        *self.settings.lock()? = s;
        Ok(())
    }

    pub fn installs(&self) -> AppResult<Vec<RobloxInstall>> {
        Ok(self.installs.lock()?.clone())
    }

    pub fn set_installs(&self, list: Vec<RobloxInstall>) -> AppResult<()> {
        *self.installs.lock()? = list;
        Ok(())
    }

    pub fn holding_singleton(&self) -> bool {
        self.singleton.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    /// Coba pegang objek singleton. `Ok(true)` bila sekarang dipegang Fynx.
    pub fn try_hold_singleton(&self) -> AppResult<bool> {
        let mut g = self.singleton.lock()?;
        if g.is_some() {
            return Ok(true);
        }
        match singleton::acquire(true)? {
            Acquire::Held(guard) => {
                *g = Some(guard);
                tracing::info!("singleton Roblox dipegang — Multi Roblox aktif");
                Ok(true)
            }
            Acquire::Busy => Ok(false),
        }
    }

    pub fn release_singleton(&self) -> AppResult<()> {
        *self.singleton.lock()? = None;
        Ok(())
    }

    /// Hentikan instance (TerminateProcess) dan batalkan launch akun ini.
    /// Event `instance:exited` dikirim ExitWatcher saat proses benar-benar keluar.
    pub fn stop(&self, app: &AppHandle, id: &str) -> AppResult<bool> {
        let mut reg = self.registry()?;
        let cancelled = reg.cancel(id);
        if cancelled {
            emit_exited(app, id, "cancelled");
        }
        let Some(inst) = reg.instance(id) else {
            return Ok(cancelled);
        };
        inst.user_stop.store(true, Ordering::SeqCst);
        let process = inst.process.clone();
        drop(reg);
        process.terminate()?;
        Ok(true)
    }

    /// Hentikan semua instance & antrean. Mengembalikan jumlah akun yang terdampak.
    pub fn stop_all(&self, app: &AppHandle) -> AppResult<usize> {
        let ids: Vec<String> = {
            let reg = self.registry()?;
            let mut v = reg.running_ids();
            v.extend(reg.pending_ids());
            v.sort();
            v.dedup();
            v
        };
        let mut n = 0;
        for id in &ids {
            match self.stop(app, id) {
                Ok(true) => n += 1,
                Ok(false) => {}
                Err(err) => tracing::warn!(%err, account = %id, "gagal menghentikan instance"),
            }
        }
        Ok(n)
    }
}

/// FPS Guard (spec §9.1): tiap 2 dtk pastikan FPS global tetap di file setting Roblox,
/// kecuali saat ada launch/SETTLE berjalan. Hanya membaca file kecil → overhead sangat rendah.
pub fn spawn_fps_guard(app: &AppHandle) {
    use tauri::Manager;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(2));
        loop {
            interval.tick().await;
            let state = app.state::<crate::state::AppState>();
            let Ok(gs) = state.launcher.graphics() else {
                continue;
            };
            if !gs.fps_guard || gs.fps_cap.is_none() {
                continue;
            }
            let Ok(_slot) = state.launcher.queue.try_lock() else {
                continue;
            };
            match state.launcher.files.guard_fps(&gs) {
                Ok(true) => tracing::info!("FPS Guard mengembalikan FPS global"),
                Ok(false) => {}
                Err(err) => tracing::debug!(%err, "FPS Guard dilewati"),
            }
        }
    });
}
