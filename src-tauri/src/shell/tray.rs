//! Ikon tray (spec §12.9). Tooltip: jumlah client berjalan + status Multi Roblox.
//! Menu: Buka, Start MAIN, Launch group ▸, Stop semua, Headless semua nyala/mati, Keluar.

use std::time::Duration;

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use super::{emit, request_quit, reveal, tr, EVT_STOP_ALL_REQUESTED};
use crate::error::{AppError, AppResult};
use crate::launch::{group, pipeline, window_mode};
use crate::state::AppState;

const TRAY_ID: &str = "fynx";
const GROUP_PREFIX: &str = "group:";

fn item(app: &AppHandle, id: &str, label: String, enabled: bool) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, id, label, enabled, None::<&str>)
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<AppState>();
    let groups = state
        .db()
        .and_then(|db| db.list_groups())
        .unwrap_or_default();
    let running = super::running_count(app);
    let has_main = state
        .db()
        .and_then(|db| db.list_accounts())
        .is_ok_and(|l| l.iter().any(|a| a.is_main));

    let group_items: Vec<MenuItem<Wry>> = groups
        .iter()
        .map(|g| {
            item(
                app,
                &format!("{GROUP_PREFIX}{}", g.id),
                g.name.clone(),
                !g.member_ids.is_empty(),
            )
        })
        .collect::<tauri::Result<_>>()?;
    let submenu = Submenu::with_id(
        app,
        "groups",
        tr(app, "Launch group", "Launch group"),
        !groups.is_empty(),
    )?;
    for g in &group_items {
        submenu.append(g)?;
    }

    let menu = Menu::new(app)?;
    menu.append(&item(app, "open", tr(app, "Buka Fynx", "Open Fynx"), true)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item(
        app,
        "start_main",
        tr(app, "Start akun MAIN", "Start MAIN accounts"),
        has_main,
    )?)?;
    menu.append(&submenu)?;
    menu.append(&item(
        app,
        "stop_all",
        tr(app, "Stop semua…", "Stop all…"),
        running > 0,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item(
        app,
        "headless_on",
        tr(app, "Headless semua: nyalakan", "Headless all: on"),
        running > 0,
    )?)?;
    menu.append(&item(
        app,
        "headless_off",
        tr(app, "Headless semua: matikan", "Headless all: off"),
        running > 0,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item(app, "quit", tr(app, "Keluar", "Quit"), true)?)?;
    Ok(menu)
}

fn tooltip(app: &AppHandle) -> String {
    let n = super::running_count(app);
    let state = app.state::<AppState>();
    let multi = state.launcher.holding_singleton();
    let enabled = state.launcher.settings().is_ok_and(|s| s.multi_roblox);
    let multi_text = match (enabled, multi) {
        (true, true) => tr(app, "Multi Roblox aktif", "Multi Roblox on"),
        (true, false) => tr(app, "Multi Roblox terblokir", "Multi Roblox blocked"),
        (false, _) => tr(app, "Multi Roblox mati", "Multi Roblox off"),
    };
    let running = if app.state::<AppState>().shell.settings().en() {
        format!("{n} running")
    } else {
        format!("{n} berjalan")
    };
    format!("Fynx Launcher — {running} · {multi_text}")
}

fn start_main(app: &AppHandle) -> AppResult<usize> {
    let state = app.state::<AppState>();
    let mains: Vec<String> = state
        .db()?
        .list_accounts()?
        .into_iter()
        .filter(|a| a.is_main)
        .map(|a| a.id)
        .collect();
    let running: Vec<String> = state
        .launcher
        .registry()?
        .instances()
        .map(|(id, _)| id.clone())
        .collect();
    let mut started = 0;
    for id in mains.iter().filter(|id| !running.contains(id)) {
        state.launcher.relaunch.lock()?.reset(id);
        pipeline::start(app, id, pipeline::Goal::Saved)?;
        started += 1;
    }
    Ok(started)
}

fn on_menu(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref().to_string();
    let result: AppResult<()> = match id.as_str() {
        "open" => {
            reveal(app);
            Ok(())
        }
        "start_main" => start_main(app).map(|_| ()),
        "stop_all" => {
            // Stop semua tetap butuh konfirmasi (spec §12.10) → dialog di UI.
            reveal(app);
            emit(app, EVT_STOP_ALL_REQUESTED, ());
            Ok(())
        }
        "headless_on" => window_mode::set_headless_for(app, None, true).map(|_| ()),
        "headless_off" => window_mode::set_headless_for(app, None, false).map(|_| ()),
        "quit" => {
            request_quit(app);
            Ok(())
        }
        other => match other.strip_prefix(GROUP_PREFIX) {
            Some(gid) => group::launch(app, gid).map(|_| ()),
            None => Ok(()),
        },
    };
    if let Err(err) = result {
        tracing::warn!(%err, action = %id, "aksi tray gagal");
        crate::automation::notify(app, "warning", err.to_string());
    }
    refresh(app);
}

fn on_icon(tray: &TrayIcon<Wry>, event: TrayIconEvent) {
    match event {
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
        | TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => reveal(tray.app_handle()),
        TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Down,
            ..
        } => {
            // Menu dibangun ulang tepat sebelum tampil agar daftar group & status selalu terkini.
            if let Ok(menu) = build_menu(tray.app_handle()) {
                let _ = tray.set_menu(Some(menu));
            }
        }
        _ => {}
    }
}

pub fn create(app: &AppHandle) -> AppResult<()> {
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| AppError::invalid("ikon aplikasi tidak ada"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip(tooltip(app))
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(on_icon)
        .build(app)?;
    spawn_tooltip_loop(app);
    Ok(())
}

/// Perbarui menu & tooltip (setelah aksi / perubahan group).
pub fn refresh(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(menu) = build_menu(app) {
        let _ = tray.set_menu(Some(menu));
    }
    let _ = tray.set_tooltip(Some(tooltip(app)));
}

/// Tooltip diperbarui tiap 2 dtk hanya bila teksnya berubah (murah).
fn spawn_tooltip_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut last = String::new();
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let text = tooltip(&app);
            if text != last {
                if let Some(tray) = app.tray_by_id(TRAY_ID) {
                    let _ = tray.set_tooltip(Some(&text));
                }
                last = text;
            }
        }
    });
}
