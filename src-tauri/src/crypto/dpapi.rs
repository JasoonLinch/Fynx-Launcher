//! Pembungkus aman DPAPI (`CryptProtectData` / `CryptUnprotectData`, scope CurrentUser).
//!
//! Blob hanya bisa dibuka oleh akun Windows yang sama di PC yang sama.

use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

/// Entropy tambahan khusus Fynx Launcher: blob kita tidak bisa dibuka oleh aplikasi
/// lain milik user yang memanggil DPAPI tanpa entropy ini.
/// Nilainya sengaja tetap memakai nama lama (Prism Manager): mengubahnya membuat cookie
/// yang sudah tersimpan tidak bisa didekripsi lagi.
pub const APP_ENTROPY: &[u8] = b"PrismManager.cookie.v1";

/// Buffer keluaran DPAPI; dibebaskan dengan `LocalFree` saat drop (RAII).
struct LocalBlob(CRYPT_INTEGER_BLOB);

impl LocalBlob {
    fn empty() -> Self {
        Self(CRYPT_INTEGER_BLOB::default())
    }

    fn as_slice(&self) -> &[u8] {
        if self.0.pbData.is_null() || self.0.cbData == 0 {
            return &[];
        }
        // SAFETY: DPAPI mengisi pbData dengan buffer sepanjang cbData byte yang valid
        // sampai kita memanggil LocalFree di Drop.
        unsafe { std::slice::from_raw_parts(self.0.pbData, self.0.cbData as usize) }
    }
}

impl Drop for LocalBlob {
    fn drop(&mut self) {
        if !self.0.pbData.is_null() {
            // Hapus isi sebelum dibebaskan (bisa berisi plaintext hasil unprotect).
            let len = self.0.cbData as usize;
            // SAFETY: buffer milik kita (dialokasikan DPAPI) dan masih valid di sini.
            unsafe {
                std::ptr::write_bytes(self.0.pbData, 0, len);
                LocalFree(Some(HLOCAL(self.0.pbData.cast())));
            }
        }
    }
}

fn input_blob(data: &[u8]) -> AppResult<CRYPT_INTEGER_BLOB> {
    let len = u32::try_from(data.len()).map_err(|_| AppError::invalid("Data terlalu besar"))?;
    Ok(CRYPT_INTEGER_BLOB {
        cbData: len,
        // DPAPI tidak menulis ke buffer input; cast ke *mut hanya karena tipe FFI.
        pbData: data.as_ptr().cast_mut(),
    })
}

/// Enkripsi `plain` dengan DPAPI. `entropy` kosong = tanpa entropy tambahan.
pub fn protect(plain: &[u8], entropy: &[u8]) -> AppResult<Vec<u8>> {
    let input = input_blob(plain)?;
    let ent = input_blob(entropy)?;
    let mut out = LocalBlob::empty();
    // SAFETY: semua pointer menunjuk ke buffer yang hidup selama panggilan; output
    // dibebaskan oleh LocalBlob.
    unsafe {
        CryptProtectData(
            &input,
            windows::core::w!("Fynx Launcher"),
            (!entropy.is_empty()).then_some(&ent as *const _),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out.0,
        )
    }
    .map_err(|e| AppError::Crypto(format!("DPAPI protect gagal ({})", e.code())))?;
    Ok(out.as_slice().to_vec())
}

/// Dekripsi blob DPAPI. Hasil dibungkus `Zeroizing` agar terhapus dari memori.
pub fn unprotect(blob: &[u8], entropy: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
    let input = input_blob(blob)?;
    let ent = input_blob(entropy)?;
    let mut out = LocalBlob::empty();
    // SAFETY: sama seperti `protect`.
    unsafe {
        CryptUnprotectData(
            &input,
            None,
            (!entropy.is_empty()).then_some(&ent as *const _),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out.0,
        )
    }
    .map_err(|e| AppError::Crypto(format!("DPAPI unprotect gagal ({})", e.code())))?;
    Ok(Zeroizing::new(out.as_slice().to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_entropy() {
        let blob = protect(b"rahasia", APP_ENTROPY).unwrap_or_default();
        assert!(!blob.is_empty());
        assert_ne!(blob.as_slice(), b"rahasia");
        let plain = unprotect(&blob, APP_ENTROPY)
            .map(|z| z.to_vec())
            .unwrap_or_default();
        assert_eq!(plain, b"rahasia");
    }

    #[test]
    fn wrong_entropy_fails() {
        let blob = protect(b"rahasia", APP_ENTROPY).unwrap_or_default();
        assert!(unprotect(&blob, b"lain").is_err());
    }

    #[test]
    fn garbage_fails_without_panic() {
        assert!(unprotect(b"bukan blob dpapi", &[]).is_err());
        assert!(unprotect(&[], &[]).is_err());
    }
}
