//! Jendela milik sebuah proses: cari, fokuskan, dan atur mode (spec §9.3).
//!
//! HWND disimpan sebagai `isize` agar bisa dibagi antar-thread; setiap pemakaian
//! memeriksa ulang `IsWindow` + pemilik PID sehingga handle basi tidak mengenai jendela lain.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, GW_OWNER, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSENDCHANGING,
    SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

use crate::error::{AppError, AppResult};

struct Search {
    pid: u32,
    found: Option<HWND>,
}

unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: `lparam` adalah pointer ke `Search` milik `main_window`, hidup selama EnumWindows.
    let search = unsafe { &mut *(lparam.0 as *mut Search) };
    let mut pid = 0u32;
    // SAFETY: hwnd berasal dari EnumWindows; pointer pid lokal valid.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    // Jendela utama: milik pid, terlihat, tanpa owner.
    let top = unsafe { GetWindow(hwnd, GW_OWNER) }.map_or(true, |o| o.0.is_null());
    if pid == search.pid && top && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        search.found = Some(hwnd);
        return BOOL(0); // berhenti
    }
    BOOL(1)
}

pub fn main_window(pid: u32) -> Option<HWND> {
    let mut search = Search { pid, found: None };
    // SAFETY: callback hanya memakai `search` selama panggilan sinkron ini.
    let _ = unsafe { EnumWindows(Some(enum_cb), LPARAM(&mut search as *mut Search as isize)) };
    search.found
}

/// Pulihkan (bila diminimize) dan bawa jendela Roblox ke depan.
pub fn focus(pid: u32) -> AppResult<()> {
    let hwnd =
        main_window(pid).ok_or_else(|| AppError::invalid("Jendela Roblox belum terlihat"))?;
    // SAFETY: hwnd valid dari EnumWindows; panggilan hanya mengubah status jendela.
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

pub fn raw(h: HWND) -> isize {
    h.0 as isize
}

/// `true` bila jendela masih ada dan milik `pid`.
pub fn belongs_to(raw: isize, pid: u32) -> bool {
    let h = hwnd(raw);
    // SAFETY: IsWindow aman untuk nilai apa pun; pid ditulis ke variabel lokal.
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return false;
        }
        let mut owner = 0u32;
        GetWindowThreadProcessId(h, Some(&mut owner));
        owner == pid
    }
}

/// Ubah extended style (tambah `add`, hapus `remove`).
fn set_ex_style(h: HWND, add: u32, remove: u32) {
    // SAFETY: hwnd sudah divalidasi pemanggil; hanya membaca/menulis style jendela.
    unsafe {
        let cur = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
        let next = (cur | add) & !remove;
        if next != cur {
            SetWindowLongPtrW(h, GWL_EXSTYLE, next as isize);
        }
    }
}

/// Headless: sembunyikan jendela & tombol taskbar; game tetap berjalan.
pub fn hide(raw: isize, pid: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    let h = hwnd(raw);
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe {
        let _ = ShowWindow(h, SW_HIDE);
    }
    set_ex_style(h, WS_EX_TOOLWINDOW.0, WS_EX_APPWINDOW.0);
    true
}

/// Munculkan lagi jendela headless (tanpa merebut fokus).
pub fn show(raw: isize, pid: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    let h = hwnd(raw);
    set_ex_style(h, WS_EX_APPWINDOW.0, WS_EX_TOOLWINDOW.0);
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe {
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    }
    true
}

pub fn minimize(raw: isize, pid: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe {
        let _ = ShowWindow(hwnd(raw), SW_SHOWMINNOACTIVE);
    }
    true
}

pub fn restore(raw: isize, pid: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe {
        let _ = ShowWindow(hwnd(raw), SW_RESTORE);
    }
    true
}

/// Ubah ukuran tanpa mengirim WM_WINDOWPOSCHANGING, sehingga batas minimum Roblox
/// (WM_GETMINMAXINFO) tidak menolak ukuran kecil.
pub fn resize(raw: isize, pid: u32, w: u32, h: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    let (w, h) = (
        i32::try_from(w).unwrap_or(480),
        i32::try_from(h).unwrap_or(270),
    );
    let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe { SetWindowPos(hwnd(raw), None, 0, 0, w, h, flags) }.is_ok()
}

/// PID pemilik jendela yang sedang di depan (foreground).
pub fn foreground_pid() -> Option<u32> {
    // SAFETY: tanpa argumen; HWND hasilnya hanya dibaca.
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    // SAFETY: hwnd dari GetForegroundWindow; pointer pid lokal valid.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// Posisi & ukuran jendela (koordinat layar virtual, piksel fisik).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Area kerja satu monitor (`rcWork`: tanpa taskbar), koordinat layar virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorArea {
    pub index: usize,
    pub primary: bool,
    pub work: Rect,
}

