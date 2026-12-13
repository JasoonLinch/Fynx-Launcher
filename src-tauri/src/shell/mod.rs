//! Cangkang aplikasi (Fase 8): pengaturan umum, tray, notifikasi Windows, autostart, alur keluar
//! (spec §7.2, §12.9, §12.10), dan log aplikasi.

pub mod logs;
pub mod tray;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_notification::NotificationExt;

use crate::error::AppResult;
use crate::launch::emit;
use crate::state::AppState;
use crate::storage::Db;

pub const MAIN_WINDOW: &str = "main";
pub const SETTINGS_KEY: &str = "general";
/// Argumen yang dipasang autostart → app mulai tersembunyi di tray.
pub const ARG_MINIMIZED: &str = "--minimized";
pub const EVT_QUIT_REQUESTED: &str = "app:quit_requested";
pub const EVT_STOP_ALL_REQUESTED: &str = "app:stop_all_requested";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    /// Tombol X menyembunyikan ke tray (bukan keluar).
    pub close_to_tray: bool,
    /// Saat dijalankan oleh autostart, mulai tersembunyi di tray.
    pub start_minimized: bool,
    /// Notifikasi Windows saat Fynx tidak di depan (crash, relaunch, jadwal).
    pub notifications: bool,
    /// Bahasa UI terakhir (untuk teks tray & notifikasi): "id" | "en".
    pub lang: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            start_minimized: true,
            notifications: true,
            lang: "id".into(),
        }
    }
}

impl GeneralSettings {
    pub fn load(db: &Db) -> Self {
        db.setting(SETTINGS_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str::<Self>(&j).ok())
            .map(Self::normalized)
            .unwrap_or_default()
    }

    pub fn normalized(mut self) -> Self {
        if self.lang != "en" {
            self.lang = "id".into();
        }
        self
    }

    pub fn en(&self) -> bool {
        self.lang == "en"
    }
}

#[derive(Default)]
pub struct Shell {
    settings: Mutex<GeneralSettings>,
    /// Sudah pernah memberi tahu "Fynx tetap berjalan di tray" pada sesi ini.
    tray_hint_shown: AtomicBool,
}

impl Shell {
    pub fn load(db: &Db) -> Self {
        Self {
            settings: Mutex::new(GeneralSettings::load(db)),
            ..Default::default()
        }
    }

    pub fn settings(&self) -> GeneralSettings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_settings(&self, s: GeneralSettings) -> AppResult<()> {
        *self.settings.lock()? = s;
        Ok(())
    }
}

pub fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN_WINDOW)
}

/// Munculkan & fokuskan jendela utama.
pub fn reveal(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    if let Err(err) = window
        .unminimize()
        .and_then(|_| window.show())
        .and_then(|_| window.set_focus())
    {
        tracing::warn!(%err, "gagal memunculkan jendela utama");
    }
}

/// Jendela Fynx sedang dilihat user (terlihat, tidak minimized, fokus).
pub fn in_front(app: &AppHandle) -> bool {
    main_window(app).is_some_and(|w| {
        w.is_visible().unwrap_or(false)
            && !w.is_minimized().unwrap_or(true)
            && w.is_focused().unwrap_or(false)
    })
}

/// Notifikasi Windows — hanya bila diaktifkan dan Fynx tidak sedang di depan.
pub fn os_notify(app: &AppHandle, title: &str, body: &str) {
    let on = app.state::<AppState>().shell.settings().notifications;
    if !on || in_front(app) {
        return;
    }
    if let Err(err) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!(%err, "notifikasi Windows gagal");
    }
}

/// Teks sesuai bahasa UI: `tr(app, "id", "en")`.
pub fn tr(app: &AppHandle, id: &str, en: &str) -> String {
    if app.state::<AppState>().shell.settings().en() {
        en.to_string()
    } else {
        id.to_string()
    }
}

/// Jumlah client yang sedang berjalan (termasuk yang sedang launch).
pub fn running_count(app: &AppHandle) -> usize {
    app.state::<AppState>()
        .launcher
        .registry()
        .map(|r| r.instances().count())
        .unwrap_or(0)
}

/// X ditekan: sembunyikan ke tray atau minta keluar.
pub fn on_close_requested(app: &AppHandle) {
    let s = app.state::<AppState>().shell.settings();
    if s.close_to_tray {
        if let Some(w) = main_window(app) {
            let _ = w.hide();
        }
        let shell = &app.state::<AppState>().shell;
        if !shell.tray_hint_shown.swap(true, Ordering::SeqCst) && s.notifications {
            let _ = app
                .notification()
                .builder()
                .title("Fynx Launcher")
                .body(tr(
                    app,
                    "Fynx tetap berjalan di tray. Klik kanan ikon untuk keluar.",
                    "Fynx keeps running in the tray. Right-click the icon to quit.",
                ))
                .show();
        }
    } else {
        request_quit(app);
    }
}

/// Keluar penuh. Bila masih ada client berjalan, UI diminta konfirmasi dulu (spec §12.10):
/// singleton dilepas saat app tertutup sehingga client tambahan ikut tertutup.
pub fn request_quit(app: &AppHandle) {
    let running = running_count(app);
    if running == 0 {
        app.exit(0);
        return;
    }
    reveal(app);
    emit(
        app,
        EVT_QUIT_REQUESTED,
        serde_json::json!({ "running": running }),
    );
}

/// Dipanggil saat app dibuka oleh autostart dengan "mulai di tray".
pub fn started_minimized(app: &AppHandle) -> bool {
    std::env::args().any(|a| a == ARG_MINIMIZED)
        && app.state::<AppState>().shell.settings().start_minimized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_defaults_and_lang() {
        let d = GeneralSettings::default();
        assert!(d.close_to_tray && d.notifications && d.start_minimized);
        let parsed: GeneralSettings =
            serde_json::from_str(r#"{"closeToTray":false,"lang":"fr"}"#).unwrap_or_default();
        let n = parsed.normalized();
        assert!(!n.close_to_tray);
        assert!(n.notifications, "field hilang → default");
        assert_eq!(n.lang, "id");
    }
}
