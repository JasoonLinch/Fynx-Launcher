//! Parser input target game (spec §7.4). Murni offline — link share hanya
//! dikenali di sini; resolve ke private server dilakukan online di fase Games.
//!
//! Format yang diterima:
//! - `920587237` (Place ID)
//! - `https://www.roblox.com/games/920587237/Nama-Game` (termasuk prefix locale `/id/games/…`)
//! - `…/games/920587237/…?privateServerLinkCode=123` (private server)
//! - `…/games/start?placeId=1&gameInstanceId=<uuid>` atau `roblox://placeId=1&gameInstanceId=<uuid>` (job)
//! - `920587237:<uuid>` atau `920587237 <uuid>` (job)
//! - `https://www.roblox.com/share?code=abc&type=Server` (share link)

use url::Url;

use crate::error::{AppError, AppResult};
use crate::models::target::{Target, TargetKind};

const MAX_CODE_LEN: usize = 128;

fn err(msg: &str) -> AppError {
    AppError::invalid(msg)
}

fn parse_place_id(s: &str) -> AppResult<u64> {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(err("Place ID harus berupa angka"));
    }
    match s.parse::<u64>() {
        Ok(0) | Err(_) => Err(err("Place ID tidak valid")),
        Ok(id) => Ok(id),
    }
}

/// Job ID Roblox berformat UUID (8-4-4-4-12 hex).
pub fn is_job_id(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    parts.len() == 5
        && parts
            .iter()
            .zip([8usize, 4, 4, 4, 12])
            .all(|(p, len)| p.len() == len && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn valid_code(code: &str) -> AppResult<String> {
    let code = code.trim();
    if code.is_empty()
        || code.len() > MAX_CODE_LEN
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(err("Kode link tidak valid"));
    }
    Ok(code.to_string())
}

fn job(place_id: u64, job_id: &str) -> AppResult<Target> {
    let job_id = job_id.trim().to_ascii_lowercase();
    if !is_job_id(&job_id) {
        return Err(err("Job ID harus berformat UUID"));
    }
    Ok(Target {
        kind: TargetKind::Job,
        place_id: Some(place_id),
        code: Some(job_id),
    })
}

fn is_roblox_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "roblox.com" || host.ends_with(".roblox.com")
}

fn query(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.is_empty())
}

fn parse_web_url(url: &Url) -> AppResult<Target> {
    let host = url.host_str().unwrap_or_default();
    if !is_roblox_host(host) {
        return Err(err("Link harus dari roblox.com"));
    }
    let segments: Vec<&str> = url.path_segments().map(|s| s.collect()).unwrap_or_default();

    if segments.iter().any(|s| s.eq_ignore_ascii_case("share")) {
        let code = query(url, "code").ok_or_else(|| err("Link share tanpa kode"))?;
        let kind = query(url, "type").unwrap_or_default();
        if !kind.eq_ignore_ascii_case("server") {
            return Err(err("Hanya link share bertipe Server yang didukung"));
        }
        return Ok(Target {
            kind: TargetKind::ShareLink,
            place_id: None,
            code: Some(valid_code(&code)?),
        });
    }

    // Cari segmen setelah "games" (melewati prefix locale seperti /id/).
    let after_games = segments
        .iter()
        .position(|s| s.eq_ignore_ascii_case("games"))
        .and_then(|i| segments.get(i + 1))
        .copied();

    let place_id = match after_games {
        Some(seg) if seg.bytes().all(|b| b.is_ascii_digit()) && !seg.is_empty() => {
            parse_place_id(seg)?
        }
        _ => match query(url, "placeId") {
            Some(id) => parse_place_id(&id)?,
            None => return Err(err("Link tidak berisi Place ID")),
        },
    };

    if let Some(code) = query(url, "privateServerLinkCode") {
        return Ok(Target {
            kind: TargetKind::PrivateServer,
            place_id: Some(place_id),
            code: Some(valid_code(&code)?),
        });
    }
    if let Some(job_id) = query(url, "gameInstanceId").or_else(|| query(url, "jobId")) {
        return job(place_id, &job_id);
    }
    Ok(Target::place(place_id))
}

