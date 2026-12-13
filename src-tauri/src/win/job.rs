//! Job Object per client (spec §8): CPU hard cap lewat `JOBOBJECT_CPU_RATE_CONTROL_INFORMATION`.
//! Job diberi nama berdasarkan PID, sehingga Fynx yang dibuka ulang (mis. setelah crash)
//! bisa membuka job yang sama dan melepas cap pada client yang masih berjalan.

use windows::core::{BOOL, HSTRING};
use windows::Win32::Foundation::{
    DuplicateHandle, GetLastError, DUPLICATE_SAME_ACCESS, ERROR_ALREADY_EXISTS, HANDLE,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JobObjectCpuRateControlInformation,
    OpenJobObjectW, SetInformationJobObject, JOBOBJECT_CPU_RATE_CONTROL_INFORMATION,
    JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0, JOB_OBJECT_CPU_RATE_CONTROL,
    JOB_OBJECT_CPU_RATE_CONTROL_ENABLE, JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use super::handle::OwnedHandle;
use super::process::Process;
use crate::error::{AppError, AppResult};

/// `CREATE_BREAKAWAY_FROM_JOB`: proses anak tidak mewarisi job induk Fynx.
pub const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

/// Apakah proses ini berada di dalam job mana pun?
pub fn in_any_job(p: &Process) -> bool {
    let mut inside = BOOL(0);
    // SAFETY: handle proses valid; job None = job apa pun; `inside` BOOL lokal.
    let _ = unsafe { IsProcessInJob(p.raw_handle(), None, &mut inside) };
    inside.as_bool()
}

/// Hak akses job untuk pemulihan: JOB_OBJECT_SET_ATTRIBUTES (0x2) | JOB_OBJECT_QUERY (0x4).
const RECOVER_ACCESS: u32 = 0x2 | 0x4;

fn job_name(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\FynxLauncher.Job.{pid}"))
}

pub struct Job {
    handle: OwnedHandle,
}

impl Job {
    /// Buat (atau buka) job milik client ini lalu masukkan prosesnya.
    /// Job tidak memakai KILL_ON_JOB_CLOSE: menutup Fynx tidak mematikan Roblox.
    pub fn for_process(p: &Process) -> AppResult<Self> {
        // SAFETY: nama berupa HSTRING valid; GetLastError dibaca segera sesudahnya di thread
        // yang sama; handle hasilnya langsung dimiliki OwnedHandle.
        let (res, existed) = unsafe {
            let r = CreateJobObjectW(None, &job_name(p.pid));
            (r, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        let raw = res.map_err(|e| AppError::invalid(format!("Gagal membuat Job Object: {e}")))?;
        let handle =
            OwnedHandle::new(raw).ok_or_else(|| AppError::invalid("Job Object tidak valid"))?;
        let mut inside = BOOL(0);
        // SAFETY: kedua handle valid; `inside` adalah BOOL lokal.
        let _ = unsafe { IsProcessInJob(p.raw_handle(), Some(handle.raw()), &mut inside) };
        if !inside.as_bool() {
            // SAFETY: handle proses punya PROCESS_SET_QUOTA | PROCESS_TERMINATE (lihat Process::open).
            unsafe { AssignProcessToJobObject(handle.raw(), p.raw_handle()) }
                .map_err(|e| AppError::invalid(format!("Gagal memasukkan client ke Job: {e}")))?;
        }
        if !existed {
            keep_name_alive(p.pid, handle.raw());
        }
        Ok(Self { handle })
    }

    /// Buka job yang sudah ada (pemulihan setelah Fynx crash). `None` bila tidak ada.
    pub fn open_existing(pid: u32) -> Option<Self> {
        // SAFETY: nama valid; handle hasilnya langsung dimiliki.
        let raw = unsafe { OpenJobObjectW(RECOVER_ACCESS, false, &job_name(pid)) }.ok()?;
        OwnedHandle::new(raw).map(|handle| Self { handle })
    }

    /// CPU hard cap dalam persen seluruh CPU (1..=99). `None` = lepas cap.
    pub fn set_cpu_cap(&self, pct: Option<u8>) -> AppResult<()> {
        let info = match pct {
            Some(p) => JOBOBJECT_CPU_RATE_CONTROL_INFORMATION {
                ControlFlags: JOB_OBJECT_CPU_RATE_CONTROL(
                    JOB_OBJECT_CPU_RATE_CONTROL_ENABLE.0 | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP.0,
                ),
                // CpuRate = persen × 100 (0 tidak valid).
                Anonymous: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION_0 {
                    CpuRate: u32::from(p.clamp(1, 99)) * 100,
                },
            },
            None => JOBOBJECT_CPU_RATE_CONTROL_INFORMATION::default(),
        };
        // SAFETY: struct lokal dengan ukuran yang tepat; handle punya hak SET_ATTRIBUTES.
        unsafe {
            SetInformationJobObject(
                self.handle.raw(),
                JobObjectCpuRateControlInformation,
                &info as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_CPU_RATE_CONTROL_INFORMATION>() as u32,
            )
        }
        .map_err(|e| AppError::invalid(format!("Gagal mengatur CPU cap: {e}")))
    }
}

/// Nama objek kernel hilang saat handle terakhir ditutup, walaupun job tetap hidup karena
/// client masih di dalamnya. Agar Fynx berikutnya (mis. setelah crash) bisa membuka job ini
/// lewat nama dan melepas cap, satu handle job dititipkan ke proses client itu sendiri;
/// handle itu ikut tertutup saat client keluar.
fn keep_name_alive(pid: u32, job: HANDLE) {
    // SAFETY: hanya membuka handle; langsung dimiliki OwnedHandle.
    let Some(target) = unsafe { OpenProcess(PROCESS_DUP_HANDLE, false, pid) }
        .ok()
        .and_then(OwnedHandle::new)
    else {
        return;
    };
    let mut out = HANDLE::default();
    // SAFETY: handle sumber (job) & proses tujuan valid; handle hasil tinggal di proses client
    // (sengaja tidak ditutup di sini).
    let res = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            job,
            target.raw(),
            &mut out,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )
    };
    if let Err(err) = res {
        tracing::debug!(%err, pid, "handle job tidak bisa dititipkan ke client");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakaway_child_is_outside_parent_job() {
        use std::os::windows::process::CommandExt;
        let Ok(me) = Process::open(std::process::id()) else {
            panic!("open self")
        };
        let spawned = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
            .spawn();
        eprintln!(
            "self in job: {}, breakaway spawn ok: {}",
            in_any_job(&me),
            spawned.is_ok()
        );
        let Ok(mut child) = spawned else { return };
        let Ok(p) = Process::open(child.id()) else {
            panic!("open child")
        };
        eprintln!("child in job: {}", in_any_job(&p));
        assert!(!in_any_job(&p));
        let _ = p.terminate();
        let _ = child.wait();
    }

    /// Fynx mati (semua handle job tertutup) → job tetap hidup selama client di dalamnya,
    /// sehingga Fynx berikutnya bisa membukanya dan melepas cap.
    #[test]
    fn job_survives_fynx_handles_for_recovery() {
        let Ok(mut child) = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
        else {
            panic!("spawn")
        };
        let Ok(p) = Process::open(child.id()) else {
            panic!("open child")
        };
        {
            let Ok(job) = Job::for_process(&p) else {
                panic!("job")
            };
            assert!(job.set_cpu_cap(Some(5)).is_ok());
        } // handle job ditutup
        let reopened = Job::open_existing(p.pid);
        eprintln!("reopened after drop: {}", reopened.is_some());
        assert!(reopened.is_some_and(|j| j.set_cpu_cap(None).is_ok()));
        let _ = p.terminate();
        let _ = child.wait();
    }

    #[test]
    fn cap_child_and_release() {
        let Ok(mut child) = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
        else {
            panic!("spawn")
        };
        let Ok(p) = Process::open(child.id()) else {
            panic!("open child")
        };
        let Ok(job) = Job::for_process(&p) else {
            panic!("job")
        };
        assert!(job.set_cpu_cap(Some(10)).is_ok());
        // Membuat ulang dengan nama sama tidak gagal (proses sudah di job ini).
        assert!(Job::for_process(&p).is_ok());
        assert!(Job::open_existing(p.pid).is_some());
        assert!(job.set_cpu_cap(None).is_ok());
        let _ = p.terminate();
        let _ = child.wait();
    }
}
