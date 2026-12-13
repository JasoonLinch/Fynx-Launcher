//! Efek latar jendela: Mica (Windows 11) → Acrylic (Windows 10) → tanpa efek
//! (frontend memakai gradasi statis).

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowEffect {
    Mica,
    Acrylic,
    None,
}

/// Warna tint Acrylic (RGBA) — selaras dengan `--bg-base` tema gelap/terang.
pub fn acrylic_tint(dark: bool) -> (u8, u8, u8, u8) {
    if dark {
        (7, 8, 12, 150)
    } else {
        (238, 241, 247, 150)
    }
}

/// Coba efek satu per satu sesuai urutan fallback, kembalikan yang berhasil.
/// `try_apply` dipisah agar logika fallback bisa diuji tanpa jendela sungguhan.
pub fn first_supported<F>(mut try_apply: F) -> WindowEffect
where
    F: FnMut(WindowEffect) -> bool,
{
    [WindowEffect::Mica, WindowEffect::Acrylic]
        .into_iter()
        .find(|e| try_apply(*e))
        .unwrap_or(WindowEffect::None)
}

/// Terapkan efek terbaik yang didukung OS ke jendela.
#[cfg(windows)]
pub fn apply_best(window: &tauri::WebviewWindow) -> WindowEffect {
    use window_vibrancy::{apply_acrylic, apply_mica};

    first_supported(|effect| {
        let result = match effect {
            WindowEffect::Mica => apply_mica(window, Some(true)),
            WindowEffect::Acrylic => apply_acrylic(window, Some(acrylic_tint(true))),
            WindowEffect::None => return true,
        };
        if let Err(err) = &result {
            tracing::info!(?effect, %err, "efek jendela tidak didukung, coba fallback");
        }
        result.is_ok()
    })
}

/// Terapkan ulang efek aktif dengan varian gelap/terang (dipanggil saat tema berubah).
#[cfg(windows)]
pub fn apply_theme(window: &tauri::WebviewWindow, effect: WindowEffect, dark: bool) {
    use window_vibrancy::{apply_acrylic, apply_mica};

    let result = match effect {
        WindowEffect::Mica => apply_mica(window, Some(dark)),
        WindowEffect::Acrylic => apply_acrylic(window, Some(acrylic_tint(dark))),
        WindowEffect::None => Ok(()),
    };
    if let Err(err) = result {
        tracing::warn!(?effect, %err, "gagal mengganti tema efek jendela");
    }
}

#[cfg(not(windows))]
pub fn apply_theme(_window: &tauri::WebviewWindow, _effect: WindowEffect, _dark: bool) {}

#[cfg(not(windows))]
pub fn apply_best(_window: &tauri::WebviewWindow) -> WindowEffect {
    WindowEffect::None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_mica_when_supported() {
        assert_eq!(first_supported(|_| true), WindowEffect::Mica);
    }

    #[test]
    fn falls_back_to_acrylic_on_windows_10() {
        assert_eq!(
            first_supported(|e| e == WindowEffect::Acrylic),
            WindowEffect::Acrylic
        );
    }

    #[test]
    fn falls_back_to_none_when_nothing_works() {
        let mut tried = Vec::new();
        let result = first_supported(|e| {
            tried.push(e);
            false
        });
        assert_eq!(result, WindowEffect::None);
        assert_eq!(tried, vec![WindowEffect::Mica, WindowEffect::Acrylic]);
    }

    #[test]
    fn serializes_lowercase_for_frontend() {
        let json = serde_json::to_string(&WindowEffect::Mica).unwrap_or_default();
        assert_eq!(json, "\"mica\"");
    }
}
