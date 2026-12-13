//! Resource Governor (spec §8): tiap 2 detik hitung kebijakan tiap client, bandingkan dengan
//! yang terakhir diterapkan, dan kirim hanya yang berubah. Mematikan fitur / menutup app
//! mengembalikan client ke kondisi semula (cap lepas, affinity penuh, priority normal, EcoQoS off).

pub mod policy;
pub mod settings;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use self::policy::{Input, Policy, Priority, RestartState};
use self::settings::{GovernorSettings, SETTINGS_KEY};
use super::emit;
use crate::error::AppResult;
use crate::state::{now_ms, AppState};
use crate::storage::Db;
use crate::win::job::Job;
use crate::win::process::{self, Process, ROBLOX_EXE};
use crate::win::{sysinfo, tune, window};

pub const EVT_APPLIED: &str = "governor:applied";
const TICK: Duration = Duration::from_secs(2);

struct Client {
    account: String,
    process: Arc<Process>,
    job: Option<Job>,
    applied: Policy,
    last_trim: Instant,
}

#[derive(Default)]
struct Runtime {
    clients: HashMap<u32, Client>,
    /// Status throttle memori per akun (hysteresis).
    throttled: HashMap<String, bool>,
    restart: HashMap<String, RestartState>,
    /// Affinity manual dari halaman Performance (berlaku selama sesi Fynx).
    manual_affinity: HashMap<String, u64>,
    /// PID yang dihentikan Governor karena memori tinggi → ExitWatcher me-relaunch.
    restarting: HashSet<u32>,
}

#[derive(Default)]
pub struct Governor {
    settings: Mutex<GovernorSettings>,
    rt: Mutex<Runtime>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppliedEvent {
    pub account_id: String,
    pub pid: u32,
    pub policy: Policy,
}

impl Governor {
    pub fn load(db: &Db) -> Self {
        let s = GovernorSettings::from_json(db.setting(SETTINGS_KEY).ok().flatten().as_deref());
        Self {
            settings: Mutex::new(s),
            ..Default::default()
        }
    }

    pub fn settings(&self) -> AppResult<GovernorSettings> {
        Ok(self.settings.lock()?.clone())
    }

    pub fn set_settings(&self, s: GovernorSettings) -> AppResult<()> {
        *self.settings.lock()? = s;
        Ok(())
    }

    /// CPU cap (%) yang sedang terpasang pada client ini (untuk `metrics:tick`).
    pub fn cap_of(&self, pid: u32) -> Option<u8> {
        self.rt
            .lock()
            .ok()
            .and_then(|rt| rt.clients.get(&pid).and_then(|c| c.applied.cap))
    }

    /// Apakah PID ini dihentikan Governor (restart on high memory)? Sekali baca.
    pub fn take_restart(&self, pid: u32) -> bool {
        self.rt
            .lock()
            .map(|mut rt| rt.restarting.remove(&pid))
            .unwrap_or(false)
    }

    pub fn set_manual_affinity(&self, account: &str, mask: Option<u64>) -> AppResult<()> {
        let mut rt = self.rt.lock()?;
        match mask {
            Some(m) if m != 0 => rt.manual_affinity.insert(account.to_string(), m),
            _ => rt.manual_affinity.remove(account),
        };
        Ok(())
    }

    /// Satu putaran Governor.
    fn tick(&self, app: &AppHandle) {
        let state = app.state::<AppState>();
        let Ok(s) = self.settings() else { return };
        let running: Vec<(String, Arc<Process>, u64)> = match state.launcher.registry() {
            Ok(reg) => reg
                .instances()
                .map(|(id, i)| (id.clone(), i.process.clone(), i.started_at))
                .collect(),
            Err(_) => return,
        };
        let accounts: HashMap<String, _> = match state.db() {
            Ok(db) => running
                .iter()
                .filter_map(|(id, ..)| db.get_account(id).ok().map(|a| (id.clone(), a)))
                .collect(),
            Err(_) => return,
        };
        let Ok(mut rt) = self.rt.lock() else { return };
        let rt = &mut *rt;

        let fg = window::foreground_pid();
        let now = now_ms();
        let instant = Instant::now();
        let mut inputs = Vec::new();
        let mut members = Vec::new();
        let mut to_restart = Vec::new();
        for (id, proc_, started_at) in &running {
            let Some(acc) = accounts.get(id) else {
                continue;
            };
            let ws_mb = proc_.working_set().unwrap_or(0) as f64 / (1024.0 * 1024.0);
            let prev = rt.throttled.get(id).copied().unwrap_or(false);
            let throttled = s.enabled && policy::throttle_next(prev, ws_mb, s.throttle_mem_mb);
            rt.throttled.insert(id.clone(), throttled);
            let due = rt.restart.entry(id.clone()).or_default().tick(
                ws_mb,
                s.restart_mem_mb.filter(|_| s.enabled),
                instant,
            );
            if due {
                to_restart.push((id.clone(), proc_.clone(), ws_mb));
            }
            let p = &acc.profile;
            inputs.push(Input {
                started_at: *started_at,
                foreground: fg == Some(proc_.pid),
                is_main: acc.is_main,
                profile: p.cpu_profile,
                custom_cap: p.custom_cpu_cap,
                custom_affinity: p.custom_affinity,
                account_ram_limit: p.ram_limit_mb,
                uptime_sec: now.saturating_sub(*started_at) / 1000,
                manual_affinity: rt.manual_affinity.get(id).copied(),
                mem_throttled: throttled,
            });
            members.push((id.clone(), proc_.clone()));
        }

        let cores = sysinfo::cpu_count() as u32;
        let wanted = policy::desired(&s, &inputs, cores);
        let mut changes = Vec::new();
        let live: HashSet<u32> = members.iter().map(|(_, p)| p.pid).collect();
        rt.clients.retain(|pid, _| live.contains(pid));

        for (((id, proc_), want), input) in members.iter().zip(wanted).zip(&inputs) {
            let client = rt.clients.entry(proc_.pid).or_insert_with(|| Client {
                account: id.clone(),
                process: proc_.clone(),
                job: None,
                applied: Policy::default(),
                last_trim: instant,
            });
            if client.job.is_none() {
                // Setiap client punya Job Object sendiri (spec §8).
                client.job = Job::for_process(proc_)
                    .map_err(|err| tracing::debug!(%err, pid = proc_.pid, "Job Object belum bisa dibuat"))
                    .ok();
            }
            if apply_diff(client, &want) {
                changes.push(AppliedEvent {
                    account_id: id.clone(),
                    pid: proc_.pid,
                    policy: client.applied.clone(),
                });
            }
            // Trim RAM client background secara berkala.
            let exempt = policy::is_exempt(&s, input.profile, input.is_main);
            let every = Duration::from_secs(u64::from(s.trim_minutes) * 60);
            if s.enabled && s.trim_minutes > 0 && !input.foreground && !exempt {
                if instant.duration_since(client.last_trim) >= every {
                    client.last_trim = instant;
                    if let Err(err) = proc_.trim_working_set() {
                        tracing::debug!(%err, pid = proc_.pid, "trim RAM gagal");
                    }
                }
            } else {
                client.last_trim = instant;
            }
        }

        for (id, proc_, ws_mb) in to_restart {
            tracing::info!(account = %id, pid = proc_.pid, ws_mb = ws_mb.round(), "memori tinggi — client di-restart Governor");
            rt.restarting.insert(proc_.pid);
            if let Err(err) = proc_.terminate() {
                rt.restarting.remove(&proc_.pid);
                tracing::warn!(%err, account = %id, "gagal menghentikan client untuk restart");
            }
        }

        if !changes.is_empty() {
            emit(app, EVT_APPLIED, changes);
        }
    }

