//! Input sintetis untuk Anti-AFK (spec §11).
//!
//! Diverifikasi 2026-12-13 (MS Learn):
//! - `GetLastInputInfo` → `dwTime` = tick count saat input terakhir (sesi ini saja);
//!   dibandingkan dengan `GetTickCount` (wrap ~49,7 hari → pakai `wrapping_sub`).
//! - `SendInput` tunduk pada UIPI: hanya ke aplikasi dengan integrity level sama/lebih rendah,
//!   dan kegagalan UIPI tidak dilaporkan → pemanggil wajib memeriksa jendela foreground sendiri.
//! - `SetForegroundWindow` hanya berhasil dengan syarat tertentu, salah satunya "proses pemanggil
//!   menerima input terakhir" → kami kirim Alt sintetis dulu bila percobaan pertama ditolak.

use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, LASTINPUTINFO,
    MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_MENU, VK_RIGHT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

/// Tombol ringan yang dipakai Anti-AFK.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfkKey {
    /// Lompat sekali.
    Space,
    /// Putar kamera sedikit (panah kanan).
    RightArrow,
}

impl AfkKey {
    fn vk(self) -> (VIRTUAL_KEY, bool) {
        match self {
            AfkKey::Space => (VK_SPACE, false),
            AfkKey::RightArrow => (VK_RIGHT, true),
        }
    }
}

/// Berapa ms sejak input terakhir user (keyboard/mouse) di sesi ini.
pub fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: struct lokal dengan cbSize benar; fungsi hanya menulis ke situ.
    if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        return 0;
    }
    // SAFETY: tanpa argumen.
    let now = unsafe { GetTickCount() };
    now.wrapping_sub(info.dwTime)
}

fn key_input(vk: VIRTUAL_KEY, extended: bool, up: bool) -> INPUT {
    // SAFETY: MapVirtualKeyW murni konversi tabel.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk.0), MAPVK_VK_TO_VSC) } as u16;
    // Game membaca scan code (raw input), jadi kirim scan code + VK.
    let mut flags = KEYEVENTF_SCANCODE;
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: KEYBD_EVENT_FLAGS(flags.0),
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> bool {
    // SAFETY: slice INPUT valid; ukuran struct sesuai dokumentasi.
    let n = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    n as usize == inputs.len()
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

pub fn foreground_raw() -> isize {
    // SAFETY: tanpa argumen.
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Bawa jendela ke depan. `true` hanya bila jendela itu benar-benar foreground setelahnya.
pub fn bring_to_front(raw: isize) -> bool {
    let h = hwnd(raw);
    // SAFETY: hwnd divalidasi pemanggil (milik proses yang dikelola).
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        if SetForegroundWindow(h).as_bool() && foreground_raw() == raw {
            return true;
        }
    }
    // Ditolak: tekan Alt sintetis agar proses ini dianggap menerima input terakhir, lalu ulangi.
    let _ = send(&[key_input(VK_MENU, false, false)]);
    // SAFETY: sama seperti di atas.
    let ok = unsafe { SetForegroundWindow(h) }.as_bool();
    let _ = send(&[key_input(VK_MENU, false, true)]);
    std::thread::sleep(Duration::from_millis(60));
    ok && foreground_raw() == raw
}

/// Tekan & lepas satu tombol. Hanya dikirim bila `target` masih foreground (input tidak
/// pernah nyasar ke aplikasi lain).
pub fn tap_on(target: isize, key: AfkKey) -> bool {
    if foreground_raw() != target {
        return false;
    }
    let (vk, ext) = key.vk();
    if !send(&[key_input(vk, ext, false)]) {
        return false;
    }
    std::thread::sleep(Duration::from_millis(80));
    send(&[key_input(vk, ext, true)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_is_sane() {
        // Nilainya tergantung user; cukup pastikan panggilan aman.
        let _ = idle_ms();
    }

    #[test]
    fn key_flags() {
        let i = key_input(VK_RIGHT, true, true);
        // SAFETY: union yang baru dibuat sebagai keyboard input.
        let ki = unsafe { i.Anonymous.ki };
        assert_eq!(ki.wVk, VK_RIGHT);
        assert!(ki.dwFlags.0 & KEYEVENTF_EXTENDEDKEY.0 != 0);
        assert!(ki.dwFlags.0 & KEYEVENTF_KEYUP.0 != 0);
        assert!(ki.wScan != 0);
    }
}
