//! Proses: snapshot daftar proses, buka handle, terminate, tunggu keluar, waktu CPU, RAM.

use std::path::PathBuf;

use windows::core::PWSTR;
use windows::Win32::Foundation::{FILETIME, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, SetPriorityClass,
    TerminateProcess, WaitForSingleObject, ABOVE_NORMAL_PRIORITY_CLASS,
    BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, INFINITE,
    NORMAL_PRIORITY_CLASS, PROCESS_ACCESS_RIGHTS, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, PROCESS_VM_READ,
};

use super::handle::OwnedHandle;
use crate::error::{AppError, AppResult};

pub const ROBLOX_EXE: &str = "RobloxPlayerBeta.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcInfo {
    pub pid: u32,
    pub exe: String,
}

fn win_err(what: &str, e: windows::core::Error) -> AppError {
    AppError::invalid(format!("{what}: {}", e.message()))
}

/// Daftar semua proses (pid + nama exe). Dipakai hanya saat menunggu PID launch.
pub fn snapshot() -> AppResult<Vec<ProcInfo>> {
    // SAFETY: flag snapshot proses standar; handle langsung dibungkus OwnedHandle.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
        .map_err(|e| win_err("Gagal membaca daftar proses", e))?;
    let snap =
        OwnedHandle::new(raw).ok_or_else(|| AppError::invalid("Snapshot proses tidak valid"))?;
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut out = Vec::new();
    // SAFETY: `entry.dwSize` sudah diisi sesuai kontrak Process32*W; buffer milik stack ini.
    let mut ok = unsafe { Process32FirstW(snap.raw(), &mut entry) }.is_ok();
    while ok {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        out.push(ProcInfo {
            pid: entry.th32ProcessID,
            exe: String::from_utf16_lossy(&entry.szExeFile[..len]),
        });
        // SAFETY: sama seperti di atas.
        ok = unsafe { Process32NextW(snap.raw(), &mut entry) }.is_ok();
    }
    Ok(out)
}

/// PID semua proses dengan nama exe tertentu (tidak peka huruf besar/kecil).
pub fn pids_named(exe: &str) -> AppResult<Vec<u32>> {
    Ok(snapshot()?
        .into_iter()
        .filter(|p| p.exe.eq_ignore_ascii_case(exe))
        .map(|p| p.pid)
        .collect())
}

/// Handle proses milik Fynx untuk satu instance.
#[derive(Debug)]
pub struct Process {
    pub pid: u32,
    handle: OwnedHandle,
}

const ACCESS: PROCESS_ACCESS_RIGHTS = PROCESS_ACCESS_RIGHTS(
    PROCESS_SYNCHRONIZE.0
        | PROCESS_TERMINATE.0
        | PROCESS_QUERY_LIMITED_INFORMATION.0
        | PROCESS_SET_INFORMATION.0
        | PROCESS_SET_QUOTA.0
        | PROCESS_VM_READ.0,
);

impl Process {
    pub fn open(pid: u32) -> AppResult<Self> {
        // SAFETY: OpenProcess tidak menyentuh memori kita; handle hasilnya langsung dimiliki.
        let raw = unsafe { OpenProcess(ACCESS, false, pid) }
            .map_err(|e| win_err("Gagal membuka proses Roblox", e))?;
        let handle =
            OwnedHandle::new(raw).ok_or_else(|| AppError::invalid("Handle proses tidak valid"))?;
        Ok(Self { pid, handle })
    }

    /// HANDLE mentah (dipinjam; tetap dimiliki `Process`) untuk pembungkus Win32 lain.
    pub(crate) fn raw_handle(&self) -> windows::Win32::Foundation::HANDLE {
        self.handle.raw()
    }

