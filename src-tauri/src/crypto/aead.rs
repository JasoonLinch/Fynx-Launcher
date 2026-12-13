//! Mode passphrase: AES-256-GCM dengan kunci dari Argon2id.
//!
//! Format blob: `nonce (12 byte) || ciphertext+tag`.
//! Yang disimpan hanya salt dan *verifier* (teks konstan yang dienkripsi), bukan kunci.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::Argon2;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
// Tetap nama lama: verifier passphrase yang sudah tersimpan dibuat dengan nilai ini.
const VERIFIER_PLAIN: &[u8] = b"prism-manager-verifier-v1";
pub const PASSPHRASE_MIN: usize = 8;
pub const PASSPHRASE_MAX: usize = 256;

pub type Key = Zeroizing<[u8; 32]>;

fn random<const N: usize>() -> AppResult<[u8; N]> {
    let mut buf = [0u8; N];
    getrandom::fill(&mut buf).map_err(|_| AppError::Crypto("RNG sistem gagal".into()))?;
    Ok(buf)
}

pub fn new_salt() -> AppResult<[u8; SALT_LEN]> {
    random::<SALT_LEN>()
}

/// Kunci 256-bit dari passphrase (Argon2id, parameter default crate: m=19 MiB, t=2, p=1).
pub fn derive_key(passphrase: &str, salt: &[u8]) -> AppResult<Key> {
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|_| AppError::Crypto("Argon2 gagal".into()))?;
    Ok(key)
}

fn cipher(key: &Key) -> AppResult<Aes256Gcm> {
    Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|_| AppError::Crypto("Kunci AES tidak valid".into()))
}

pub fn encrypt(key: &Key, plain: &[u8]) -> AppResult<Vec<u8>> {
    let nonce_bytes = random::<NONCE_LEN>()?;
    let nonce = Nonce::from(nonce_bytes);
    let ct = cipher(key)?
        .encrypt(&nonce, plain)
        .map_err(|_| AppError::Crypto("Enkripsi gagal".into()))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

pub fn decrypt(key: &Key, blob: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
    if blob.len() <= NONCE_LEN {
        return Err(AppError::Crypto("Blob terenkripsi terlalu pendek".into()));
    }
    let (nonce_bytes, ct) = blob.split_at(NONCE_LEN);
    let nonce_arr: [u8; NONCE_LEN] = nonce_bytes
        .try_into()
        .map_err(|_| AppError::Crypto("Nonce tidak valid".into()))?;
    cipher(key)?
        .decrypt(&Nonce::from(nonce_arr), ct)
        .map(Zeroizing::new)
        .map_err(|_| AppError::Crypto("Dekripsi gagal (passphrase salah atau data rusak)".into()))
}

pub fn make_verifier(key: &Key) -> AppResult<Vec<u8>> {
    encrypt(key, VERIFIER_PLAIN)
}

pub fn check_verifier(key: &Key, verifier: &[u8]) -> bool {
    decrypt(key, verifier).is_ok_and(|p| p.as_slice() == VERIFIER_PLAIN)
}

pub fn validate_passphrase(p: &str) -> AppResult<()> {
    let n = p.chars().count();
    if n < PASSPHRASE_MIN {
        return Err(AppError::invalid(format!(
            "Passphrase minimal {PASSPHRASE_MIN} karakter"
        )));
    }
    if n > PASSPHRASE_MAX {
        return Err(AppError::invalid("Passphrase terlalu panjang"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(pass: &str, salt: &[u8]) -> Key {
        derive_key(pass, salt).unwrap_or_else(|_| Zeroizing::new([0u8; 32]))
    }

    #[test]
    fn roundtrip() {
        let salt = new_salt().unwrap_or_default();
        let k = key("kata-sandi-panjang", &salt);
        let blob = encrypt(&k, b"cookie").unwrap_or_default();
        let plain = decrypt(&k, &blob).map(|z| z.to_vec()).unwrap_or_default();
        assert_eq!(plain, b"cookie");
    }

    #[test]
    fn nonce_is_random_per_message() {
        let k = key("kata-sandi-panjang", b"0123456789abcdef");
        let a = encrypt(&k, b"x").unwrap_or_default();
        let b = encrypt(&k, b"x").unwrap_or_default();
        assert_ne!(a, b);
    }

    #[test]
    fn wrong_passphrase_fails_verifier() {
        let salt = b"0123456789abcdef";
        let v = make_verifier(&key("benar-sekali", salt)).unwrap_or_default();
        assert!(check_verifier(&key("benar-sekali", salt), &v));
        assert!(!check_verifier(&key("salah-sekali", salt), &v));
        assert!(!check_verifier(
            &key("benar-sekali", b"fedcba9876543210"),
            &v
        ));
    }

    #[test]
    fn tampered_blob_fails() {
        let k = key("kata-sandi-panjang", b"0123456789abcdef");
        let mut blob = encrypt(&k, b"cookie").unwrap_or_default();
        if let Some(last) = blob.last_mut() {
            *last ^= 1;
        }
        assert!(decrypt(&k, &blob).is_err());
        assert!(decrypt(&k, &[1, 2, 3]).is_err());
    }

    #[test]
    fn passphrase_length_rules() {
        assert!(validate_passphrase("pendek").is_err());
        assert!(validate_passphrase("cukup-panjang").is_ok());
        assert!(validate_passphrase(&"x".repeat(300)).is_err());
    }
}
