//! Kalkulasi kebijakan Governor (murni, tanpa Win32): fair cap, sebaran core,
//! hysteresis throttle memori, dan cooldown restart (spec §8, §17).

use std::time::{Duration, Instant};

use serde::Serialize;

use super::settings::GovernorSettings;
use crate::models::account::CpuProfile;

/// RAM limit baru diterapkan setelah client selesai loading.
pub const RAM_LIMIT_DELAY_SEC: u64 = 60;
pub const RESTART_TICKS: u8 = 3;
pub const RESTART_COOLDOWN: Duration = Duration::from_secs(10 * 60);
/// Batas bawah cap CPU apa pun (spec: fair cap minimal 5%; throttle bisa sampai 2%).
pub const FAIR_MIN: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Normal,
    BelowNormal,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::Normal => "normal",
            Priority::BelowNormal => "below_normal",
        }
    }
}

/// Kebijakan yang diinginkan untuk satu client. `Default` = kondisi semula.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    /// CPU hard cap (%), `None` = tanpa cap.
    pub cap: Option<u8>,
    /// EcoQoS nyala; `false` = diserahkan ke Windows.
    pub eco: bool,
    pub priority: Priority,
    /// Mask affinity; `None` = semua core.
    pub affinity: Option<u64>,
    pub ram_limit_mb: Option<u32>,
}

/// Data satu client untuk menghitung kebijakan.
#[derive(Debug, Clone, Default)]
pub struct Input {
    pub started_at: u64,
    pub foreground: bool,
    pub is_main: bool,
    pub profile: CpuProfile,
    pub custom_cap: Option<u8>,
    pub custom_affinity: Option<u64>,
    pub account_ram_limit: Option<u32>,
    pub uptime_sec: u64,
    /// Affinity yang diatur manual dari halaman Performance (sesi ini saja).
    pub manual_affinity: Option<u64>,
    /// Sedang di-throttle karena memori tinggi.
    pub mem_throttled: bool,
}

/// Fair cap: total CPU dibagi rata, minimal 5%.
pub fn fair_cap(n: usize) -> u8 {
    if n == 0 {
        return 100;
    }
    ((100 / n) as u8).max(FAIR_MIN)
}

/// Blok core untuk client ke-`rank` dari `n` (round-robin bila client > core).
pub fn spread_mask(rank: usize, n: usize, cores: u32) -> Option<u64> {
    let cores = cores.min(64) as usize;
    if n < 2 || cores < 2 {
        return None;
    }
    let block = (cores / n).max(1);
    let start = (rank * block) % cores;
    let mut mask = 0u64;
    for i in 0..block {
        mask |= 1u64 << ((start + i) % cores);
    }
    Some(mask)
}

/// Hysteresis: mulai throttle di atas ambang, lepas di bawah 90% ambang.
pub fn throttle_next(throttled: bool, ws_mb: f64, threshold_mb: Option<u32>) -> bool {
    let Some(t) = threshold_mb else {
        return false;
    };
    let t = f64::from(t);
    if ws_mb > t {
        true
    } else if throttled && ws_mb < t * 0.9 {
        false
    } else {
        throttled
    }
}

/// Status restart-on-high-memory per akun (bertahan lintas PID).
#[derive(Debug, Clone, Default)]
pub struct RestartState {
    pub over_ticks: u8,
    pub last_restart: Option<Instant>,
}

impl RestartState {
    /// Hitung tick; `true` = saatnya relaunch (3 tick berturut-turut, di luar cooldown).
    pub fn tick(&mut self, ws_mb: f64, threshold_mb: Option<u32>, now: Instant) -> bool {
        let over = threshold_mb.is_some_and(|t| ws_mb > f64::from(t));
        self.over_ticks = if over {
            self.over_ticks.saturating_add(1)
        } else {
            0
        };
        let cooled = self
            .last_restart
            .is_none_or(|t| now.duration_since(t) >= RESTART_COOLDOWN);
        if self.over_ticks >= RESTART_TICKS && cooled {
            self.over_ticks = 0;
            self.last_restart = Some(now);
            return true;
        }
        false
    }
}

