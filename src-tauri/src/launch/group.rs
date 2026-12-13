//! Group launch dengan join mode (spec §7.9): same / random / closest / own_private.
//! Server dipilih di sini, lalu tiap akun dimasukkan ke antrean launch biasa dengan
//! jeda milik group.

use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::pipeline::{self, rand_u64, Goal};
use super::registry::CancelToken;
use super::{emit, LaunchFailed, EVT_LAUNCH_FAILED};
use crate::error::{AppError, AppResult};
use crate::models::game::ServerInfo;
use crate::models::target::{Target, TargetKind};
use crate::models::{Group, JoinMode};
use crate::state::AppState;

pub const EVT_GROUP: &str = "group:status";
/// Maks halaman server publik (100 per halaman) yang dibaca untuk memilih server.
const SERVER_PAGES: usize = 3;
/// Batas menunggu akun pertama berjalan (mode `same`).
const ANCHOR_START: Duration = Duration::from_secs(150);
/// Batas menunggu presence akun pertama menunjukkan Job ID (mode `same`).
const ANCHOR_PRESENCE: Duration = Duration::from_secs(90);
const PRESENCE_EVERY: Duration = Duration::from_secs(4);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupStatus {
    pub group_id: String,
    pub active: bool,
}

fn free(s: &ServerInfo) -> u32 {
    s.max_players.saturating_sub(s.playing)
}

/// `random`: server acak berbeda yang masih punya slot. Bila server lebih sedikit dari akun,
/// sisa akun diisikan ke server yang masih punya slot. `None` = tidak ada server → place biasa.
pub fn plan_random(
    servers: &[ServerInfo],
    n: usize,
    mut rnd: impl FnMut() -> u64,
) -> Vec<Option<String>> {
    let mut pool: Vec<(String, u32)> = servers
        .iter()
        .filter(|s| free(s) > 0)
        .map(|s| (s.id.clone(), free(s)))
        .collect();
    // Fisher–Yates.
    for i in (1..pool.len()).rev() {
        let j = usize::try_from(rnd() % (i as u64 + 1)).unwrap_or(0);
        pool.swap(i, j);
    }
    let mut out = Vec::with_capacity(n);
    let mut idx = 0usize;
    while out.len() < n {
        if pool.iter().all(|(_, f)| *f == 0) {
            out.push(None);
            continue;
        }
        let k = idx % pool.len();
        idx += 1;
        if pool[k].1 > 0 {
            pool[k].1 -= 1;
            out.push(Some(pool[k].0.clone()));
        }
    }
    out
}

/// `closest`: tiap akun ke server berping terendah yang masih punya slot.
pub fn plan_closest(servers: &[ServerInfo], n: usize) -> Vec<Option<String>> {
    let mut pool: Vec<(String, u32, u32)> = servers
        .iter()
        .filter(|s| free(s) > 0)
        .map(|s| (s.id.clone(), s.ping.unwrap_or(u32::MAX), free(s)))
        .collect();
    pool.sort_by_key(|(_, ping, _)| *ping);
    (0..n)
        .map(|_| {
            let slot = pool.iter_mut().find(|(_, _, f)| *f > 0)?;
            slot.2 -= 1;
            Some(slot.0.clone())
        })
        .collect()
}

/// Cadangan mode `same`: server yang muat untuk `n` akun sekaligus (ping terendah),
/// atau yang paling lowong.
pub fn plan_together(servers: &[ServerInfo], n: usize) -> Option<String> {
    let need = u32::try_from(n).unwrap_or(u32::MAX);
    servers
        .iter()
        .filter(|s| free(s) >= need)
        .min_by_key(|s| s.ping.unwrap_or(u32::MAX))
        .or_else(|| {
            servers
                .iter()
                .filter(|s| free(s) > 0)
                .max_by_key(|s| free(s))
        })
        .map(|s| s.id.clone())
}

fn job(place_id: u64, job_id: String) -> Target {
    Target {
        kind: TargetKind::Job,
        place_id: Some(place_id),
        code: Some(job_id),
    }
}

fn fail(app: &AppHandle, id: &str, message: String) {
    tracing::warn!(account = %id, %message, "group launch: akun dilewati");
    emit(
        app,
        EVT_LAUNCH_FAILED,
        LaunchFailed {
            account_id: id.to_string(),
            code: "group".into(),
            message,
        },
    );
}

fn running(state: &AppState, id: &str) -> bool {
    state.launcher.registry().is_ok_and(|r| r.is_running(id))
}

fn pending(state: &AppState, id: &str) -> bool {
    state
        .launcher
        .registry()
        .is_ok_and(|r| r.pending_ids().iter().any(|p| p == id))
}

