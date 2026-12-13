//! Pipeline satu launch (spec §7.6): antre → tiket → spawn → tunggu PID → daftarkan.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use zeroize::Zeroizing;

use super::registry::{CancelToken, Instance};
use super::{
    emit, profile, watcher, window_mode, AccountEvent, LaunchFailed, EVT_LAUNCHING,
    EVT_LAUNCH_FAILED, EVT_STARTED,
};
use crate::commands::accounts::{InvalidCookieEvent, EVT_INVALID_COOKIE};
use crate::error::{AppError, AppResult};
use crate::models::account::{CookieStatus, WindowMode};
use crate::models::instance::{LaunchStage, LaunchingEvent, RunningInstance};
use crate::models::target::{Target, TargetKind};
use crate::roblox::install;
use crate::roblox::uri::{build_uri, JoinRequest, LaunchParams};
use crate::state::{now_ms, AppState};
use crate::win::process::{pids_named, Process, ROBLOX_EXE};

const PID_TIMEOUT: Duration = Duration::from_secs(30);
const SPAWN_ATTEMPTS: u32 = 3;
/// Child yang bertahan selama ini dianggap client sebenarnya.
const CHILD_STABLE: Duration = Duration::from_millis(1500);
const POLL: Duration = Duration::from_millis(250);

fn cancelled_err() -> AppError {
    AppError::invalid("Launch dibatalkan")
}

/// Tujuan launch.
#[derive(Debug, Clone)]
pub enum Goal {
    /// Target tersimpan akun; bila kosong → beranda Roblox.
    Saved,
    /// Tujuan pasti (override Start, atau relaunch ke tempat yang sama). `None` = beranda.
    Exact(Option<Target>),
}

/// Mulai launch akun (dipakai command Start & auto-relaunch). `false` = sudah jalan / antre.
pub fn start(app: &AppHandle, id: &str, goal: Goal) -> AppResult<bool> {
    start_with(app, id, goal, None)
}

/// Seperti [`start`], dengan jeda antar-launch khusus (mis. jeda milik group).
pub fn start_with(app: &AppHandle, id: &str, goal: Goal, delay_ms: Option<u32>) -> AppResult<bool> {
    let state = app.state::<AppState>();
    state.db()?.get_account(id)?; // akun harus ada
                                  // Validasi cepat agar UI langsung dapat error (bukan lewat event).
    if state.vault.status()?.locked {
        return Err(AppError::Locked);
    }
    let Some(token) = state.launcher.registry()?.begin(id) else {
        return Ok(false);
    };
    emit(
        app,
        EVT_LAUNCHING,
        LaunchingEvent {
            account_id: id.to_string(),
            stage: LaunchStage::Ticket,
        },
    );
    let (app2, id2) = (app.clone(), id.to_string());
    tauri::async_runtime::spawn(async move { run(app2, id2, token, goal, delay_ms).await });
    Ok(true)
}

async fn sleep_cancellable(d: Duration, token: &CancelToken) -> AppResult<()> {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if token.is_cancelled() {
            return Err(cancelled_err());
        }
        tokio::time::sleep(POLL.min(end.saturating_duration_since(Instant::now()))).await;
    }
    Ok(())
}

