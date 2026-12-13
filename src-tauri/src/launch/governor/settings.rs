//! Pengaturan Resource Governor (spec §8) + preset Performance / Balanced / Eco / Farm.

use serde::{Deserialize, Deserializer, Serialize};

use crate::error::AppResult;
use crate::models::validate::clamp_ram_limit;

pub const SETTINGS_KEY: &str = "governor";
pub const BG_CAPS: [u8; 5] = [0, 50, 25, 10, 5];
pub const TRIM_MINUTES: [u32; 5] = [0, 5, 15, 30, 60];
pub const THROTTLE_CAPS: [u8; 4] = [25, 10, 5, 2];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GovernorSettings {
    /// Saklar utama. Mati = semua client dikembalikan ke kondisi semula
    /// (kecuali pengaturan eksplisit per akun: profil CPU custom & RAM limit akun).
    pub enabled: bool,
    /// CPU hard cap client di background (%); 0 = off.
    pub bg_cap: u8,
    pub eco_qos: bool,
    /// Trim RAM client background tiap N menit; 0 = off.
    pub trim_minutes: u32,
    pub fair_cap: bool,
    pub spread_cores: bool,
    /// Working set > X MB → cap CPU `throttle_cap` (dilepas di bawah 90% X).
    pub throttle_mem_mb: Option<u32>,
    pub throttle_cap: u8,
    /// Working set > Y MB selama 3 tick → relaunch ke game yang sama (cooldown 10 mnt/akun).
    pub restart_mem_mb: Option<u32>,
    /// RAM limit global; RAM limit akun menang.
    pub ram_limit_mb: Option<u32>,
    pub low_priority: bool,
    pub low_priority_min: u32,
    /// Akun MAIN dikecualikan dari cap background.
    pub exempt_main: bool,
}

impl Default for GovernorSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bg_cap: 25,
            eco_qos: true,
            trim_minutes: 15,
            fair_cap: false,
            spread_cores: false,
            throttle_mem_mb: None,
            throttle_cap: 10,
            restart_mem_mb: None,
            ram_limit_mb: None,
            low_priority: true,
            low_priority_min: 4,
            exempt_main: true,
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
pub struct GovernorPatch {
    pub enabled: Option<bool>,
    pub bg_cap: Option<u8>,
    pub eco_qos: Option<bool>,
    pub trim_minutes: Option<u32>,
    pub fair_cap: Option<bool>,
    pub spread_cores: Option<bool>,
    #[serde(default, deserialize_with = "double_option")]
    pub throttle_mem_mb: Option<Option<u32>>,
    pub throttle_cap: Option<u8>,
    #[serde(default, deserialize_with = "double_option")]
    pub restart_mem_mb: Option<Option<u32>>,
    #[serde(default, deserialize_with = "double_option")]
    pub ram_limit_mb: Option<Option<u32>>,
    pub low_priority: Option<bool>,
    pub low_priority_min: Option<u32>,
    pub exempt_main: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Performance,
    Balanced,
    Eco,
    Farm,
}

/// Nilai terdekat dari daftar pilihan yang diizinkan.
fn nearest<T: Copy + Into<i64>>(v: T, allowed: &[T]) -> T {
    let x: i64 = v.into();
    allowed
        .iter()
        .copied()
        .min_by_key(|a| ((*a).into() - x).abs())
        .unwrap_or(v)
}

impl GovernorSettings {
    pub fn from_json(raw: Option<&str>) -> Self {
        let mut s: Self = raw
            .and_then(|r| serde_json::from_str(r).ok())
            .unwrap_or_default();
        // Nilai tersimpan yang rusak dinormalkan, bukan ditolak.
        let _ = s.normalize();
        s
    }

