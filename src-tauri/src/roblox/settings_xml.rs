//! Edit `GlobalBasicSettings_*.xml` Roblox (spec §9.1–9.2).
//!
//! Diverifikasi 2026-12-13 pada file `%LOCALAPPDATA%\Roblox\GlobalBasicSettings_13.xml` (client 0.750):
//! `<Item class="UserGameSettings"><Properties>` berisi `<int name="FramerateCap">` (-1 = bawaan)
//! dan `<token name="SavedQualityLevel">` (0 = otomatis, 1–10 manual).
//!
//! Hanya elemen yang diminta yang diubah; sisa file tetap byte-per-byte. Elemen ganda dibersihkan.

use std::ops::Range;
use std::path::{Path, PathBuf};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::error::{AppError, AppResult};

pub const FRAMERATE_CAP: &str = "FramerateCap";
pub const SAVED_QUALITY: &str = "SavedQualityLevel";
/// "Unlimited" = nilai sangat tinggi.
pub const FPS_UNLIMITED: i32 = 9999;

/// Satu properti di dalam `UserGameSettings/Properties`.
struct Prop {
    /// Rentang byte seluruh elemen (`<int …>…</int>` atau `<int …/>`).
    span: Range<usize>,
    tag: String,
    value: Range<usize>,
}

struct Scan {
    props: Vec<Prop>,
    /// Posisi awal `</Properties>` milik UserGameSettings.
    props_end: usize,
}

fn attr_is(e: &BytesStart<'_>, key: &str, val: &str) -> bool {
    e.try_get_attribute(key)
        .ok()
        .flatten()
        .is_some_and(|a| a.value.as_ref() == val)
}

fn xml_err(e: impl std::fmt::Display) -> AppError {
    AppError::invalid(format!("File setting Roblox tidak bisa dibaca: {e}"))
}

fn scan(xml: &str, name: &str) -> AppResult<Scan> {
    let mut r = Reader::from_str(xml);
    let mut depth = 0usize;
    let mut ugs_depth: Option<usize> = None;
    let mut props_depth: Option<usize> = None;
    let mut out = Vec::new();
    // Elemen kandidat yang sedang terbuka: (awal, tag, awal nilai).
    let mut open: Option<(usize, String, usize)> = None;
    loop {
        let before = usize::try_from(r.buffer_position()).map_err(xml_err)?;
        let ev = r.read_event().map_err(xml_err)?;
        let after = usize::try_from(r.buffer_position()).map_err(xml_err)?;
        match ev {
            Event::Start(e) => {
                depth += 1;
                if ugs_depth.is_none()
                    && e.name().as_ref() == "Item"
                    && attr_is(&e, "class", "UserGameSettings")
                {
                    ugs_depth = Some(depth);
                } else if ugs_depth.is_some_and(|d| depth == d + 1)
                    && e.name().as_ref() == "Properties"
                {
                    props_depth = Some(depth);
                } else if props_depth.is_some_and(|d| depth == d + 1) && attr_is(&e, "name", name) {
                    let tag = e.name().as_ref().to_string();
                    open = Some((before, tag, after));
                }
            }
            Event::Empty(e) => {
                if props_depth.is_some_and(|d| depth == d) && attr_is(&e, "name", name) {
                    let tag = e.name().as_ref().to_string();
                    out.push(Prop {
                        span: before..after,
                        tag,
                        value: after..after,
                    });
                }
            }
            Event::End(_) => {
                if let Some((start, tag, vstart)) =
                    open.take_if(|_| props_depth.is_some_and(|d| depth == d + 1))
                {
                    out.push(Prop {
                        span: start..after,
                        tag,
                        value: vstart..before,
                    });
                }
                if props_depth == Some(depth) {
                    return Ok(Scan {
                        props: out,
                        props_end: before,
                    });
                }
                depth = depth.saturating_sub(1);
            }
            Event::Eof => {
                return Err(AppError::invalid(
                    "Bagian UserGameSettings tidak ditemukan di file setting Roblox",
                ))
            }
            _ => {}
        }
    }
}

/// Nilai mentah properti (yang pertama bila ganda).
pub fn get(xml: &str, name: &str) -> AppResult<Option<String>> {
    let s = scan(xml, name)?;
    Ok(s.props
        .first()
        .map(|p| xml[p.value.clone()].trim().to_string()))
}

/// Set properti `name` ke `value`. Elemen ganda dihapus; bila belum ada, ditambahkan dengan `tag`.
pub fn set(xml: &str, tag: &str, name: &str, value: &str) -> AppResult<String> {
    let s = scan(xml, name)?;
    let Some(first) = s.props.first() else {
        let mut out = String::with_capacity(xml.len() + 64);
        out.push_str(&xml[..s.props_end]);
        out.push_str(&format!("\t<{tag} name=\"{name}\">{value}</{tag}>\n\t\t"));
        out.push_str(&xml[s.props_end..]);
        return Ok(out);
    };
    let mut out = String::with_capacity(xml.len());
    let mut cursor = 0;
    for (i, p) in s.props.iter().enumerate() {
        if i == 0 {
            out.push_str(&xml[cursor..p.span.start]);
            out.push_str(&format!("<{0} name=\"{name}\">{value}</{0}>", first.tag));
        } else {
            // Duplikat: buang beserta spasi/indentasi sebelumnya.
            let prefix = &xml[cursor..p.span.start];
            out.push_str(prefix.trim_end());
        }
        cursor = p.span.end;
    }
    out.push_str(&xml[cursor..]);
    Ok(out)
}

