//! Builder URI `roblox-player:` (spec §7.5).
//!
//! Diverifikasi 2026-12-13 terhadap launcher resmi di bundle JS www.roblox.com:
//! `roblox-player:1+launchmode:play+gameinfo:{enc(ticket)}+launchtime:{ms}+placelauncherurl:{enc(url)}
//!  +browsertrackerid:{id}+robloxLocale:{loc}+gameLocale:{loc}`
//! dengan URL `https://www.roblox.com/Game/PlaceLauncher.ashx?request=…&browserTrackerId=…&…`
//! (query di-encode per komponen, `%20` → `+`). Client hanya membaca parameter URL ini.
//!
//! Mode beranda (tanpa game): `launchmode:app` tanpa `placelauncherurl`. Diverifikasi
//! 2026-12-13 dari string `RobloxPlayerBeta.exe` 0.750: mode `play` = "launching of a game",
//! `app` = "launching of an app"; tiket/launchtime/btid/locale tetap dibaca.

use crate::models::target::{Target, TargetKind};

const PLACE_LAUNCHER: &str = "https://www.roblox.com/Game/PlaceLauncher.ashx";
const LOCALE: &str = "en_us";

/// Setara `encodeURIComponent` JavaScript.
pub fn encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Target yang siap diluncurkan (share link sudah di-resolve).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinRequest {
    /// Tanpa target: buka aplikasi Roblox di beranda.
    Home,
    Game {
        place_id: u64,
    },
    Job {
        place_id: u64,
        job_id: String,
    },
    Private {
        place_id: u64,
        link_code: String,
    },
    /// Private server lewat `accessCode` (rahasia join; jangan di-log).
    PrivateAccess {
        place_id: u64,
        access_code: String,
    },
}

impl JoinRequest {
    /// `None` untuk share link (harus di-resolve online dulu) atau target tidak lengkap.
    pub fn from_target(t: &Target) -> Option<Self> {
        let place_id = t.place_id?;
        match t.kind {
            TargetKind::Place => Some(Self::Game { place_id }),
            TargetKind::Job => Some(Self::Job {
                place_id,
                job_id: t.code.clone()?,
            }),
            TargetKind::PrivateServer => Some(Self::Private {
                place_id,
                link_code: t.code.clone()?,
            }),
            TargetKind::PrivateAccess => Some(Self::PrivateAccess {
                place_id,
                access_code: t.code.clone()?,
            }),
            TargetKind::ShareLink => None,
        }
    }

    /// Kembali ke `Target` (untuk relaunch ke game yang sama). `None` = beranda.
    pub fn to_target(&self) -> Option<Target> {
        Some(match self {
            Self::Home => return None,
            Self::Game { place_id } => Target::place(*place_id),
            Self::Job { place_id, job_id } => Target {
                kind: TargetKind::Job,
                place_id: Some(*place_id),
                code: Some(job_id.clone()),
            },
            Self::Private {
                place_id,
                link_code,
            } => Target {
                kind: TargetKind::PrivateServer,
                place_id: Some(*place_id),
                code: Some(link_code.clone()),
            },
            Self::PrivateAccess {
                place_id,
                access_code,
            } => Target {
                kind: TargetKind::PrivateAccess,
                place_id: Some(*place_id),
                code: Some(access_code.clone()),
            },
        })
    }

    pub fn job_id(&self) -> Option<&str> {
        match self {
            Self::Job { job_id, .. } => Some(job_id),
            _ => None,
        }
    }

    pub fn place_id(&self) -> Option<u64> {
        match self {
            Self::Home => None,
            Self::Game { place_id }
            | Self::Job { place_id, .. }
            | Self::Private { place_id, .. }
            | Self::PrivateAccess { place_id, .. } => Some(*place_id),
        }
    }
}

pub struct LaunchParams<'a> {
    pub ticket: &'a str,
    pub launch_time_ms: u64,
    pub browser_tracker_id: u64,
    pub join_attempt_id: &'a str,
}