async fn run(app: AppHandle, id: String, token: CancelToken, goal: Goal, delay_ms: Option<u32>) {
    let state = app.state::<AppState>();
    // Antre: satu launch pada satu waktu (bisa dibatalkan selama menunggu).
    let mut slot = loop {
        if token.is_cancelled() {
            return;
        }
        if let Ok(g) = state.launcher.queue.try_lock() {
            break g;
        }
        tokio::time::sleep(POLL).await;
    };
    let delay = delay_ms.unwrap_or_else(|| {
        state
            .launcher
            .settings()
            .map(|s| s.launch_delay_ms)
            .unwrap_or(4_000)
    });
    if let Some(last) = *slot {
        let wait = Duration::from_millis(u64::from(delay)).saturating_sub(last.elapsed());
        if sleep_cancellable(wait, &token).await.is_err() {
            return;
        }
    }
    let mut applied = None;
    let result = launch(&app, &id, &token, goal, &mut applied).await;
    *slot = Some(Instant::now());
    drop(slot);
    if let Some(gen) = applied {
        schedule_restore(&app, gen);
    }

    match result {
        Ok(inst) => register(&app, &id, &token, inst),
        Err(_) if token.is_cancelled() => {}
        Err(err) => {
            if let Ok(mut reg) = state.launcher.registry() {
                reg.abandon(&id, &token);
            }
            if matches!(err, AppError::Unauthorized) {
                if let Ok(db) = state.db() {
                    let _ = db.set_cookie_status(&id, CookieStatus::Expired);
                }
                emit(
                    &app,
                    EVT_INVALID_COOKIE,
                    InvalidCookieEvent {
                        account_id: id.clone(),
                    },
                );
            }
            tracing::warn!(account = %id, code = err.code(), "launch gagal");
            emit(
                &app,
                EVT_LAUNCH_FAILED,
                LaunchFailed {
                    account_id: id.clone(),
                    code: err.code().into(),
                    message: err.to_string(),
                },
            );
        }
    }
}

/// Setelah SETTLE, kembalikan nilai grafik global (kecuali sudah ada launch baru sesudahnya).
fn schedule_restore(app: &AppHandle, gen: u64) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let wait = state
            .launcher
            .files
            .pending_settle()
            .map(|(until, _)| until.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        tokio::time::sleep(wait).await;
        // Pegang antrean agar tidak bentrok dengan launch yang sedang menerapkan profil.
        let _slot = state.launcher.queue.lock().await;
        let gs = state.launcher.graphics().unwrap_or_default();
        let exe = state.launcher.chosen_exe();
        let result = state.db().and_then(|db| {
            state
                .launcher
                .files
                .restore(&db, &gs, exe.as_deref(), Some(gen))
        });
        if let Err(err) = result {
            tracing::warn!(%err, "gagal mengembalikan setting grafik global");
        }
    });
}

fn register(app: &AppHandle, id: &str, token: &CancelToken, inst: Instance) {
    let state = app.state::<AppState>();
    let started = RunningInstance {
        account_id: id.to_string(),
        pid: inst.process.pid,
        started_at: inst.started_at,
        headless: inst.headless,
    };
    let process = inst.process.clone();
    let hwnd = inst.hwnd.clone();
    let finished = match state.launcher.registry() {
        Ok(mut reg) => reg.finish(id, token, inst),
        Err(_) => Err(inst),
    };
    match finished {
        Ok(()) => {
            let pid = process.pid;
            watcher::watch(app.clone(), id.to_string(), process);
            let mode = state
                .db()
                .and_then(|db| db.get_account(id))
                .map(|a| a.profile.window_mode)
                .unwrap_or_default();
            window_mode::attach(app.clone(), id.to_string(), pid, hwnd, mode);
            emit(app, EVT_STARTED, started);
        }
        Err(inst) => {
            // Dibatalkan tepat saat client terbuka → tutup lagi.
            let _ = inst.process.terminate();
            if let Ok(db) = state.db() {
                let _ = db.end_session(&inst.session_id, "cancelled");
            }
        }
    }
}

async fn resolve_join(state: &AppState, cookie: &str, target: &Target) -> AppResult<JoinRequest> {
    if target.kind == TargetKind::ShareLink {
        let code = target
            .code
            .as_deref()
            .ok_or_else(|| AppError::invalid("Link share tanpa kode"))?;
        let r = state.api.resolve_share(cookie, code).await?;
        return Ok(JoinRequest::Private {
            place_id: r.place_id,
            link_code: r.link_code,
        });
    }
    JoinRequest::from_target(target).ok_or_else(|| AppError::invalid("Target game tidak lengkap"))
}

