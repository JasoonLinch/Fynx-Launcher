//! Mixer (spec §9.4): volume/mute per akun yang disimpan, plus model halaman Mixer.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::storage::Db;

pub const SETTINGS_KEY: &str = "mixer";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Volume {
    /// 0..1
    pub volume: f32,
    pub muted: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
        }
    }
}

impl Volume {
    pub fn clamped(self) -> Self {
        let volume = if self.volume.is_finite() {
            self.volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        Self {
            volume,
            muted: self.muted,
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Volume tersimpan per account id.
pub type Volumes = BTreeMap<String, Volume>;

pub fn load(db: &Db) -> Volumes {
    db.setting(SETTINGS_KEY)
        .ok()
        .flatten()
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or_default()
}

pub fn save(db: &Db, v: &Volumes) -> crate::error::AppResult<()> {
    let clean: Volumes = v
        .iter()
        .filter(|(_, x)| !x.is_default())
        .map(|(k, x)| (k.clone(), *x))
        .collect();
    let json =
        serde_json::to_string(&clean).map_err(|e| crate::error::AppError::Db(e.to_string()))?;
    db.set_setting(SETTINGS_KEY, &json)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixerItem {
    pub account_id: String,
    pub pid: u32,
    pub volume: f32,
    pub muted: bool,
    /// Volume sedang berlaku di Windows (`false` = proses belum memutar audio).
    pub audio_active: bool,
    pub fps_cap: Option<u32>,
    pub graphics_level: Option<u8>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MixerDraftItem {
    pub account_id: String,
    pub volume: f32,
    pub muted: bool,
    pub fps_cap: Option<u32>,
    pub graphics_level: Option<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_and_default() {
        let v = Volume {
            volume: 3.0,
            muted: true,
        }
        .clamped();
        assert_eq!(v.volume, 1.0);
        assert_eq!(
            Volume {
                volume: f32::NAN,
                muted: false
            }
            .clamped(),
            Volume::default()
        );
        assert!(Volume::default().is_default());
    }
}
