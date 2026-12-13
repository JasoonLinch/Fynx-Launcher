//! Rate limit auto-relaunch (spec §7.8): maks 3 relaunch per 10 menit per akun.

use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MAX_RELAUNCH: usize = 3;
pub const WINDOW: Duration = Duration::from_secs(10 * 60);

#[derive(Default)]
pub struct RelaunchLimiter {
    history: HashMap<String, Vec<Instant>>,
}

impl RelaunchLimiter {
    /// Catat percobaan relaunch bila masih di bawah batas. `false` = batas tercapai.
    pub fn try_acquire(&mut self, account: &str, now: Instant) -> bool {
        let list = self.history.entry(account.to_string()).or_default();
        list.retain(|t| now.saturating_duration_since(*t) < WINDOW);
        if list.len() >= MAX_RELAUNCH {
            return false;
        }
        list.push(now);
        true
    }

    /// Reset (mis. user menjalankan akun secara manual).
    pub fn reset(&mut self, account: &str) {
        self.history.remove(account);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_three_per_window_then_blocks() {
        let mut l = RelaunchLimiter::default();
        let t0 = Instant::now();
        assert!(l.try_acquire("a", t0));
        assert!(l.try_acquire("a", t0 + Duration::from_secs(60)));
        assert!(l.try_acquire("a", t0 + Duration::from_secs(120)));
        assert!(!l.try_acquire("a", t0 + Duration::from_secs(180)));
        // Akun lain tidak terpengaruh.
        assert!(l.try_acquire("b", t0 + Duration::from_secs(180)));
    }

    #[test]
    fn window_slides() {
        let mut l = RelaunchLimiter::default();
        let t0 = Instant::now();
        for i in 0..3 {
            assert!(l.try_acquire("a", t0 + Duration::from_secs(i)));
        }
        assert!(!l.try_acquire("a", t0 + Duration::from_secs(599)));
        // Percobaan pertama keluar dari jendela 10 menit.
        assert!(l.try_acquire("a", t0 + WINDOW + Duration::from_secs(1)));
    }

    #[test]
    fn reset_clears_history() {
        let mut l = RelaunchLimiter::default();
        let t0 = Instant::now();
        for _ in 0..3 {
            l.try_acquire("a", t0);
        }
        l.reset("a");
        assert!(l.try_acquire("a", t0));
    }
}
