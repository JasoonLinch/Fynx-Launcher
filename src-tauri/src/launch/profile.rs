//! Profil per akun ke file Roblox (spec §7.6 langkah 3–4, §9.1–9.2):
//! terapkan tepat sebelum spawn, kembalikan nilai global setelah SETTLE.
//!
//! Agar tidak saling bocor: setiap launch menulis nilai eksplisit (nilai akun, atau baseline
//! user bila akun "ikut Roblox"). Baseline = isi file sebelum Fynx pertama kali mengubahnya,
//! diambil ulang hanya saat tidak ada client Fynx berjalan. Client Roblox menulis ulang file
//! saat keluar, jadi setelah tiap client Fynx keluar nilai global/baseline dikembalikan lagi.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::graphics::GraphicsSettings;
use crate::error::AppResult;
use crate::models::account::PerfProfile;
use crate::roblox::fflags::{self, Flags};
use crate::roblox::settings_xml::{self as xml, FPS_UNLIMITED, FRAMERATE_CAP, SAVED_QUALITY};
use crate::storage::Db;

pub const STATE_KEY: &str = "graphics_state";

/// Nilai yang akan ditulis untuk satu launch. `None` = pakai baseline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub fps: Option<i32>,
    pub quality: Option<u8>,
    pub flags: Flags,
}

impl Plan {
    pub fn signature(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

fn file_fps(v: u32) -> i32 {
    if v == 0 {
        FPS_UNLIMITED
    } else {
        i32::try_from(v).unwrap_or(FPS_UNLIMITED)
    }
}

/// Nilai global (dipakai saat restore & FPS Guard).
pub fn global_plan(g: &GraphicsSettings) -> Plan {
    let mut flags = g.custom_fflags.clone();
    flags.extend(fflags::api_flags(g.graphics_api));
    Plan {
        fps: g.fps_cap.map(file_fps),
        quality: None,
        flags,
    }
}

/// Profil akun di atas nilai global (akun menang).
pub fn account_plan(p: &PerfProfile, g: &GraphicsSettings) -> Plan {
    let mut plan = global_plan(g);
    if let Some(fps) = p.fps_cap {
        plan.fps = Some(file_fps(fps));
    }
    plan.quality = p.graphics_level.map(|q| q.clamp(1, 10));
    plan.flags
        .extend(fflags::advanced_flags(p.advanced.as_ref()));
    plan
}

/// Isi asli file sebelum diubah Fynx.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    pub fps: Option<String>,
    pub quality: Option<String>,
}

/// Disimpan di DB agar bisa dipulihkan setelah crash.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    pub baseline: Option<Baseline>,
    /// Flag yang ditulis Fynx per file ClientAppSettings.json.
    pub owned: BTreeMap<String, BTreeSet<String>>,
}

struct Settle {
    until: Instant,
    sig: String,
}

#[derive(Default)]
struct Inner {
    persisted: Persisted,
    settle: Option<Settle>,
    gen: u64,
    last_exe: Option<PathBuf>,
}

#[derive(Default)]
pub struct ProfileFiles {
    inner: Mutex<Inner>,
}

/// Tulis nilai ke XML hanya bila berubah.
fn write_xml(path: &Path, fps: Option<&str>, quality: Option<&str>) -> AppResult<()> {
    let original = std::fs::read_to_string(path)?;
    let mut next = original.clone();
    if let Some(v) = fps {
        next = xml::set(&next, "int", FRAMERATE_CAP, v)?;
    }
    if let Some(v) = quality {
        next = xml::set(&next, "token", SAVED_QUALITY, v)?;
    }
    if next != original {
        std::fs::write(path, next)?;
    }
    Ok(())
}

fn read_baseline(path: &Path) -> AppResult<Baseline> {
    let x = std::fs::read_to_string(path)?;
    Ok(Baseline {
        fps: xml::get(&x, FRAMERATE_CAP)?,
        quality: xml::get(&x, SAVED_QUALITY)?,
    })
}

impl ProfileFiles {
    pub fn load(db: &Db) -> Self {
        let persisted = db
            .setting(STATE_KEY)
            .ok()
            .flatten()
            .and_then(|r| serde_json::from_str(&r).ok())
            .unwrap_or_default();
        Self {
            inner: Mutex::new(Inner {
                persisted,
                ..Default::default()
            }),
        }
    }

    fn save(db: &Db, p: &Persisted) {
        if let Ok(json) = serde_json::to_string(p) {
            if let Err(err) = db.set_setting(STATE_KEY, &json) {
                tracing::warn!(%err, "gagal menyimpan status file grafik");
            }
        }
    }

    /// SETTLE yang masih berjalan: (sampai kapan, signature).
    pub fn pending_settle(&self) -> Option<(Instant, String)> {
        let g = self.inner.lock().ok()?;
        g.settle
            .as_ref()
            .filter(|s| s.until > Instant::now())
            .map(|s| (s.until, s.sig.clone()))
    }

