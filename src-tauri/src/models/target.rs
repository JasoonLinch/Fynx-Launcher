//! Target game sebuah akun/launch.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// Server publik acak dari sebuah place.
    Place,
    /// Private server via `privateServerLinkCode`.
    PrivateServer,
    /// Server spesifik (Job ID).
    Job,
    /// Link share `roblox.com/share?code=…&type=Server` — perlu di-resolve online.
    ShareLink,
    /// Private server via `accessCode` (dari daftar private server akun).
    PrivateAccess,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    pub kind: TargetKind,
    /// Kosong hanya untuk `ShareLink` yang belum di-resolve.
    pub place_id: Option<u64>,
    /// linkCode (private server), jobId (job), atau code (share link).
    pub code: Option<String>,
}

impl Target {
    pub fn place(place_id: u64) -> Self {
        Self {
            kind: TargetKind::Place,
            place_id: Some(place_id),
            code: None,
        }
    }
}
