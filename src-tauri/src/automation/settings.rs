//! Pengaturan Automation (spec §11), disimpan sebagai JSON di `settings["automation"]`.

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::net;
use crate::win::input::AfkKey;

pub const SETTINGS_KEY: &str = "automation";

pub const AFK_MIN: u32 = 5;
pub const AFK_MAX: u32 = 17;
pub const TRACK_MIN: u32 = 5;
pub const TRACK_MAX: u32 = 1440;

/// Sudut awal grid auto layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AutomationSettings {
    /// Anti-AFK (default OFF).
    pub anti_afk: bool,
    /// Interval Anti-AFK dalam menit (5–17), ±30 dtk acak.
    pub afk_interval_min: u32,
    pub afk_key: AfkKey,
    /// Client baru otomatis ikut grid.
    pub layout_auto: bool,
    pub layout_width: u32,
    pub layout_height: u32,
    pub layout_corner: Corner,
    pub layout_gap: u32,
    /// Indeks monitor (0 = primary).
    pub layout_monitor: usize,
    /// Thumbnail live di kartu akun (tiap 5 dtk, hanya saat Fynx terlihat).
    pub thumbnails: bool,
    /// Ganti judul jendela Roblox menjadi alias akun.
    pub rename_windows: bool,
    /// Tracking screenshot ke Discord.
    pub tracking: bool,
    /// Webhook milik user sendiri (rahasia: jangan di-log).
    pub webhook_url: Option<String>,
    pub tracking_interval_min: u32,
}

impl Default for AutomationSettings {
    fn default() -> Self {
        Self {
            anti_afk: false,
            afk_interval_min: 10,
            afk_key: AfkKey::Space,
            layout_auto: false,
            layout_width: 480,
            layout_height: 270,
            layout_corner: Corner::TopLeft,
            layout_gap: 8,
            layout_monitor: 0,
            thumbnails: false,
            rename_windows: false,
            tracking: false,
            webhook_url: None,
            tracking_interval_min: 30,
        }
    }
}

impl AutomationSettings {
    pub fn from_json(raw: Option<&str>) -> Self {
        raw.and_then(|r| serde_json::from_str::<Self>(r).ok())
            .map(Self::normalized)
            .unwrap_or_default()
    }

    /// Jepit nilai ke rentang yang aman.
    pub fn normalized(mut self) -> Self {
        self.afk_interval_min = self.afk_interval_min.clamp(AFK_MIN, AFK_MAX);
        self.layout_width = self.layout_width.clamp(160, 3840);
        self.layout_height = self.layout_height.clamp(90, 2160);
        self.layout_gap = self.layout_gap.min(64);
        self.layout_monitor = self.layout_monitor.min(15);
        self.tracking_interval_min = self.tracking_interval_min.clamp(TRACK_MIN, TRACK_MAX);
        self.webhook_url = self
            .webhook_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());
        self
    }

    /// Validasi sebelum disimpan: webhook harus Discord resmi; tracking butuh webhook.
    pub fn validate(&self) -> AppResult<()> {
        if let Some(u) = &self.webhook_url {
            net::parse_webhook(u)?;
        }
        if self.tracking && self.webhook_url.is_none() {
            return Err(crate::error::AppError::invalid(
                "Isi webhook Discord dulu sebelum menyalakan tracking",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_validates() {
        let s = AutomationSettings {
            afk_interval_min: 99,
            tracking_interval_min: 1,
            layout_gap: 500,
            webhook_url: Some("  ".into()),
            ..Default::default()
        }
        .normalized();
        assert_eq!(
            (s.afk_interval_min, s.tracking_interval_min, s.layout_gap),
            (17, 5, 64)
        );
        assert!(s.webhook_url.is_none());
        let mut t = s.clone();
        t.tracking = true;
        assert!(t.validate().is_err());
        t.webhook_url = Some("https://discord.com.evil.test/api/webhooks/1/x".into());
        assert!(t.validate().is_err());
        t.webhook_url = Some("https://discord.com/api/webhooks/123/abc".into());
        assert!(t.validate().is_ok());
        assert_eq!(
            AutomationSettings::from_json(Some("{bad")),
            AutomationSettings::default()
        );
    }
}