/// `None` untuk beranda (tidak ada place yang diminta).
pub fn place_launcher_url(
    req: &JoinRequest,
    tracker: u64,
    join_attempt_id: &str,
) -> Option<String> {
    let tracker = tracker.to_string();
    let place = req.place_id()?.to_string();
    let mut q: Vec<(&str, &str)> = Vec::new();
    match req {
        JoinRequest::Home => return None,
        JoinRequest::Game { .. } => {
            q.extend([
                ("request", "RequestGame"),
                ("browserTrackerId", &tracker),
                ("placeId", &place),
            ]);
            q.push(("isPlayTogetherGame", "false"));
        }
        JoinRequest::Job { job_id, .. } => {
            q.extend([
                ("request", "RequestGameJob"),
                ("browserTrackerId", &tracker),
                ("placeId", &place),
            ]);
            q.extend([("gameId", job_id.as_str()), ("isPlayTogetherGame", "false")]);
        }
        JoinRequest::Private { link_code, .. } => {
            q.extend([
                ("request", "RequestPrivateGame"),
                ("browserTrackerId", &tracker),
                ("placeId", &place),
            ]);
            q.push(("linkCode", link_code.as_str()));
        }
        JoinRequest::PrivateAccess { access_code, .. } => {
            q.extend([
                ("request", "RequestPrivateGame"),
                ("browserTrackerId", &tracker),
                ("placeId", &place),
            ]);
            q.push(("accessCode", access_code.as_str()));
        }
    }
    q.extend([
        ("joinAttemptId", join_attempt_id),
        ("joinAttemptOrigin", "PlayButton"),
    ]);
    let query = q
        .iter()
        .map(|(k, v)| format!("{}={}", encode_component(k), encode_component(v)))
        .collect::<Vec<_>>()
        .join("&")
        .replace("%20", "+");
    Some(format!("{PLACE_LAUNCHER}?{query}"))
}