/// Mulai group launch di latar. Mengembalikan jumlah akun yang akan diluncurkan.
pub fn launch(app: &AppHandle, group_id: &str) -> AppResult<usize> {
    let state = app.state::<AppState>();
    let group = state.db()?.get_group(group_id)?;
    if state.vault.status()?.locked {
        return Err(AppError::Locked);
    }
    let todo: Vec<String> = group
        .member_ids
        .iter()
        .filter(|id| !running(&state, id) && !pending(&state, id))
        .cloned()
        .collect();
    if group.member_ids.is_empty() {
        return Err(AppError::invalid("Group belum punya anggota"));
    }
    if todo.is_empty() {
        return Ok(0);
    }
    let token = CancelToken::standalone();
    {
        let mut runs = state.launcher.group_runs.lock()?;
        if runs.get(group_id).is_some_and(|t| !t.is_cancelled()) {
            return Err(AppError::invalid("Group ini sedang diluncurkan"));
        }
        runs.insert(group_id.to_string(), token.clone());
    }
    emit(
        app,
        EVT_GROUP,
        GroupStatus {
            group_id: group_id.to_string(),
            active: true,
        },
    );
    let n = todo.len();
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let gid = group.id.clone();
        if let Err(err) = run(&app2, &group, todo, &token).await {
            tracing::warn!(%err, group = %gid, "group launch gagal");
        }
        let state = app2.state::<AppState>();
        if let Ok(mut runs) = state.launcher.group_runs.lock() {
            if runs.get(&gid).is_some_and(|t| t.id == token.id) {
                runs.remove(&gid);
            }
        }
        emit(
            &app2,
            EVT_GROUP,
            GroupStatus {
                group_id: gid,
                active: false,
            },
        );
    });
    Ok(n)
}

/// Batalkan group launch yang berjalan lalu hentikan semua anggotanya.
pub fn kill(app: &AppHandle, group_id: &str) -> AppResult<usize> {
    let state = app.state::<AppState>();
    if let Some(t) = state.launcher.group_runs.lock()?.remove(group_id) {
        t.cancel();
    }
    let group = state.db()?.get_group(group_id)?;
    let mut n = 0;
    for id in &group.member_ids {
        match state.launcher.stop(app, id) {
            Ok(true) => n += 1,
            Ok(false) => {}
            Err(err) => tracing::warn!(%err, account = %id, "gagal menghentikan anggota group"),
        }
    }
    Ok(n)
}

pub fn active_groups(state: &AppState) -> AppResult<Vec<String>> {
    Ok(state
        .launcher
        .group_runs
        .lock()?
        .iter()
        .filter(|(_, t)| !t.is_cancelled())
        .map(|(g, _)| g.clone())
        .collect())
}

fn enqueue(app: &AppHandle, id: &str, target: Option<Target>, delay: u32, token: &CancelToken) {
    if token.is_cancelled() {
        return;
    }
    let goal = match target {
        Some(t) => Goal::Exact(Some(t)),
        None => Goal::Saved,
    };
    if let Err(err) = pipeline::start_with(app, id, goal, Some(delay)) {
        fail(app, id, err.to_string());
    }
}

async fn public_servers(state: &AppState, place: u64) -> Vec<ServerInfo> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..SERVER_PAGES {
        match state
            .api
            .public_servers(place, cursor.as_deref(), 100)
            .await
        {
            Ok(page) => {
                out.extend(page.servers);
                match page.next_cursor {
                    Some(c) if !c.is_empty() => cursor = Some(c),
                    _ => break,
                }
            }
            Err(err) => {
                tracing::warn!(%err, place, "daftar server publik gagal dibaca");
                break;
            }
        }
    }
    out
}

async fn run(
    app: &AppHandle,
    group: &Group,
    todo: Vec<String>,
    token: &CancelToken,
) -> AppResult<()> {
    let state = app.state::<AppState>();
    let delay = group.launch_delay_ms;
    let Some(place) = group.place_id else {
        // Tanpa place group: tiap akun memakai target tersimpannya.
        for id in &todo {
            enqueue(app, id, None, delay, token);
        }
        return Ok(());
    };
    tracing::info!(group = %group.id, mode = ?group.join_mode, n = todo.len(), "group launch");
    match group.join_mode {
        JoinMode::Random | JoinMode::Closest => {
            let servers = public_servers(&state, place).await;
            let plan = if group.join_mode == JoinMode::Random {
                plan_random(&servers, todo.len(), rand_u64)
            } else {
                plan_closest(&servers, todo.len())
            };
            for (id, server) in todo.iter().zip(plan) {
                let t = server.map_or_else(|| Target::place(place), |s| job(place, s));
                enqueue(app, id, Some(t), delay, token);
            }
        }
        JoinMode::OwnPrivate => {
            for id in &todo {
                if token.is_cancelled() {
                    break;
                }
                match own_private(&state, id, place).await {
                    Ok(Some(code)) => {
                        let t = Target {
                            kind: TargetKind::PrivateAccess,
                            place_id: Some(place),
                            code: Some(code),
                        };
                        enqueue(app, id, Some(t), delay, token);
                    }
                    Ok(None) => fail(
                        app,
                        id,
                        "Akun ini tidak punya private server aktif di game group".into(),
                    ),
                    Err(err) => fail(app, id, format!("Private server tidak bisa dibaca: {err}")),
                }
            }
        }
        JoinMode::Same => same(app, &state, group, place, todo, token).await?,
    }
    Ok(())
}

