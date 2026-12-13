//! Metrik sistem: CPU total (delta GetSystemTimes) dan RAM (GlobalMemoryStatusEx).

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

use super::process::ft;

/// (idle, kernel, user) dalam 100 ns. Kernel sudah termasuk idle.
pub fn system_times() -> Option<(u64, u64, u64)> {
    let (mut i, mut k, mut u) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: tiga pointer ke FILETIME lokal yang valid.
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.ok()?;
    Some((ft(i), ft(k), ft(u)))
}

/// (terpakai, total) RAM fisik dalam MB.
pub fn memory_mb() -> Option<(f64, f64)> {
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength diisi sesuai kontrak API.
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    Some((
        mb(m.ullTotalPhys.saturating_sub(m.ullAvailPhys)),
        mb(m.ullTotalPhys),
    ))
}

pub fn cpu_count() -> f64 {
    std::thread::available_parallelism()
        .map(|n| n.get() as f64)
        .unwrap_or(1.0)
}

/// Waktu boot Windows (ms epoch) — untuk mendeteksi QoS ActiveStore yang hilang setelah restart.
pub fn boot_time_ms(now_ms: u64) -> u64 {
    // SAFETY: tanpa argumen.
    let up = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
    now_ms.saturating_sub(up)
}
