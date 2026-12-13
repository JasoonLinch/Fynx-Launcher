//! Model halaman Games & server (spec §7.9, §7.10).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    Playing,
    Rated,
    Earning,
}

impl ChartKind {
    /// `sortId` explore API (diverifikasi 2026-12-13).
    pub fn sort_id(self) -> &'static str {
        match self {
            ChartKind::Playing => "top-playing-now",
            ChartKind::Rated => "top-rated",
            ChartKind::Earning => "top-earning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    pub universe_id: u64,
    pub place_id: u64,
    pub name: String,
    pub playing: u64,
    pub up_votes: u64,
    pub down_votes: u64,
    pub icon_url: Option<String>,
    pub creator: Option<String>,
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartPage {
    pub games: Vec<GameSummary>,
    /// Explore API mengembalikan satu halaman penuh; disediakan untuk kontrak IPC.
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDetail {
    pub universe_id: u64,
    pub place_id: u64,
    pub name: String,
    pub description: String,
    pub creator: String,
    pub playing: u64,
    pub visits: u64,
    pub max_players: u32,
    pub favorited_count: u64,
    pub up_votes: u64,
    pub down_votes: u64,
    pub icon_url: Option<String>,
    pub thumbnails: Vec<String>,
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Job ID.
    pub id: String,
    pub playing: u32,
    pub max_players: u32,
    pub ping: Option<u32>,
    pub fps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerPage {
    pub servers: Vec<ServerInfo>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateServer {
    /// Job ID (kosong bila server belum berjalan).
    pub id: Option<String>,
    pub vip_server_id: u64,
    pub name: String,
    pub owner_id: Option<u64>,
    pub owner_name: Option<String>,
    pub playing: u32,
    pub max_players: u32,
    /// Kode masuk server (dipakai untuk join; jangan di-log).
    pub access_code: Option<String>,
    /// Akun yang memiliki server ini.
    pub owned: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateServerOffer {
    /// Harga Robux; `None` = game tidak menjual private server.
    pub price: Option<u32>,
}
