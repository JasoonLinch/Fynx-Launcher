//! Objek singleton Roblox untuk Multi Roblox (spec §7.2).
//!
//! Diverifikasi 2026-12-13 di PC uji: client Roblox 0.750 membuat dua objek bernama,
//! `ROBLOX_singletonMutex` (mutex) dan `ROBLOX_singletonEvent` (event). Fynx mencoba
//! memiliki keduanya sebelum Roblox berjalan. Bila salah satu sudah ada, berarti proses
//! Roblox lain (mis. ikon tray `--launch-to-tray`) sudah memegangnya.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW};

use super::handle::OwnedHandle;
use crate::error::{AppError, AppResult};

const MUTEX_NAME: PCWSTR = w!("ROBLOX_singletonMutex");
const EVENT_NAME: PCWSTR = w!("ROBLOX_singletonEvent");

/// Handle singleton yang dipegang selama app hidup (dilepas otomatis saat drop).
#[derive(Debug)]
pub struct SingletonGuard {
    _mutex: OwnedHandle,
    _event: Option<OwnedHandle>,
}

pub enum Acquire {
    Held(SingletonGuard),
    /// Sudah dimiliki proses lain (Roblox sedang berjalan).
    Busy,
}

/// Buat objek bernama; `Ok((handle, sudah_ada))`.
fn create(kind_mutex: bool, name: PCWSTR) -> AppResult<(OwnedHandle, bool)> {
    // SAFETY: atribut keamanan default, nama literal statis; GetLastError dibaca segera
    // setelah panggilan pada thread yang sama sesuai kontrak CreateMutexW/CreateEventW.
    let (res, existed) = unsafe {
        let r = if kind_mutex {
            CreateMutexW(None, true, name)
        } else {
            CreateEventW(None, true, false, name)
        };
        (r, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    let raw = res.map_err(|e| {
        AppError::invalid(format!("Gagal membuat objek singleton: {}", e.message()))
    })?;
    let h =
        OwnedHandle::new(raw).ok_or_else(|| AppError::invalid("Handle singleton tidak valid"))?;
    Ok((h, existed))
}

/// Coba ambil kedua objek. `hold_event = false` hanya memegang mutex (mode lama).
pub fn acquire(hold_event: bool) -> AppResult<Acquire> {
    let (mutex, mutex_existed) = create(true, MUTEX_NAME)?;
    if mutex_existed {
        return Ok(Acquire::Busy); // handle dilepas saat drop
    }
    let event = if hold_event {
        let (ev, ev_existed) = create(false, EVENT_NAME)?;
        if ev_existed {
            return Ok(Acquire::Busy);
        }
        Some(ev)
    } else {
        None
    };
    Ok(Acquire::Held(SingletonGuard {
        _mutex: mutex,
        _event: event,
    }))
}