/// Normalisasi nilai FPS dari file (bisa negatif/float). `None` bila bukan angka.
pub fn parse_fps(raw: &str) -> Option<i32> {
    let v: f64 = raw.trim().parse().ok()?;
    v.is_finite()
        .then(|| v.round().clamp(-1.0, f64::from(FPS_UNLIMITED)) as i32)
}

/// File `GlobalBasicSettings_<n>.xml` dengan versi tertinggi (bukan varian Studio).
pub fn find_file(roblox_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(roblox_dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let n: u32 = name
                .strip_prefix("GlobalBasicSettings_")?
                .strip_suffix(".xml")?
                .parse()
                .ok()?;
            Some((n, e.path()))
        })
        .max_by_key(|(n, _)| *n)
        .map(|(_, p)| p)
}

pub fn default_file() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")?;
    find_file(&PathBuf::from(local).join("Roblox"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<roblox version=\"4\">\n\t<External>null</External>\n\t<Item class=\"UserGameSettings\" referent=\"RBX1\">\n\t\t<Properties>\n\t\t\t<bool name=\"AllTutorialsDisabled\">false</bool>\n\t\t\t<int name=\"FramerateCap\">-1</int>\n\t\t\t<token name=\"SavedQualityLevel\">10</token>\n\t\t</Properties>\n\t</Item>\n\t<Item class=\"Other\">\n\t\t<Properties>\n\t\t\t<int name=\"FramerateCap\">5</int>\n\t\t</Properties>\n\t</Item>\n</roblox>\n";

    #[test]
    fn replaces_only_target_element() {
        let Ok(out) = set(XML, "int", FRAMERATE_CAP, "60") else {
            panic!("set")
        };
        assert_eq!(
            out,
            XML.replacen(
                "<int name=\"FramerateCap\">-1</int>",
                "<int name=\"FramerateCap\">60</int>",
                1
            )
        );
        assert_eq!(
            get(&out, FRAMERATE_CAP).ok().flatten().as_deref(),
            Some("60")
        );
        // Item lain tidak tersentuh.
        assert!(out.contains("<int name=\"FramerateCap\">5</int>"));
        let Ok(q) = set(&out, "token", SAVED_QUALITY, "3") else {
            panic!("set")
        };
        assert_eq!(get(&q, SAVED_QUALITY).ok().flatten().as_deref(), Some("3"));
    }

    #[test]
    fn removes_duplicates_and_inserts_missing() {
        let dup = XML.replace(
            "<token name=\"SavedQualityLevel\">10</token>",
            "<int name=\"FramerateCap\">30.5</int>\n\t\t\t<int name=\"FramerateCap\"/>\n\t\t\t<token name=\"SavedQualityLevel\">10</token>",
        );
        let Ok(out) = set(&dup, "int", FRAMERATE_CAP, "144") else {
            panic!("set")
        };
        assert_eq!(out.matches("name=\"FramerateCap\">144<").count(), 1);
        assert_eq!(out.matches("FramerateCap").count(), 2); // satu di UGS, satu di Item lain
        assert!(out.contains(
            "<int name=\"FramerateCap\">144</int>\n\t\t\t<token name=\"SavedQualityLevel\">"
        ));

        let missing = XML.replace("\n\t\t\t<int name=\"FramerateCap\">-1</int>", "");
        let Ok(out) = set(&missing, "int", FRAMERATE_CAP, "30") else {
            panic!("set")
        };
        assert!(out.contains("<token name=\"SavedQualityLevel\">10</token>\n\t\t\t<int name=\"FramerateCap\">30</int>\n\t\t</Properties>"));
    }

    #[test]
    fn fps_values_and_errors() {
        assert_eq!(parse_fps("-1"), Some(-1));
        assert_eq!(parse_fps(" 59.6 "), Some(60));
        assert_eq!(parse_fps("-50"), Some(-1));
        assert_eq!(parse_fps("1e9"), Some(FPS_UNLIMITED));
        assert_eq!(parse_fps("abc"), None);
        assert!(set("<roblox></roblox>", "int", FRAMERATE_CAP, "1").is_err());
        assert!(set("<roblox><Item", "int", FRAMERATE_CAP, "1").is_err());
    }

    #[test]
    fn picks_highest_version_file() {
        let d = std::env::temp_dir().join(format!("fynx-xml-{}", uuid::Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&d);
        for f in [
            "GlobalBasicSettings_9.xml",
            "GlobalBasicSettings_13.xml",
            "GlobalBasicSettings_13_Studio.xml",
        ] {
            let _ = std::fs::write(d.join(f), "x");
        }
        assert_eq!(find_file(&d), Some(d.join("GlobalBasicSettings_13.xml")));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// File asli di PC ini: hanya dibaca, tidak ditulis.
    #[test]
    #[ignore = "butuh instalasi Roblox"]
    fn live_file_changes_only_two_lines() {
        let Some(path) = default_file() else {
            panic!("file tidak ada")
        };
        let Ok(orig) = std::fs::read_to_string(&path) else {
            panic!("baca")
        };
        let Ok(a) = set(&orig, "int", FRAMERATE_CAP, "60") else {
            panic!("fps")
        };
        let Ok(b) = set(&a, "token", SAVED_QUALITY, "3") else {
            panic!("quality")
        };
        let diff = orig.lines().zip(b.lines()).filter(|(x, y)| x != y).count();
        assert_eq!(orig.lines().count(), b.lines().count());
        assert!(diff <= 2, "baris berubah: {diff}");
        assert_eq!(get(&b, FRAMERATE_CAP).ok().flatten().as_deref(), Some("60"));
    }
}
