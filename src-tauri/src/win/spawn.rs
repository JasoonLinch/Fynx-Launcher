//! Menjalankan client Roblox "terlepas" dari Fynx: proses dibuat dengan explorer.exe sebagai
//! induk (PROC_THREAD_ATTRIBUTE_PARENT_PROCESS), sehingga tidak mewarisi Job Object yang
//! mungkin membungkus Fynx (mis. `cargo run` memakai job kill-on-close). Menutup atau
//! me-restart Fynx tidak boleh ikut mematikan Roblox.

use std::path::Path;

use windows::core::{HSTRING, PWSTR};
use windows::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList, OpenProcess,
    UpdateProcThreadAttribute, EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROCESS_CREATE_PROCESS, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION,
    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, STARTUPINFOEXW, STARTUPINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId};

use super::handle::OwnedHandle;
use super::job::CREATE_BREAKAWAY_FROM_JOB;
use super::process::Process;
use crate::error::{AppError, AppResult};

/// Cara proses dibuat (untuk log).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detach {
    /// Induk = explorer.exe (tanpa job Fynx).
    ShellParent,
    /// Keluar dari job lewat CREATE_BREAKAWAY_FROM_JOB.
    Breakaway,
    /// Cara biasa (bisa mewarisi job Fynx).
    Plain,
}

/// PID proses shell (explorer.exe) dari jendela desktop.
fn shell_pid() -> Option<u32> {
    // SAFETY: tanpa argumen.
    let hwnd = unsafe { GetShellWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: hwnd valid dari GetShellWindow; pointer pid lokal.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// Satu argumen command line Windows. Argumen berisi tanda kutip ditolak (URI/path tidak memuatnya).
fn quote(arg: &str) -> AppResult<String> {
    if arg.contains('"') {
        return Err(AppError::invalid("Argumen launch tidak valid"));
    }
    // Backslash di akhir harus digandakan agar tidak meng-escape kutip penutup.
    let trailing = arg.chars().rev().take_while(|c| *c == '\\').count();
    Ok(format!("\"{arg}{}\"", "\\".repeat(trailing)))
}

fn command_line(exe: &Path, args: &[&str]) -> AppResult<Vec<u16>> {
    let mut parts = vec![quote(&exe.to_string_lossy())?];
    for a in args {
        parts.push(quote(a)?);
    }
    Ok(parts
        .join(" ")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect())
}

/// Daftar atribut proses (RAII: dihapus saat drop).
struct AttrList {
    buf: Vec<u8>,
}

impl AttrList {
    fn with_parent(
        parent: &OwnedHandle,
    ) -> Option<(Self, Box<windows::Win32::Foundation::HANDLE>)> {
        let mut size = 0usize;
        // SAFETY: panggilan ukuran; list None. Gagal dengan INSUFFICIENT_BUFFER tapi mengisi size.
        let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &mut size) };
        if size == 0 {
            return None;
        }
        let mut list = Self {
            buf: vec![0u8; size],
        };
        // SAFETY: buffer berukuran `size` hasil panggilan di atas.
        unsafe { InitializeProcThreadAttributeList(Some(list.ptr()), 1, None, &mut size) }.ok()?;
        // Nilai atribut harus tetap hidup sampai CreateProcess → disimpan di Box.
        let value = Box::new(parent.raw());
        // SAFETY: list terinisialisasi; nilai menunjuk HANDLE di heap yang hidup selama list.
        unsafe {
            UpdateProcThreadAttribute(
                list.ptr(),
                0,
                PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                Some(&*value as *const _ as *const core::ffi::c_void),
                std::mem::size_of::<windows::Win32::Foundation::HANDLE>(),
                None,
                None,
            )
        }
        .ok()?;
        Some((list, value))
    }

    fn ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.buf.as_mut_ptr().cast())
    }
}