async fn launch(
    app: &AppHandle,
    id: &str,
    token: &CancelToken,
    goal: Goal,
    applied: &mut Option<u64>,
) -> AppResult<Instance> {
    let state = app.state::<AppState>();
    let account = state.db()?.get_account(id)?;
    let target = match goal {
        Goal::Saved => account.target.clone(),
        Goal::Exact(t) => t,
    };
    let cookie = state.cookie(id)?;
    // Tanpa target → buka aplikasi Roblox di beranda, tidak masuk game mana pun.
    let join = match &target {
        Some(t) => resolve_join(&state, &cookie, t).await?,
        None => JoinRequest::Home,
    };

    let installs = ensure_installs(&state).await?;
    let selected = state.launcher.settings()?.install_root;
    let inst = install::choose(&installs, selected.as_deref())
        .ok_or_else(|| {
            AppError::invalid("Roblox tidak ditemukan — install Roblox atau bootstrapper dulu")
        })?
        .clone();

    if !state.launcher.holding_singleton() && !state.launcher.registry()?.running_ids().is_empty() {
        return Err(AppError::invalid(
            "Multi Roblox tidak aktif, jadi hanya satu Roblox bisa berjalan. Aktifkan di Settings → Roblox.",
        ));
    }

    // Profil grafik akun. Bila launch sebelumnya masih SETTLE dengan nilai berbeda, tunggu
    // sampai client itu selesai membaca setting agar nilainya tidak saling bocor.
    let gs = state.launcher.graphics()?;
    let plan = profile::account_plan(&account.profile, &gs);
    let settle = Duration::from_millis(u64::from(gs.settle_ms));
    if let Some((until, sig)) = state.launcher.files.pending_settle() {
        if sig != plan.signature() {
            sleep_cancellable(until.saturating_duration_since(Instant::now()), token).await?;
        }
    }

    for attempt in 0..SPAWN_ATTEMPTS {
        if token.is_cancelled() {
            return Err(cancelled_err());
        }
        let ticket = state
            .api
            .auth_ticket(&cookie, &|| token.is_cancelled())
            .await?;
        emit(
            app,
            EVT_LAUNCHING,
            LaunchingEvent {
                account_id: id.to_string(),
                stage: LaunchStage::Opening,
            },
        );

        // Terapkan profil tepat sebelum spawn (Roblox bisa menulis ulang file di antara percobaan).
        let fresh = state.launcher.registry()?.running_ids().is_empty();
        let result = {
            let db = state.db()?;
            state
                .launcher
                .files
                .apply(&db, &plan, Path::new(&inst.exe_path), fresh, settle)
        };
        match result {
            Ok(gen) => *applied = Some(gen),
            Err(err) => tracing::warn!(%err, account = %id, "profil grafik gagal diterapkan"),
        }

        let before: HashSet<u32> = pids_named(ROBLOX_EXE)?.into_iter().collect();
        let tracker = rand_u64() % 9_000_000_000 + 1_000_000_000;
        let join_attempt = uuid::Uuid::new_v4().to_string();
        let uri = Zeroizing::new(build_uri(
            &join,
            &LaunchParams {
                ticket: &ticket,
                launch_time_ms: now_ms(),
                browser_tracker_id: tracker,
                join_attempt_id: &join_attempt,
            },
        ));
        drop(ticket);
        let child = spawn(Path::new(&inst.exe_path), &uri)?;
        drop(uri);

        match wait_for_pid(&state, child, &before, token).await? {
            Some(pid) => {
                let process = Arc::new(Process::open(pid)?);
                let session_id =
                    state
                        .db()?
                        .insert_session(id, join.place_id(), join.job_id(), pid)?;
                if let Some(p) = join.place_id() {
                    let _ = state.db()?.touch_game_played(p);
                }
                tracing::info!(account = %id, pid, attempt, "Roblox berjalan");
                return Ok(Instance {
                    process,
                    started_at: now_ms(),
                    headless: account.profile.window_mode == WindowMode::Headless,
                    session_id,
                    join,
                    user_stop: Arc::new(AtomicBool::new(false)),
                    hwnd: Arc::new(AtomicIsize::new(0)),
                });
            }
            None => tracing::warn!(account = %id, attempt, "Roblox tidak muncul, mencoba lagi"),
        }
    }
    Err(AppError::invalid(
        "Roblox tidak terbuka dalam 30 detik. Bila ikon Roblox ada di tray, tutup dulu lalu coba lagi.",
    ))
}

