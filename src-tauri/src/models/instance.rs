//! Status instance Roblox & payload event (spec §4, §10).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchStage {
    /// Mengambil tiket autentikasi.
    Ticket,
    /// Membuka RobloxPlayerBeta.exe.
    Opening,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInstance {
    pub account_id: String,
    pub pid: u32,
    /// Epoch ms.
    pub started_at: u64,
    pub headless: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchingEvent {
    pub account_id: String,
    pub stage: LaunchStage,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitedEvent {
    pub account_id: String,
    /// user_stop | closed | crash | disconnected | cancelled
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetrics {
    pub cpu: f64,
    pub ram_used_mb: f64,
    pub ram_total_mb: f64,
    /// `None` = counter GPU tidak tersedia (UI: "—").
    pub gpu: Option<f64>,
    pub gpu_mem_mb: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceMetrics {
    pub account_id: String,
    pub pid: u32,
    pub cpu: f64,
    pub ram_mb: f64,
    pub gpu: Option<f64>,
    pub uptime_sec: u64,
    /// CPU cap Governor yang terpasang (%); `None` = tidak dibatasi.
    pub cap_pct: Option<u8>,
    pub headless: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsTick {
    pub ts: u64,
    pub system: SystemMetrics,
    pub instances: Vec<InstanceMetrics>,
}
