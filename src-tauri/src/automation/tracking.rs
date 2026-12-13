//! Tracking ke Discord (spec §11): screenshot jendela akun (di memori saja), crop opsional per
//! akun, dikirim `multipart/form-data` ke webhook milik user.
//!
//! Diverifikasi 2026-12-13 (docs.discord.com): `POST /api/webhooks/{id}/{token}`; field
//! `payload_json` (JSON non-file) + `files[n]`; `content` ≤ 2000 karakter; batas file default
//! 20 MiB; 429 → body `retry_after` (detik, float). URL webhook berisi token → tidak pernah di-log.

use std::time::Duration;

use reqwest::multipart::{Form, Part};
use reqwest::StatusCode;
use tauri::{AppHandle, Manager};

use super::settings::AutomationSettings;
use super::{clients, notify, Client, TempVisible};
use crate::error::{AppError, AppResult};
use crate::net;
use crate::state::{now_ms, AppState};
use crate::win::capture::{self, RelRect};

const MAX_WIDTH: u32 = 1280;
const QUALITY: u8 = 80;
const MAX_RETRY_WAIT: f64 = 15.0;

/// Gambar siap kirim untuk satu akun.
pub struct Shot {
    pub caption: String,
    pub jpeg: Vec<u8>,
}

pub fn format_uptime(secs: u64) -> String {
    let (h, m) = (secs / 3600, (secs % 3600) / 60);
    if h > 0 {
        format!("{h}j {m}m")
    } else {
        format!("{m}m")
    }
}

/// Tangkap satu client: munculkan sesaat bila headless/minimized, crop, perkecil, JPEG.
pub fn shoot(c: &Client, crop: Option<RelRect>) -> AppResult<Vec<u8>> {
    let shown = TempVisible::new(c);
    if shown.changed() {
        // Beri waktu client menggambar ulang frame.
        std::thread::sleep(Duration::from_millis(500));
    }
    let frame = capture::capture(c.hwnd);
    drop(shown);
    let frame = frame?;
    let frame = match crop {
        Some(r) => capture::crop(&frame, r),
        None => frame,
    };
    capture::to_jpeg(&capture::downscale(&frame, MAX_WIDTH), QUALITY)
}

fn collect(app: &AppHandle) -> Vec<Shot> {
    let state = app.state::<AppState>();
    let mut out = Vec::new();
    for c in clients(app) {
        let Ok(acc) = state.db().and_then(|db| db.get_account(&c.account_id)) else {
            continue;
        };
        if !acc.tracking_enabled {
            continue;
        }
        let crop = acc.tracking_crop.map(|k| RelRect {
            x: k.x,
            y: k.y,
            w: k.w,
            h: k.h,
        });
        let game = c
            .place_id
            .and_then(|p| {
                state
                    .db()
                    .ok()?
                    .game_name(p)
                    .ok()
                    .flatten()
                    .or(Some(format!("Place {p}")))
            })
            .unwrap_or_else(|| "Beranda Roblox".into());
        let uptime = format_uptime(now_ms().saturating_sub(c.started_at) / 1000);
        let name = acc.alias.unwrap_or(acc.username);
        match shoot(&c, crop) {
            Ok(jpeg) => out.push(Shot {
                caption: format!("**{name}** · {game} · {uptime}"),
                jpeg,
            }),
            Err(err) => tracing::warn!(%err, account = %c.account_id, "tracking: screenshot gagal"),
        }
    }
    out
}

/// Satu putaran: tangkap di thread ini (butuh akses jendela), unggah di async runtime.
pub fn round(app: &AppHandle, s: &AutomationSettings) {
    let Some(url) = s.webhook_url.clone() else {
        return;
    };
    let shots = collect(app);
    if shots.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut sent = 0usize;
        for shot in shots {
            match send(&url, &shot.caption, Some(shot.jpeg)).await {
                Ok(()) => sent += 1,
                Err(err) => {
                    tracing::warn!(%err, "tracking: kirim ke Discord gagal");
                    notify(&app, "warning", format!("Tracking Discord gagal: {err}"));
                    break;
                }
            }
        }
        tracing::info!(sent, "tracking Discord terkirim");
    });
}

/// Kirim pesan (opsional dengan gambar) ke webhook. Satu kali coba ulang bila kena 429.
pub async fn send(url: &str, content: &str, jpeg: Option<Vec<u8>>) -> AppResult<()> {
    let url = net::parse_webhook(url)?;
    let client = net::build_webhook_client()?;
    for attempt in 0..2 {
        let payload = match &jpeg {
            Some(_) => serde_json::json!({
                "content": content,
                "attachments": [{ "id": 0, "filename": "fynx.jpg" }],
            }),
            None => serde_json::json!({ "content": content }),
        };
        let mut form = Form::new().text("payload_json", payload.to_string());
        if let Some(bytes) = &jpeg {
            let part = Part::bytes(bytes.clone())
                .file_name("fynx.jpg")
                .mime_str("image/jpeg")
                .map_err(|e| AppError::invalid(e.to_string()))?;
            form = form.part("files[0]", part);
        }
        // Pesan error reqwest bisa memuat URL (berisi token) → buang URL-nya.
        let res = client
            .post(url.clone())
            .multipart(form)
            .send()
            .await
            .map_err(|e| AppError::Network(e.without_url().to_string()))?;
        let status = res.status();
        if status.is_success() {
            return Ok(());
        }
        if status == StatusCode::TOO_MANY_REQUESTS && attempt == 0 {
            let wait = res
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|v| v.get("retry_after").and_then(serde_json::Value::as_f64))
                .unwrap_or(2.0)
                .clamp(0.5, MAX_RETRY_WAIT);
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
            continue;
        }
        return Err(AppError::Network(match status {
            StatusCode::NOT_FOUND | StatusCode::UNAUTHORIZED => {
                "webhook tidak ditemukan / sudah dihapus".into()
            }
            StatusCode::PAYLOAD_TOO_LARGE => "gambar terlalu besar".into(),
            s => format!("Discord menolak (HTTP {})", s.as_u16()),
        }));
    }
    Err(AppError::Network(
        "Discord membatasi kiriman (rate limit)".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_text() {
        assert_eq!(format_uptime(59), "0m");
        assert_eq!(format_uptime(3 * 60), "3m");
        assert_eq!(format_uptime(3600 + 20 * 60), "1j 20m");
    }
}
