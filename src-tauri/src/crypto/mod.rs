//! Enkripsi cookie: DPAPI (default) atau passphrase (AES-256-GCM + Argon2id).

pub mod aead;
pub mod dpapi;
pub mod vault;
