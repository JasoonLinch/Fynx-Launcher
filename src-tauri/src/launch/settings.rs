//! Pengaturan launch (disimpan di tabel `settings`, key `launch`).

use serde::{Deserialize, Serialize};

pub const SETTINGS_KEY: &str = "launch";
pub const DELAY_MIN_MS: u32 = 0;
pub const DELAY_MAX_MS: u32 = 30_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaunchSettings {
    /// Pegang objek singleton Roblox agar banyak client bisa berjalan.
    pub multi_roblox: bool,
    /// Root install pilihan user; `None` = otomatis.
    pub install_root: Option<String>,
    /// Jeda antar launch dalam antrean.
    pub launch_delay_ms: u32,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            multi_roblox: true,
            install_root: None,
            launch_delay_ms: 4_000,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LaunchSettingsPatch {
    pub launch_delay_ms: Option<u32>,
}

impl LaunchSettings {
    /// JSON rusak → default (pengaturan ini tidak berisi rahasia, aman di-reset).
    pub fn from_json(raw: Option<&str>) -> Self {
        raw.and_then(|r| serde_json::from_str(r).ok())
            .unwrap_or_default()
    }

    pub fn apply(&mut self, p: LaunchSettingsPatch) {
        if let Some(d) = p.launch_delay_ms {
            self.launch_delay_ms = d.clamp(DELAY_MIN_MS, DELAY_MAX_MS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_corrupt_json() {
        assert_eq!(LaunchSettings::from_json(None), LaunchSettings::default());
        assert_eq!(
            LaunchSettings::from_json(Some("{rusak")),
            LaunchSettings::default()
        );
        let partial = LaunchSettings::from_json(Some(r#"{"launchDelayMs":1500}"#));
        assert_eq!(partial.launch_delay_ms, 1500);
        assert!(partial.multi_roblox);
    }

    #[test]
    fn patch_clamps_delay() {
        let mut s = LaunchSettings::default();
        s.apply(LaunchSettingsPatch {
            launch_delay_ms: Some(999_999),
        });
        assert_eq!(s.launch_delay_ms, DELAY_MAX_MS);
    }
}
