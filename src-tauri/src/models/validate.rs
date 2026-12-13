//! Validasi & normalisasi input akun. Dipakai oleh repo (mock sekarang, SQLite di Fase 2).

use crate::error::{AppError, AppResult};

use super::account::{Account, AccountPatch, AdvancedGraphics, Crop, PerfProfile};

pub const ALIAS_MAX: usize = 40;
pub const TAG_MAX_LEN: usize = 24;
pub const TAGS_MAX: usize = 10;
pub const RAM_LIMIT_MIN_MB: u32 = 300;
/// 1 TB — di atas ini hampir pasti salah ketik.
pub const RAM_LIMIT_MAX_MB: u32 = 1024 * 1024;
pub const FPS_MIN: u32 = 10;
pub const FPS_MAX: u32 = 1000;

/// Trim; string kosong menjadi `None`.
pub fn normalize_alias(alias: Option<String>) -> AppResult<Option<String>> {
    let Some(alias) = alias else { return Ok(None) };
    let alias = alias.trim().to_string();
    if alias.is_empty() {
        return Ok(None);
    }
    if alias.chars().count() > ALIAS_MAX {
        return Err(AppError::invalid(format!(
            "Alias maksimal {ALIAS_MAX} karakter"
        )));
    }
    Ok(Some(alias))
}

/// RAM limit: `None`/0 = tanpa limit; < 300 MB dinaikkan ke 300; > 1 TB ditolak (spec §8).
pub fn clamp_ram_limit(mb: Option<u32>) -> AppResult<Option<u32>> {
    match mb {
        None | Some(0) => Ok(None),
        Some(v) if v > RAM_LIMIT_MAX_MB => Err(AppError::invalid(
            "RAM limit terlalu besar (maks 1 TB) — periksa angkanya",
        )),
        Some(v) => Ok(Some(v.max(RAM_LIMIT_MIN_MB))),
    }
}

/// FPS: 0 = unlimited; 1..9 dinaikkan ke 10; di atas 1000 ditolak.
pub fn normalize_fps(fps: Option<u32>) -> AppResult<Option<u32>> {
    match fps {
        None => Ok(None),
        Some(0) => Ok(Some(0)),
        Some(v) if v > FPS_MAX => Err(AppError::invalid(format!(
            "FPS cap maksimal {FPS_MAX} (pakai 0 untuk unlimited)"
        ))),
        Some(v) => Ok(Some(v.max(FPS_MIN))),
    }
}

fn check_range(name: &str, v: Option<u8>, min: u8, max: u8) -> AppResult<()> {
    match v {
        Some(x) if !(min..=max).contains(&x) => {
            Err(AppError::invalid(format!("{name} harus {min}–{max}")))
        }
        _ => Ok(()),
    }
}

fn validate_advanced(adv: &AdvancedGraphics) -> AppResult<()> {
    if let Some(aa) = adv.anti_aliasing {
        if ![1, 2, 4, 8].contains(&aa) {
            return Err(AppError::invalid("Anti-aliasing harus x1, x2, x4, atau x8"));
        }
    }
    check_range("Kualitas tekstur", adv.texture_quality, 0, 3)
}

pub fn normalize_profile(mut p: PerfProfile) -> AppResult<PerfProfile> {
    p.fps_cap = normalize_fps(p.fps_cap)?;
    p.ram_limit_mb = clamp_ram_limit(p.ram_limit_mb)?;
    check_range("Kualitas grafik", p.graphics_level, 1, 10)?;
    check_range("CPU cap", p.custom_cpu_cap, 1, 100)?;
    if p.custom_affinity == Some(0) {
        p.custom_affinity = None;
    }
    if let Some(adv) = &p.advanced {
        validate_advanced(adv)?;
    }
    Ok(p)
}

pub fn validate_crop(c: Option<Crop>) -> AppResult<Option<Crop>> {
    let Some(c) = c else { return Ok(None) };
    let in_unit = |v: f64| v.is_finite() && (0.0..=1.0).contains(&v);
    let ok = [c.x, c.y, c.w, c.h].into_iter().all(in_unit)
        && c.w > 0.0
        && c.h > 0.0
        && c.x + c.w <= 1.0 + f64::EPSILON
        && c.y + c.h <= 1.0 + f64::EPSILON;
    if !ok {
        return Err(AppError::invalid("Area crop di luar jendela"));
    }
    Ok(Some(c))
}

