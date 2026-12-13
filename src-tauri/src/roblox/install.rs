//! Deteksi instalasi Roblox (spec §7.1): vanilla + semua bootstrapper (tanpa daftar nama
//! hardcode) + handler protocol di registry + Program Files.
//!
//! Root = folder yang berisi `Versions\version-*\RobloxPlayerBeta.exe` (atau `RblxVersions`).
//! Per root dipilih build terbaru (waktu modifikasi exe).
//!
//! Catatan (diverifikasi 2026-12-13): Roblox juga ada sebagai paket Microsoft Store/GDK di
//! `C:\Program Files\WindowsApps\ROBLOXCorporation.RobloxGDK_*`. Exe paket tidak bisa
//! dijalankan langsung dari luar paket, jadi hanya dilaporkan (untuk peringatan tray),
//! tidak dipakai untuk launch.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::win::process::ROBLOX_EXE;

const VERSION_DIRS: &[&str] = &["Versions", "RblxVersions"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallSource {
    /// `%LOCALAPPDATA%\Roblox` atau Program Files.
    Vanilla,
    /// Folder bootstrapper (Bloxstrap, Fishstrap, …) — nama diambil dari folder.
    Bootstrapper,
    /// Ditemukan lewat handler `roblox-player` di registry.
    Registry,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RobloxInstall {
    /// Root install (kunci pilihan user).
    pub root: String,
    /// Nama tampilan (nama folder root).
    pub name: String,
    pub source: InstallSource,
    /// Nama folder versi, mis. `version-70bb79661b974de9`.
    pub version: String,
    pub exe_path: String,
    /// Epoch ms waktu modifikasi exe.
    pub modified: u64,
    /// `Some(true)` = sama dengan versi live Roblox; `None` = belum dicek.
    pub up_to_date: Option<bool>,
    /// Folder `Modifications` milik bootstrapper (overlay file), bila ada.
    pub modifications_dir: Option<String>,
}

fn mtime_ms(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Build terbaru di dalam satu root, atau `None` bila bukan root Roblox.
pub fn inspect_root(root: &Path, source: InstallSource) -> Option<RobloxInstall> {
    let mut best: Option<(u64, String, PathBuf)> = None;
    for vdir in VERSION_DIRS {
        let Ok(entries) = std::fs::read_dir(root.join(vdir)) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("version-") {
                continue;
            }
            let exe = e.path().join(ROBLOX_EXE);
            if !exe.is_file() {
                continue;
            }
            let m = mtime_ms(&exe);
            if best.as_ref().is_none_or(|(bm, _, _)| m > *bm) {
                best = Some((m, name, exe));
            }
        }
    }
    let (modified, version, exe) = best?;
    let mods = root.join("Modifications");
    Some(RobloxInstall {
        root: root.to_string_lossy().into_owned(),
        name: root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Roblox".into()),
        source,
        version,
        exe_path: exe.to_string_lossy().into_owned(),
        modified,
        up_to_date: None,
        modifications_dir: mods.is_dir().then(|| mods.to_string_lossy().into_owned()),
    })
}

/// Pindai semua subfolder langsung dari `parent` (bootstrapper apa pun).
fn scan_children(parent: &Path, out: &mut Vec<RobloxInstall>) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let is_vanilla = e.file_name().eq_ignore_ascii_case("Roblox");
        let src = if is_vanilla {
            InstallSource::Vanilla
        } else {
            InstallSource::Bootstrapper
        };
        if let Some(i) = inspect_root(&p, src) {
            out.push(i);
        }
    }
}

/// Root dari command handler, mis. `"C:\…\Bloxstrap\Bloxstrap.exe" -player "%1"` → `C:\…\Bloxstrap`.
/// Untuk handler vanilla (`…\Versions\version-x\RobloxPlayerBeta.exe`) naik dua tingkat.
pub fn root_from_handler(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    let exe = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        cmd.split_whitespace().next()?
    };
    let dir = Path::new(exe).parent()?;
    let parent_name = dir
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_string());
    if parent_name.is_some_and(|n| VERSION_DIRS.iter().any(|v| v.eq_ignore_ascii_case(&n))) {
        return dir.parent()?.parent().map(Path::to_path_buf);
    }
    Some(dir.to_path_buf())
}

/// Gabungkan hasil per root (root yang sama hanya sekali; sumber non-registry diutamakan).
fn dedup(list: Vec<RobloxInstall>) -> Vec<RobloxInstall> {
    let mut map: BTreeMap<String, RobloxInstall> = BTreeMap::new();
    for i in list {
        let key = i.root.to_ascii_lowercase();
        map.entry(key).or_insert(i);
    }
    let mut v: Vec<RobloxInstall> = map.into_values().collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.modified));
    v
}