/// URI lengkap. Berisi tiket sekali-pakai — jangan pernah di-log.
pub fn build_uri(req: &JoinRequest, p: &LaunchParams<'_>) -> String {
    let url = place_launcher_url(req, p.browser_tracker_id, p.join_attempt_id);
    let mode = if url.is_some() { "play" } else { "app" };
    let mut parts = vec![
        "roblox-player:1".to_string(),
        format!("launchmode:{mode}"),
        format!("gameinfo:{}", encode_component(p.ticket)),
        format!("launchtime:{}", p.launch_time_ms),
    ];
    if let Some(url) = url {
        parts.push(format!("placelauncherurl:{}", encode_component(&url)));
    }
    parts.extend([
        format!("browsertrackerid:{}", p.browser_tracker_id),
        format!("robloxLocale:{LOCALE}"),
        format!("gameLocale:{LOCALE}"),
    ]);
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "3f2a9b1c-1234-4abc-9def-0123456789ab";

    fn params() -> LaunchParams<'static> {
        LaunchParams {
            ticket: "AB+c/d=",
            launch_time_ms: 1_700_000_000_000,
            browser_tracker_id: 123_456_789,
            join_attempt_id: "11111111-2222-3333-4444-555555555555",
        }
    }

    #[test]
    fn encode_matches_js_encode_uri_component() {
        assert_eq!(
            encode_component("a b&c=d/e?f+g"),
            "a%20b%26c%3Dd%2Fe%3Ff%2Bg"
        );
        assert_eq!(encode_component("-_.!~*'()"), "-_.!~*'()");
        assert_eq!(encode_component("é"), "%C3%A9");
        assert_eq!(encode_component(":"), "%3A");
    }

    #[test]
    fn place_launcher_variants() {
        let id = "j";
        assert_eq!(
            place_launcher_url(&JoinRequest::Game { place_id: 1818 }, 7, id).unwrap_or_default(),
            "https://www.roblox.com/Game/PlaceLauncher.ashx?request=RequestGame&browserTrackerId=7&placeId=1818&isPlayTogetherGame=false&joinAttemptId=j&joinAttemptOrigin=PlayButton"
        );
        let job = place_launcher_url(
            &JoinRequest::Job {
                place_id: 1,
                job_id: JOB.into(),
            },
            7,
            id,
        )
        .unwrap_or_default();
        assert!(job.contains("request=RequestGameJob&browserTrackerId=7&placeId=1&gameId=3f2a9b1c-1234-4abc-9def-0123456789ab&"));
        let private = place_launcher_url(
            &JoinRequest::Private {
                place_id: 2,
                link_code: "9 9&x".into(),
            },
            7,
            id,
        )
        .unwrap_or_default();
        assert!(private
            .contains("request=RequestPrivateGame&browserTrackerId=7&placeId=2&linkCode=9+9%26x&"));
    }

    #[test]
    fn full_uri_shape() {
        let uri = build_uri(&JoinRequest::Game { place_id: 1818 }, &params());
        let parts: Vec<&str> = uri.split('+').collect();
        assert_eq!(parts.first(), Some(&"roblox-player:1"));
        assert_eq!(parts.get(1), Some(&"launchmode:play"));
        assert_eq!(parts.get(2), Some(&"gameinfo:AB%2Bc%2Fd%3D"));
        assert_eq!(parts.get(3), Some(&"launchtime:1700000000000"));
        assert!(parts.get(4).is_some_and(|p| p.starts_with("placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame%26")));
        assert_eq!(
            &parts[5..],
            [
                "browsertrackerid:123456789",
                "robloxLocale:en_us",
                "gameLocale:en_us"
            ]
        );
        // Tidak ada spasi atau '+' mentah dari isi (pemisah hanya '+').
        assert!(!uri.contains(' '));
        assert_eq!(parts.len(), 8);
    }

    #[test]
    fn home_uri_uses_app_mode_without_place_launcher() {
        assert_eq!(place_launcher_url(&JoinRequest::Home, 7, "j"), None);
        let uri = build_uri(&JoinRequest::Home, &params());
        assert_eq!(
            uri,
            "roblox-player:1+launchmode:app+gameinfo:AB%2Bc%2Fd%3D+launchtime:1700000000000\
             +browsertrackerid:123456789+robloxLocale:en_us+gameLocale:en_us"
        );
        assert_eq!(JoinRequest::Home.to_target(), None);
        assert_eq!(JoinRequest::Home.place_id(), None);
    }

    #[test]
    fn join_request_from_target() {
        let t = Target {
            kind: TargetKind::Job,
            place_id: Some(5),
            code: Some(JOB.into()),
        };
        assert_eq!(
            JoinRequest::from_target(&t),
            Some(JoinRequest::Job {
                place_id: 5,
                job_id: JOB.into()
            })
        );
        let share = Target {
            kind: TargetKind::ShareLink,
            place_id: None,
            code: Some("abc".into()),
        };
        assert!(JoinRequest::from_target(&share).is_none());
        let broken = Target {
            kind: TargetKind::PrivateServer,
            place_id: Some(1),
            code: None,
        };
        assert!(JoinRequest::from_target(&broken).is_none());
        assert_eq!(
            JoinRequest::from_target(&Target::place(9)).and_then(|r| r.place_id()),
            Some(9)
        );
        for t in [
            t,
            Target::place(3),
            Target {
                kind: TargetKind::PrivateServer,
                place_id: Some(1),
                code: Some("c".into()),
            },
        ] {
            assert_eq!(
                JoinRequest::from_target(&t).and_then(|r| r.to_target()),
                Some(t)
            );
        }
    }

    #[test]
    fn private_access_url() {
        let req = JoinRequest::PrivateAccess {
            place_id: 5,
            access_code: "ab-cd".into(),
        };
        let url = place_launcher_url(&req, 1, "j").unwrap_or_default();
        assert!(
            url.contains("request%3DRequestPrivateGame")
                || url.contains("request=RequestPrivateGame"),
            "{url}"
        );
        assert!(url.contains("accessCode"), "{url}");
        assert_eq!(
            req.to_target().and_then(|t| JoinRequest::from_target(&t)),
            Some(req)
        );
    }
}
