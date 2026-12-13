//! Daftar instance berjalan & launch yang sedang antre (cancel token per launch, spec §7.6).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;

use crate::models::instance::RunningInstance;
use crate::roblox::uri::JoinRequest;
use crate::win::process::Process;

/// Token pembatalan satu launch.
#[derive(Clone, Debug)]
pub struct CancelToken {
    pub id: u64,
    flag: Arc<AtomicBool>,
}

impl CancelToken {
    /// Token mandiri (di luar registry), mis. untuk orkestrasi group launch.
    pub fn standalone() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1 << 62);
        Self {
            id: NEXT.fetch_add(1, Ordering::SeqCst),
            flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }
}

pub struct Instance {
    pub process: Arc<Process>,
    pub started_at: u64,
    pub headless: bool,
    pub session_id: String,
    /// Target yang dipakai (untuk auto-relaunch ke game yang sama).
    pub join: JoinRequest,
    /// Diset sebelum TerminateProcess agar ExitWatcher tahu ini Stop dari user.
    pub user_stop: Arc<AtomicBool>,
    /// HWND jendela utama (0 = belum terlihat).
    pub hwnd: Arc<AtomicIsize>,
}

/// Instance yang status headless-nya baru diubah.
pub struct HeadlessTarget {
    pub pid: u32,
    pub hwnd: Arc<AtomicIsize>,
}

#[derive(Default)]
pub struct Registry {
    instances: HashMap<String, Instance>,
    pending: HashMap<String, CancelToken>,
    next_token: u64,
}