impl Drop for AttrList {
    fn drop(&mut self) {
        // SAFETY: list sudah diinisialisasi (hanya dibuat lewat `with_parent`).
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

fn create(
    exe: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    flags: u32,
    attrs: Option<&mut AttrList>,
) -> AppResult<Process> {
    let mut cmd = command_line(exe, args)?;
    let app = HSTRING::from(exe.as_os_str());
    let dir = cwd.map(|d| HSTRING::from(d.as_os_str()));
    let mut si = STARTUPINFOEXW::default();
    si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    let mut flags = PROCESS_CREATION_FLAGS(flags);
    if let Some(a) = attrs {
        si.lpAttributeList = a.ptr();
        flags |= EXTENDED_STARTUPINFO_PRESENT;
    } else {
        si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
    }
    let mut pi = PROCESS_INFORMATION::default();
    // SAFETY: semua buffer (cmd, app, dir, si, pi) hidup selama panggilan; cmd dapat ditulis
    // dan null-terminated; handle tidak diwariskan.
    unsafe {
        CreateProcessW(
            &app,
            Some(PWSTR(cmd.as_mut_ptr())),
            None,
            None,
            false,
            flags,
            None,
            dir.as_ref().map_or(windows::core::PCWSTR::null(), |d| {
                windows::core::PCWSTR(d.as_ptr())
            }),
            &si.StartupInfo,
            &mut pi,
        )
    }
    .map_err(|e| AppError::invalid(format!("Gagal menjalankan Roblox: {e}")))?;
    let process = OwnedHandle::new(pi.hProcess);
    drop(OwnedHandle::new(pi.hThread));
    let _ = process.ok_or_else(|| AppError::invalid("Handle proses tidak valid"))?;
    // Buka ulang dengan hak akses standar Fynx (handle CreateProcess ditutup di atas).
    Process::open(pi.dwProcessId)
}

/// Jalankan `exe args...` terlepas dari job Fynx. Mencoba: induk explorer → breakaway → biasa.
pub fn spawn_detached(
    exe: &Path,
    args: &[&str],
    cwd: Option<&Path>,
) -> AppResult<(Process, Detach)> {
    if let Some(pid) = shell_pid() {
        // SAFETY: hanya membuka handle; langsung dimiliki OwnedHandle.
        let parent = unsafe { OpenProcess(PROCESS_CREATE_PROCESS, false, pid) }
            .ok()
            .and_then(OwnedHandle::new);
        if let Some((mut list, _value)) = parent.as_ref().and_then(AttrList::with_parent) {
            match create(exe, args, cwd, 0, Some(&mut list)) {
                Ok(p) => return Ok((p, Detach::ShellParent)),
                Err(err) => tracing::debug!(%err, "spawn dengan induk explorer gagal"),
            }
        }
    }
    if let Ok(p) = create(exe, args, cwd, CREATE_BREAKAWAY_FROM_JOB, None) {
        return Ok((p, Detach::Breakaway));
    }
    create(exe, args, cwd, 0, None).map(|p| (p, Detach::Plain))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::job::in_any_job;

    #[test]
    fn quoting() {
        assert_eq!(quote("a b").ok().as_deref(), Some("\"a b\""));
        assert_eq!(quote("C:\\x\\").ok().as_deref(), Some("\"C:\\x\\\\\""));
        assert!(quote("a\"b").is_err());
    }

    /// `cargo test` berjalan di dalam job cargo (kill-on-close, tanpa izin breakaway):
    /// proses yang dibuat lewat induk explorer harus berada di luar job itu.
    #[test]
    fn detached_child_is_outside_cargo_job() {
        let cmd = std::path::PathBuf::from(std::env::var("ComSpec").unwrap_or_default());
        let Ok((p, how)) = spawn_detached(&cmd, &["/C", "ping -n 30 127.0.0.1 >NUL"], None) else {
            panic!("spawn")
        };
        eprintln!("detach: {how:?}, child in job: {}", in_any_job(&p));
        if how == Detach::ShellParent {
            assert!(!in_any_job(&p));
        }
        assert_eq!(p.exit_code(), Some(259)); // masih berjalan
        let _ = p.terminate();
    }
}
