//! Tambah akun lewat jendela login Roblox (WebView2, mode InPrivate/incognito).
//!
//! Alur: buka `https://www.roblox.com/login` → user login → Roblox mengarahkan ke `/home`
//! → ambil cookie `.ROBLOSECURITY` dari cookie store WebView → validasi & simpan terenkripsi
//! → bersihkan data browsing & tutup jendela. Tidak mengunduh browser apa pun.
//!
//! Catatan Tauri 2.13 (diverifikasi): `cookies_for_url` dan pembuatan jendela bisa deadlock
//! di Windows bila dipanggil dari handler sinkron → command ini `async` dan cookie dibaca
//! di thread terpisah (`spawn_blocking`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};
use url::Url;
use zeroize::Zeroizing;

use crate::commands::accounts::emit_added;
use crate::error::{AppError, AppResult};
use crate::net;
use crate::roblox::cookie::{self, COOKIE_NAME};
use crate::services;
use crate::state::AppState;

const LOGIN_LABEL: &str = "roblox-login";
const LOGIN_URL: &str = "https://www.roblox.com/login";
pub const EVT_LOGIN_FAILED: &str = "account:login_failed";
pub const EVT_LOGIN_CLOSED: &str = "account:login_closed";

#[derive(Clone, Serialize)]
struct LoginFailed {
    message: String,
}

/// Halaman setelah login sukses: `/home` (dengan atau tanpa prefiks locale).
fn is_logged_in_url(u: &Url) -> bool {
    net::url_allowed(u) && {
        let path = u.path().trim_end_matches('/');
        path == "/home" || path.ends_with("/home")
    }
}

/// Navigasi halaman utama hanya boleh ke domain Roblox (iframe captcha tidak terpengaruh).
fn navigation_allowed(u: &Url) -> bool {
    u.scheme() == "about" || net::url_allowed(u)
}

async fn read_cookie(win: &WebviewWindow) -> AppResult<Zeroizing<String>> {
    let w = win.clone();
    let url =
        Url::parse("https://www.roblox.com/").map_err(|_| AppError::invalid("URL tidak valid"))?;
    let cookies = tauri::async_runtime::spawn_blocking(move || w.cookies_for_url(url))
        .await
        .map_err(|_| AppError::invalid("Gagal membaca cookie login"))??;
    let found = cookies
        .iter()
        .find(|c| c.name() == COOKIE_NAME)
        .map(|c| Zeroizing::new(c.value().to_owned()));
    drop(cookies);
    let raw =
        found.ok_or_else(|| AppError::invalid("Cookie login tidak ditemukan — coba login lagi"))?;
    cookie::normalize(&raw)
}

async fn capture(app: AppHandle, win: WebviewWindow) {
    let result = async {
        let value = read_cookie(&win).await?;
        let state = app.state::<AppState>();
        services::add_with_cookie(&state, value, None).await
    }
    .await;
    match result {
        Ok(added) => emit_added(&app, &added),
        Err(err) => {
            tracing::warn!(code = err.code(), "login WebView gagal");
            let _ = app.emit(
                EVT_LOGIN_FAILED,
                LoginFailed {
                    message: err.to_string(),
                },
            );
        }
    }
    // Sesi InPrivate dibuang saat jendela ditutup; bersihkan juga secara eksplisit.
    if let Err(err) = win.clear_all_browsing_data() {
        tracing::warn!(%err, "gagal membersihkan data browsing login");
    }
    if let Err(err) = win.destroy() {
        tracing::warn!(%err, "gagal menutup jendela login");
    }
}

#[tauri::command]
pub async fn open_login_window(app: AppHandle, state: State<'_, AppState>) -> AppResult<()> {
    if state.vault.status()?.locked {
        return Err(AppError::Locked);
    }
    if let Some(existing) = app.get_webview_window(LOGIN_LABEL) {
        existing.unminimize()?;
        existing.set_focus()?;
        return Ok(());
    }
    let url = net::parse_allowed(LOGIN_URL)?;
    let done = Arc::new(AtomicBool::new(false));
    let handle = app.clone();

    let window = WebviewWindowBuilder::new(&app, LOGIN_LABEL, WebviewUrl::External(url))
        .title("Login Roblox — Fynx Launcher")
        .inner_size(480.0, 760.0)
        .min_inner_size(400.0, 560.0)
        .center()
        .incognito(true)
        .on_navigation(navigation_allowed)
        .on_page_load(move |win, payload| {
            if payload.event() != PageLoadEvent::Finished || !is_logged_in_url(payload.url()) {
                return;
            }
            if done.swap(true, Ordering::SeqCst) {
                return; // sudah diproses
            }
            tauri::async_runtime::spawn(capture(handle.clone(), win));
        })
        .build()?;

    let closer = app.clone();
    window.on_window_event(move |e| {
        if matches!(e, WindowEvent::Destroyed) {
            let _ = closer.emit(EVT_LOGIN_CLOSED, ());
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap_or_else(|_| panic!("url {s}"))
    }

    #[test]
    fn detects_home_after_login() {
        assert!(is_logged_in_url(&u("https://www.roblox.com/home")));
        assert!(is_logged_in_url(&u("https://www.roblox.com/home/")));
        assert!(is_logged_in_url(&u(
            "https://www.roblox.com/id/home?nl=true"
        )));
        assert!(!is_logged_in_url(&u("https://www.roblox.com/login")));
        assert!(!is_logged_in_url(&u("https://www.roblox.com/homepage")));
        assert!(!is_logged_in_url(&u("https://roblox.com.evil.test/home")));
    }

    #[test]
    fn navigation_restricted_to_roblox() {
        assert!(navigation_allowed(&u("https://www.roblox.com/login")));
        assert!(navigation_allowed(&u("about:blank")));
        assert!(!navigation_allowed(&u("https://phish.example/login")));
        assert!(!navigation_allowed(&u("http://www.roblox.com/login")));
    }
}
