//! Chart, pencarian, dan detail game (spec §7.10). Diverifikasi langsung 2026-12-13:
//! - `GET apis.roblox.com/explore-api/v1/get-sort-content?sessionId&sortId&device=computer&country=all`
//!   → `games[] { universeId, rootPlaceId, name, playerCount, totalUpVotes, totalDownVotes }`.
//!   `sortId` yang tersedia: top-playing-now, top-rated, top-earning (dan lainnya).
//! - `GET apis.roblox.com/search-api/omni-search?searchQuery&sessionId&pageType=all`
//!   → `searchResults[] { contentGroupType: "Game", contents[] { …sama…, creatorName } }`.
//! - `GET apis.roblox.com/universes/v1/places/{placeId}/universe` → `{ universeId }`.
//! - `GET games.roblox.com/v1/games?universeIds=` → `data[] { name, description, creator{name},
//!   playing, visits, maxPlayers, favoritedCount, rootPlaceId }`.
//! - `GET games.roblox.com/v1/games/votes?universeIds=` → `data[] { id, upVotes, downVotes }`.
//! - `GET thumbnails.roblox.com/v1/games/icons?universeIds=&size=150x150&format=Png` dan
//!   `/v1/games/multiget/thumbnails?universeIds=&size=768x432&format=Png&countPerUniverse=`.
//!
//! Semua endpoint di atas publik (tanpa cookie).

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::Deserialize;

use super::api::{net_err, RobloxApi};
use crate::error::{AppError, AppResult};
use crate::models::game::{ChartKind, ChartPage, GameDetail, GameSummary};
use crate::net;

/// Batas id per request thumbnails/games (dibagi per 50 agar aman).
const BATCH: usize = 50;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ApiGame {
    universe_id: u64,
    root_place_id: u64,
    name: String,
    #[serde(default)]
    player_count: u64,
    #[serde(default)]
    total_up_votes: u64,
    #[serde(default)]
    total_down_votes: u64,
    #[serde(default)]
    creator_name: Option<String>,
}

impl From<ApiGame> for GameSummary {
    fn from(g: ApiGame) -> Self {
        Self {
            universe_id: g.universe_id,
            place_id: g.root_place_id,
            name: g.name,
            playing: g.player_count,
            up_votes: g.total_up_votes,
            down_votes: g.total_down_votes,
            icon_url: None,
            creator: g.creator_name,
            favorite: false,
        }
    }
}