pub(crate) fn rand_u64() -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    u64::from_le_bytes(b)
}

/// Jalankan exe build terpilih langsung dengan URI sebagai argumen (bukan lewat protocol handler).
/// Proses dibuat terlepas dari job Fynx agar menutup/me-restart Fynx tidak mematikan Roblox.
fn spawn(exe: &Path, uri: &str) -> AppResult<Process> {
    let (process, how) = crate::win::spawn::spawn_detached(exe, &[uri], exe.parent())?;
    if how != crate::win::spawn::Detach::ShellParent {
        tracing::info!(
            ?how,
            "client tidak bisa dibuat lewat explorer — memakai cara cadangan"
        );
    }
    if how == crate::win::spawn::Detach::Plain && crate::win::job::in_any_job(&process) {
        tracing::warn!(
            "client mewarisi Job Object induk Fynx — bisa ikut tertutup bila induk Fynx ditutup"
        );
    }
    Ok(process)
}

/// Tunggu PID client baru (snapshot sebelum/sesudah, timeout 30 dtk). `None` = tidak muncul.
async fn wait_for_pid(
    state: &AppState,
    child: Process,
    before: &HashSet<u32>,
    token: &CancelToken,
) -> AppResult<Option<u32>> {
    let started = Instant::now();
    let child_pid = child.pid;
    loop {
        // 259 = STILL_ACTIVE.
        let child_alive = child.exit_code() == Some(259);
        let claimed: HashSet<u32> = state
            .launcher
            .registry()?
            .claimed_pids()
            .into_iter()
            .collect();
        let found = if child_alive && started.elapsed() >= CHILD_STABLE {
            Some(child_pid)
        } else if !child_alive {
            // Child keluar (mis. menyerahkan ke proses lain): cari RobloxPlayerBeta baru.
            pids_named(ROBLOX_EXE)?
                .into_iter()
                .filter(|p| !before.contains(p) && !claimed.contains(p) && *p != child_pid)
                .min()
        } else {
            None
        };
        if token.is_cancelled() {
            if let Some(pid) = found.or(child_alive.then_some(child_pid)) {
                if let Ok(p) = Process::open(pid) {
                    let _ = p.terminate();
                }
            }
            return Err(cancelled_err());
        }
        if found.is_some() {
            return Ok(found);
        }
        if started.elapsed() >= PID_TIMEOUT {
            if child_alive {
                let _ = child.terminate();
            }
            return Ok(None);
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Daftar install (cache; dipindai ulang bila kosong).
pub async fn ensure_installs(
    state: &AppState,
) -> AppResult<Vec<crate::roblox::install::RobloxInstall>> {
    let cached = state.launcher.installs()?;
    if !cached.is_empty() {
        return Ok(cached);
    }
    refresh_installs(state).await
}

pub async fn refresh_installs(
    state: &AppState,
) -> AppResult<Vec<crate::roblox::install::RobloxInstall>> {
    let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
    let (local, roaming) = (env("LOCALAPPDATA"), env("APPDATA"));
    let pf: Vec<_> = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|k| env(k))
        .collect();
    let handler = crate::win::registry::roblox_player_handler();
    let mut list = tauri::async_runtime::spawn_blocking(move || {
        install::discover_in(
            local.as_deref(),
            roaming.as_deref(),
            &pf,
            handler.as_deref(),
        )
    })
    .await
    .map_err(|_| AppError::invalid("Gagal memindai instalasi Roblox"))?;
    match state.api.client_version().await {
        Ok(v) => install::mark_live(&mut list, &v.client_version_upload),
        Err(err) => tracing::warn!(%err, "versi live Roblox tidak bisa dicek"),
    }
    state.launcher.set_installs(list.clone())?;
    Ok(list)
}

/// Payload event akun sederhana (relaunch dihentikan, dsb.).
pub fn account_event(id: &str) -> AccountEvent {
    AccountEvent {
        account_id: id.to_string(),
    }
}
