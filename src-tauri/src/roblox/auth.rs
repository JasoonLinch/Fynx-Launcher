//! Tiket autentikasi launch, versi live client, dan resolve share link (spec §7.1, §7.4, §7.5).
//!
//! Diverifikasi 2026-12-13:
//! - `POST https://auth.roblox.com/v1/authentication-ticket` tanpa/dengan cookie salah → 401
//!   (`code 9002 "User is not authenticated"`). Dengan cookie valid tanpa CSRF → 403 berisi
//!   header `x-csrf-token`; ulangi dengan token → header `rbx-authentication-ticket`.
//! - `GET https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer` →
//!   `{version, clientVersionUpload, bootstrapperVersion}`.
//! - `POST https://apis.roblox.com/sharelinks/v1/resolve-link` butuh cookie + CSRF
//!   (tanpa token → 403 "XSRF token invalid"). Bentuk respons sukses belum bisa diverifikasi
//!   tanpa akun, jadi parser dibuat toleran.

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE, REFERER};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::Deserialize;
use zeroize::Zeroizing;

use super::api::{cookie_header, net_err, RobloxApi};
use crate::error::{AppError, AppResult};
use crate::net;

const MAX_ATTEMPTS: u32 = 3;
const CSRF: &str = "x-csrf-token";

/// Status yang layak dicoba ulang (rate limit / gangguan server).
pub fn should_retry(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

/// Backoff eksponensial: 1 dtk, 2 dtk, 4 dtk … (maks 8 dtk).
pub fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(1u64 << attempt.min(3))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientVersion {
    pub client_version_upload: String,
}

/// Hasil resolve share link tipe Server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedShare {
    pub place_id: u64,
    pub link_code: String,
}

/// Cari `placeId` + `linkCode` di respons resolve-link (toleran terhadap bentuk).
pub fn parse_share_response(v: &serde_json::Value) -> Option<ResolvedShare> {
    let data = v.get("privateServerInviteData")?;
    let place_id = data.get("placeId").and_then(|p| {
        p.as_u64()
            .or_else(|| p.as_str().and_then(|s| s.parse().ok()))
    })?;
    let link_code = data.get("linkCode").and_then(|c| match c {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    })?;
    (!link_code.is_empty()).then_some(ResolvedShare {
        place_id,
        link_code,
    })
}

fn csrf_from(res: &Response) -> Option<HeaderValue> {
    res.headers().get(CSRF).cloned()
}