/// `roblox://placeId=1&gameInstanceId=…` (deep link lama) atau
/// `roblox://experiences/start?placeId=1…`.
fn parse_deep_link(raw: &str) -> AppResult<Target> {
    let rest = raw.split_once("://").map(|(_, r)| r).unwrap_or_default();
    let qs = rest.split_once('?').map(|(_, q)| q).unwrap_or(rest);
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(qs.as_bytes())
        .map(|(k, v)| (k.to_ascii_lowercase(), v.into_owned()))
        .collect();
    let get = |k: &str| {
        pairs
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.clone())
    };

    let place_id = parse_place_id(&get("placeid").ok_or_else(|| err("Deep link tanpa placeId"))?)?;
    if let Some(code) = get("linkcode") {
        return Ok(Target {
            kind: TargetKind::PrivateServer,
            place_id: Some(place_id),
            code: Some(valid_code(&code)?),
        });
    }
    match get("gameinstanceid") {
        Some(job_id) => job(place_id, &job_id),
        None => Ok(Target::place(place_id)),
    }
}

/// Ubah input bebas dari user menjadi [`Target`].
pub fn parse_target(input: &str) -> AppResult<Target> {
    let s = input.trim();
    if s.is_empty() {
        return Err(err("Target kosong"));
    }

    if s.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(Target::place(parse_place_id(s)?));
    }

    // "placeId:jobId" atau "placeId jobId"
    if let Some((place, job_id)) = s.split_once([':', ' ']) {
        if place.bytes().all(|b| b.is_ascii_digit()) && is_job_id(job_id.trim()) {
            return job(parse_place_id(place)?, job_id);
        }
    }

    if is_job_id(s) {
        return Err(err(
            "Job ID saja tidak cukup — gunakan format placeId:jobId atau tempel link server",
        ));
    }

    let lower = s.to_ascii_lowercase();
    if lower.starts_with("roblox://") {
        return parse_deep_link(s);
    }

    let with_scheme = if lower.starts_with("http://") || lower.starts_with("https://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| err("Format target tidak dikenali"))?;
    parse_web_url(&url)
}

#[cfg(test)]
mod tests {
    use super::*;

    const JOB: &str = "1b2c3d4e-0000-4abc-9def-0123456789ab";

    fn ok(input: &str) -> Target {
        match parse_target(input) {
            Ok(t) => t,
            Err(e) => panic!("{input:?} gagal: {e}"),
        }
    }

    #[test]
    fn plain_place_id() {
        assert_eq!(ok("  920587237 "), Target::place(920587237));
    }

    #[test]
    fn game_url_variants() {
        for input in [
            "https://www.roblox.com/games/920587237/Some-Game",
            "www.roblox.com/games/920587237",
            "roblox.com/id/games/920587237/Nama?ref=x",
            "https://web.roblox.com/games/920587237/",
            "https://www.roblox.com/games/start?placeId=920587237",
        ] {
            assert_eq!(ok(input), Target::place(920587237), "{input}");
        }
    }

    #[test]
    fn private_server_link() {
        let t = ok("https://www.roblox.com/games/123/X?privateServerLinkCode=987654321");
        assert_eq!(t.kind, TargetKind::PrivateServer);
        assert_eq!(t.place_id, Some(123));
        assert_eq!(t.code.as_deref(), Some("987654321"));
    }

    #[test]
    fn job_formats() {
        for input in [
            format!("123:{JOB}"),
            format!("123 {JOB}"),
            format!("https://www.roblox.com/games/start?placeId=123&gameInstanceId={JOB}"),
            format!("roblox://placeId=123&gameInstanceId={JOB}"),
            format!(
                "roblox://experiences/start?placeId=123&gameInstanceId={}",
                JOB.to_uppercase()
            ),
        ] {
            let t = ok(&input);
            assert_eq!(t.kind, TargetKind::Job, "{input}");
            assert_eq!(t.place_id, Some(123));
            assert_eq!(t.code.as_deref(), Some(JOB));
        }
    }

    #[test]
    fn share_link() {
        let t = ok("https://www.roblox.com/share?code=a1b2c3d4&type=Server");
        assert_eq!(t.kind, TargetKind::ShareLink);
        assert_eq!(t.place_id, None);
        assert_eq!(t.code.as_deref(), Some("a1b2c3d4"));
    }

    #[test]
    fn rejects_bad_input() {
        for input in [
            "",
            "0",
            "abc",
            JOB,
            "https://evil.com/games/123",
            "https://roblox.com.evil.test/games/123",
            "https://www.roblox.com/home",
            "https://www.roblox.com/share?code=abc&type=Profile",
            "https://www.roblox.com/games/123?privateServerLinkCode=a%20b",
            "99999999999999999999999",
            "123:not-a-uuid",
        ] {
            assert!(parse_target(input).is_err(), "{input:?} seharusnya ditolak");
        }
    }

    #[test]
    fn job_id_shape() {
        assert!(is_job_id(JOB));
        assert!(!is_job_id("1b2c3d4e00004abc9def0123456789ab"));
        assert!(!is_job_id("zzzzzzzz-0000-4abc-9def-0123456789ab"));
    }
}