impl Registry {
    pub fn is_running(&self, id: &str) -> bool {
        self.instances.contains_key(id)
    }

    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.get(id)
    }

    pub fn instances(&self) -> impl Iterator<Item = (&String, &Instance)> {
        self.instances.iter()
    }

    /// PID yang sudah dimiliki Fynx (agar launch lain tidak "mengklaim" PID yang sama).
    pub fn claimed_pids(&self) -> Vec<u32> {
        self.instances.values().map(|i| i.process.pid).collect()
    }

    /// Mulai launch baru. `None` bila akun sudah berjalan atau sedang diluncurkan
    /// (double-click tidak menimpa token launch sebelumnya).
    pub fn begin(&mut self, id: &str) -> Option<CancelToken> {
        if self.is_running(id) || self.pending.contains_key(id) {
            return None;
        }
        self.next_token += 1;
        let t = CancelToken {
            id: self.next_token,
            flag: Arc::new(AtomicBool::new(false)),
        };
        self.pending.insert(id.to_string(), t.clone());
        Some(t)
    }

    /// Selesaikan launch: hanya bila token masih aktif (belum dibatalkan / diganti).
    pub fn finish(
        &mut self,
        id: &str,
        token: &CancelToken,
        inst: Instance,
    ) -> Result<(), Instance> {
        let valid = self.pending.get(id).is_some_and(|t| t.id == token.id) && !token.is_cancelled();
        if !valid {
            return Err(inst);
        }
        self.pending.remove(id);
        self.instances.insert(id.to_string(), inst);
        Ok(())
    }

    /// Hapus launch yang gagal (bila token masih miliknya).
    pub fn abandon(&mut self, id: &str, token: &CancelToken) {
        if self.pending.get(id).is_some_and(|t| t.id == token.id) {
            self.pending.remove(id);
        }
    }

    /// Batalkan launch akun ini. `true` bila ada yang dibatalkan.
    pub fn cancel(&mut self, id: &str) -> bool {
        self.pending.remove(id).map(|t| t.cancel()).is_some()
    }

    /// Lepas instance yang sudah keluar — hanya bila PID-nya masih sama (bukan instance baru).
    pub fn remove_exited(&mut self, id: &str, pid: u32) -> Option<Instance> {
        if self.instances.get(id).is_some_and(|i| i.process.pid == pid) {
            self.instances.remove(id)
        } else {
            None
        }
    }

    pub fn pending_ids(&self) -> Vec<String> {
        let mut v: Vec<String> = self.pending.keys().cloned().collect();
        v.sort();
        v
    }

    pub fn running_ids(&self) -> Vec<String> {
        self.instances.keys().cloned().collect()
    }

    /// Ubah flag headless; mengembalikan instance yang berubah (untuk disembunyikan/dimunculkan).
    pub fn set_headless(&mut self, target: Option<&str>, on: bool) -> Vec<HeadlessTarget> {
        self.instances
            .iter_mut()
            .filter(|(id, i)| target.is_none_or(|t| t == id.as_str()) && i.headless != on)
            .map(|(_, i)| {
                i.headless = on;
                HeadlessTarget {
                    pid: i.process.pid,
                    hwnd: i.hwnd.clone(),
                }
            })
            .collect()
    }

    /// (pid, hwnd) semua jendela yang sedang headless (untuk dipulihkan saat app ditutup/crash).
    pub fn headless_windows(&self) -> Vec<(u32, isize)> {
        self.instances
            .values()
            .filter(|i| i.headless)
            .map(|i| (i.process.pid, i.hwnd.load(Ordering::SeqCst)))
            .filter(|(_, h)| *h != 0)
            .collect()
    }

    pub fn list(&self) -> Vec<RunningInstance> {
        let mut out: Vec<RunningInstance> = self
            .instances
            .iter()
            .map(|(id, i)| RunningInstance {
                account_id: id.clone(),
                pid: i.process.pid,
                started_at: i.started_at,
                headless: i.headless,
            })
            .collect();
        out.sort_by_key(|r| r.started_at);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst() -> Option<Instance> {
        let p = Process::open(std::process::id()).ok()?;
        Some(Instance {
            process: Arc::new(p),
            started_at: 1,
            headless: false,
            session_id: "s".into(),
            join: JoinRequest::Game { place_id: 1 },
            user_stop: Arc::new(AtomicBool::new(false)),
            hwnd: Arc::new(AtomicIsize::new(0)),
        })
    }

    #[test]
    fn headless_toggle_reports_changes() {
        let mut r = Registry::default();
        let Some(t) = r.begin("a") else {
            panic!("begin")
        };
        let Some(i) = inst() else { panic!("inst") };
        i.hwnd.store(42, Ordering::SeqCst);
        assert!(r.finish("a", &t, i).is_ok());
        assert_eq!(r.set_headless(None, true).len(), 1);
        assert!(r.set_headless(Some("a"), true).is_empty(), "sudah headless");
        assert_eq!(r.headless_windows().first().map(|w| w.1), Some(42));
        assert_eq!(r.set_headless(Some("a"), false).len(), 1);
        assert!(r.headless_windows().is_empty());
    }

    #[test]
    fn double_begin_is_ignored() {
        let mut r = Registry::default();
        let t = r.begin("a");
        assert!(t.is_some());
        assert!(r.begin("a").is_none());
        assert_eq!(r.pending_ids(), ["a"]);
    }

    #[test]
    fn cancelled_token_cannot_finish() {
        let mut r = Registry::default();
        let Some(t) = r.begin("a") else {
            panic!("begin")
        };
        assert!(r.cancel("a"));
        assert!(t.is_cancelled());
        let Some(i) = inst() else { panic!("inst") };
        assert!(r.finish("a", &t, i).is_err());
        assert!(!r.is_running("a"));
        // Setelah dibatalkan, launch baru mendapat token baru yang berbeda.
        let Some(t2) = r.begin("a") else {
            panic!("begin2")
        };
        assert_ne!(t.id, t2.id);
        assert!(r
            .finish("a", &t, inst().unwrap_or_else(|| panic!("inst")))
            .is_err());
        assert!(r
            .finish("a", &t2, inst().unwrap_or_else(|| panic!("inst")))
            .is_ok());
        assert!(r.is_running("a"));
        assert!(r.begin("a").is_none(), "sudah berjalan");
    }

    #[test]
    fn remove_exited_checks_pid() {
        let mut r = Registry::default();
        let Some(t) = r.begin("a") else {
            panic!("begin")
        };
        let Some(i) = inst() else { panic!("inst") };
        let pid = i.process.pid;
        assert!(r.finish("a", &t, i).is_ok());
        assert!(
            r.remove_exited("a", pid + 1).is_none(),
            "PID lain tidak menghapus"
        );
        assert!(r.remove_exited("a", pid).is_some());
        assert!(r.list().is_empty());
    }
}
