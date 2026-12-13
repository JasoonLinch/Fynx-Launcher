//! Automation & window (spec §11, Fase 7): auto layout, thumbnail live, Anti-AFK,
//! tracking Discord, scheduler. Semua jalan di satu thread latar dan hanya bekerja bila
//! fiturnya dinyalakan; mematikan fitur tidak meninggalkan efek sisa.

pub mod afk;
pub mod layout;
pub mod scheduler;
pub mod settings;
pub mod thumbs;
pub mod tracking;

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::AppResult;
use crate::launch::emit;
use crate::state::AppState;
use crate::storage::Db;
use crate::win::window::{self, Rect};
use settings::AutomationSettings;

pub const EVT_NOTICE: &str = "automation:notice";
const TICK: Duration = Duration::from_secs(1);
const THUMB_EVERY: Duration = Duration::from_secs(5);
const SCHEDULE_EVERY: Duration = Duration::from_secs(15);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// "info" | "success" | "warning".
    pub level: &'static str,
    pub message: String,
}

pub fn notify(app: &AppHandle, level: &'static str, message: impl Into<String>) {
    let message = message.into();
    crate::shell::os_notify(app, "Fynx Launcher", &message);
    emit(app, EVT_NOTICE, Notice { level, message });
}

#[derive(Default)]
pub struct Automation {
    settings: Mutex<AutomationSettings>,
    /// Posisi jendela sebelum auto layout (pid → hwnd, rect) untuk "Kembalikan posisi".
    saved: Mutex<HashMap<u32, (isize, Rect)>>,
}

impl Automation {
    pub fn load(db: &Db) -> Self {
        Self {
            settings: Mutex::new(AutomationSettings::from_json(
                db.setting(settings::SETTINGS_KEY).ok().flatten().as_deref(),
            )),
            ..Default::default()
        }
    }

    pub fn settings(&self) -> AppResult<AutomationSettings> {
        Ok(self.settings.lock()?.clone())
    }

    pub fn set_settings(&self, s: AutomationSettings) -> AppResult<()> {
        *self.settings.lock()? = s;
        Ok(())
    }

    pub(crate) fn saved(&self) -> AppResult<MutexGuard<'_, HashMap<u32, (isize, Rect)>>> {
        Ok(self.saved.lock()?)
    }
}

/// Satu client yang sedang berjalan dan jendelanya sudah terlihat.
#[derive(Debug, Clone)]
pub struct Client {
    pub account_id: String,
    pub pid: u32,
    pub hwnd: isize,
    pub headless: bool,
    pub started_at: u64,
    pub place_id: Option<u64>,
}

/// Client berjalan, urut sesuai urutan akun di dashboard.
pub fn clients(app: &AppHandle) -> Vec<Client> {
    let state = app.state::<AppState>();
    let order: HashMap<String, usize> = state
        .db()
        .and_then(|db| db.list_accounts())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(i, a)| (a.id, i))
        .collect();
    let Ok(reg) = state.launcher.registry() else {
        return Vec::new();
    };
    let mut out: Vec<Client> = reg
        .instances()
        .map(|(id, i)| Client {
            account_id: id.clone(),
            pid: i.process.pid,
            hwnd: i.hwnd.load(Ordering::SeqCst),
            headless: i.headless,
            started_at: i.started_at,
            place_id: i.join.place_id(),
        })
        .filter(|c| c.hwnd != 0)
        .collect();
    out.sort_by_key(|c| order.get(&c.account_id).copied().unwrap_or(usize::MAX));
    out
}

/// Munculkan jendela sementara (headless / minimized) lalu kembalikan saat guard di-drop.
pub struct TempVisible {
    hwnd: isize,
    pid: u32,
    headless: bool,
    minimized: bool,
}

impl TempVisible {
    pub fn new(c: &Client) -> Self {
        let minimized = !c.headless && window::is_minimized(c.hwnd);
        if c.headless {
            window::show(c.hwnd, c.pid);
        } else if minimized {
            window::show_no_activate(c.hwnd, c.pid);
        }
        Self {
            hwnd: c.hwnd,
            pid: c.pid,
            headless: c.headless,
            minimized,
        }
    }

    /// Ada yang perlu dimunculkan (beri waktu client menggambar ulang).
    pub fn changed(&self) -> bool {
        self.headless || self.minimized
    }
}

impl Drop for TempVisible {
    fn drop(&mut self) {
        if self.headless {
            window::hide(self.hwnd, self.pid);
        } else if self.minimized {
            window::minimize(self.hwnd, self.pid);
        }
    }
}

/// Jendela Fynx sedang terlihat (bukan di tray / minimized).
fn main_visible(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true))
}

/// Dipanggil saat jendela client baru terlihat: rename judul & ikut grid bila dinyalakan.
pub fn on_window_ready(app: &AppHandle, account_id: &str, pid: u32, hwnd: isize, headless: bool) {
    let Ok(s) = app.state::<AppState>().automation.settings() else {
        return;
    };
    if s.rename_windows {
        layout::set_title_for(app, account_id, pid, hwnd);
    }
    if s.layout_auto && !headless {
        // Roblox bisa mengubah ukuran sendiri saat selesai memuat → ulangi beberapa kali.
        for delay in [0u64, 1500, 4000] {
            std::thread::sleep(Duration::from_millis(delay));
            if let Err(err) = layout::apply(app) {
                tracing::warn!(%err, "auto layout gagal");
                return;
            }
        }
    }
}

/// App ditutup: kembalikan judul jendela bila fitur rename aktif.
pub fn on_exit(app: &AppHandle) {
    let on = app
        .state::<AppState>()
        .automation
        .settings()
        .is_ok_and(|s| s.rename_windows);
    if on {
        layout::apply_titles(app, false);
    }
}

/// Thread latar Automation.
pub fn spawn_loop(app: &AppHandle) {
    let app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("automation".into())
        .spawn(move || run(&app));
    if let Err(err) = spawned {
        tracing::warn!(%err, "gagal membuat thread automation");
    }
}

fn run(app: &AppHandle) {
    let mut next_afk: Option<Instant> = None;
    let mut last_thumb = Instant::now();
    let mut next_track: Option<Instant> = None;
    let mut last_schedule = Instant::now() - SCHEDULE_EVERY;
    loop {
        std::thread::sleep(TICK);
        let Ok(s) = app.state::<AppState>().automation.settings() else {
            continue;
        };
        let now = Instant::now();

        if s.anti_afk {
            let due = *next_afk.get_or_insert_with(|| now + afk::interval(&s));
            if now >= due {
                next_afk = Some(match afk::round(app, &s) {
                    afk::Round::UserActive => now + Duration::from_secs(5),
                    afk::Round::Done => now + afk::interval(&s),
                });
            }
        } else {
            next_afk = None;
        }

        if s.thumbnails && now.duration_since(last_thumb) >= THUMB_EVERY {
            last_thumb = now;
            if main_visible(app) {
                thumbs::tick(app);
            }
        }

        if s.tracking && s.webhook_url.is_some() {
            let every = Duration::from_secs(u64::from(s.tracking_interval_min) * 60);
            let due = *next_track.get_or_insert(now + every);
            if now >= due {
                next_track = Some(now + every);
                tracking::round(app, &s);
            }
        } else {
            next_track = None;
        }

        if now.duration_since(last_schedule) >= SCHEDULE_EVERY {
            last_schedule = now;
            scheduler::tick(app);
        }
    }
}
