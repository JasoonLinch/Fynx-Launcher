//! Import akun dari Vanta Manager / MultiRoblox (data milik user sendiri, spec §7.11).
//!
//! File: `%APPDATA%\multiroblox\accounts.json` — array akun JSON dengan field `cookie`.
//! - `safe2:<base64>` = blob DPAPI (CurrentUser, tanpa entropy) → `CryptUnprotectData`.
//! - Cookie polos (`_|WARNING…`) diterima apa adanya.
//! - Format lain dianggap terkunci passphrase Vanta.
//!
//! File Vanta hanya dibaca, tidak pernah diubah.

use std::path::PathBuf;

use base64::Engine;
use serde_json::Value;
use zeroize::Zeroizing;

use crate::crypto::dpapi;
use crate::error::{AppError, AppResult};
use crate::roblox::cookie;

const SAFE2: &str = "safe2:";
const MAX_FILE_BYTES: u64 = 8 * 1024 * 1024;

pub enum VantaCookie {
    Ready(Zeroizing<String>),
    /// Terenkripsi dengan passphrase Vanta → user harus mematikannya dulu.
    Locked,
    Unreadable(String),
}

pub struct VantaEntry {
    pub index: usize,
    /// Nama dari file Vanta (bila ada) — hanya untuk tampilan bila cookie tidak terbaca.
    pub hint: Option<String>,
    pub cookie: VantaCookie,
}

pub fn default_path() -> AppResult<PathBuf> {
    let appdata = std::env::var_os("APPDATA")
        .ok_or_else(|| AppError::invalid("%APPDATA% tidak ditemukan"))?;
    Ok(PathBuf::from(appdata)
        .join("multiroblox")
        .join("accounts.json"))
}

pub fn read_file(path: &std::path::Path) -> AppResult<String> {
    let meta = std::fs::metadata(path).map_err(|_| {
        AppError::invalid(
            "File akun Vanta Manager tidak ditemukan (%APPDATA%\\multiroblox\\accounts.json)",
        )
    })?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(AppError::invalid("File akun Vanta terlalu besar"));
    }
    std::fs::read_to_string(path)
        .map_err(|e| AppError::invalid(format!("Gagal membaca file Vanta: {e}")))
}

fn decode_safe2(payload: &str) -> VantaCookie {
    let b64 = base64::engine::general_purpose::STANDARD;
    let bytes = match b64.decode(payload.trim()) {
        Ok(b) => Zeroizing::new(b),
        Err(_) => return VantaCookie::Unreadable("Format safe2 rusak (base64)".into()),
    };
    let plain = match dpapi::unprotect(&bytes, &[]) {
        Ok(p) => p,
        Err(_) => {
            return VantaCookie::Unreadable(
                "Tidak bisa didekripsi — file berasal dari user Windows atau PC lain".into(),
            )
        }
    };
    match std::str::from_utf8(&plain).ok().map(cookie::normalize) {
        Some(Ok(c)) => VantaCookie::Ready(c),
        _ => VantaCookie::Unreadable("Isi cookie tidak valid".into()),
    }
}

pub fn decode_cookie(raw: &str) -> VantaCookie {
    let raw = raw.trim();
    if let Some(payload) = raw.strip_prefix(SAFE2) {
        return decode_safe2(payload);
    }
    match cookie::normalize(raw) {
        Ok(c) => VantaCookie::Ready(c),
        Err(_) => VantaCookie::Locked,
    }
}

fn hint(obj: &serde_json::Map<String, Value>) -> Option<String> {
    ["username", "Username", "name", "Name", "alias", "Alias"]
        .iter()
        .find_map(|k| obj.get(*k).and_then(Value::as_str))
        .map(|s| s.chars().take(40).collect())
}

/// Parse isi file. Menerima array akun atau objek `{ "accounts": [...] }`.
pub fn parse(json: &str) -> AppResult<Vec<VantaEntry>> {
    let root: Value = serde_json::from_str(json)
        .map_err(|_| AppError::invalid("File akun Vanta bukan JSON yang valid"))?;
    let list = match &root {
        Value::Array(a) => a,
        Value::Object(o) => o
            .get("accounts")
            .and_then(Value::as_array)
            .ok_or_else(|| AppError::invalid("Struktur file Vanta tidak dikenali"))?,
        _ => return Err(AppError::invalid("Struktur file Vanta tidak dikenali")),
    };
    Ok(list
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let obj = item.as_object()?;
            let raw = ["cookie", "Cookie"]
                .iter()
                .find_map(|k| obj.get(*k).and_then(Value::as_str));
            Some(VantaEntry {
                index,
                hint: hint(obj),
                cookie: match raw {
                    Some(r) => decode_cookie(r),
                    None => VantaCookie::Unreadable("Tidak ada field cookie".into()),
                },
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cookie(tag: &str) -> String {
        format!("_|WARNING:-DO-NOT-SHARE-THIS.--Sharing-this-will-allow-someone-to-log-in-as-you.|_{tag}{}", "Z9".repeat(60))
    }

    fn safe2(plain: &str) -> String {
        let blob = dpapi::protect(plain.as_bytes(), &[]).unwrap_or_default();
        format!(
            "safe2:{}",
            base64::engine::general_purpose::STANDARD.encode(blob)
        )
    }

    fn ready(c: &VantaCookie) -> Option<String> {
        match c {
            VantaCookie::Ready(z) => Some(z.to_string()),
            _ => None,
        }
    }

    #[test]
    fn decodes_safe2_dpapi_blob() {
        let c = sample_cookie("A");
        assert_eq!(ready(&decode_cookie(&safe2(&c))), Some(c));
    }

    #[test]
    fn accepts_plain_cookie() {
        let c = sample_cookie("B");
        assert_eq!(ready(&decode_cookie(&c)), Some(c));
    }

    #[test]
    fn unknown_format_is_locked() {
        assert!(matches!(decode_cookie("enc3:QUJD"), VantaCookie::Locked));
    }

    #[test]
    fn broken_safe2_is_unreadable() {
        assert!(matches!(
            decode_cookie("safe2:@@@"),
            VantaCookie::Unreadable(_)
        ));
        let other = format!(
            "safe2:{}",
            base64::engine::general_purpose::STANDARD.encode(b"bukan dpapi")
        );
        assert!(matches!(decode_cookie(&other), VantaCookie::Unreadable(_)));
    }

    #[test]
    fn parses_array_and_wrapped_object() {
        let c = sample_cookie("C");
        let arr = serde_json::json!([
            { "username": "Satu", "cookie": safe2(&c) },
            { "username": "Dua", "cookie": "enc3:xyz" },
            { "username": "Tiga" },
            "bukan objek"
        ])
        .to_string();
        let entries = parse(&arr).unwrap_or_default();
        assert_eq!(entries.len(), 3);
        assert_eq!(
            entries.first().and_then(|e| ready(&e.cookie)),
            Some(c.clone())
        );
        assert!(matches!(
            entries.get(1).map(|e| &e.cookie),
            Some(VantaCookie::Locked)
        ));
        assert!(matches!(
            entries.get(2).map(|e| &e.cookie),
            Some(VantaCookie::Unreadable(_))
        ));
        assert_eq!(
            entries.get(1).and_then(|e| e.hint.clone()).as_deref(),
            Some("Dua")
        );

        let wrapped = serde_json::json!({ "accounts": [{ "cookie": c }] }).to_string();
        assert_eq!(parse(&wrapped).map(|v| v.len()).ok(), Some(1));
    }

    #[test]
    fn rejects_non_json() {
        assert!(parse("bukan json").is_err());
        assert!(parse("42").is_err());
    }
}
