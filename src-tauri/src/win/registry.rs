//! Baca nilai string registry (hanya baca).

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, RRF_RT_REG_SZ,
};

fn read(root: HKEY, subkey: &str, value: Option<&str>) -> Option<String> {
    let sub = HSTRING::from(subkey);
    let val = value.map(HSTRING::from);
    let val_ptr = val.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let mut buf = vec![0u16; 2048];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: string null-terminated dari HSTRING; buffer & ukurannya (byte) valid.
    let r = unsafe {
        RegGetValueW(
            root,
            PCWSTR(sub.as_ptr()),
            val_ptr,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let chars = (size as usize / 2).min(buf.len());
    buf.truncate(chars);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Some(String::from_utf16_lossy(&buf))
}

/// Command handler protocol `roblox-player` (HKCU dulu, fallback HKCR).
pub fn roblox_player_handler() -> Option<String> {
    read(
        HKEY_CURRENT_USER,
        r"Software\Classes\roblox-player\shell\open\command",
        None,
    )
    .or_else(|| read(HKEY_CLASSES_ROOT, r"roblox-player\shell\open\command", None))
}

/// Entri autostart Roblox di Run key (mis. tray `--launch-to-tray`).
pub fn roblox_run_entry() -> Option<String> {
    read(
        HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        Some("RobloxPlayerBeta"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_known_value_and_handles_missing() {
        // Nilai yang selalu ada di Windows.
        let v = read(
            windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            Some("ProductName"),
        );
        assert!(v.is_some_and(|s| s.contains("Windows")));
        assert!(read(HKEY_CURRENT_USER, r"Software\PrismTidakAda\X", None).is_none());
    }
}