    /// Terapkan `plan` sebelum spawn. Mengembalikan generasi (untuk restore setelah SETTLE).
    /// `fresh` = tidak ada client Fynx yang berjalan → baseline boleh diambil ulang.
    pub fn apply(
        &self,
        db: &Db,
        plan: &Plan,
        exe: &Path,
        fresh: bool,
        settle: Duration,
    ) -> AppResult<u64> {
        let mut g = self.inner.lock()?;
        let xml_path = xml::default_file();
        let settling = g.settle.as_ref().is_some_and(|s| s.until > Instant::now());
        if let Some(path) = &xml_path {
            if g.persisted.baseline.is_none() || (fresh && !settling) {
                g.persisted.baseline = Some(read_baseline(path)?);
            }
            let base = g.persisted.baseline.clone().unwrap_or_default();
            let fps = plan.fps.map(|v| v.to_string()).or(base.fps);
            let quality = plan.quality.map(|v| v.to_string()).or(base.quality);
            write_xml(path, fps.as_deref(), quality.as_deref())?;
        } else {
            tracing::warn!("GlobalBasicSettings Roblox belum ada — FPS/grafik dilewati");
        }
        if let Some(path) = fflags::settings_path(exe) {
            Self::write_flags(&mut g, &path, &plan.flags)?;
        }
        g.gen += 1;
        let gen = g.gen;
        g.settle = Some(Settle {
            until: Instant::now() + settle,
            sig: plan.signature(),
        });
        g.last_exe = Some(exe.to_path_buf());
        Self::save(db, &g.persisted);
        Ok(gen)
    }

    fn write_flags(g: &mut Inner, path: &Path, flags: &Flags) -> AppResult<()> {
        let key = path.to_string_lossy().into_owned();
        let owned = g.persisted.owned.get(&key).cloned().unwrap_or_default();
        fflags::write(path, flags, &owned)?;
        let keys: BTreeSet<String> = flags.keys().cloned().collect();
        if keys.is_empty() {
            g.persisted.owned.remove(&key);
        } else {
            g.persisted.owned.insert(key, keys);
        }
        Ok(())
    }

    /// Kembalikan nilai global/baseline. `gen` = hanya bila belum ada launch baru sejak itu.
    pub fn restore(
        &self,
        db: &Db,
        gs: &GraphicsSettings,
        exe: Option<&Path>,
        gen: Option<u64>,
    ) -> AppResult<()> {
        let mut g = self.inner.lock()?;
        if gen.is_some_and(|n| n != g.gen) {
            return Ok(());
        }
        g.settle = None;
        let plan = global_plan(gs);
        if let Some(path) = xml::default_file() {
            let base = g.persisted.baseline.clone().unwrap_or_default();
            let fps = plan.fps.map(|v| v.to_string()).or(base.fps);
            write_xml(path.as_path(), fps.as_deref(), base.quality.as_deref())?;
        }
        // File flag: install yang dipakai + semua file yang pernah ditulis Fynx.
        let mut paths: BTreeSet<PathBuf> = g.persisted.owned.keys().map(PathBuf::from).collect();
        if let Some(p) = exe
            .map(Path::to_path_buf)
            .or_else(|| g.last_exe.clone())
            .and_then(|e| fflags::settings_path(&e))
        {
            paths.insert(p);
        }
        for path in paths {
            if let Err(err) = Self::write_flags(&mut g, &path, &plan.flags) {
                tracing::warn!(%err, path = %path.display(), "gagal mengembalikan FFlag global");
            }
        }
        Self::save(db, &g.persisted);
        Ok(())
    }

    /// FPS Guard: kembalikan FPS global bila file ditulis ulang Roblox (di luar SETTLE).
    pub fn guard_fps(&self, gs: &GraphicsSettings) -> AppResult<bool> {
        let (Some(fps), true) = (gs.fps_cap, gs.fps_guard) else {
            return Ok(false);
        };
        let g = self.inner.lock()?;
        if g.settle.as_ref().is_some_and(|s| s.until > Instant::now()) {
            return Ok(false);
        }
        let Some(path) = xml::default_file() else {
            return Ok(false);
        };
        let want = file_fps(fps);
        let current = std::fs::read_to_string(&path)?;
        if xml::get(&current, FRAMERATE_CAP)?.and_then(|v| xml::parse_fps(&v)) == Some(want) {
            return Ok(false);
        }
        write_xml(&path, Some(&want.to_string()), None)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::account::AdvancedGraphics;
    use crate::roblox::fflags::GraphicsApi;

    #[test]
    fn account_overrides_global() {
        let g = GraphicsSettings {
            fps_cap: Some(60),
            graphics_api: GraphicsApi::Vulkan,
            ..Default::default()
        };
        let plain = account_plan(&PerfProfile::default(), &g);
        assert_eq!(plain, global_plan(&g));
        assert_eq!(plain.fps, Some(60));
        assert_eq!(plain.quality, None);

        let p = PerfProfile {
            fps_cap: Some(0),
            graphics_level: Some(12),
            advanced: Some(AdvancedGraphics {
                anti_aliasing: Some(4),
                ..Default::default()
            }),
            ..Default::default()
        };
        let plan = account_plan(&p, &g);
        assert_eq!(plan.fps, Some(FPS_UNLIMITED));
        assert_eq!(plan.quality, Some(10));
        assert!(plan.flags.contains_key("FIntDebugForceMSAASamples"));
        assert!(plan.flags.contains_key("FFlagDebugGraphicsPreferVulkan"));
        assert_ne!(plan.signature(), plain.signature());
        assert_eq!(global_plan(&GraphicsSettings::default()).fps, None);
    }
}