#[derive(Deserialize)]
struct SortContent {
    #[serde(default)]
    games: Vec<ApiGame>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchGroup {
    content_group_type: String,
    #[serde(default)]
    contents: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchPage {
    #[serde(default)]
    search_results: Vec<SearchGroup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UniverseOf {
    universe_id: Option<u64>,
}

#[derive(Deserialize)]
struct Creator {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameInfo {
    root_place_id: u64,
    name: String,
    #[serde(default)]
    description: Option<String>,
    creator: Creator,
    #[serde(default)]
    playing: u64,
    #[serde(default)]
    visits: u64,
    #[serde(default)]
    max_players: u32,
    #[serde(default)]
    favorited_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Votes {
    id: u64,
    up_votes: u64,
    down_votes: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thumb {
    target_id: u64,
    state: String,
    image_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UniverseThumbs {
    universe_id: u64,
    #[serde(default)]
    thumbnails: Vec<Thumb>,
}

#[derive(Deserialize)]
struct Data<T> {
    data: Vec<T>,
}

/// Hanya URL gambar di host yang diizinkan (rbxcdn) yang diteruskan ke UI.
fn safe_image(t: Thumb) -> Option<(u64, String)> {
    if t.state != "Completed" {
        return None;
    }
    let u = t.image_url?;
    url::Url::parse(&u)
        .is_ok_and(|p| net::url_allowed(&p))
        .then_some((t.target_id, u))
}

fn session_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl RobloxApi {
    /// GET JSON publik (tanpa cookie).
    pub(crate) async fn get_public<T: DeserializeOwned>(&self, url: &str) -> AppResult<T> {
        let url = net::parse_allowed(url)?;
        let res = self.http.get(url).send().await.map_err(net_err)?;
        let status = res.status();
        if !status.is_success() {
            return Err(AppError::Network(format!(
                "Roblox menolak permintaan (HTTP {})",
                status.as_u16()
            )));
        }
        res.json().await.map_err(net_err)
    }

    pub async fn game_chart(&self, kind: ChartKind) -> AppResult<ChartPage> {
        let page: SortContent = self
            .get_public(&format!(
                "https://apis.roblox.com/explore-api/v1/get-sort-content?sessionId={}&sortId={}&device=computer&country=all",
                session_id(),
                kind.sort_id()
            ))
            .await?;
        let mut games: Vec<GameSummary> = page.games.into_iter().map(Into::into).collect();
        self.fill_icons(&mut games).await;
        Ok(ChartPage {
            games,
            next_cursor: None,
        })
    }

    pub async fn search_games(&self, query: &str) -> AppResult<Vec<GameSummary>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let mut url = url::Url::parse("https://apis.roblox.com/search-api/omni-search")
            .map_err(|e| AppError::invalid(e.to_string()))?;
        url.query_pairs_mut()
            .append_pair("searchQuery", q)
            .append_pair("sessionId", &session_id())
            .append_pair("pageType", "all");
        let page: SearchPage = self.get_public(url.as_str()).await?;
        let mut games: Vec<GameSummary> = page
            .search_results
            .into_iter()
            .filter(|g| g.content_group_type == "Game")
            .flat_map(|g| g.contents)
            .filter_map(|v| serde_json::from_value::<ApiGame>(v).ok())
            .map(Into::into)
            .collect();
        let mut seen = std::collections::HashSet::new();
        games.retain(|g| seen.insert(g.universe_id));
        self.fill_icons(&mut games).await;
        Ok(games)
    }

    pub async fn universe_of(&self, place_id: u64) -> AppResult<u64> {
        let u: UniverseOf = self
            .get_public(&format!(
                "https://apis.roblox.com/universes/v1/places/{place_id}/universe"
            ))
            .await?;
        u.universe_id
            .ok_or_else(|| AppError::invalid("Place tidak ditemukan"))
    }

    pub async fn game_detail(&self, place_id: u64) -> AppResult<GameDetail> {
        let uid = self.universe_of(place_id).await?;
        let info: Data<GameInfo> = self
            .get_public(&format!(
                "https://games.roblox.com/v1/games?universeIds={uid}"
            ))
            .await?;
        let g = info
            .data
            .into_iter()
            .next()
            .ok_or_else(|| AppError::invalid("Game tidak ditemukan"))?;
        let votes = self
            .get_public::<Data<Votes>>(&format!(
                "https://games.roblox.com/v1/games/votes?universeIds={uid}"
            ))
            .await
            .ok()
            .and_then(|v| v.data.into_iter().find(|x| x.id == uid));
        let icon = self.icons(&[uid]).await.remove(&uid);
        let thumbnails = self.thumbnails(uid).await;
        Ok(GameDetail {
            universe_id: uid,
            place_id: g.root_place_id,
            name: g.name,
            description: g.description.unwrap_or_default(),
            creator: g.creator.name,
            playing: g.playing,
            visits: g.visits,
            max_players: g.max_players,
            favorited_count: g.favorited_count,
            up_votes: votes.as_ref().map_or(0, |v| v.up_votes),
            down_votes: votes.as_ref().map_or(0, |v| v.down_votes),
            icon_url: icon,
            thumbnails,
            favorite: false,
        })
    }

    /// Ikon game (universeId → URL). Gagal → peta kosong (UI menampilkan placeholder).
    pub async fn icons(&self, ids: &[u64]) -> HashMap<u64, String> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(BATCH) {
            let list = chunk
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let Ok(page) = self
                .get_public::<Data<Thumb>>(&format!(
                    "https://thumbnails.roblox.com/v1/games/icons?universeIds={list}&size=150x150&format=Png&isCircular=false"
                ))
                .await
            else {
                continue;
            };
            out.extend(page.data.into_iter().filter_map(safe_image));
        }
        out
    }

    async fn thumbnails(&self, uid: u64) -> Vec<String> {
        self.get_public::<Data<UniverseThumbs>>(&format!(
            "https://thumbnails.roblox.com/v1/games/multiget/thumbnails?universeIds={uid}&size=768x432&format=Png&countPerUniverse=5"
        ))
        .await
        .map(|d| {
            d.data
                .into_iter()
                .filter(|u| u.universe_id == uid)
                .flat_map(|u| u.thumbnails)
                .filter_map(safe_image)
                .map(|(_, u)| u)
                .collect()
        })
        .unwrap_or_default()
    }

    async fn fill_icons(&self, games: &mut [GameSummary]) {
        let ids: Vec<u64> = games.iter().map(|g| g.universe_id).collect();
        let icons = self.icons(&ids).await;
        for g in games {
            g.icon_url = icons.get(&g.universe_id).cloned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_verified_shapes() {
        let sort: SortContent = serde_json::from_str(
            r#"{"sortId":"top-playing-now","games":[{"universeId":10,"rootPlaceId":20,"name":"X","playerCount":5,"totalUpVotes":3,"totalDownVotes":1,"isSponsored":false}]}"#,
        )
        .unwrap_or(SortContent { games: vec![] });
        let g: GameSummary = match sort.games.into_iter().next() {
            Some(g) => g.into(),
            None => panic!("sort content"),
        };
        assert_eq!((g.universe_id, g.place_id, g.playing), (10, 20, 5));

        let search: SearchPage = serde_json::from_str(
            r#"{"searchResults":[{"contentGroupType":"Game","contents":[{"universeId":1,"rootPlaceId":2,"name":"A","playerCount":9,"creatorName":"C","contentType":"Game"}]},{"contentGroupType":"Ad","contents":[{}]}]}"#,
        )
        .unwrap_or(SearchPage { search_results: vec![] });
        assert_eq!(search.search_results.len(), 2);

        let thumb = Thumb {
            target_id: 1,
            state: "Completed".into(),
            image_url: Some("https://tr.rbxcdn.com/a/150/150/Image/Png".into()),
        };
        assert!(safe_image(thumb).is_some());
        let evil = Thumb {
            target_id: 1,
            state: "Completed".into(),
            image_url: Some("https://evil.example/a.png".into()),
        };
        assert!(safe_image(evil).is_none());
    }

    /// Uji live terhadap API Roblox publik: `cargo test live_public_game_api -- --ignored`.
    #[test]
    #[ignore = "butuh internet"]
    fn live_public_game_api() {
        let Ok(api) = RobloxApi::new() else {
            panic!("client")
        };
        tauri::async_runtime::block_on(async {
            let chart = api.game_chart(ChartKind::Playing).await;
            let Ok(chart) = chart else {
                panic!("chart: {chart:?}")
            };
            assert!(chart.games.len() > 10);
            assert!(chart.games.iter().filter(|g| g.icon_url.is_some()).count() > 5);
            let found = api.search_games("adopt me").await.unwrap_or_default();
            assert!(found.iter().any(|g| g.place_id == 920587237));
            let d = api.game_detail(920587237).await;
            let Ok(d) = d else { panic!("detail: {d:?}") };
            assert_eq!(d.universe_id, 383310974);
            assert!(d.up_votes > 0 && !d.thumbnails.is_empty());
            let page = api.public_servers(920587237, None, 25).await;
            let Ok(page) = page else {
                panic!("servers: {page:?}")
            };
            assert!(!page.servers.is_empty() && page.next_cursor.is_some());
            let offer = api.private_server_offer(2753915549).await;
            println!("offer: {offer:?}");
        });
    }
}