    /// Paksa semua nilai ke pilihan yang sah (cap, interval trim, ambang RAM ≥ 300 MB).
    pub fn normalize(&mut self) -> AppResult<()> {
        self.bg_cap = nearest(self.bg_cap, &BG_CAPS);
        self.trim_minutes = nearest(self.trim_minutes, &TRIM_MINUTES);
        self.throttle_cap = nearest(self.throttle_cap, &THROTTLE_CAPS);
        self.low_priority_min = self.low_priority_min.clamp(1, 50);
        self.throttle_mem_mb = clamp_ram_limit(self.throttle_mem_mb)?;
        self.restart_mem_mb = clamp_ram_limit(self.restart_mem_mb)?;
        self.ram_limit_mb = clamp_ram_limit(self.ram_limit_mb)?;
        Ok(())
    }

    pub fn apply(&mut self, p: GovernorPatch) -> AppResult<()> {
        let mut next = self.clone();
        macro_rules! set {
            ($($f:ident),*) => { $( if let Some(v) = p.$f { next.$f = v; } )* };
        }
        set!(
            enabled,
            bg_cap,
            eco_qos,
            trim_minutes,
            fair_cap,
            spread_cores,
            throttle_mem_mb,
            throttle_cap,
            restart_mem_mb,
            ram_limit_mb,
            low_priority,
            low_priority_min,
            exempt_main
        );
        next.normalize()?;
        *self = next;
        Ok(())
    }

    /// Preset cepat: mengisi semua opsi CPU/prioritas/trim sekaligus. Ambang RAM
    /// (throttle/restart/limit) bergantung pada PC masing-masing, jadi tidak diubah.
    pub fn apply_preset(&mut self, p: Preset) {
        let (bg, eco, trim, fair, spread, low, low_min) = match p {
            Preset::Performance => (0, false, 0, false, false, false, 4),
            Preset::Balanced => (25, true, 15, false, false, true, 4),
            Preset::Eco => (10, true, 5, true, false, true, 3),
            Preset::Farm => (5, true, 5, true, true, true, 2),
        };
        self.enabled = true;
        self.bg_cap = bg;
        self.eco_qos = eco;
        self.trim_minutes = trim;
        self.fair_cap = fair;
        self.spread_cores = spread;
        self.low_priority = low;
        self.low_priority_min = low_min;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_snaps_values() {
        let mut s = GovernorSettings {
            bg_cap: 30,
            trim_minutes: 20,
            throttle_cap: 3,
            throttle_mem_mb: Some(100),
            low_priority_min: 0,
            ..Default::default()
        };
        assert!(s.normalize().is_ok());
        assert_eq!(s.bg_cap, 25);
        assert_eq!(s.trim_minutes, 15);
        assert_eq!(s.throttle_cap, 2);
        assert_eq!(s.throttle_mem_mb, Some(300));
        assert_eq!(s.low_priority_min, 1);
    }

    #[test]
    fn patch_rejects_typo_ram_and_keeps_old() {
        let mut s = GovernorSettings::default();
        let bad = GovernorPatch {
            ram_limit_mb: Some(Some(u32::MAX)),
            bg_cap: Some(5),
            ..Default::default()
        };
        assert!(s.apply(bad).is_err());
        assert_eq!(s, GovernorSettings::default());
        let clear: GovernorPatch =
            serde_json::from_str(r#"{"throttleMemMb":null,"bgCap":10}"#).unwrap_or_default();
        assert!(s.apply(clear).is_ok());
        assert_eq!((s.bg_cap, s.throttle_mem_mb), (10, None));
    }

    #[test]
    fn presets_fill_cpu_options() {
        let mut s = GovernorSettings {
            ram_limit_mb: Some(2048),
            ..Default::default()
        };
        s.apply_preset(Preset::Farm);
        assert_eq!((s.bg_cap, s.fair_cap, s.spread_cores), (5, true, true));
        assert_eq!(s.ram_limit_mb, Some(2048));
        s.apply_preset(Preset::Performance);
        assert_eq!((s.bg_cap, s.eco_qos, s.low_priority), (0, false, false));
    }
}
