//! HANDLE milik sendiri — ditutup tepat sekali saat di-drop.

use windows::Win32::Foundation::{CloseHandle, HANDLE};

pub struct OwnedHandle(HANDLE);

// HANDLE kernel boleh dipakai lintas thread (objek kernel, bukan pointer memori proses).
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    /// Ambil kepemilikan HANDLE yang valid. HANDLE null/invalid → `None`.
    pub fn new(h: HANDLE) -> Option<Self> {
        (!h.is_invalid() && !h.0.is_null()).then_some(Self(h))
    }

    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: HANDLE valid dan hanya dimiliki struct ini, jadi ditutup tepat sekali.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl std::fmt::Debug for OwnedHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "OwnedHandle({:?})", self.0 .0)
    }
}
