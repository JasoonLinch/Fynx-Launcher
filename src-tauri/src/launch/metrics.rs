//! MetricsLoop (spec §4, §10): CPU, RAM & GPU per sistem dan per instance tiap 1 detik
//! (3 detik saat app minimized/tersembunyi). Rata-rata/peak per sesi disimpan saat keluar.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::emit;
use crate::models::instance::{InstanceMetrics, MetricsTick, SystemMetrics};
use crate::state::{now_ms, AppState};
use crate::win::gpu::{GpuSample, GpuSampler};
use crate::win::sysinfo;

/// Akumulasi metrik satu sesi (per PID).
#[derive(Debug, Default, Clone)]
pub struct SessionAcc {
    n: u32,
    cpu: f64,
    ram: f64,
    peak_ram: f64,
    gpu: f64,
    gpu_n: u32,
}

impl SessionAcc {
    pub fn add(&mut self, cpu: f64, ram_mb: f64, gpu: Option<f64>) {
        self.n += 1;
        self.cpu += cpu;
        self.ram += ram_mb;
        self.peak_ram = self.peak_ram.max(ram_mb);
        if let Some(g) = gpu {
            self.gpu += g;
            self.gpu_n += 1;
        }
    }

    /// (avg cpu, avg ram, peak ram, avg gpu) — `None` bila belum ada sampel.
    pub fn summary(&self) -> Option<(f64, f64, f64, Option<f64>)> {
        if self.n == 0 {
            return None;
        }
        let n = f64::from(self.n);
        let gpu = (self.gpu_n > 0).then(|| round1(self.gpu / f64::from(self.gpu_n)));
        Some((
            round1(self.cpu / n),
            (self.ram / n).round(),
            self.peak_ram.round(),
            gpu,
        ))
    }
}

#[derive(Default)]
struct Prev {
    system: Option<(u64, u64, u64)>,
    /// pid → (cpu_time 100ns, waktu sampel)
    procs: HashMap<u32, (u64, Instant)>,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// CPU % sistem dari dua sampel GetSystemTimes.
pub fn system_cpu(prev: (u64, u64, u64), now: (u64, u64, u64)) -> f64 {
    let idle = now.0.saturating_sub(prev.0) as f64;
    let total = (now.1.saturating_sub(prev.1) + now.2.saturating_sub(prev.2)) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    ((total - idle) / total * 100.0).clamp(0.0, 100.0)
}

/// CPU % proses (relatif ke seluruh core) dari delta waktu CPU.
pub fn process_cpu(delta_cpu_100ns: u64, wall: Duration, cores: f64) -> f64 {
    let wall_100ns = wall.as_nanos() as f64 / 100.0;
    if wall_100ns <= 0.0 || cores <= 0.0 {
        return 0.0;
    }
    (delta_cpu_100ns as f64 / (wall_100ns * cores) * 100.0).clamp(0.0, 100.0)
}

fn sample(state: &AppState, prev: &mut Prev, gpu: Option<&GpuSample>) -> MetricsTick {
    let now = now_ms();
    let cores = sysinfo::cpu_count();
    let sys_now = sysinfo::system_times();
    let cpu = match (prev.system, sys_now) {
        (Some(p), Some(n)) => system_cpu(p, n),
        _ => 0.0,
    };
    prev.system = sys_now;
    let (ram_used, ram_total) = sysinfo::memory_mb().unwrap_or((0.0, 0.0));

    let mut instances = Vec::new();
    let mut seen = HashMap::new();
    if let Ok(reg) = state.launcher.registry() {
        for (id, inst) in reg.instances() {
            let p = &inst.process;
            let t = Instant::now();
            let cpu_time = p.cpu_time().unwrap_or(0);
            let pct = match prev.procs.get(&p.pid) {
                Some((c, at)) => {
                    process_cpu(cpu_time.saturating_sub(*c), t.duration_since(*at), cores)
                }
                None => 0.0,
            };
            let first = !prev.procs.contains_key(&p.pid);
            seen.insert(p.pid, (cpu_time, t));
            let ram_mb = (p.working_set().unwrap_or(0) as f64 / (1024.0 * 1024.0)).round();
            let g = gpu.map(|g| round1(g.per_pid.get(&p.pid).copied().unwrap_or(0.0)));
            if !first {
                if let Ok(mut stats) = state.launcher.stats.lock() {
                    stats.entry(p.pid).or_default().add(pct, ram_mb, g);
                }
            }
            instances.push(InstanceMetrics {
                account_id: id.clone(),
                pid: p.pid,
                cpu: round1(pct),
                ram_mb,
                gpu: g,
                uptime_sec: now.saturating_sub(inst.started_at) / 1000,
                cap_pct: state.launcher.governor.cap_of(p.pid),
                headless: inst.headless,
            });
        }
    }
    prev.procs = seen;
    MetricsTick {
        ts: now,
        system: SystemMetrics {
            cpu: round1(cpu),
            ram_used_mb: ram_used.round(),
            ram_total_mb: ram_total.round(),
            gpu: gpu.map(|g| round1(g.system)),
            gpu_mem_mb: gpu.and_then(|g| g.dedicated_mb).map(f64::round),
        },
        instances,
    }
}

/// 1 dtk normal; 3 dtk saat jendela app minimized/tersembunyi (tray).
fn period(app: &AppHandle) -> Duration {
    let idle = app
        .get_webview_window("main")
        .is_none_or(|w| w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(true));
    Duration::from_secs(if idle { 3 } else { 1 })
}

pub fn spawn_loop(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut prev = Prev::default();
        // Counter GPU tidak tersedia → `None` → UI menampilkan "—".
        let mut gpu = GpuSampler::new();
        if gpu.is_none() {
            tracing::info!("counter GPU (PDH) tidak tersedia — GPU ditampilkan sebagai —");
        }
        loop {
            let g = gpu.as_mut().and_then(GpuSampler::sample);
            let tick = sample(&app.state::<AppState>(), &mut prev, g.as_ref());
            let period = period(&app);
            // Hemat resource saat di tray: tetap mengukur (Governor & statistik sesi butuh),
            // tapi tidak membangunkan UI yang tidak terlihat.
            if period < Duration::from_secs(3) {
                emit(&app, "metrics:tick", tick);
            }
            tokio::time::sleep(period).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_cpu_math() {
        // 1000 total, 250 idle → 75%.
        assert_eq!(system_cpu((0, 0, 0), (250, 600, 400)), 75.0);
        assert_eq!(system_cpu((5, 5, 5), (5, 5, 5)), 0.0);
    }

    #[test]
    fn session_acc_summary() {
        let mut a = SessionAcc::default();
        assert!(a.summary().is_none());
        a.add(10.0, 500.0, None);
        a.add(20.0, 700.0, Some(40.0));
        assert_eq!(a.summary(), Some((15.0, 600.0, 700.0, Some(40.0))));
    }

    #[test]
    fn process_cpu_math() {
        // 0,5 dtk CPU dalam 1 dtk di 2 core → 25%.
        assert_eq!(process_cpu(5_000_000, Duration::from_secs(1), 2.0), 25.0);
        assert_eq!(process_cpu(1, Duration::ZERO, 4.0), 0.0);
        assert_eq!(process_cpu(u64::MAX, Duration::from_secs(1), 1.0), 100.0);
    }
}
