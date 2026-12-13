//! Batas upload semua `RobloxPlayerBeta.exe` lewat Windows QoS policy di ActiveStore
//! (spec §8). PowerShell di-elevate (UAC tiap kali). Hanya angka yang masuk ke script.
//! ActiveStore hilang saat Windows restart → boot time disimpan untuk mendeteksinya.

use std::os::windows::process::CommandExt;
use std::process::Command;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::storage::Db;
use crate::win::sysinfo;

pub const SETTINGS_KEY: &str = "bandwidth";
pub const POLICY_NAME: &str = "FynxLauncher-Roblox";
pub const KBPS_MIN: u32 = 64;
pub const KBPS_MAX: u32 = 10_000_000;
/// Selisih boot time lebih dari ini = Windows sudah restart.
const BOOT_TOLERANCE_MS: u64 = 120_000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    kbps: Option<u32>,
    boot_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BandwidthStatus {
    /// Batas terakhir yang dipasang (kbps); `None` = tidak ada.
    pub kbps: Option<u32>,
    /// Policy masih aktif sejak dipasang.
    pub active: bool,
    /// Policy pernah dipasang tapi hilang karena Windows restart.
    pub stale: bool,
}

pub fn status(db: &Db, now_ms: u64) -> BandwidthStatus {
    let s: Stored = db
        .setting(SETTINGS_KEY)
        .ok()
        .flatten()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default();
    let boot = sysinfo::boot_time_ms(now_ms);
    let same_boot = s
        .boot_ms
        .is_some_and(|b| b.abs_diff(boot) <= BOOT_TOLERANCE_MS);
    BandwidthStatus {
        kbps: s.kbps,
        active: s.kbps.is_some() && same_boot,
        stale: s.kbps.is_some() && !same_boot,
    }
}

pub fn clamp_kbps(kbps: Option<u32>) -> Option<u32> {
    kbps.filter(|k| *k > 0).map(|k| k.clamp(KBPS_MIN, KBPS_MAX))
}

/// Script QoS: hapus policy lama, lalu (bila ada) pasang batas baru. Hanya angka yang disisipkan.
pub fn script(kbps: Option<u32>) -> String {
    let mut s = format!(
        "$ErrorActionPreference='Stop'; try {{ Remove-NetQosPolicy -Name '{POLICY_NAME}' -PolicyStore ActiveStore -Confirm:$false -ErrorAction SilentlyContinue; "
    );
    if let Some(k) = kbps {
        let bits = u64::from(k) * 1000;
        s.push_str(&format!(
            "New-NetQosPolicy -Name '{POLICY_NAME}' -AppPathNameMatchCondition 'RobloxPlayerBeta.exe' -ThrottleRateActionBitsPerSecond {bits} -PolicyStore ActiveStore | Out-Null; "
        ));
    }
    s.push_str("exit 0 } catch { exit 2 }");
    s
}

fn encode(script: &str) -> String {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    base64::engine::general_purpose::STANDARD.encode(utf16)
}

/// Jalankan script lewat PowerShell yang di-elevate. Pembungkus luar tidak butuh admin;
/// ia memanggil `Start-Process -Verb RunAs` dan meneruskan exit code-nya.
fn run_elevated(script: &str) -> AppResult<()> {
    let inner = encode(script);
    let outer = format!(
        "try {{ $p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-EncodedCommand','{inner}'; exit $p.ExitCode }} catch {{ exit 1 }}"
    );
    let status = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &encode(&outer),
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| AppError::invalid(format!("Gagal menjalankan PowerShell: {e}")))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(1) => Err(AppError::invalid(
            "Izin administrator ditolak atau dibatalkan",
        )),
        _ => Err(AppError::invalid("Windows menolak QoS policy")),
    }
}

/// Pasang (`Some`) atau hapus (`None`) batas upload lewat UAC. Mengembalikan nilai yang dipasang.
pub fn apply(kbps: Option<u32>) -> AppResult<Option<u32>> {
    let kbps = clamp_kbps(kbps);
    run_elevated(&script(kbps))?;
    Ok(kbps)
}

/// Catat batas yang terpasang beserta boot time saat ini.
pub fn record(db: &Db, kbps: Option<u32>, now_ms: u64) -> AppResult<BandwidthStatus> {
    let stored = Stored {
        kbps,
        boot_ms: kbps.map(|_| sysinfo::boot_time_ms(now_ms)),
    };
    let json = serde_json::to_string(&stored).map_err(|e| AppError::Db(e.to_string()))?;
    db.set_setting(SETTINGS_KEY, &json)?;
    Ok(status(db, now_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_contains_only_numbers() {
        let s = script(Some(512));
        assert!(s.contains("-ThrottleRateActionBitsPerSecond 512000 "));
        assert!(s.contains("ActiveStore"));
        assert!(!script(None).contains("New-NetQosPolicy"));
        assert_eq!(clamp_kbps(Some(1)), Some(KBPS_MIN));
        assert_eq!(clamp_kbps(Some(0)), None);
        assert_eq!(clamp_kbps(Some(u32::MAX)), Some(KBPS_MAX));
    }

    #[test]
    fn encoded_is_utf16_base64() {
        // "a" → 61 00 → "YQA="
        assert_eq!(encode("a"), "YQA=");
    }
}
