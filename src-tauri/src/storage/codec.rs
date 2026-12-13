//! Konversi nilai kolom SQLite ⇄ model (target, enum, JSON).

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::models::target::{Target, TargetKind};

/// Target disimpan sebagai `(target_kind, target_value)` sesuai skema:
/// - place          → "placeId"
/// - private_server → "placeId:linkCode"
/// - job            → "placeId:jobId"
/// - share_link     → "code"
/// - private_access → "placeId:accessCode"
pub fn encode_target(t: &Target) -> (&'static str, String) {
    let place = t.place_id.map(|p| p.to_string()).unwrap_or_default();
    let code = t.code.clone().unwrap_or_default();
    match t.kind {
        TargetKind::Place => ("place", place),
        TargetKind::PrivateServer => ("private_server", format!("{place}:{code}")),
        TargetKind::Job => ("job", format!("{place}:{code}")),
        TargetKind::ShareLink => ("share_link", code),
        TargetKind::PrivateAccess => ("private_access", format!("{place}:{code}")),
    }
}

fn place_code(value: &str) -> AppResult<(u64, String)> {
    let (p, c) = value
        .split_once(':')
        .ok_or_else(|| AppError::Db(format!("target_value tidak valid: {value}")))?;
    let place = p
        .parse::<u64>()
        .map_err(|_| AppError::Db(format!("placeId tidak valid: {p}")))?;
    if c.is_empty() {
        return Err(AppError::Db("kode target kosong".into()));
    }
    Ok((place, c.to_owned()))
}

pub fn decode_target(kind: Option<&str>, value: Option<&str>) -> AppResult<Option<Target>> {
    let (Some(kind), Some(value)) = (kind, value) else {
        return Ok(None);
    };
    let t = match kind {
        "place" => Target::place(
            value
                .parse()
                .map_err(|_| AppError::Db(format!("placeId tidak valid: {value}")))?,
        ),
        "private_server" | "job" | "private_access" => {
            let (place, code) = place_code(value)?;
            Target {
                kind: match kind {
                    "job" => TargetKind::Job,
                    "private_access" => TargetKind::PrivateAccess,
                    _ => TargetKind::PrivateServer,
                },
                place_id: Some(place),
                code: Some(code),
            }
        }
        "share_link" => Target {
            kind: TargetKind::ShareLink,
            place_id: None,
            code: Some(value.to_owned()),
        },
        other => return Err(AppError::Db(format!("target_kind tidak dikenal: {other}"))),
    };
    Ok(Some(t))
}

/// Enum serde (snake_case) → teks kolom, mis. `WindowMode::Headless` → "headless".
pub fn enum_to_str<T: Serialize>(v: &T) -> AppResult<String> {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => Ok(s),
        _ => Err(AppError::Db("enum tidak bisa diserialisasi".into())),
    }
}

pub fn enum_from_str<T: DeserializeOwned>(s: &str) -> AppResult<T> {
    serde_json::from_value(serde_json::Value::String(s.to_owned()))
        .map_err(|_| AppError::Db(format!("nilai enum tidak dikenal: {s}")))
}

pub fn to_json<T: Serialize>(v: &T) -> AppResult<String> {
    serde_json::to_string(v).map_err(|e| AppError::Db(e.to_string()))
}

pub fn from_json_opt<T: DeserializeOwned>(s: Option<&str>) -> AppResult<Option<T>> {
    s.map(|s| serde_json::from_str(s).map_err(|e| AppError::Db(e.to_string())))
        .transpose()
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::account::{CpuProfile, WindowMode};

    fn roundtrip(t: Target) {
        let (k, v) = encode_target(&t);
        let back = decode_target(Some(k), Some(&v)).ok().flatten();
        assert_eq!(back, Some(t));
    }

    #[test]
    fn target_roundtrips() {
        roundtrip(Target::place(920_587_237));
        roundtrip(Target {
            kind: TargetKind::PrivateServer,
            place_id: Some(1),
            code: Some("ABC123".into()),
        });
        roundtrip(Target {
            kind: TargetKind::Job,
            place_id: Some(2),
            code: Some("3f2a1b4c-0000-4000-8000-000000000001".into()),
        });
        roundtrip(Target {
            kind: TargetKind::ShareLink,
            place_id: None,
            code: Some("x1y2".into()),
        });
    }

    #[test]
    fn missing_target_is_none() {
        assert!(matches!(decode_target(None, None), Ok(None)));
        assert!(matches!(decode_target(Some("place"), None), Ok(None)));
    }

    #[test]
    fn bad_target_values_error() {
        assert!(decode_target(Some("place"), Some("abc")).is_err());
        assert!(decode_target(Some("job"), Some("123")).is_err());
        assert!(decode_target(Some("job"), Some("123:")).is_err());
        assert!(decode_target(Some("aneh"), Some("1")).is_err());
    }

    #[test]
    fn enums_roundtrip_as_text() {
        assert_eq!(
            enum_to_str(&WindowMode::Headless).ok().as_deref(),
            Some("headless")
        );
        assert_eq!(
            enum_from_str::<CpuProfile>("farm").ok(),
            Some(CpuProfile::Farm)
        );
        assert!(enum_from_str::<CpuProfile>("turbo").is_err());
    }
}
