//! Command Games & servers (spec §7.9, §7.10, §13).

use tauri::State;

use crate::error::{AppError, AppResult};
use crate::models::game::{
    ChartKind, ChartPage, GameDetail, GameSummary, PrivateServer, PrivateServerOffer, ServerPage,
};
use crate::state::AppState;
use crate::storage::groups::SavedGame;

fn mark_favorites(state: &AppState, games: &mut [GameSummary]) {
    let favs = state
        .db()
        .and_then(|db| db.favorite_place_ids())
        .unwrap_or_default();
    for g in games {
        g.favorite = favs.contains(&g.place_id);
    }
}

#[tauri::command]
pub async fn game_charts(
    state: State<'_, AppState>,
    kind: ChartKind,
    cursor: Option<String>,
) -> AppResult<ChartPage> {
    let _ = cursor; // explore API memberi satu halaman penuh per sort
    let mut page = state.api.game_chart(kind).await?;
    mark_favorites(&state, &mut page.games);
    Ok(page)
}

#[tauri::command]
pub async fn search_games(state: State<'_, AppState>, q: String) -> AppResult<Vec<GameSummary>> {
    if q.chars().count() > 100 {
        return Err(AppError::invalid("Kata kunci terlalu panjang"));
    }
    let mut games = state.api.search_games(&q).await?;
    mark_favorites(&state, &mut games);
    Ok(games)
}

#[tauri::command]
pub async fn game_detail(state: State<'_, AppState>, place_id: u64) -> AppResult<GameDetail> {
    let mut d = state.api.game_detail(place_id).await?;
    let db = state.db()?;
    // Cache nama + ikon (dipakai untuk nama target akun dan daftar favorit).
    db.upsert_game(&SavedGame {
        place_id: d.place_id,
        universe_id: Some(d.universe_id),
        name: d.name.clone(),
        icon_url: d.icon_url.clone(),
    })?;
    d.favorite = db.favorite_place_ids()?.contains(&d.place_id);
    Ok(d)
}

#[tauri::command]
pub fn favorite_games(state: State<'_, AppState>) -> AppResult<Vec<SavedGame>> {
    state.db()?.favorite_games()
}

/// `game` dikirim UI agar game yang belum pernah dibuka tetap bisa difavoritkan.
#[tauri::command]
pub fn set_favorite_game(
    state: State<'_, AppState>,
    place_id: u64,
    fav: bool,
    game: Option<SavedGame>,
) -> AppResult<()> {
    let db = state.db()?;
    if let Some(g) = game {
        if g.place_id != place_id || g.name.trim().is_empty() {
            return Err(AppError::invalid("Data game tidak cocok"));
        }
        db.upsert_game(&g)?;
    }
    db.set_favorite_game(place_id, fav)
}

#[tauri::command]
pub async fn public_servers(
    state: State<'_, AppState>,
    place_id: u64,
    cursor: Option<String>,
) -> AppResult<ServerPage> {
    state
        .api
        .public_servers(place_id, cursor.as_deref(), 25)
        .await
}

#[tauri::command]
pub async fn private_servers(
    state: State<'_, AppState>,
    account_id: String,
    place_id: u64,
) -> AppResult<Vec<PrivateServer>> {
    let me = state.db()?.get_account(&account_id)?.roblox_user_id;
    let cookie = state.cookie(&account_id)?;
    state.api.private_servers(&cookie, place_id, me).await
}

#[tauri::command]
pub async fn private_server_offer(
    state: State<'_, AppState>,
    place_id: u64,
) -> AppResult<PrivateServerOffer> {
    state.api.private_server_offer(place_id).await
}

/// Beli private server memakai Robux akun. UI wajib menampilkan konfirmasi harga + akun dulu.
#[tauri::command]
pub async fn buy_private_server(
    state: State<'_, AppState>,
    account_id: String,
    universe_id: u64,
    name: String,
    expected_price: u32,
) -> AppResult<PrivateServer> {
    let me = state.db()?.get_account(&account_id)?.roblox_user_id;
    let cookie = state.cookie(&account_id)?;
    let ps = state
        .api
        .buy_private_server(&cookie, universe_id, &name, expected_price, me)
        .await?;
    tracing::info!(account = %account_id, universe_id, price = expected_price, "private server dibeli");
    Ok(ps)
}

#[tauri::command]
pub async fn update_private_server(
    state: State<'_, AppState>,
    account_id: String,
    vip_server_id: u64,
    name: Option<String>,
    active: Option<bool>,
) -> AppResult<()> {
    let cookie = state.cookie(&account_id)?;
    state
        .api
        .update_private_server(&cookie, vip_server_id, name.as_deref(), active)
        .await
}