impl RobloxApi {
    /// Kirim POST ber-cookie dengan penanganan CSRF + retry/backoff.
    pub(super) async fn post_authed(
        &self,
        url: &str,
        cookie: &str,
        body: serde_json::Value,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> AppResult<Response> {
        self.send_authed(Method::POST, url, cookie, body, cancelled)
            .await
    }

    /// Request ber-cookie yang mengubah data (POST/PATCH): CSRF + retry/backoff.
    pub(super) async fn send_authed(
        &self,
        method: Method,
        url: &str,
        cookie: &str,
        body: serde_json::Value,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> AppResult<Response> {
        let url = net::parse_allowed(url)?;
        let mut csrf: Option<HeaderValue> = None;
        let mut attempt = 0u32;
        loop {
            if cancelled() {
                return Err(AppError::invalid("Launch dibatalkan"));
            }
            let mut headers = HeaderMap::new();
            headers.insert(REFERER, HeaderValue::from_static("https://www.roblox.com/"));
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
            if let Some(t) = &csrf {
                headers.insert(CSRF, t.clone());
            }
            let req: RequestBuilder = self
                .http
                .request(method.clone(), url.clone())
                .headers(headers)
                .header(reqwest::header::COOKIE, cookie_header(cookie)?)
                .json(&body);
            let res = req.send().await.map_err(net_err);
            let res = match res {
                Ok(r) => r,
                Err(e) if attempt + 1 < MAX_ATTEMPTS => {
                    tracing::warn!(attempt, "request Roblox gagal, mencoba lagi");
                    tokio::time::sleep(backoff(attempt)).await;
                    attempt += 1;
                    let _ = e;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let status = res.status();
            if status == StatusCode::FORBIDDEN {
                if let Some(t) = csrf_from(&res) {
                    if csrf.as_ref() != Some(&t) {
                        csrf = Some(t);
                        continue; // token baru: ulangi segera (tidak dihitung sebagai percobaan)
                    }
                }
            }
            if status == StatusCode::UNAUTHORIZED {
                return Err(AppError::Unauthorized);
            }
            if should_retry(status) && attempt + 1 < MAX_ATTEMPTS {
                tracing::warn!(status = status.as_u16(), attempt, "Roblox sibuk, backoff");
                tokio::time::sleep(backoff(attempt)).await;
                attempt += 1;
                continue;
            }
            return Ok(res);
        }
    }

    /// Tiket autentikasi sekali-pakai untuk launch. Jangan pernah di-log.
    pub async fn auth_ticket(
        &self,
        cookie: &str,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> AppResult<Zeroizing<String>> {
        let res = self
            .post_authed(
                "https://auth.roblox.com/v1/authentication-ticket",
                cookie,
                serde_json::json!({}),
                cancelled,
            )
            .await?;
        let status = res.status();
        let ticket = res
            .headers()
            .get("rbx-authentication-ticket")
            .and_then(|v| v.to_str().ok())
            .filter(|t| !t.is_empty())
            .map(|t| Zeroizing::new(t.to_owned()));
        match ticket {
            Some(t) if status.is_success() => Ok(t),
            _ if status == StatusCode::TOO_MANY_REQUESTS => Err(AppError::Network(
                "Roblox membatasi permintaan tiket, coba lagi sebentar".into(),
            )),
            _ => Err(AppError::Network(format!(
                "Gagal mengambil tiket launch (HTTP {})",
                status.as_u16()
            ))),
        }
    }

    /// Resolve `roblox.com/share?code=…&type=Server` → place + linkCode private server.
    pub async fn resolve_share(&self, cookie: &str, code: &str) -> AppResult<ResolvedShare> {
        let res = self
            .post_authed(
                "https://apis.roblox.com/sharelinks/v1/resolve-link",
                cookie,
                serde_json::json!({ "linkId": code, "linkType": "Server" }),
                &|| false,
            )
            .await?;
        if !res.status().is_success() {
            return Err(AppError::invalid(format!(
                "Link share tidak bisa dibuka (HTTP {})",
                res.status().as_u16()
            )));
        }
        let v: serde_json::Value = res.json().await.map_err(net_err)?;
        parse_share_response(&v).ok_or_else(|| {
            AppError::invalid("Link share bukan private server yang valid / sudah kedaluwarsa")
        })
    }

    pub async fn client_version(&self) -> AppResult<ClientVersion> {
        let url = net::parse_allowed(
            "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer",
        )?;
        let res = self.http.get(url).send().await.map_err(net_err)?;
        res.error_for_status()
            .map_err(net_err)?
            .json()
            .await
            .map_err(net_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_policy() {
        assert!(should_retry(StatusCode::TOO_MANY_REQUESTS));
        assert!(should_retry(StatusCode::BAD_GATEWAY));
        assert!(should_retry(StatusCode::SERVICE_UNAVAILABLE));
        assert!(!should_retry(StatusCode::FORBIDDEN));
        assert!(!should_retry(StatusCode::UNAUTHORIZED));
        assert!(!should_retry(StatusCode::OK));
        assert_eq!(backoff(0), Duration::from_secs(1));
        assert_eq!(backoff(2), Duration::from_secs(4));
        assert_eq!(backoff(9), Duration::from_secs(8));
    }

    #[test]
    fn share_response_parsing() {
        let ok = serde_json::json!({"privateServerInviteData": {"status": "Valid", "placeId": 920587237, "linkCode": "4567"}});
        assert_eq!(
            parse_share_response(&ok),
            Some(ResolvedShare {
                place_id: 920587237,
                link_code: "4567".into()
            })
        );
        let num = serde_json::json!({"privateServerInviteData": {"placeId": "12", "linkCode": 99}});
        assert_eq!(
            parse_share_response(&num),
            Some(ResolvedShare {
                place_id: 12,
                link_code: "99".into()
            })
        );
        assert!(parse_share_response(&serde_json::json!({"experienceInviteData": {}})).is_none());
        assert!(parse_share_response(
            &serde_json::json!({"privateServerInviteData": {"placeId": 1, "linkCode": ""}})
        )
        .is_none());
    }

    #[test]
    #[ignore = "butuh internet"]
    fn live_client_version_and_unauthorized_ticket() {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            panic!("rt")
        };
        let Ok(api) = RobloxApi::new() else {
            panic!("api")
        };
        rt.block_on(async {
            let v = api.client_version().await;
            assert!(v.is_ok_and(|v| v.client_version_upload.starts_with("version-")));
            let fake = format!("_|WARNING:-DO-NOT-SHARE-THIS.|_{}", "0".repeat(120));
            assert!(matches!(
                api.auth_ticket(&fake, &|| false).await,
                Err(AppError::Unauthorized)
            ));
        });
    }
}