    /// Kembalikan semua client ke kondisi semula (saat app ditutup).
    pub fn release_all(&self) {
        let Ok(mut rt) = self.rt.lock() else { return };
        for client in rt.clients.values_mut() {
            apply_diff(client, &Policy::default());
        }
        rt.clients.clear();
    }
}

/// Terapkan hanya bagian kebijakan yang berubah. `true` bila ada yang berubah.
fn apply_diff(c: &mut Client, want: &Policy) -> bool {
    let before = c.applied.clone();
    let p = &c.process;
    if c.applied.cap != want.cap {
        match &c.job {
            Some(job) => match job.set_cpu_cap(want.cap) {
                Ok(()) => c.applied.cap = want.cap,
                Err(err) => tracing::debug!(%err, pid = p.pid, "CPU cap gagal"),
            },
            None if want.cap.is_none() => c.applied.cap = None,
            None => {}
        }
    }
    if c.applied.eco != want.eco {
        match tune::set_eco_qos(p, want.eco.then_some(true)) {
            Ok(()) => c.applied.eco = want.eco,
            Err(err) => tracing::debug!(%err, pid = p.pid, "EcoQoS gagal"),
        }
    }
    if c.applied.priority != want.priority {
        match p.set_priority(want.priority.as_str()) {
            Ok(()) => c.applied.priority = want.priority,
            Err(err) => tracing::debug!(%err, pid = p.pid, "prioritas gagal"),
        }
    }
    if c.applied.affinity != want.affinity {
        match tune::set_affinity(p, want.affinity) {
            Ok(()) => c.applied.affinity = want.affinity,
            Err(err) => tracing::debug!(%err, pid = p.pid, "affinity gagal"),
        }
    }
    if c.applied.ram_limit_mb != want.ram_limit_mb {
        match tune::set_ws_limit(p, want.ram_limit_mb) {
            Ok(()) => c.applied.ram_limit_mb = want.ram_limit_mb,
            Err(err) => tracing::debug!(%err, pid = p.pid, "RAM limit gagal"),
        }
    }
    let changed = c.applied != before;
    if changed {
        tracing::debug!(account = %c.account, pid = p.pid, policy = ?c.applied, "governor diterapkan");
    }
    changed
}

/// Saat start: lepas cap dari client Roblox yang masih memakai Job Fynx sebelumnya
/// (mis. Fynx crash). Client tanpa job Fynx tidak disentuh.
pub fn recover_orphans() -> usize {
    let pids = process::pids_named(ROBLOX_EXE).unwrap_or_default();
    let mut n = 0;
    for pid in pids {
        let Some(job) = Job::open_existing(pid) else {
            continue;
        };
        let _ = job.set_cpu_cap(None);
        if let Ok(p) = Process::open(pid) {
            let _ = tune::set_eco_qos(&p, None);
            let _ = p.set_priority(Priority::Normal.as_str());
            let _ = tune::set_affinity(&p, None);
            let _ = tune::set_ws_limit(&p, None);
        }
        n += 1;
    }
    n
}

pub fn spawn_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(TICK);
        loop {
            interval.tick().await;
            let a = app.clone();
            // Panggilan Win32 & SQLite sinkron → jangan blok worker async.
            let _ = tauri::async_runtime::spawn_blocking(move || {
                a.state::<AppState>().launcher.governor.tick(&a);
            })
            .await;
        }
    });
}