/// Cap background menurut profil CPU akun.
fn bg_cap_for(s: &GovernorSettings, profile: CpuProfile) -> u8 {
    match profile {
        CpuProfile::Eco => {
            if s.bg_cap == 0 {
                10
            } else {
                s.bg_cap.min(10)
            }
        }
        CpuProfile::Farm => 5,
        _ => s.bg_cap,
    }
}

/// Akun bebas dari pembatasan background? Performance selalu bebas. Pengecualian MAIN
/// hanya berlaku untuk akun yang ikut global (Balanced); profil Eco/Farm/Custom yang dipilih
/// sendiri untuk akun tetap berlaku walau akunnya MAIN.
pub fn is_exempt(s: &GovernorSettings, profile: CpuProfile, is_main: bool) -> bool {
    profile == CpuProfile::Performance
        || (s.exempt_main && is_main && profile == CpuProfile::Balanced)
}

/// Kebijakan semua client sekaligus (urutan sama dengan `inputs`).
///
/// Profil CPU akun: Performance = bebas cap/EcoQoS/prioritas rendah; Balanced = ikut global;
/// Eco = cap background ≤10% + EcoQoS; Farm = cap background 5% + EcoQoS + prioritas rendah;
/// Custom = cap & affinity akun selalu berlaku (juga saat di depan).
pub fn desired(s: &GovernorSettings, inputs: &[Input], cores: u32) -> Vec<Policy> {
    let n = inputs.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&i| inputs[i].started_at);
    let mut rank = vec![0usize; n];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }

    inputs
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let on = s.enabled;
            let exempt = is_exempt(s, x.profile, x.is_main);
            let bg = on && !x.foreground && !exempt;

            let mut caps: Vec<u8> = Vec::new();
            if bg {
                let c = bg_cap_for(s, x.profile);
                if c > 0 {
                    caps.push(c);
                }
            }
            if on && s.fair_cap && !exempt && n > 1 {
                caps.push(fair_cap(n));
            }
            if on && x.mem_throttled {
                caps.push(s.throttle_cap);
            }
            if x.profile == CpuProfile::Custom {
                if let Some(c) = x.custom_cap {
                    caps.push(c);
                }
            }
            let cap = caps.into_iter().min().filter(|c| *c < 100);

            let eco = bg && (s.eco_qos || matches!(x.profile, CpuProfile::Eco | CpuProfile::Farm));
            let low =
                (s.low_priority && n as u32 >= s.low_priority_min) || x.profile == CpuProfile::Farm;
            let priority = if bg && low {
                Priority::BelowNormal
            } else {
                Priority::Normal
            };

            let custom_aff = (x.profile == CpuProfile::Custom)
                .then_some(x.custom_affinity)
                .flatten();
            let affinity = x.manual_affinity.or(custom_aff).or_else(|| {
                (on && s.spread_cores)
                    .then(|| spread_mask(rank[i], n, cores))
                    .flatten()
            });

            let ram_limit_mb = (x.uptime_sec >= RAM_LIMIT_DELAY_SEC)
                .then(|| {
                    x.account_ram_limit
                        .or(on.then_some(s.ram_limit_mb).flatten())
                })
                .flatten();

            Policy {
                cap,
                eco,
                priority,
                affinity,
                ram_limit_mb,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(fg: bool) -> Input {
        Input {
            foreground: fg,
            uptime_sec: 100,
            ..Default::default()
        }
    }

    #[test]
    fn fair_cap_math() {
        assert_eq!(fair_cap(1), 100);
        assert_eq!(fair_cap(4), 25);
        assert_eq!(fair_cap(30), 5);
    }

    #[test]
    fn spread_blocks_round_robin() {
        assert_eq!(spread_mask(0, 2, 8), Some(0b0000_1111));
        assert_eq!(spread_mask(1, 2, 8), Some(0b1111_0000));
        // 3 client di 2 core → satu core masing-masing, berputar.
        assert_eq!(spread_mask(2, 3, 2), Some(0b01));
        assert_eq!(spread_mask(0, 1, 8), None);
    }

    #[test]
    fn hysteresis_throttle() {
        let t = Some(1000);
        assert!(!throttle_next(false, 950.0, t));
        assert!(throttle_next(false, 1001.0, t));
        assert!(throttle_next(true, 950.0, t)); // masih di atas 90%
        assert!(!throttle_next(true, 899.0, t));
        assert!(!throttle_next(true, 5000.0, None));
    }

    #[test]
    fn restart_needs_three_ticks_and_cooldown() {
        let mut r = RestartState::default();
        let t0 = Instant::now();
        let thr = Some(1000);
        assert!(!r.tick(2000.0, thr, t0));
        assert!(!r.tick(2000.0, thr, t0));
        assert!(r.tick(2000.0, thr, t0));
        // Masih cooldown: tidak restart lagi walau 3 tick di atas ambang.
        for _ in 0..3 {
            assert!(!r.tick(2000.0, thr, t0 + Duration::from_secs(60)));
        }
        let later = t0 + RESTART_COOLDOWN + Duration::from_secs(1);
        assert!(r.tick(2000.0, thr, later));
        // Turun di bawah ambang → hitungan direset.
        r.over_ticks = 2;
        assert!(!r.tick(10.0, thr, later));
        assert_eq!(r.over_ticks, 0);
    }

    #[test]
    fn background_capped_foreground_free() {
        let s = GovernorSettings::default();
        let p = desired(&s, &[input(true), input(false)], 8);
        assert_eq!(p[0], Policy::default());
        assert_eq!(p[1].cap, Some(25));
        assert!(p[1].eco);
    }

    #[test]
    fn main_and_performance_exempt() {
        let s = GovernorSettings::default();
        let main = Input {
            is_main: true,
            ..input(false)
        };
        let perf = Input {
            profile: CpuProfile::Performance,
            ..input(false)
        };
        // MAIN dengan profil Farm: Farm tetap berlaku.
        let main_farm = Input {
            is_main: true,
            profile: CpuProfile::Farm,
            ..input(false)
        };
        let p = desired(&s, &[main, perf, main_farm], 8);
        assert_eq!(p[0].cap, None);
        assert_eq!(p[1].cap, None);
        assert_eq!(p[2].cap, Some(5));
        assert_eq!(p[2].priority, Priority::BelowNormal);
    }

    #[test]
    fn disabled_restores_but_keeps_account_settings() {
        let s = GovernorSettings {
            enabled: false,
            ram_limit_mb: Some(4000),
            ..Default::default()
        };
        let custom = Input {
            profile: CpuProfile::Custom,
            custom_cap: Some(40),
            custom_affinity: Some(0b11),
            account_ram_limit: Some(1500),
            ..input(true)
        };
        let p = desired(&s, &[input(false), custom], 8);
        assert_eq!(p[0], Policy::default());
        assert_eq!(p[1].cap, Some(40));
        assert_eq!(p[1].affinity, Some(0b11));
        assert_eq!(p[1].ram_limit_mb, Some(1500));
    }

    #[test]
    fn profiles_and_priority() {
        let s = GovernorSettings {
            bg_cap: 0,
            low_priority_min: 3,
            ..Default::default()
        };
        let eco = Input {
            profile: CpuProfile::Eco,
            ..input(false)
        };
        let farm = Input {
            profile: CpuProfile::Farm,
            ..input(false)
        };
        let p = desired(&s, &[eco, farm], 8);
        assert_eq!(p[0].cap, Some(10));
        assert_eq!(p[0].priority, Priority::Normal); // baru 2 client < 3
        assert_eq!(p[1].cap, Some(5));
        assert_eq!(p[1].priority, Priority::BelowNormal);
    }

    #[test]
    fn ram_limit_waits_for_loading() {
        let s = GovernorSettings {
            ram_limit_mb: Some(2000),
            ..Default::default()
        };
        let young = Input {
            uptime_sec: 10,
            ..input(true)
        };
        let p = desired(&s, &[young, input(true)], 8);
        assert_eq!(p[0].ram_limit_mb, None);
        assert_eq!(p[1].ram_limit_mb, Some(2000));
    }

    #[test]
    fn fair_and_throttle_take_minimum() {
        let s = GovernorSettings {
            fair_cap: true,
            throttle_cap: 2,
            ..Default::default()
        };
        let hot = Input {
            mem_throttled: true,
            ..input(true)
        };
        let p = desired(&s, &[input(true), hot, input(true), input(true)], 8);
        assert_eq!(p[0].cap, Some(25));
        assert_eq!(p[1].cap, Some(2));
    }
}
