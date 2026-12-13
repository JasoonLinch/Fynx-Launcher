//! Server publik, private server, dan presence (spec §7.9).
//!
//! Diverifikasi 2026-12-13:
//! - `GET games.roblox.com/v1/games/{placeId}/servers/Public?limit=(10|25|50|100)&cursor=&excludeFullGames=true`
//!   (publik) → `{ nextPageCursor, data[] { id, maxPlayers, playing, fps, ping } }`.
//! - `GET games.roblox.com/v1/games/{placeId}/private-servers` (cookie; tanpa cookie → 401
//!   "Authentication token is missing") → `data[] { id, maxPlayers, playing, name, vipServerId,
//!   accessCode, owner }` (referensi resmi create.roblox.com).
//! - `POST games.roblox.com/v1/games/vip-servers/{universeId}` (cookie + CSRF) body
//!   `{ name, expectedPrice, isPurchaseConfirmed, idempotencyKey }` (referensi resmi).
//! - `PATCH games.roblox.com/v1/vip-servers/{id}` body `{ name, active }` (referensi resmi).
//! - `POST presence.roblox.com/v1/presence/users` body `{ userIds }` → `userPresences[]
//!   { userPresenceType, placeId, gameId }` (referensi resmi). Apakah `gameId` terlihat saat
//!   akun menanyakan dirinya sendiri belum bisa diuji tanpa cookie → ada cadangan di group launch.
//! - Harga private server tidak ada di API publik; halaman game resmi memuat atribut
//!   `data-private-server-price="…"` (mis. 200; 0 = gratis).
//! - Client Roblox 0.750 menyusun `PlaceLauncher.ashx?request=RequestPrivateGame&…&accessCode=`.
//!   Batas panjang nama private server tidak terdokumentasi; spec menetapkan 50 karakter.

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use super::api::{cookie_header, net_err, RobloxApi};
use crate::error::{AppError, AppResult};
use crate::models::game::{PrivateServer, PrivateServerOffer, ServerInfo, ServerPage};
use crate::net;

pub const PRIVATE_NAME_MAX: usize = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiServer {
    id: Option<String>,
    #[serde(default)]
    max_players: u32,
    #[serde(default)]
    playing: u32,
    ping: Option<f64>,
    fps: Option<f64>,
    #[serde(default)]
    name: Option<String>,
    vip_server_id: Option<u64>,
    access_code: Option<String>,
    owner: Option<Owner>,
}

#[derive(Deserialize)]
struct Owner {
    id: Option<u64>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServerList {
    #[serde(default)]
    data: Vec<ApiServer>,
    next_page_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Presence {
    user_id: u64,
    #[serde(default)]
    user_presence_type: u8,
    place_id: Option<u64>,
    game_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PresencePage {
    #[serde(default)]
    user_presences: Vec<Presence>,
}

#[derive(Deserialize)]
struct ApiErrors {
    #[serde(default)]
    errors: Vec<ApiErrorItem>,
}

#[derive(Deserialize)]
struct ApiErrorItem {
    #[serde(default)]
    message: String,
}

fn to_private(s: ApiServer, me: u64) -> Option<PrivateServer> {
    let owner_id = s.owner.as_ref().and_then(|o| o.id);
    Some(PrivateServer {
        id: s.id.filter(|i| !i.is_empty()),
        vip_server_id: s.vip_server_id?,
        name: s.name.unwrap_or_default(),
        owner_name: s.owner.and_then(|o| o.name),
        owner_id,
        playing: s.playing,
        max_players: s.max_players,
        access_code: s.access_code.filter(|c| !c.is_empty()),
        owned: owner_id == Some(me),
    })
}

/// Ambil `data-private-server-price="N"` dari HTML halaman game.
pub fn parse_offer_price(html: &str) -> Option<u32> {
    let key = "data-private-server-price=\"";
    let start = html.find(key)? + key.len();
    let rest = &html[start..];
    let end = rest.find('"')?;
    rest[..end].trim().parse().ok()
}

/// Nama private server: dipangkas, tidak kosong, maks 50 karakter.
pub fn clean_private_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(AppError::invalid("Nama private server tidak boleh kosong"));
    }
    if n.chars().count() > PRIVATE_NAME_MAX {
        return Err(AppError::invalid(format!(
            "Nama private server maksimal {PRIVATE_NAME_MAX} karakter"
        )));
    }
    Ok(n.to_string())
}

async fn api_error(res: reqwest::Response, what: &str) -> AppError {
    let status = res.status().as_u16();
    let msg = res
        .json::<ApiErrors>()
        .await
        .ok()
        .and_then(|e| e.errors.into_iter().next())
        .map(|e| e.message)
        .filter(|m| !m.is_empty());
    AppError::invalid(match msg {
        Some(m) => format!("{what}: {m}"),
        None => format!("{what} (HTTP {status})"),
    })
}

impl RobloxApi {
    /// GET JSON ber-cookie.
    async fn get_authed<T: DeserializeOwned>(&self, url: &str, cookie: &str) -> AppResult<T> {
        let url = net::parse_allowed(url)?;
        let res = self
            .http
            .get(url)
            .header(reqwest::header::COOKIE, cookie_header(cookie)?)
            .send()
            .await
            .map_err(net_err)?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(AppError::Unauthorized);
        }
        if !res.status().is_success() {
            return Err(api_error(res, "Roblox menolak permintaan").await);
        }
        res.json().await.map_err(net_err)
    }

