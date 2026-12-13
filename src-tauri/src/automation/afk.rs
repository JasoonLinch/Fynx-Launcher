//! Anti-AFK (spec §11): tiap interval, fokus singkat ke tiap jendela client → tekan tombol
//! ringan → kembalikan fokus. Dilewati bila user aktif dalam 3 dtk terakhir.

use std::time::Duration;

use tauri::AppHandle;

use super::settings::AutomationSettings;
use super::{clients, TempVisible};
use crate::launch::pipeline::rand_u64;
use crate::win::input;

/// User dianggap aktif bila ada input dalam 3 dtk terakhir.
const USER_ACTIVE_MS: u32 = 3_000;
/// Jitter acak ±30 dtk.
const JITTER_SECS: u64 = 30;

pub enum Round {
    /// User sedang aktif → coba lagi sebentar lagi.
    UserActive,
    Done,
}

/// Interval berikutnya: menit setting ± 30 dtk acak.
pub fn interval(s: &AutomationSettings) -> Duration {
    let base = u64::from(s.afk_interval_min) * 60;
    let jitter = rand_u64() % (JITTER_SECS * 2 + 1);
    Duration::from_secs(base + jitter - JITTER_SECS)
}

pub fn round(app: &AppHandle, s: &AutomationSettings) -> Round {
    // Input sintetis kami sendiri ikut memperbarui GetLastInputInfo, jadi cek sekali di awal.
    if input::idle_ms() < USER_ACTIVE_MS {
        return Round::UserActive;
    }
    let list = clients(app);
    if list.is_empty() {
        return Round::Done;
    }
    let previous = input::foreground_raw();
    let mut ok = 0usize;
    for c in &list {
        let shown = TempVisible::new(c);
        if shown.changed() {
            std::thread::sleep(Duration::from_millis(150));
        }
        if input::bring_to_front(c.hwnd) {
            std::thread::sleep(Duration::from_millis(120));
            if input::tap_on(c.hwnd, s.afk_key) {
                ok += 1;
            }
        }
        drop(shown);
    }
    if previous != 0 {
        let _ = input::bring_to_front(previous);
    }
    if ok < list.len() {
        tracing::warn!(
            ok,
            total = list.len(),
            "Anti-AFK: sebagian jendela tidak bisa difokuskan"
        );
    } else {
        tracing::info!(n = ok, "Anti-AFK dijalankan");
    }
    Round::Done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_within_jitter() {
        let s = AutomationSettings {
            afk_interval_min: 5,
            ..Default::default()
        };
        for _ in 0..50 {
            let d = interval(&s).as_secs();
            assert!((270..=330).contains(&d), "{d}");
        }
    }
}
