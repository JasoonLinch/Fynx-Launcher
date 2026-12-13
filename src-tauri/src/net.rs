//! Klien HTTP tunggal dengan allowlist host ketat (spec §6.4).
//!
//! Diizinkan: `roblox.com`, `*.roblox.com`, `rbxcdn.com`, `*.rbxcdn.com` — hanya https.
//! Webhook Discord (Fase 7) punya validator sendiri.

use std::time::Duration;

use url::Url;

use crate::error::{AppError, AppResult};

const ALLOWED_SUFFIXES: &[&str] = &["roblox.com", "rbxcdn.com"];

/// `true` bila host persis domain yang diizinkan atau subdomainnya.
/// `roblox.com.evil.test` dan `evilroblox.com` ditolak.
pub fn host_allowed(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ALLOWED_SUFFIXES.iter().any(|s| {
        host == *s
            || host
                .strip_suffix(s)
                .is_some_and(|prefix| prefix.ends_with('.') && prefix.len() > 1)
    })
}

pub fn url_allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(host_allowed)
}

pub fn parse_allowed(raw: &str) -> AppResult<Url> {
    let url = Url::parse(raw).map_err(|_| AppError::invalid("URL tidak valid"))?;
    if !url_allowed(&url) {
        return Err(AppError::Network(format!(
            "Host tidak diizinkan: {}",
            url.host_str().unwrap_or("?")
        )));
    }
    Ok(url)
}

/// Host webhook Discord yang diterima (spec §6.4).
const WEBHOOK_HOSTS: &[&str] = &[
    "discord.com",
    "discordapp.com",
    "canary.discord.com",
    "ptb.discord.com",
];

/// Validasi ketat URL webhook Discord: https, host persis salah satu di atas, tanpa port /
/// userinfo, path `/api/webhooks/{id angka}/{token}`.
pub fn parse_webhook(raw: &str) -> AppResult<Url> {
    let bad = || AppError::invalid("URL webhook Discord tidak valid");
    let url = Url::parse(raw.trim()).map_err(|_| bad())?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !WEBHOOK_HOSTS.contains(&host.as_str())
    {
        return Err(bad());
    }
    let mut seg = url.path_segments().ok_or_else(bad)?;
    let ok = seg.next() == Some("api")
        && seg.next() == Some("webhooks")
        && seg
            .next()
            .is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        && seg.next().is_some_and(|t| {
            !t.is_empty()
                && t.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        && seg.next().is_none_or(str::is_empty);
    if !ok {
        return Err(bad());
    }
    Ok(url)
}

/// Klien khusus webhook: tanpa redirect (tujuan tidak boleh berubah ke host lain).
pub fn build_webhook_client() -> AppResult<reqwest::Client> {
    install_crypto_provider();
    reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(30))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("FynxLauncher/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AppError::Network(format!("Gagal membuat klien HTTP: {e}")))
}

/// Pasang provider kripto rustls (ring) sekali di awal proses.
pub fn install_crypto_provider() {
    // rustls 0.23.48+ menandai provider ring "deprecated" karena tidak punya key-exchange
    // post-quantum. Alternatifnya (aws-lc-rs) butuh toolchain C/CMake saat build, jadi ring
    // dipilih dengan sadar; TLS 1.2/1.3 klasik tetap aman untuk API Roblox.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    // Gagal hanya bila sudah terpasang — aman diabaikan.
    let _ = provider.install_default();
}

pub fn build_client() -> AppResult<reqwest::Client> {
    install_crypto_provider();
    reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("FynxLauncher/", env!("CARGO_PKG_VERSION")))
        // Redirect hanya diikuti bila tujuan juga lolos allowlist.
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !url_allowed(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| AppError::Network(format!("Gagal membuat klien HTTP: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(s: &str) -> bool {
        Url::parse(s).is_ok_and(|u| url_allowed(&u))
    }

    #[test]
    fn accepts_roblox_hosts() {
        assert!(allowed("https://roblox.com/"));
        assert!(allowed("https://users.roblox.com/v1/users/authenticated"));
        assert!(allowed("https://tr.rbxcdn.com/abc"));
        assert!(allowed("https://WWW.ROBLOX.COM/home"));
        assert!(host_allowed("auth.roblox.com."));
    }

    #[test]
    fn rejects_lookalikes_and_other_hosts() {
        assert!(!allowed("https://roblox.com.evil.test/"));
        assert!(!allowed("https://evilroblox.com/"));
        assert!(!allowed("https://roblox.co/"));
        assert!(!allowed("https://rbxcdn.com.attacker.net/x"));
        assert!(!allowed("https://example.com/?u=https://roblox.com"));
        assert!(!host_allowed(".roblox.com"));
        assert!(!host_allowed(""));
    }

    #[test]
    fn rejects_insecure_or_tricky_urls() {
        assert!(!allowed("http://users.roblox.com/"));
        assert!(!allowed("https://users.roblox.com:8443/"));
        assert!(!allowed("https://user:pw@users.roblox.com/"));
        assert!(!allowed("https://evil.test@users.roblox.com.evil.test/"));
        assert!(parse_allowed("ftp://roblox.com").is_err());
    }

    #[test]
    fn webhook_validation() {
        let ok = [
            "https://discord.com/api/webhooks/123456/abc-DEF_9",
            "https://discordapp.com/api/webhooks/1/t",
            "https://canary.discord.com/api/webhooks/1/t",
            "https://ptb.discord.com/api/webhooks/1/t/",
            "https://DISCORD.com/api/webhooks/1/t?wait=true",
        ];
        for u in ok {
            assert!(parse_webhook(u).is_ok(), "{u}");
        }
        let bad = [
            "https://discord.com.evil.test/api/webhooks/1/t",
            "https://evil.test/api/webhooks/1/t",
            "https://evildiscord.com/api/webhooks/1/t",
            "https://x.discord.com/api/webhooks/1/t",
            "http://discord.com/api/webhooks/1/t",
            "https://discord.com:8443/api/webhooks/1/t",
            "https://user@discord.com/api/webhooks/1/t",
            "https://discord.com/api/webhook/1/t",
            "https://discord.com/api/webhooks/abc/t",
            "https://discord.com/api/webhooks/1/",
            "https://discord.com/api/webhooks/1/t/extra",
            "https://discord.com/api/webhooks/1/t%2F..",
            "discord.com/api/webhooks/1/t",
        ];
        for u in bad {
            assert!(parse_webhook(u).is_err(), "{u}");
        }
    }
}