    /// Path lengkap exe proses ini.
    pub fn image_path(&self) -> Option<PathBuf> {
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: buffer & panjangnya valid; API menulis maks `len` karakter.
        unsafe {
            QueryFullProcessImageNameW(
                self.handle.raw(),
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
        }
        .ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(
            buf.get(..len as usize)?,
        )))
    }

    pub fn terminate(&self) -> AppResult<()> {
        // SAFETY: handle punya hak PROCESS_TERMINATE.
        unsafe { TerminateProcess(self.handle.raw(), 1) }
            .map_err(|e| win_err("Gagal menghentikan Roblox", e))
    }

    /// Blok thread pemanggil sampai proses keluar; kembalikan exit code.
    /// Dipanggil dari thread khusus (ExitWatcher), bukan dari runtime async.
    pub fn wait_exit(&self) -> Option<u32> {
        // SAFETY: handle punya hak SYNCHRONIZE dan tetap hidup selama `self` dipinjam.
        let r = unsafe { WaitForSingleObject(self.handle.raw(), INFINITE) };
        (r == WAIT_OBJECT_0).then(|| self.exit_code()).flatten()
    }

    pub fn exit_code(&self) -> Option<u32> {
        let mut code = 0u32;
        // SAFETY: pointer ke variabel lokal yang valid.
        unsafe { GetExitCodeProcess(self.handle.raw(), &mut code) }.ok()?;
        Some(code)
    }

    /// Total waktu CPU (kernel + user) dalam satuan 100 ns.
    pub fn cpu_time(&self) -> Option<u64> {
        let (mut c, mut e, mut k, mut u) = (
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
            FILETIME::default(),
        );
        // SAFETY: empat pointer ke FILETIME lokal yang valid.
        unsafe { GetProcessTimes(self.handle.raw(), &mut c, &mut e, &mut k, &mut u) }.ok()?;
        Some(ft(k) + ft(u))
    }

    /// Working set (RAM fisik) dalam byte.
    pub fn working_set(&self) -> Option<u64> {
        let mut pmc = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..Default::default()
        };
        // SAFETY: struct & ukurannya cocok; handle punya hak QUERY + VM_READ.
        unsafe { K32GetProcessMemoryInfo(self.handle.raw(), &mut pmc, pmc.cb) }
            .as_bool()
            .then_some(pmc.WorkingSetSize as u64)
    }

    /// Kosongkan working set (halaman dipindah ke standby/pagefile).
    pub fn trim_working_set(&self) -> AppResult<()> {
        // SAFETY: handle punya hak SET_QUOTA + QUERY.
        if unsafe { K32EmptyWorkingSet(self.handle.raw()) }.as_bool() {
            Ok(())
        } else {
            Err(AppError::invalid("Gagal trim memori"))
        }
    }

    pub fn set_priority(&self, level: &str) -> AppResult<()> {
        let class = match level {
            "idle" => IDLE_PRIORITY_CLASS,
            "below_normal" => BELOW_NORMAL_PRIORITY_CLASS,
            "normal" => NORMAL_PRIORITY_CLASS,
            "above_normal" => ABOVE_NORMAL_PRIORITY_CLASS,
            "high" => HIGH_PRIORITY_CLASS,
            _ => return Err(AppError::invalid("Level prioritas tidak dikenal")),
        };
        // SAFETY: handle punya hak PROCESS_SET_INFORMATION.
        unsafe { SetPriorityClass(self.handle.raw(), class) }
            .map_err(|e| win_err("Gagal mengubah prioritas", e))
    }
}

pub fn ft(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_contains_self() {
        let me = std::process::id();
        let procs = snapshot().unwrap_or_default();
        assert!(procs.iter().any(|p| p.pid == me));
    }

    #[test]
    fn open_self_reads_info() {
        let Ok(p) = Process::open(std::process::id()) else {
            panic!("open self")
        };
        assert!(p.image_path().is_some_and(|x| x.exists()));
        assert!(p.cpu_time().is_some());
        assert!(p.working_set().is_some_and(|w| w > 0));
        assert_eq!(p.exit_code(), Some(259)); // STILL_ACTIVE
    }

    #[test]
    fn wait_and_terminate_child() {
        let Ok(mut child) = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
        else {
            panic!("spawn")
        };
        let Ok(p) = Process::open(child.id()) else {
            panic!("open child")
        };
        assert!(p.terminate().is_ok());
        assert_eq!(p.wait_exit(), Some(1));
        let _ = child.wait();
    }
}
