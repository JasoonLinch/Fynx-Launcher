//! Pengaturan proses untuk Governor (spec §8): EcoQoS, affinity, batas working set.

use windows::Win32::System::Memory::{
    GetProcessWorkingSetSizeEx, SetProcessWorkingSetSizeEx, QUOTA_LIMITS_HARDWS_MAX_DISABLE,
    QUOTA_LIMITS_HARDWS_MAX_ENABLE, QUOTA_LIMITS_HARDWS_MIN_DISABLE,
    SETPROCESSWORKINGSETSIZEEX_FLAGS,
};
use windows::Win32::System::Threading::{
    GetProcessAffinityMask, ProcessPowerThrottling, SetProcessAffinityMask, SetProcessInformation,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
    PROCESS_POWER_THROTTLING_STATE,
};

use super::process::Process;
use crate::error::{AppError, AppResult};

fn err(what: &str, e: windows::core::Error) -> AppError {
    AppError::invalid(format!("{what}: {e}"))
}

/// EcoQoS: `Some(true)` = nyala, `Some(false)` = paksa mati, `None` = serahkan ke Windows.
pub fn set_eco_qos(p: &Process, on: Option<bool>) -> AppResult<()> {
    let (control, state) = match on {
        Some(true) => (
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        ),
        Some(false) => (PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0),
        None => (0, 0),
    };
    let info = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control,
        StateMask: state,
    };
    // SAFETY: struct lokal & ukurannya tepat; handle punya PROCESS_SET_INFORMATION.
    unsafe {
        SetProcessInformation(
            p.raw_handle(),
            ProcessPowerThrottling,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .map_err(|e| err("Gagal mengatur EcoQoS", e))
}

/// (mask proses, mask sistem).
pub fn affinity(p: &Process) -> Option<(u64, u64)> {
    let (mut proc_mask, mut sys_mask) = (0usize, 0usize);
    // SAFETY: dua pointer usize lokal yang valid.
    unsafe { GetProcessAffinityMask(p.raw_handle(), &mut proc_mask, &mut sys_mask) }.ok()?;
    Some((proc_mask as u64, sys_mask as u64))
}

/// Set affinity; `None` = semua core sistem. Mask diiris dengan mask sistem.
pub fn set_affinity(p: &Process, mask: Option<u64>) -> AppResult<()> {
    let sys = affinity(p).map(|(_, s)| s).unwrap_or(u64::MAX);
    let want = mask.map_or(sys, |m| m & sys);
    if want == 0 {
        return Err(AppError::invalid("Affinity tidak mengenai core yang ada"));
    }
    // SAFETY: handle punya PROCESS_SET_INFORMATION; mask subset mask sistem.
    unsafe { SetProcessAffinityMask(p.raw_handle(), want as usize) }
        .map_err(|e| err("Gagal mengatur affinity", e))
}

fn ws_sizes(p: &Process) -> Option<(usize, usize)> {
    let (mut min, mut max, mut flags) = (0usize, 0usize, 0u32);
    // SAFETY: tiga pointer lokal valid; handle punya QUERY_LIMITED_INFORMATION.
    unsafe { GetProcessWorkingSetSizeEx(p.raw_handle(), &mut min, &mut max, &mut flags) }
        .as_bool()
        .then_some((min, max))
}

/// Batas keras working set (RAM fisik) dalam MB; `None` = lepas batas.
/// Memakai QUOTA_LIMITS_HARDWS_MAX_ENABLE (bukan commit limit job object, spec §8).
pub fn set_ws_limit(p: &Process, mb: Option<u32>) -> AppResult<()> {
    let (cur_min, cur_max) = ws_sizes(p).unwrap_or((200 * 1024, 1380 * 1024));
    let (min, max, flags) = match mb {
        Some(mb) => {
            let max = (mb as usize) * 1024 * 1024;
            (
                cur_min.min(max / 2),
                max,
                SETPROCESSWORKINGSETSIZEEX_FLAGS(
                    QUOTA_LIMITS_HARDWS_MAX_ENABLE.0 | QUOTA_LIMITS_HARDWS_MIN_DISABLE.0,
                ),
            )
        }
        None => (
            cur_min,
            cur_max.max(cur_min),
            SETPROCESSWORKINGSETSIZEEX_FLAGS(
                QUOTA_LIMITS_HARDWS_MAX_DISABLE.0 | QUOTA_LIMITS_HARDWS_MIN_DISABLE.0,
            ),
        ),
    };
    // SAFETY: handle punya PROCESS_SET_QUOTA; min ≤ max.
    unsafe { SetProcessWorkingSetSizeEx(p.raw_handle(), min, max, flags) }
        .map_err(|e| err("Gagal mengatur batas RAM", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tune_child_roundtrip() {
        let Ok(mut child) = std::process::Command::new("cmd")
            .args(["/C", "ping -n 30 127.0.0.1 >NUL"])
            .spawn()
        else {
            panic!("spawn")
        };
        let Ok(p) = Process::open(child.id()) else {
            panic!("open child")
        };
        assert!(set_eco_qos(&p, Some(true)).is_ok());
        assert!(set_eco_qos(&p, None).is_ok());
        let Some((_, sys)) = affinity(&p) else {
            panic!("affinity")
        };
        assert!(set_affinity(&p, Some(1)).is_ok());
        assert_eq!(affinity(&p).map(|a| a.0), Some(1));
        assert!(set_affinity(&p, None).is_ok());
        assert_eq!(affinity(&p).map(|a| a.0), Some(sys));
        assert!(set_ws_limit(&p, Some(300)).is_ok());
        assert!(set_ws_limit(&p, None).is_ok());
        let _ = p.terminate();
        let _ = child.wait();
    }
}
