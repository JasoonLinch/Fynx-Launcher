//! Panggilan web API Roblox (diverifikasi 2026-12-13 terhadap swagger resmi):
//! - `GET https://users.roblox.com/v1/users/authenticated` → `{ id, name, displayName }`, 401 bila cookie tidak valid.
//! - `GET https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds=…&size=150x150&format=Png`
//!   → `{ data: [{ targetId, state, imageUrl }] }`; hanya `state == "Completed"` yang dipakai.

use reqwest::header::{HeaderValue, COOKIE};
use reqwest::StatusCode;
use serde::Deserialize;
use zeroize::Zeroizing;

use super::cookie::COOKIE_NAME;
use crate::error::{AppError, AppResult};
use crate::net;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: u64,
    pub name: String,
    pub display_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thumb {
    target_id: u64,
    state: String,
    image_url: Option<String>,
}

#[derive(Deserialize)]
struct ThumbPage {
    data: Vec<Thumb>,
}

#[derive(Clone)]
pub struct RobloxApi {
    pub(super) http: reqwest::Client,
}

pub(super) fn net_err(e: reqwest::Error) -> AppError {
    // Pesan reqwest hanya berisi URL (tanpa header), aman untuk ditampilkan.
    if e.is_timeout() {
        AppError::Network("Roblox tidak merespons (timeout)".into())
    } else if e.is_connect() {
        AppError::Network("Tidak bisa terhubung ke Roblox — periksa koneksi internet".into())
    } else {
        AppError::Network(e.without_url().to_string())
    }
}

/// Header Cookie yang ditandai sensitif (tidak ikut tercetak di debug/log).
pub(super) fn cookie_header(cookie: &str) -> AppResult<HeaderValue> {
    let raw = Zeroizing::new(format!("{COOKIE_NAME}={cookie}"));
    let mut v = HeaderValue::from_str(&raw)
        .map_err(|_| AppError::invalid("Cookie berisi karakter tidak valid"))?;
    v.set_sensitive(true);
    Ok(v)
}

impl RobloxApi {
    pub fn new() -> AppResult<Self> {
        Ok(Self {
            http: net::build_client()?,
        })
    }

    /// Validasi cookie. `Err(Unauthorized)` bila Roblox menolak cookie.
    pub async fn authenticated(&self, cookie: &str) -> AppResult<AuthUser> {
        let url = net::parse_allowed("https://users.roblox.com/v1/users/authenticated")?;
        let res = self
            .http
            .get(url)
            .header(COOKIE, cookie_header(cookie)?)
            .send()
            .await
            .map_err(net_err)?;
        match res.status() {
            StatusCode::OK => res.json::<AuthUser>().await.map_err(net_err),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(AppError::Unauthorized),
            StatusCode::TOO_MANY_REQUESTS => Err(AppError::Network(
                "Terlalu banyak permintaan ke Roblox, coba lagi sebentar".into(),
            )),
            s => Err(AppError::Network(format!(
                "Roblox membalas HTTP {}",
                s.as_u16()
            ))),
        }
    }

    /// URL avatar headshot 150×150; `None` bila belum siap / diblokir / gagal.
    pub async fn headshot(&self, user_id: u64) -> Option<String> {
        let url = net::parse_allowed(&format!(
            "https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={user_id}&size=150x150&format=Png&isCircular=false"
        ))
        .ok()?;
        let page: ThumbPage = self
            .http
            .get(url)
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        page.data
            .into_iter()
            .find(|t| t.target_id == user_id && t.state == "Completed")
            .and_then(|t| t.image_url)
            // Simpan hanya URL yang lolos allowlist (CSP img-src juga membatasi rbxcdn).
            .filter(|u| url::Url::parse(u).is_ok_and(|u| net::url_allowed(&u)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_documented_shapes() {
        let u: AuthUser = serde_json::from_str(
            r#"{"id":1,"name":"Roblox","displayName":"Roblox"}"#,
        )
        .unwrap_or(AuthUser {
            id: 0,
            name: String::new(),
            display_name: String::new(),
        });
        assert_eq!((u.id, u.name.as_str()), (1, "Roblox"));
        let p: ThumbPage = serde_json::from_str(
            r#"{"data":[{"targetId":1,"state":"Completed","imageUrl":"https://tr.rbxcdn.com/x/150/150/AvatarHeadshot/Png/noFilter","version":"TN3"}]}"#,
        )
        .unwrap_or(ThumbPage { data: vec![] });
        assert_eq!(p.data.len(), 1);
        assert_eq!(p.data.first().map(|t| t.state.as_str()), Some("Completed"));
    }

    #[test]
    fn cookie_header_is_sensitive() {
        let h = cookie_header("abc").ok();
        assert!(h.is_some_and(|h| h.is_sensitive()));
        assert!(cookie_header("a\nb").is_err());
    }

    /// Tes jaringan nyata (manual): `cargo test -- --ignored roblox_live`.
    #[test]
    #[ignore = "butuh internet"]
    fn roblox_live() {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            panic!("runtime")
        };
        let Ok(api) = RobloxApi::new() else {
            panic!("client")
        };
        rt.block_on(async {
            let fake = format!("_|WARNING:-DO-NOT-SHARE-THIS.|_{}", "0".repeat(120));
            assert!(matches!(
                api.authenticated(&fake).await,
                Err(AppError::Unauthorized)
            ));
            let url = api.headshot(1).await.unwrap_or_default();
            assert!(
                url.starts_with("https://") && url.contains("rbxcdn.com"),
                "{url}"
            );
        });
    }
}
