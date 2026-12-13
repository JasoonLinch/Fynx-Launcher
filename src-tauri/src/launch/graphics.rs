//! Pengaturan grafik global (Settings → Grafik): FPS global + Guard, graphics API,
//! custom FFlags, SETTLE, ukuran jendela "small".

use serde::{Deserialize, Deserializer, Serialize};

use crate::roblox::fflags::{Flags, GraphicsApi};

pub const SETTINGS_KEY: &str = "graphics";
pub const SETTLE_MIN_MS: u32 = 3_000;
pub const SETTLE_MAX_MS: u32 = 30_000;
pub const SMALL_MIN: u32 = 160;
pub const SMALL_MAX: u32 = 1920;
/// Rentang FPS manual (0 = unlimited).
pub const FPS_MIN: u32 = 10;
pub const FPS_MAX: u32 = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GraphicsSettings {
    /// FPS global. `None` = biarkan Roblox, `0` = unlimited.
    pub fps_cap: Option<u32>,
    /// Kembalikan FPS global bila Roblox menulis ulang file setting.
    pub fps_guard: bool,
    pub graphics_api: GraphicsApi,
    /// Flag allowlist yang sudah divalidasi (nilai string).
    pub custom_fflags: Flags,
    /// Waktu tunggu sampai client selesai membaca setting sebelum nilai global dikembalikan.
    pub settle_ms: u32,
    pub small_width: u32,
    pub small_height: u32,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            fps_cap: None,
            fps_guard: true,
            graphics_api: GraphicsApi::Auto,
            custom_fflags: Flags::new(),
            settle_ms: 8_000,
            small_width: 480,
            small_height: 270,
        }
    }
}

fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GraphicsPatch {
    #[serde(default, deserialize_with = "double_option")]
    pub fps_cap: Option<Option<u32>>,
    pub fps_guard: Option<bool>,
    pub graphics_api: Option<GraphicsApi>,
    pub settle_ms: Option<u32>,
    pub small_width: Option<u32>,
    pub small_height: Option<u32>,
}

/// FPS valid: 0 (unlimited) atau 10..=1000.
pub fn clamp_fps(v: u32) -> u32 {
    if v == 0 {
        0
    } else {
        v.clamp(FPS_MIN, FPS_MAX)
    }
}

impl GraphicsSettings {
    pub fn from_json(raw: Option<&str>) -> Self {
        raw.and_then(|r| serde_json::from_str(r).ok())
            .unwrap_or_default()
    }

    pub fn apply(&mut self, p: GraphicsPatch) {
        if let Some(fps) = p.fps_cap {
            self.fps_cap = fps.map(clamp_fps);
        }
        if let Some(g) = p.fps_guard {
            self.fps_guard = g;
        }
        if let Some(a) = p.graphics_api {
            self.graphics_api = a;
        }
        if let Some(s) = p.settle_ms {
            self.settle_ms = s.clamp(SETTLE_MIN_MS, SETTLE_MAX_MS);
        }
        if let Some(w) = p.small_width {
            self.small_width = w.clamp(SMALL_MIN, SMALL_MAX);
        }
        if let Some(h) = p.small_height {
            self.small_height = h.clamp(SMALL_MIN / 2, SMALL_MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_and_clamp() {
        let mut g = GraphicsSettings::from_json(Some("rusak"));
        assert_eq!(g, GraphicsSettings::default());
        let p: GraphicsPatch =
            serde_json::from_str(r#"{"fpsCap":5,"settleMs":1,"smallWidth":99999}"#)
                .unwrap_or_default();
        g.apply(p);
        assert_eq!(g.fps_cap, Some(FPS_MIN));
        assert_eq!(g.settle_ms, SETTLE_MIN_MS);
        assert_eq!(g.small_width, SMALL_MAX);
        let p: GraphicsPatch = serde_json::from_str(r#"{"fpsCap":null}"#).unwrap_or_default();
        g.apply(p);
        assert_eq!(g.fps_cap, None);
        assert_eq!(clamp_fps(0), 0);
        assert!(serde_json::from_str::<GraphicsPatch>(r#"{"customFflags":{}}"#).is_err());
    }
}