/// Kandidat dari lokasi standar. `handler_cmd` = isi registry `roblox-player\shell\open\command`.
pub fn discover_in(
    local: Option<&Path>,
    roaming: Option<&Path>,
    program_files: &[PathBuf],
    handler_cmd: Option<&str>,
) -> Vec<RobloxInstall> {
    let mut out = Vec::new();
    if let Some(l) = local {
        scan_children(l, &mut out);
    }
    if let Some(r) = roaming {
        scan_children(r, &mut out);
    }
    for pf in program_files {
        if let Some(i) = inspect_root(&pf.join("Roblox"), InstallSource::Vanilla) {
            out.push(i);
        }
    }
    if let Some(root) = handler_cmd.and_then(root_from_handler) {
        if let Some(i) = inspect_root(&root, InstallSource::Registry) {
            out.push(i);
        }
    }
    dedup(out)
}

/// Tandai `up_to_date` terhadap `clientVersionUpload` live.
pub fn mark_live(list: &mut [RobloxInstall], live_version: &str) {
    for i in list {
        i.up_to_date = Some(i.version.eq_ignore_ascii_case(live_version));
    }
}

/// Pilih install untuk launch: pilihan user bila masih ada, else yang up-to-date terbaru, else terbaru.
pub fn choose<'a>(list: &'a [RobloxInstall], selected: Option<&str>) -> Option<&'a RobloxInstall> {
    if let Some(sel) = selected {
        if let Some(i) = list.iter().find(|i| i.root.eq_ignore_ascii_case(sel)) {
            return Some(i);
        }
    }
    list.iter()
        .find(|i| i.up_to_date == Some(true))
        .or_else(|| list.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tmp() -> Tmp {
        let d = std::env::temp_dir().join(format!("fynx-install-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&d);
        Tmp(d)
    }

    fn fake_build(root: &Path, vdir: &str, ver: &str) {
        let d = root.join(vdir).join(ver);
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join(ROBLOX_EXE), b"x");
    }

    #[test]
    fn finds_vanilla_and_unknown_bootstrappers() {
        let t = tmp();
        let local = t.0.join("Local");
        let roaming = t.0.join("Roaming");
        fake_build(&local.join("Roblox"), "Versions", "version-aaa");
        fake_build(&local.join("Fishstrap"), "Versions", "version-bbb");
        fake_build(&roaming.join("SomeNewStrap"), "RblxVersions", "version-ccc");
        // Folder versi tanpa exe (mis. Studio) diabaikan.
        let _ =
            std::fs::create_dir_all(local.join("Studioish").join("Versions").join("version-ddd"));
        let found = discover_in(Some(&local), Some(&roaming), &[], None);
        let mut names: Vec<_> = found.iter().map(|i| (i.name.as_str(), i.source)).collect();
        names.sort_by_key(|n| n.0);
        assert_eq!(
            names,
            [
                ("Fishstrap", InstallSource::Bootstrapper),
                ("Roblox", InstallSource::Vanilla),
                ("SomeNewStrap", InstallSource::Bootstrapper)
            ]
        );
    }

    #[test]
    fn picks_newest_build_per_root() {
        let t = tmp();
        let root = t.0.join("Roblox");
        fake_build(&root, "Versions", "version-old");
        std::thread::sleep(std::time::Duration::from_millis(30));
        fake_build(&root, "Versions", "version-new");
        let i = inspect_root(&root, InstallSource::Vanilla);
        assert_eq!(i.map(|i| i.version), Some("version-new".into()));
    }

    #[test]
    fn handler_command_roots() {
        assert_eq!(
            root_from_handler(r#""C:\Users\u\AppData\Local\Bloxstrap\Bloxstrap.exe" -player "%1""#),
            Some(PathBuf::from(r"C:\Users\u\AppData\Local\Bloxstrap"))
        );
        assert_eq!(
            root_from_handler(r#""C:\R\Versions\version-1\RobloxPlayerBeta.exe" %1"#),
            Some(PathBuf::from(r"C:\R"))
        );
        assert_eq!(root_from_handler(""), None);
    }

    #[test]
    fn registry_root_dedups_with_scan() {
        let t = tmp();
        let local = t.0.join("Local");
        fake_build(&local.join("Bloxstrap"), "Versions", "version-x");
        let cmd = format!(
            "\"{}\" -player \"%1\"",
            local.join("Bloxstrap").join("Bloxstrap.exe").display()
        );
        let found = discover_in(Some(&local), None, &[], Some(&cmd));
        assert_eq!(found.len(), 1);
        assert_eq!(
            found.first().map(|i| i.source),
            Some(InstallSource::Bootstrapper)
        );
    }

    #[test]
    fn choose_prefers_selection_then_live() {
        let mk = |root: &str, m: u64, live: bool| RobloxInstall {
            root: root.into(),
            name: root.into(),
            source: InstallSource::Vanilla,
            version: "v".into(),
            exe_path: String::new(),
            modified: m,
            up_to_date: Some(live),
            modifications_dir: None,
        };
        let list = [mk("A", 3, false), mk("B", 2, true)];
        assert_eq!(choose(&list, None).map(|i| i.root.as_str()), Some("B"));
        assert_eq!(choose(&list, Some("a")).map(|i| i.root.as_str()), Some("A"));
        assert_eq!(
            choose(&list, Some("gone")).map(|i| i.root.as_str()),
            Some("B")
        );
        assert!(choose(&[], None).is_none());
    }
}