/// Trim, buang kosong & duplikat (case-insensitive), batasi jumlah/panjang.
pub fn normalize_tags(tags: Vec<String>) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_string();
        if tag.is_empty() || out.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
            continue;
        }
        if tag.chars().count() > TAG_MAX_LEN {
            return Err(AppError::invalid(format!(
                "Tag maksimal {TAG_MAX_LEN} karakter"
            )));
        }
        out.push(tag);
    }
    if out.len() > TAGS_MAX {
        return Err(AppError::invalid(format!("Maksimal {TAGS_MAX} tag")));
    }
    Ok(out)
}

/// Terapkan patch ke salinan akun (validasi dulu, baru ubah — atomik).
/// `game_name_for` dipakai untuk mengisi nama game dari Place ID.
pub fn apply_patch(
    account: &Account,
    patch: AccountPatch,
    game_name_for: impl Fn(u64) -> Option<String>,
) -> AppResult<Account> {
    let mut next = account.clone();
    if let Some(alias) = patch.alias {
        next.alias = normalize_alias(alias)?;
    }
    if let Some(is_main) = patch.is_main {
        next.is_main = is_main;
    }
    if let Some(target) = patch.target {
        next.game_name = target
            .as_ref()
            .and_then(|t| t.place_id)
            .and_then(&game_name_for);
        next.target = target;
    }
    if let Some(groups) = patch.group_ids {
        let mut groups = groups;
        groups.sort();
        groups.dedup();
        next.group_ids = groups;
    }
    if let Some(profile) = patch.profile {
        next.profile = normalize_profile(profile)?;
    }
    if let Some(v) = patch.auto_relaunch {
        next.auto_relaunch = v;
    }
    if let Some(v) = patch.tracking_enabled {
        next.tracking_enabled = v;
    }
    if let Some(crop) = patch.tracking_crop {
        next.tracking_crop = validate_crop(crop)?;
    }
    if let Some(tags) = patch.tags {
        next.tags = normalize_tags(tags)?;
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_limit_clamp() {
        assert_eq!(clamp_ram_limit(None).ok(), Some(None));
        assert_eq!(clamp_ram_limit(Some(0)).ok(), Some(None));
        assert_eq!(clamp_ram_limit(Some(1)).ok(), Some(Some(300)));
        assert_eq!(clamp_ram_limit(Some(299)).ok(), Some(Some(300)));
        assert_eq!(clamp_ram_limit(Some(2048)).ok(), Some(Some(2048)));
        assert_eq!(
            clamp_ram_limit(Some(RAM_LIMIT_MAX_MB)).ok(),
            Some(Some(RAM_LIMIT_MAX_MB))
        );
        assert!(clamp_ram_limit(Some(RAM_LIMIT_MAX_MB + 1)).is_err());
    }

    #[test]
    fn fps_normalization() {
        assert_eq!(normalize_fps(Some(0)).ok(), Some(Some(0)));
        assert_eq!(normalize_fps(Some(5)).ok(), Some(Some(10)));
        assert_eq!(normalize_fps(Some(60)).ok(), Some(Some(60)));
        assert!(normalize_fps(Some(1001)).is_err());
    }

    #[test]
    fn alias_trim_and_limit() {
        assert_eq!(normalize_alias(Some("  ".into())).ok(), Some(None));
        assert_eq!(
            normalize_alias(Some(" Farm ".into())).ok(),
            Some(Some("Farm".into()))
        );
        assert!(normalize_alias(Some("x".repeat(41))).is_err());
    }

    #[test]
    fn tags_dedupe_case_insensitive() {
        let tags = normalize_tags(vec![
            "farm".into(),
            " Farm ".into(),
            "".into(),
            "alt".into(),
        ]);
        assert_eq!(tags.ok(), Some(vec!["farm".to_string(), "alt".to_string()]));
        assert!(normalize_tags((0..11).map(|i| format!("t{i}")).collect()).is_err());
    }

    #[test]
    fn crop_bounds() {
        let c = |x, y, w, h| Some(Crop { x, y, w, h });
        assert!(validate_crop(c(0.1, 0.1, 0.5, 0.5)).is_ok());
        assert!(validate_crop(c(0.6, 0.0, 0.5, 0.5)).is_err());
        assert!(validate_crop(c(0.0, 0.0, 0.0, 0.5)).is_err());
        assert!(validate_crop(c(f64::NAN, 0.0, 0.5, 0.5)).is_err());
    }

    #[test]
    fn profile_ranges() {
        let bad = PerfProfile {
            graphics_level: Some(11),
            ..Default::default()
        };
        assert!(normalize_profile(bad).is_err());
        let bad_aa = PerfProfile {
            advanced: Some(AdvancedGraphics {
                anti_aliasing: Some(3),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert!(normalize_profile(bad_aa).is_err());
    }
}
