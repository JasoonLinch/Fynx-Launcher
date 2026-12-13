//! FFlag lokal yang diizinkan Roblox (spec §9.2) dan penulisan `ClientAppSettings.json`.
//!
//! Allowlist diverifikasi 2026-12-13 dari pengumuman resmi DevForum "Allowlist for local client
//! configuration via Fast Flags" (29 Sep 2025). Flag di luar daftar diabaikan client, jadi Fynx
//! menolaknya sejak awal. Daftar ini bisa berubah sewaktu-waktu oleh Roblox.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::models::account::AdvancedGraphics;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    Bool,
    Int,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlagDef {
    pub name: &'static str,
    pub kind: FlagKind,
    /// geometry | rendering | ui
    pub group: &'static str,
}

const fn def(name: &'static str, kind: FlagKind, group: &'static str) -> FlagDef {
    FlagDef { name, kind, group }
}

use FlagKind::{Bool, Int};

pub const ALLOWLIST: &[FlagDef] = &[
    def("DFIntCSGLevelOfDetailSwitchingDistance", Int, "geometry"),
    def("DFIntCSGLevelOfDetailSwitchingDistanceL12", Int, "geometry"),
    def("DFIntCSGLevelOfDetailSwitchingDistanceL23", Int, "geometry"),
    def("DFIntCSGLevelOfDetailSwitchingDistanceL34", Int, "geometry"),
    def("FFlagHandleAltEnterFullscreenManually", Bool, "rendering"),
    def("DFFlagTextureQualityOverrideEnabled", Bool, "rendering"),
    def("DFIntTextureQualityOverride", Int, "rendering"),
    def("FIntDebugForceMSAASamples", Int, "rendering"),
    def("DFFlagDisableDPIScale", Bool, "rendering"),
    def("FFlagDebugGraphicsPreferD3D11", Bool, "rendering"),
    def("FFlagDebugSkyGray", Bool, "rendering"),
    def("DFFlagDebugPauseVoxelizer", Bool, "rendering"),
    def("DFIntDebugFRMQualityLevelOverride", Int, "rendering"),
    def("FIntFRMMaxGrassDistance", Int, "rendering"),
    def("FIntFRMMinGrassDistance", Int, "rendering"),
    def("FFlagDebugGraphicsPreferVulkan", Bool, "rendering"),
    def("FFlagDebugGraphicsPreferOpenGL", Bool, "rendering"),
    def("FIntGrassMovementReducedMotionFactor", Int, "ui"),
];

const D3D11: &str = "FFlagDebugGraphicsPreferD3D11";
const VULKAN: &str = "FFlagDebugGraphicsPreferVulkan";
const OPENGL: &str = "FFlagDebugGraphicsPreferOpenGL";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsApi {
    #[default]
    Auto,
    D3d11,
    Vulkan,
    Opengl,
}

/// Nilai flag sebagai string, format yang dibaca client (`"True"`, `"4"`).
pub type Flags = BTreeMap<String, String>;

fn find(name: &str) -> Option<&'static FlagDef> {
    ALLOWLIST.iter().find(|d| d.name == name)
}

/// Validasi editor custom FFlags: hanya flag allowlist, tipe nilai harus cocok.
pub fn validate(input: &BTreeMap<String, Value>) -> AppResult<Flags> {
    let mut out = Flags::new();
    for (name, value) in input {
        let def = find(name).ok_or_else(|| {
            AppError::invalid(format!(
                "{name} tidak ada di allowlist resmi Roblox, jadi client akan mengabaikannya"
            ))
        })?;
        let v = match (def.kind, value) {
            (Bool, Value::Bool(b)) => bool_str(*b),
            (Bool, Value::String(s)) if s.eq_ignore_ascii_case("true") => bool_str(true),
            (Bool, Value::String(s)) if s.eq_ignore_ascii_case("false") => bool_str(false),
            (Int, Value::Number(n)) if n.is_i64() => n.to_string(),
            (Int, Value::String(s)) if s.trim().parse::<i64>().is_ok() => s.trim().to_string(),
            (Bool, _) => return Err(AppError::invalid(format!("{name} harus true/false"))),
            (Int, _) => return Err(AppError::invalid(format!("{name} harus bilangan bulat"))),
        };
        out.insert(name.clone(), v);
    }
    Ok(out)
}

fn bool_str(b: bool) -> String {
    if b { "True" } else { "False" }.to_string()
}

pub fn api_flags(api: GraphicsApi) -> Flags {
    let name = match api {
        GraphicsApi::Auto => return Flags::new(),
        GraphicsApi::D3d11 => D3D11,
        GraphicsApi::Vulkan => VULKAN,
        GraphicsApi::Opengl => OPENGL,
    };
    Flags::from([(name.to_string(), bool_str(true))])
}