pub fn rect(raw: isize, pid: u32) -> Option<Rect> {
    if !belongs_to(raw, pid) {
        return None;
    }
    let mut rc = windows::Win32::Foundation::RECT::default();
    // SAFETY: hwnd tervalidasi; fungsi hanya menulis ke `rc`.
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd(raw), &mut rc) }.ok()?;
    Some(Rect {
        x: rc.left,
        y: rc.top,
        w: rc.right - rc.left,
        h: rc.bottom - rc.top,
    })
}

/// Pindah + ubah ukuran tanpa fokus; `SWP_NOSENDCHANGING` agar ukuran kecil tidak ditolak.
pub fn place(raw: isize, pid: u32, r: Rect) -> bool {
    if !belongs_to(raw, pid) || r.w <= 0 || r.h <= 0 {
        return false;
    }
    let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe { SetWindowPos(hwnd(raw), None, r.x, r.y, r.w, r.h, flags) }.is_ok()
}

pub fn is_minimized(raw: isize) -> bool {
    // SAFETY: IsIconic aman untuk nilai apa pun.
    unsafe { IsIconic(hwnd(raw)) }.as_bool()
}

pub fn is_visible(raw: isize) -> bool {
    // SAFETY: IsWindowVisible aman untuk nilai apa pun.
    unsafe { IsWindowVisible(hwnd(raw)) }.as_bool()
}

/// Ganti judul jendela proses lain lewat `WM_SETTEXT` (sistem menyalin string lintas proses)
/// dengan timeout agar jendela yang hang tidak membekukan Fynx.
pub fn set_title(raw: isize, pid: u32, title: &str) -> bool {
    use windows::Win32::Foundation::WPARAM;
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_SETTEXT,
    };
    if !belongs_to(raw, pid) {
        return false;
    }
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut result = 0usize;
    // SAFETY: `wide` diakhiri NUL dan hidup selama panggilan sinkron ini.
    let r = unsafe {
        SendMessageTimeoutW(
            hwnd(raw),
            WM_SETTEXT,
            WPARAM(0),
            LPARAM(wide.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            1000,
            Some(&mut result),
        )
    };
    r.0 != 0
}

unsafe extern "system" fn monitor_cb(
    hmon: windows::Win32::Graphics::Gdi::HMONITOR,
    _hdc: windows::Win32::Graphics::Gdi::HDC,
    _clip: *mut windows::Win32::Foundation::RECT,
    lparam: LPARAM,
) -> BOOL {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    // SAFETY: lparam menunjuk ke Vec milik `monitors`, hidup selama EnumDisplayMonitors.
    let list = unsafe { &mut *(lparam.0 as *mut Vec<MonitorArea>) };
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: hmon dari enumerasi; info dengan cbSize benar.
    if unsafe { GetMonitorInfoW(hmon, &mut info) }.as_bool() {
        let w = info.rcWork;
        list.push(MonitorArea {
            index: list.len(),
            primary: info.dwFlags & 1 != 0, // MONITORINFOF_PRIMARY
            work: Rect {
                x: w.left,
                y: w.top,
                w: w.right - w.left,
                h: w.bottom - w.top,
            },
        });
    }
    BOOL(1)
}

/// Semua monitor (area kerja). Primary diurutkan pertama.
pub fn monitors() -> Vec<MonitorArea> {
    use windows::Win32::Graphics::Gdi::EnumDisplayMonitors;
    let mut list: Vec<MonitorArea> = Vec::new();
    // SAFETY: callback hanya memakai `list` selama panggilan sinkron ini.
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(monitor_cb),
            LPARAM(&mut list as *mut Vec<MonitorArea> as isize),
        )
    };
    list.sort_by_key(|m| (!m.primary, m.work.x, m.work.y));
    for (i, m) in list.iter_mut().enumerate() {
        m.index = i;
    }
    list
}

/// Pulihkan jendela yang diminimize tanpa merebut fokus (untuk capture sesaat).
pub fn show_no_activate(raw: isize, pid: u32) -> bool {
    if !belongs_to(raw, pid) {
        return false;
    }
    // SAFETY: hwnd tervalidasi milik pid.
    unsafe {
        let _ = ShowWindow(hwnd(raw), SW_SHOWNOACTIVATE);
    }
    true
}