/// Access code private server aktif milik akun di place ini.
async fn own_private(state: &AppState, id: &str, place: u64) -> AppResult<Option<String>> {
    let me = state.db()?.get_account(id)?.roblox_user_id;
    let cookie = state.cookie(id)?;
    let list = state.api.private_servers(&cookie, place, me).await?;
    Ok(list
        .into_iter()
        .filter(|s| s.owned)
        .find_map(|s| s.access_code))
}

/// Mode `same`: akun pertama (atau anggota yang sudah berjalan) jadi jangkar; Job ID-nya
/// dibaca lewat presence, lalu sisanya join job itu.
async fn same(
    app: &AppHandle,
    state: &AppState,
    group: &Group,
    place: u64,
    todo: Vec<String>,
    token: &CancelToken,
) -> AppResult<()> {
    let delay = group.launch_delay_ms;
    let already = group
        .member_ids
        .iter()
        .find(|id| running(state, id))
        .cloned();
    let (anchor, rest) = match already {
        Some(a) => (a, todo),
        None => {
            let mut it = todo.into_iter();
            let Some(first) = it.next() else {
                return Ok(());
            };
            enqueue(app, &first, Some(Target::place(place)), delay, token);
            (first, it.collect::<Vec<_>>())
        }
    };
    if rest.is_empty() {
        return Ok(());
    }

    // Tunggu jangkar berjalan.
    let started = Instant::now();
    while !running(state, &anchor) {
        if token.is_cancelled() {
            return Ok(());
        }
        if !pending(state, &anchor) || started.elapsed() > ANCHOR_START {
            break; // gagal / dibatalkan / terlalu lama → pakai cadangan
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let mut target = None;
    if running(state, &anchor) {
        target = anchor_job(state, &anchor, token).await;
    }
    if token.is_cancelled() {
        return Ok(());
    }
    let target = match target {
        Some(t) => t,
        None => {
            tracing::warn!(group = %group.id, "Job ID akun pertama tidak terbaca, memilih server yang muat");
            let servers = public_servers(state, place).await;
            plan_together(&servers, rest.len())
                .map_or_else(|| Target::place(place), |s| job(place, s))
        }
    };
    for id in &rest {
        enqueue(app, id, Some(target.clone()), delay, token);
    }
    Ok(())
}

async fn anchor_job(state: &AppState, anchor: &str, token: &CancelToken) -> Option<Target> {
    let user_id = state.db().ok()?.get_account(anchor).ok()?.roblox_user_id;
    let started = Instant::now();
    while started.elapsed() < ANCHOR_PRESENCE && !token.is_cancelled() && running(state, anchor) {
        let cookie = state.cookie(anchor).ok()?;
        match state.api.current_job(&cookie, user_id).await {
            Ok(Some((place, job_id))) => return Some(job(place, job_id)),
            Ok(None) => {}
            Err(err) => {
                tracing::warn!(%err, "presence gagal dibaca");
                return None;
            }
        }
        drop(cookie);
        tokio::time::sleep(PRESENCE_EVERY).await;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srv(id: &str, playing: u32, max: u32, ping: Option<u32>) -> ServerInfo {
        ServerInfo {
            id: id.into(),
            playing,
            max_players: max,
            ping,
            fps: None,
        }
    }

    #[test]
    fn random_uses_distinct_servers_first() {
        let s = vec![
            srv("a", 5, 10, None),
            srv("b", 9, 10, None),
            srv("c", 10, 10, None),
        ];
        let mut x = 7u64;
        let plan = plan_random(&s, 3, || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            x
        });
        assert_eq!(plan.len(), 3);
        let ids: Vec<&str> = plan.iter().flatten().map(String::as_str).collect();
        assert!(!ids.contains(&"c"), "server penuh tidak dipakai");
        assert!(ids[..2].contains(&"a") && ids[..2].contains(&"b"));
        assert_eq!(ids[2], "a", "b sudah penuh setelah 1 akun");
        assert_eq!(plan_random(&[], 2, || 1), vec![None, None]);
    }

    #[test]
    fn closest_fills_lowest_ping() {
        let s = vec![
            srv("far", 0, 10, Some(200)),
            srv("near", 8, 10, Some(40)),
            srv("none", 0, 10, None),
        ];
        assert_eq!(
            plan_closest(&s, 4),
            vec![
                Some("near".into()),
                Some("near".into()),
                Some("far".into()),
                Some("far".into())
            ]
        );
    }

    #[test]
    fn together_prefers_fit_then_emptiest() {
        let s = vec![
            srv("small", 8, 10, Some(10)),
            srv("big", 1, 10, Some(90)),
            srv("big2", 2, 10, Some(50)),
        ];
        assert_eq!(plan_together(&s, 5).as_deref(), Some("big2"));
        assert_eq!(plan_together(&s, 2).as_deref(), Some("small"));
        assert_eq!(plan_together(&s, 20).as_deref(), Some("big"));
        assert_eq!(plan_together(&[], 1), None);
    }
}