/// Grafik lanjutan per akun → flag allowlist. `None` = ikuti Roblox (tidak ditulis).
pub fn advanced_flags(adv: Option<&AdvancedGraphics>) -> Flags {
    let mut f = Flags::new();
    let Some(adv) = adv else { return f };
    if let Some(aa) = adv.anti_aliasing {
        f.insert("FIntDebugForceMSAASamples".into(), aa.to_string());
    }
    if let Some(q) = adv.texture_quality {
        f.insert("DFFlagTextureQualityOverrideEnabled".into(), bool_str(true));
        f.insert("DFIntTextureQualityOverride".into(), q.min(3).to_string());
    }
    if adv.grass == Some(false) {
        f.insert("FIntFRMMinGrassDistance".into(), "0".into());
        f.insert("FIntFRMMaxGrassDistance".into(), "0".into());
    }
    f
}

/// Gabungkan dengan isi file yang ada: flag yang dulu ditulis Fynx (`owned`) dibuang, lalu
/// `managed` ditulis. Flag milik user/bootstrapper lain dipertahankan.
pub fn merge(existing: Option<&str>, managed: &Flags, owned: &BTreeSet<String>) -> String {
    let mut obj: Map<String, Value> = existing
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    obj.retain(|k, _| !owned.contains(k));
    for (k, v) in managed {
        obj.insert(k.clone(), Value::String(v.clone()));
    }
    serde_json::to_string_pretty(&Value::Object(obj)).unwrap_or_else(|_| "{}".into())
}

/// `<folder versi>\ClientSettings\ClientAppSettings.json` untuk exe terpilih.
pub fn settings_path(exe: &Path) -> Option<PathBuf> {
    Some(
        exe.parent()?
            .join("ClientSettings")
            .join("ClientAppSettings.json"),
    )
}

/// Tulis flag yang dikelola ke `path` (ClientAppSettings.json); tidak menulis bila isinya sama.
pub fn write(path: &Path, managed: &Flags, owned: &BTreeSet<String>) -> AppResult<()> {
    let existing = std::fs::read_to_string(path).ok();
    if existing.is_none() && managed.is_empty() {
        return Ok(());
    }
    let next = merge(existing.as_deref(), managed, owned);
    if existing.as_deref() == Some(next.as_str()) {
        return Ok(());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, next)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_rejects_unknown_and_wrong_types() {
        let ok = BTreeMap::from([
            ("FIntDebugForceMSAASamples".to_string(), Value::from(4)),
            ("DFFlagDisableDPIScale".to_string(), Value::from("true")),
        ]);
        let Ok(f) = validate(&ok) else {
            panic!("valid")
        };
        assert_eq!(
            f.get("FIntDebugForceMSAASamples").map(String::as_str),
            Some("4")
        );
        assert_eq!(
            f.get("DFFlagDisableDPIScale").map(String::as_str),
            Some("True")
        );
        let unknown =
            BTreeMap::from([("DFIntTaskSchedulerTargetFps".to_string(), Value::from(999))]);
        assert!(validate(&unknown).is_err());
        let wrong = BTreeMap::from([("FIntDebugForceMSAASamples".to_string(), Value::from(true))]);
        assert!(validate(&wrong).is_err());
        assert_eq!(ALLOWLIST.len(), 18);
    }

    #[test]
    fn advanced_and_api_flags() {
        let adv = AdvancedGraphics {
            anti_aliasing: Some(8),
            texture_quality: Some(9),
            grass: Some(false),
        };
        let f = advanced_flags(Some(&adv));
        assert_eq!(
            f.get("DFIntTextureQualityOverride").map(String::as_str),
            Some("3")
        );
        assert_eq!(
            f.get("FIntFRMMaxGrassDistance").map(String::as_str),
            Some("0")
        );
        assert!(advanced_flags(None).is_empty());
        let grass_on = AdvancedGraphics {
            grass: Some(true),
            ..Default::default()
        };
        assert!(advanced_flags(Some(&grass_on)).is_empty());
        assert!(api_flags(GraphicsApi::Auto).is_empty());
        assert!(api_flags(GraphicsApi::Vulkan).contains_key(VULKAN));
        for f in ALLOWLIST.iter().map(|d| d.name) {
            assert!(find(f).is_some());
        }
    }

    #[test]
    fn merge_keeps_foreign_keys_and_replaces_managed() {
        let existing = r#"{"FFlagSomethingElse":"True","FIntDebugForceMSAASamples":"2","FFlagDebugGraphicsPreferVulkan":"True"}"#;
        let managed = Flags::from([("FIntDebugForceMSAASamples".to_string(), "8".to_string())]);
        let owned = BTreeSet::from([VULKAN.to_string()]);
        let out = merge(Some(existing), &managed, &owned);
        let v: Value = serde_json::from_str(&out).unwrap_or_default();
        assert_eq!(v["FFlagSomethingElse"], "True");
        assert_eq!(v["FIntDebugForceMSAASamples"], "8");
        assert!(v.get("FFlagDebugGraphicsPreferVulkan").is_none());
        // Flag allowlist yang bukan milik Fynx dibiarkan.
        let out = merge(Some(existing), &Flags::new(), &BTreeSet::new());
        let v: Value = serde_json::from_str(&out).unwrap_or_default();
        assert_eq!(v["FFlagDebugGraphicsPreferVulkan"], "True");
        assert_eq!(merge(Some("rusak"), &Flags::new(), &BTreeSet::new()), "{}");
    }
}
