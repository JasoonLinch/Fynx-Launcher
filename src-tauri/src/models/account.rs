//! Model akun (DTO ke frontend). Cookie TIDAK pernah ada di struct ini.

use serde::{Deserialize, Deserializer, Serialize};

use super::target::Target;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Default,
    Normal,
    Small,
    Minimized,
    Headless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CpuProfile {
    Performance,
    #[default]
    Balanced,
    Eco,
    Farm,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookieStatus {
    #[default]
    Valid,
    Expired,
}

/// Pengaturan grafik lanjutan per akun. `None` di profil = ikut global.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedGraphics {
    /// 1, 2, 4, atau 8 (x1–x8). `None` = ikuti Roblox.
    pub anti_aliasing: Option<u8>,
    /// 0 (rendah) … 3 (tinggi). `None` = ikuti Roblox.
    pub texture_quality: Option<u8>,
    pub grass: Option<bool>,
}

/// Profil performa per akun. Field `None` = ikut pengaturan global.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfProfile {
    /// 0 = unlimited, selain itu 10..=1000.
    pub fps_cap: Option<u32>,
    /// 1..=10, `None` = otomatis Roblox.
    pub graphics_level: Option<u8>,
    pub window_mode: WindowMode,
    /// MB, minimal 300. `None` = tanpa limit.
    pub ram_limit_mb: Option<u32>,
    pub cpu_profile: CpuProfile,
    pub custom_cpu_cap: Option<u8>,
    pub custom_affinity: Option<u64>,
    pub advanced: Option<AdvancedGraphics>,
}

/// Area crop tracking, relatif 0..1 terhadap jendela.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub roblox_user_id: u64,
    pub username: String,
    pub display_name: String,
    pub alias: Option<String>,
    pub avatar_url: Option<String>,
    pub is_main: bool,
    pub target: Option<Target>,
    pub game_name: Option<String>,
    pub group_ids: Vec<String>,
    pub profile: PerfProfile,
    pub auto_relaunch: bool,
    pub tracking_enabled: bool,
    pub tracking_crop: Option<Crop>,
    pub tags: Vec<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub cookie_status: CookieStatus,
}

/// Bedakan "field tidak dikirim" (`None`) dari "set ke null" (`Some(None)`).
fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Patch parsial dari frontend. Field yang tidak dikirim tidak diubah.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountPatch {
    #[serde(default, deserialize_with = "double_option")]
    pub alias: Option<Option<String>>,
    pub is_main: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub target: Option<Option<Target>>,
    pub group_ids: Option<Vec<String>>,
    pub profile: Option<PerfProfile>,
    pub auto_relaunch: Option<bool>,
    pub tracking_enabled: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub tracking_crop: Option<Option<Crop>>,
    pub tags: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_distinguishes_missing_and_null() {
        let p: AccountPatch = serde_json::from_str(r#"{"alias":null}"#).unwrap_or_default();
        assert_eq!(p.alias, Some(None));
        let p: AccountPatch = serde_json::from_str(r#"{}"#).unwrap_or_default();
        assert_eq!(p.alias, None);
    }

    #[test]
    fn patch_rejects_unknown_fields() {
        assert!(serde_json::from_str::<AccountPatch>(r#"{"cookie":"x"}"#).is_err());
    }

    #[test]
    fn enums_serialize_snake_case() {
        let json = serde_json::to_string(&WindowMode::Headless).unwrap_or_default();
        assert_eq!(json, "\"headless\"");
    }
}