    pub async fn public_servers(
        &self,
        place_id: u64,
        cursor: Option<&str>,
        limit: u32,
    ) -> AppResult<ServerPage> {
        let limit = [10, 25, 50, 100]
            .into_iter()
            .find(|l| *l >= limit)
            .unwrap_or(100);
        let mut url = url::Url::parse(&format!(
            "https://games.roblox.com/v1/games/{place_id}/servers/Public"
        ))
        .map_err(|e| AppError::invalid(e.to_string()))?;
        {
            let mut q = url.query_pairs_mut();
            q.append_pair("limit", &limit.to_string());
            q.append_pair("excludeFullGames", "true");
            if let Some(c) = cursor.filter(|c| !c.is_empty()) {
                q.append_pair("cursor", c);
            }
        }
        let list: ServerList = self.get_public(url.as_str()).await?;
        Ok(ServerPage {
            servers: list
                .data
                .into_iter()
                .filter_map(|s| {
                    Some(ServerInfo {
                        id: s.id?,
                        playing: s.playing,
                        max_players: s.max_players,
                        ping: s.ping.map(|p| p.round() as u32),
                        fps: s.fps,
                    })
                })
                .collect(),
            next_cursor: list.next_page_cursor,
        })
    }

    /// Private server sebuah place yang bisa dimasuki akun ini (`me` = user id akun).
    pub async fn private_servers(
        &self,
        cookie: &str,
        place_id: u64,
        me: u64,
    ) -> AppResult<Vec<PrivateServer>> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        // Maks 5 halaman agar tidak berputar terlalu lama.
        for _ in 0..5 {
            let mut url = format!("https://games.roblox.com/v1/games/{place_id}/private-servers");
            if let Some(c) = &cursor {
                url.push_str(&format!("?cursor={}", urlencode(c)));
            }
            let list: ServerList = self.get_authed(&url, cookie).await?;
            out.extend(list.data.into_iter().filter_map(|s| to_private(s, me)));
            match list.next_page_cursor {
                Some(c) if !c.is_empty() => cursor = Some(c),
                _ => break,
            }
        }
        Ok(out)
    }

    /// Harga private server dari halaman game resmi. `None` = tidak dijual.
    pub async fn private_server_offer(&self, place_id: u64) -> AppResult<PrivateServerOffer> {
        let url = net::parse_allowed(&format!("https://www.roblox.com/games/{place_id}"))?;
        let html = self
            .http
            .get(url)
            .send()
            .await
            .map_err(net_err)?
            .text()
            .await
            .map_err(net_err)?;
        Ok(PrivateServerOffer {
            price: parse_offer_price(&html),
        })
    }

    /// Beli/buat private server. `expected_price` dikirim agar Roblox menolak bila harga berubah.
    pub async fn buy_private_server(
        &self,
        cookie: &str,
        universe_id: u64,
        name: &str,
        expected_price: u32,
        me: u64,
    ) -> AppResult<PrivateServer> {
        let name = clean_private_name(name)?;
        let res = self
            .send_authed(
                Method::POST,
                &format!("https://games.roblox.com/v1/games/vip-servers/{universe_id}"),
                cookie,
                serde_json::json!({
                    "name": name,
                    "expectedPrice": expected_price,
                    "isPurchaseConfirmed": true,
                    "idempotencyKey": uuid::Uuid::new_v4().to_string(),
                }),
                &|| false,
            )
            .await?;
        if !res.status().is_success() {
            return Err(api_error(res, "Pembelian private server gagal").await);
        }
        let s: ApiServer = res.json().await.map_err(net_err)?;
        let mut ps = to_private(s, me)
            .ok_or_else(|| AppError::invalid("Respons pembelian tidak dikenali"))?;
        ps.owned = true;
        if ps.name.is_empty() {
            ps.name = name;
        }
        Ok(ps)
    }

    /// Ubah nama dan/atau aktif/nonaktif private server milik akun.
    pub async fn update_private_server(
        &self,
        cookie: &str,
        vip_server_id: u64,
        name: Option<&str>,
        active: Option<bool>,
    ) -> AppResult<()> {
        let mut body = serde_json::Map::new();
        if let Some(n) = name {
            body.insert("name".into(), clean_private_name(n)?.into());
        }
        if let Some(a) = active {
            body.insert("active".into(), a.into());
        }
        if body.is_empty() {
            return Ok(());
        }
        let res = self
            .send_authed(
                Method::PATCH,
                &format!("https://games.roblox.com/v1/vip-servers/{vip_server_id}"),
                cookie,
                serde_json::Value::Object(body),
                &|| false,
            )
            .await?;
        if !res.status().is_success() {
            return Err(api_error(res, "Gagal mengubah private server").await);
        }
        Ok(())
    }

    /// Job ID tempat akun ini sedang bermain (`None` bila tidak di game / tidak terlihat).
    pub async fn current_job(
        &self,
        cookie: &str,
        user_id: u64,
    ) -> AppResult<Option<(u64, String)>> {
        let res = self
            .post_authed(
                "https://presence.roblox.com/v1/presence/users",
                cookie,
                serde_json::json!({ "userIds": [user_id] }),
                &|| false,
            )
            .await?;
        if !res.status().is_success() {
            return Err(api_error(res, "Presence tidak tersedia").await);
        }
        let page: PresencePage = res.json().await.map_err(net_err)?;
        Ok(page
            .user_presences
            .into_iter()
            .find(|p| p.user_id == user_id && p.user_presence_type == 2)
            .and_then(|p| Some((p.place_id?, p.game_id.filter(|g| !g.is_empty())?))))
    }
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offer_price_from_html() {
        let html = r#"<div id="x" data-private-server-limit="2" data-private-server-price="200" data-x="1">"#;
        assert_eq!(parse_offer_price(html), Some(200));
        assert_eq!(
            parse_offer_price(r#"data-private-server-price="0""#),
            Some(0)
        );
        assert_eq!(parse_offer_price("<html></html>"), None);
        assert_eq!(parse_offer_price(r#"data-private-server-price="""#), None);
    }

    #[test]
    fn private_name_rules() {
        assert_eq!(
            clean_private_name("  Farm 1 ").ok().as_deref(),
            Some("Farm 1")
        );
        assert!(clean_private_name("   ").is_err());
        assert!(clean_private_name(&"x".repeat(51)).is_err());
        assert!(clean_private_name(&"é".repeat(50)).is_ok());
    }

    #[test]
    fn parses_private_list() {
        let list: ServerList = serde_json::from_str(
            r#"{"data":[{"id":"job-1","maxPlayers":12,"playing":1,"name":"Mine","vipServerId":77,"accessCode":"abc","owner":{"id":5,"name":"me"}},{"id":null,"name":"NoVip"}],"nextPageCursor":null}"#,
        )
        .unwrap_or(ServerList { data: vec![], next_page_cursor: None });
        let ps: Vec<PrivateServer> = list
            .data
            .into_iter()
            .filter_map(|s| to_private(s, 5))
            .collect();
        assert_eq!(ps.len(), 1);
        assert!(ps[0].owned);
        assert_eq!(ps[0].access_code.as_deref(), Some("abc"));
    }

    #[test]
    fn presence_in_game_only() {
        let page: PresencePage = serde_json::from_str(
            r#"{"userPresences":[{"userPresenceType":2,"userId":9,"placeId":1,"gameId":"g-1","rootPlaceId":1}]}"#,
        )
        .unwrap_or(PresencePage { user_presences: vec![] });
        let p = &page.user_presences[0];
        assert_eq!(
            (p.user_id, p.user_presence_type, p.game_id.as_deref()),
            (9, 2, Some("g-1"))
        );
    }
}
