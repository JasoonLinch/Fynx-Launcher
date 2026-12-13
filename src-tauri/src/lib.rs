//! Fynx Launcher — entry point backend.

mod automation;
mod commands;
mod crypto;
mod error;
mod import;
mod launch;
mod models;
mod net;
mod roblox;
mod services;
mod shell;
mod state;
mod storage;
mod win;
mod windows_ui;

use tauri::Manager;
use tauri_plugin_window_state::StateFlags;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::Layer;

use crate::error::AppError;
use crate::state::AppState;

use crate::shell::MAIN_WINDOW;

fn init_tracing() {
    // Folder log disiapkan lebih dulu agar log awal ikut tertulis ke file.
    if let Ok(dir) = state::data_dir() {
        shell::logs::set_dir(dir.join("logs"));
    }
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    // Konsol (dev) + layer log aplikasi (ring buffer, file harian, event UI).
    // `try_init` agar tidak panic jika subscriber sudah terpasang.
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_filter(filter))
        .with(shell::logs::AppLogLayer)
        .try_init();
}

pub fn run() {
    init_tracing();

    let result = tauri::Builder::default()
        // Single-instance harus plugin pertama.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            shell::reveal(app);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([shell::ARG_MINIMIZED])
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .setup(|app| {
            // DB + brankas dibuka sebelum jendela tampil; gagal di sini = gagal start (dilog).
            let dir = state::data_dir()?;
            let app_state = AppState::init(&dir)?;
            tracing::info!(dir = %dir.display(), "data aplikasi dimuat");
            app.manage(app_state);
            shell::logs::attach(app.handle());

            let window = app
                .get_webview_window(MAIN_WINDOW)
                .ok_or(AppError::WindowNotFound)?;

            let effect = windows_ui::effects::apply_best(&window);
            tracing::info!(?effect, "efek jendela diterapkan");
            app.state::<AppState>().set_window_effect(effect)?;

            launch::metrics::spawn_loop(app.handle());
            launch::spawn_fps_guard(app.handle());
            let orphans = launch::governor::recover_orphans();
            if orphans > 0 {
                tracing::info!(orphans, "cap Governor dilepas dari client sesi sebelumnya");
            }
            launch::governor::spawn_loop(app.handle());
            automation::spawn_loop(app.handle());
            {
                let state = app.state::<AppState>();
                let db = state.db()?;
                // Crash-recovery: jendela headless dari run sebelumnya dimunculkan lagi.
                let shown = launch::window_mode::recover(&db);
                if shown > 0 {
                    tracing::info!(shown, "jendela headless dari run sebelumnya dimunculkan");
                }
                // File setting Roblox kembali ke nilai global (bila app sempat crash saat SETTLE).
                state.launcher.sync_global_files(&db);
            }

            shell::tray::create(app.handle())?;
            {
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        // X → tray atau konfirmasi keluar; keluar penuh lewat `app.exit`.
                        api.prevent_close();
                        shell::on_close_requested(&handle);
                    }
                });
            }

            // Jendela dibuat tersembunyi agar tidak berkedip sebelum efek terpasang.
            // Dibuka oleh autostart + "mulai di tray" → tetap tersembunyi.
            if shell::started_minimized(app.handle()) {
                tracing::info!("dimulai tersembunyi di tray (autostart)");
            } else {
                window.show()?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::get_window_effect,
            commands::system::set_window_theme,
            commands::system::app_info,
            commands::accounts::list_accounts,
            commands::accounts::update_account,
            commands::accounts::delete_account,
            commands::accounts::reorder_accounts,
            commands::accounts::refresh_account,
            commands::groups::list_groups,
            commands::groups::save_group,
            commands::groups::delete_group,
            commands::groups::launch_group,
            commands::groups::kill_group,
            commands::groups::launching_groups,
            commands::games::game_charts,
            commands::games::search_games,
            commands::games::game_detail,
            commands::games::favorite_games,
            commands::games::set_favorite_game,
            commands::games::public_servers,
            commands::games::private_servers,
            commands::games::private_server_offer,
            commands::games::buy_private_server,
            commands::games::update_private_server,
            commands::accounts::list_sessions,
            commands::accounts::resolve_target,
            commands::accounts::add_account_by_cookie,
            commands::login::open_login_window,
            commands::import::preview_vanta_import,
            commands::import::import_vanta,
            commands::import::cancel_vanta_import,
            commands::security::vault_status,
            commands::security::take_startup_notices,
            commands::security::unlock,
            commands::security::lock_vault,
            commands::security::set_passphrase,
            commands::instances::list_running,
            commands::instances::start_account,
            commands::instances::cancel_launch,
            commands::instances::stop_account,
            commands::instances::stop_all,
            commands::instances::set_headless,
            commands::instances::focus_account,
            commands::instances::trim_memory,
            commands::instances::set_priority,
            commands::roblox::list_roblox_installs,
            commands::roblox::get_launch_settings,
            commands::roblox::update_launch_settings,
            commands::roblox::select_roblox_install,
            commands::roblox::get_multi_roblox_status,
            commands::roblox::set_multi_roblox,
            commands::roblox::close_foreign_roblox,
            commands::graphics::get_graphics_settings,
            commands::graphics::update_graphics_settings,
            commands::graphics::set_global_fps,
            commands::graphics::get_fflag_allowlist,
            commands::graphics::set_custom_fflags,
            commands::graphics::get_mixer,
            commands::graphics::apply_mixer,
            commands::performance::get_governor,
            commands::performance::set_governor,
            commands::performance::apply_preset,
            commands::performance::set_affinity,
            commands::performance::get_bandwidth,
            commands::performance::set_bandwidth_limit,
            commands::automation::get_automation,
            commands::automation::set_automation,
            commands::automation::list_monitors,
            commands::automation::auto_layout,
            commands::automation::restore_layout,
            commands::automation::minimize_all_except_main,
            commands::automation::test_webhook,
            commands::automation::capture_preview,
            commands::automation::list_schedules,
            commands::automation::save_schedule,
            commands::automation::delete_schedule,
            commands::shell::get_general,
            commands::shell::set_general,
            commands::shell::set_ui_lang,
            commands::shell::request_quit,
            commands::shell::quit_app,
            commands::shell::get_logs,
            commands::shell::export_logs,
            commands::shell::open_data_folder,
            commands::shell::get_stats,
        ])
        .build(tauri::generate_context!())
        .map(|app| {
            app.run(|handle, event| {
                // Saat app ditutup: semua jendela headless dimunculkan kembali (spec §9.3).
                if let tauri::RunEvent::Exit = event {
                    launch::window_mode::reveal_all(handle);
                    // Judul jendela kembali ke "Roblox" bila sempat diganti alias (tanpa efek sisa).
                    automation::on_exit(handle);
                    // Lepas cap/affinity/EcoQoS/prioritas semua client (spec §8).
                    use tauri::Manager;
                    handle
                        .state::<state::AppState>()
                        .launcher
                        .governor
                        .release_all();
                }
            })
        });

    if let Err(err) = result {
        tracing::error!(%err, "aplikasi berhenti karena error");
        std::process::exit(1);
    }
}
