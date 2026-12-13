//! Brankas cookie: memilih DPAPI atau passphrase, menyimpan kunci saat terbuka,
//! dan cache cookie terdekripsi (dikosongkan setiap kunci berubah / dikunci).

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::{aead, dpapi};
use crate::error::{AppError, AppResult};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Cara sebuah blob cookie dienkripsi (kolom `accounts.enc_kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncKind {
    Dpapi,
    Passphrase,
}

impl EncKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EncKind::Dpapi => "dpapi",
            EncKind::Passphrase => "passphrase",
        }
    }

    pub fn parse(s: &str) -> AppResult<Self> {
        match s {
            "dpapi" => Ok(EncKind::Dpapi),
            "passphrase" => Ok(EncKind::Passphrase),
            other => Err(AppError::Db(format!("enc_kind tidak dikenal: {other}"))),
        }
    }
}

/// Konfigurasi yang disimpan di tabel `settings` (kunci `vault`). Tidak berisi kunci.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VaultConfig {
    Dpapi,
    Passphrase { salt: String, verifier: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    /// `true` bila mode passphrase aktif.
    pub passphrase: bool,
    pub locked: bool,
}

struct Inner {
    config: VaultConfig,
    key: Option<aead::Key>,
    cache: HashMap<String, Zeroizing<String>>,
}

pub struct Vault {
    inner: Mutex<Inner>,
}

/// Hasil persiapan ganti kunci: dipakai untuk enkripsi ulang semua cookie
/// sebelum di-commit (agar DB dan brankas tidak pernah tidak sinkron).
pub struct Rekey {
    pub config: VaultConfig,
    old_key: Option<aead::Key>,
    new_key: Option<aead::Key>,
}

impl Rekey {
    pub fn reencrypt(&self, blob: &[u8], kind: EncKind) -> AppResult<(Vec<u8>, EncKind)> {
        let plain = decrypt_with(self.old_key.as_ref(), blob, kind)?;
        encrypt_with(self.new_key.as_ref(), &plain)
    }
}

fn decrypt_with(
    key: Option<&aead::Key>,
    blob: &[u8],
    kind: EncKind,
) -> AppResult<Zeroizing<Vec<u8>>> {
    match kind {
        EncKind::Dpapi => dpapi::unprotect(blob, dpapi::APP_ENTROPY),
        EncKind::Passphrase => aead::decrypt(key.ok_or(AppError::Locked)?, blob),
    }
}

fn encrypt_with(key: Option<&aead::Key>, plain: &[u8]) -> AppResult<(Vec<u8>, EncKind)> {
    match key {
        Some(k) => Ok((aead::encrypt(k, plain)?, EncKind::Passphrase)),
        None => Ok((dpapi::protect(plain, dpapi::APP_ENTROPY)?, EncKind::Dpapi)),
    }
}

fn decode_b64(s: &str) -> AppResult<Vec<u8>> {
    B64.decode(s)
        .map_err(|_| AppError::Db("Konfigurasi brankas rusak".into()))
}

/// Kunci dari passphrase bila cocok dengan verifier konfigurasi.
fn key_for(config: &VaultConfig, pass: &str) -> AppResult<Option<aead::Key>> {
    match config {
        VaultConfig::Dpapi => Ok(None),
        VaultConfig::Passphrase { salt, verifier } => {
            let key = aead::derive_key(pass, &decode_b64(salt)?)?;
            if aead::check_verifier(&key, &decode_b64(verifier)?) {
                Ok(Some(key))
            } else {
                Err(AppError::WrongPassphrase)
            }
        }
    }
}

impl Vault {
    pub fn new(config: VaultConfig) -> Self {
        Self {
            inner: Mutex::new(Inner {
                config,
                key: None,
                cache: HashMap::new(),
            }),
        }
    }

    pub fn status(&self) -> AppResult<VaultStatus> {
        let g = self.inner.lock()?;
        let passphrase = matches!(g.config, VaultConfig::Passphrase { .. });
        Ok(VaultStatus {
            passphrase,
            locked: passphrase && g.key.is_none(),
        })
    }

    /// Enkripsi dengan mode aktif. Mode passphrase yang terkunci → `Locked`.
    pub fn encrypt(&self, plain: &str) -> AppResult<(Vec<u8>, EncKind)> {
        let g = self.inner.lock()?;
        if matches!(g.config, VaultConfig::Passphrase { .. }) && g.key.is_none() {
            return Err(AppError::Locked);
        }
        encrypt_with(g.key.as_ref(), plain.as_bytes())
    }

    /// Cookie terdekripsi untuk akun `id`, dari cache atau dari `load()`.
    pub fn cookie(
        &self,
        id: &str,
        load: impl FnOnce() -> AppResult<(Vec<u8>, EncKind)>,
    ) -> AppResult<Zeroizing<String>> {
        let mut g = self.inner.lock()?;
        if let Some(c) = g.cache.get(id) {
            return Ok(c.clone());
        }
        let (blob, kind) = load()?;
        let plain = decrypt_with(g.key.as_ref(), &blob, kind)?;
        let text = std::str::from_utf8(&plain)
            .map_err(|_| AppError::Crypto("Cookie tersimpan rusak".into()))?;
        let cookie = Zeroizing::new(text.to_owned());
        g.cache.insert(id.to_owned(), cookie.clone());
        Ok(cookie)
    }

    /// Buang cookie akun dari cache (cookie diganti / akun dihapus).
    pub fn forget(&self, id: &str) -> AppResult<()> {
        self.inner.lock()?.cache.remove(id);
        Ok(())
    }

    pub fn unlock(&self, pass: &str) -> AppResult<()> {
        let mut g = self.inner.lock()?;
        let key = key_for(&g.config, pass)?;
        g.key = key;
        g.cache.clear();
        Ok(())
    }

    pub fn lock(&self) -> AppResult<()> {
        let mut g = self.inner.lock()?;
        g.key = None;
        g.cache.clear();
        Ok(())
    }

    /// Siapkan pergantian mode/kunci.
    /// - `old`: passphrase saat ini (wajib bila mode passphrase aktif).
    /// - `next`: passphrase baru, atau `None` untuk kembali ke DPAPI.
    pub fn prepare_change(&self, old: Option<&str>, next: Option<&str>) -> AppResult<Rekey> {
        let g = self.inner.lock()?;
        let old_key = match &g.config {
            VaultConfig::Dpapi => None,
            VaultConfig::Passphrase { .. } => {
                let pass = old.ok_or_else(|| AppError::invalid("Masukkan passphrase saat ini"))?;
                key_for(&g.config, pass)?
            }
        };
        drop(g);
        let (config, new_key) = match next {
            None => (VaultConfig::Dpapi, None),
            Some(pass) => {
                aead::validate_passphrase(pass)?;
                let salt = aead::new_salt()?;
                let key = aead::derive_key(pass, &salt)?;
                let verifier = aead::make_verifier(&key)?;
                (
                    VaultConfig::Passphrase {
                        salt: B64.encode(salt),
                        verifier: B64.encode(verifier),
                    },
                    Some(key),
                )
            }
        };
        Ok(Rekey {
            config,
            old_key,
            new_key,
        })
    }

    /// Terapkan konfigurasi baru setelah semua cookie berhasil dienkripsi ulang.
    pub fn commit(&self, rekey: Rekey) -> AppResult<()> {
        let mut g = self.inner.lock()?;
        g.config = rekey.config;
        g.key = rekey.new_key;
        g.cache.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok<T: Default>(r: AppResult<T>) -> T {
        r.unwrap_or_default()
    }

    #[test]
    fn dpapi_mode_is_never_locked() {
        let v = Vault::new(VaultConfig::Dpapi);
        let st = v
            .status()
            .map(|s| (s.passphrase, s.locked))
            .unwrap_or((true, true));
        assert_eq!(st, (false, false));
        let (blob, kind) = v
            .encrypt("cookie-a")
            .unwrap_or((vec![], EncKind::Passphrase));
        assert_eq!(kind, EncKind::Dpapi);
        let c = v.cookie("a", || Ok((blob, kind))).map(|c| c.to_string());
        assert_eq!(ok(c), "cookie-a");
    }

    #[test]
    fn switch_to_passphrase_reencrypts_and_locks() {
        let v = Vault::new(VaultConfig::Dpapi);
        let (blob, kind) = v.encrypt("cookie-a").unwrap_or((vec![], EncKind::Dpapi));
        let Ok(rekey) = v.prepare_change(None, Some("passphrase-baru")) else {
            panic!("prepare_change gagal");
        };
        let (blob2, kind2) = rekey
            .reencrypt(&blob, kind)
            .unwrap_or((vec![], EncKind::Dpapi));
        assert_eq!(kind2, EncKind::Passphrase);
        let config = rekey.config.clone();
        assert!(v.commit(rekey).is_ok());

        // Setelah restart (brankas baru dari konfigurasi tersimpan) → terkunci.
        let v2 = Vault::new(config);
        assert!(matches!(v2.status(), Ok(VaultStatus { locked: true, .. })));
        assert!(matches!(
            v2.cookie("a", || Ok((blob2.clone(), kind2))),
            Err(AppError::Locked)
        ));
        assert!(matches!(
            v2.unlock("salah-total"),
            Err(AppError::WrongPassphrase)
        ));
        assert!(v2.unlock("passphrase-baru").is_ok());
        let c = v2.cookie("a", || Ok((blob2, kind2))).map(|c| c.to_string());
        assert_eq!(ok(c), "cookie-a");
    }

    #[test]
    fn changing_passphrase_requires_old_one() {
        let v = Vault::new(VaultConfig::Dpapi);
        let Ok(r) = v.prepare_change(None, Some("passphrase-satu")) else {
            panic!("prepare_change gagal");
        };
        assert!(v.commit(r).is_ok());
        assert!(v.prepare_change(None, None).is_err());
        assert!(matches!(
            v.prepare_change(Some("bukan-ini"), None),
            Err(AppError::WrongPassphrase)
        ));
        assert!(v.prepare_change(Some("passphrase-satu"), None).is_ok());
    }

    #[test]
    fn lock_clears_cache() {
        let v = Vault::new(VaultConfig::Dpapi);
        let (blob, kind) = v.encrypt("cookie-a").unwrap_or((vec![], EncKind::Dpapi));
        assert!(v.cookie("a", || Ok((blob, kind))).is_ok());
        assert!(v.lock().is_ok());
        // Cache kosong → loader dipanggil lagi.
        let called = std::cell::Cell::new(false);
        let _ = v.cookie("a", || {
            called.set(true);
            Err(AppError::NotFound("Akun"))
        });
        assert!(called.get());
    }

    #[test]
    fn config_serializes_tagged() {
        let json = serde_json::to_string(&VaultConfig::Dpapi).unwrap_or_default();
        assert_eq!(json, r#"{"kind":"dpapi"}"#);
    }
}
