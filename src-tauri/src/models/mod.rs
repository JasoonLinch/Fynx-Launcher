//! Model data yang dikirim ke / diterima dari frontend.

pub mod account;
pub mod game;
pub mod instance;
pub mod target;
pub mod validate;

use serde::{Deserialize, Serialize};

/// Cara memilih server saat group diluncurkan (spec §7.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinMode {
    /// Semua akun ke server (Job ID) yang sama.
    Same,
    /// Server acak berbeda yang masih punya slot.
    Random,
    /// Server dengan ping terendah.
    Closest,
    /// Tiap akun ke private server miliknya sendiri.
    OwnPrivate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Warna hex, mis. `#30d158`.
    pub color: String,
    /// Kosong = tiap akun memakai target tersimpannya sendiri.
    pub place_id: Option<u64>,
    pub join_mode: JoinMode,
    pub launch_delay_ms: u32,
    pub sort_order: i64,
    /// Anggota, urut sesuai urutan akun.
    pub member_ids: Vec<String>,
}

/// Data dari form group (id kosong = group baru).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupInput {
    pub id: Option<String>,
    pub name: String,
    pub color: String,
    pub place_id: Option<u64>,
    pub join_mode: JoinMode,
    pub launch_delay_ms: u32,
    pub member_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub account_id: String,
    pub game_name: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    /// user_stop | closed | crash | disconnected | relaunch | governor_restart
    pub end_reason: Option<String>,
    pub avg_cpu: Option<f64>,
    pub avg_ram_mb: Option<f64>,
    pub peak_ram_mb: Option<f64>,
}
