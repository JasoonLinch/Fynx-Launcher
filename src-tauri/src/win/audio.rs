//! Volume per proses lewat sesi audio WASAPI (`ISimpleAudioVolume`, spec §9.4).
//! Dipanggil dari thread blocking; COM diinisialisasi per panggilan (MTA).

use windows::core::{Interface, GUID};
use windows::Win32::Media::Audio::{
    eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
    MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use crate::error::{AppError, AppResult};

/// RAII: CoUninitialize hanya bila CoInitializeEx berhasil di thread ini.
struct ComGuard(bool);

impl ComGuard {
    fn init() -> Self {
        // SAFETY: inisialisasi COM untuk thread saat ini; diimbangi di Drop.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self(hr.is_ok())
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: pasangan CoInitializeEx yang berhasil di thread yang sama.
            unsafe { CoUninitialize() };
        }
    }
}

fn com_err(e: windows::core::Error) -> AppError {
    AppError::invalid(format!("Audio Windows: {}", e.message()))
}

/// Semua `ISimpleAudioVolume` milik `pid` di semua perangkat output aktif.
fn volumes_of(pid: u32) -> AppResult<Vec<ISimpleAudioVolume>> {
    let mut out = Vec::new();
    // SAFETY: panggilan COM standar; semua interface dilepas otomatis (Drop).
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(com_err)?;
        let devices = enumerator
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .map_err(com_err)?;
        for i in 0..devices.GetCount().map_err(com_err)? {
            let Ok(device) = devices.Item(i) else {
                continue;
            };
            let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                continue;
            };
            let Ok(sessions) = manager.GetSessionEnumerator() else {
                continue;
            };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(ctrl) = sessions.GetSession(j) else {
                    continue;
                };
                let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if ctrl2.GetProcessId().ok() == Some(pid) {
                    if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                        out.push(vol);
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Set volume (0..1) & mute. `false` bila proses belum punya sesi audio.
pub fn set_volume(pid: u32, volume: f32, muted: bool) -> AppResult<bool> {
    let _com = ComGuard::init();
    let list = volumes_of(pid)?;
    let level = volume.clamp(0.0, 1.0);
    for v in &list {
        // SAFETY: interface valid dari enumerasi di atas; konteks event null.
        unsafe {
            v.SetMasterVolume(level, &GUID::zeroed()).map_err(com_err)?;
            v.SetMute(muted, &GUID::zeroed()).map_err(com_err)?;
        }
    }
    Ok(!list.is_empty())
}

/// Volume & mute saat ini, `None` bila belum ada sesi audio.
pub fn get_volume(pid: u32) -> AppResult<Option<(f32, bool)>> {
    let _com = ComGuard::init();
    let list = volumes_of(pid)?;
    let Some(v) = list.first() else {
        return Ok(None);
    };
    // SAFETY: interface valid dari enumerasi di atas.
    unsafe {
        let level = v.GetMasterVolume().map_err(com_err)?;
        let muted = v.GetMute().map_err(com_err)?.as_bool();
        Ok(Some((level, muted)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_without_audio_has_no_session() {
        // Proses tes tidak memutar audio → tidak ada sesi, tanpa error.
        let pid = std::process::id();
        assert_eq!(get_volume(pid).ok(), Some(None));
        assert_eq!(set_volume(pid, 0.5, false).ok(), Some(false));
    }
}
