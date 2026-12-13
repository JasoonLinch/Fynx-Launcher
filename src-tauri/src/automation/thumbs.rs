//! Thumbnail live di kartu akun (spec §11): `PrintWindow` tiap 5 dtk, kecil (JPEG ±5 KB),
//! hanya untuk jendela yang terlihat dan hanya saat Fynx sendiri terlihat.

use base64::Engine;
use serde::Serialize;
use tauri::AppHandle;

use super::clients;
use crate::launch::emit;
use crate::win::{capture, window};

pub const EVT_THUMB: &str = "instance:thumbnail";
const WIDTH: u32 = 320;
const QUALITY: u8 = 60;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Thumbnail {
    pub account_id: String,
    pub data_url: String,
}

pub fn to_data_url(jpeg: &[u8]) -> String {
    format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(jpeg)
    )
}

pub fn tick(app: &AppHandle) {
    for c in clients(app) {
        // Headless / minimized tidak dimunculkan hanya demi thumbnail.
        if c.headless || window::is_minimized(c.hwnd) || !window::is_visible(c.hwnd) {
            continue;
        }
        let Ok(frame) = capture::capture(c.hwnd) else {
            continue;
        };
        let small = capture::downscale(&frame, WIDTH);
        if let Ok(jpg) = capture::to_jpeg(&small, QUALITY) {
            emit(
                app,
                EVT_THUMB,
                Thumbnail {
                    account_id: c.account_id,
                    data_url: to_data_url(&jpg),
                },
            );
        }
    }
}
