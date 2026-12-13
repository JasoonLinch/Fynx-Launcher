//! Auto layout jendela (grid), kembalikan posisi, minimize semua kecuali MAIN, judul = alias.

use tauri::{AppHandle, Manager};

use super::settings::{AutomationSettings, Corner};
use super::{clients, Client};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::win::window::{self, MonitorArea, Rect};

/// Judul bawaan Roblox (dipakai saat fitur rename dimatikan).
const DEFAULT_TITLE: &str = "Roblox";

/// Posisi slot grid ke-`n` di area kerja monitor. Bila jendela melebihi kapasitas,
/// urutan berulang dari slot pertama (bertumpuk) — tidak pernah keluar layar.
pub fn slots(area: Rect, w: i32, h: i32, gap: i32, corner: Corner, n: usize) -> Vec<Rect> {
    let w = w.clamp(1, area.w.max(1));
    let h = h.clamp(1, area.h.max(1));
    let cols = ((area.w + gap) / (w + gap)).max(1) as usize;
    let rows = ((area.h + gap) / (h + gap)).max(1) as usize;
    let cap = cols * rows;
    let (left, top) = match corner {
        Corner::TopLeft => (true, true),
        Corner::TopRight => (false, true),
        Corner::BottomLeft => (true, false),
        Corner::BottomRight => (false, false),
    };
    (0..n)
        .map(|i| {
            let idx = i % cap;
            let (c, r) = ((idx % cols) as i32, (idx / cols) as i32);
            let x = if left {
                area.x + c * (w + gap)
            } else {
                area.x + area.w - w - c * (w + gap)
            };
            let y = if top {
                area.y + r * (h + gap)
            } else {
                area.y + area.h - h - r * (h + gap)
            };
            Rect { x, y, w, h }
        })
        .collect()
}

fn monitor(s: &AutomationSettings) -> AppResult<MonitorArea> {
    let list = window::monitors();
    list.get(s.layout_monitor)
        .or_else(|| list.first())
        .copied()
        .ok_or_else(|| AppError::invalid("Monitor tidak terdeteksi"))
}

/// Susun semua jendela client yang terlihat (bukan headless) ke grid. Posisi awal disimpan sekali.
pub fn apply(app: &AppHandle) -> AppResult<usize> {
    let state = app.state::<AppState>();
    let s = state.automation.settings()?;
    let area = monitor(&s)?.work;
    let targets: Vec<Client> = clients(app).into_iter().filter(|c| !c.headless).collect();
    let grid = slots(
        area,
        i32::try_from(s.layout_width).unwrap_or(480),
        i32::try_from(s.layout_height).unwrap_or(270),
        i32::try_from(s.layout_gap).unwrap_or(8),
        s.layout_corner,
        targets.len(),
    );
    let mut placed = 0;
    for (c, r) in targets.iter().zip(grid) {
        if let Some(before) = window::rect(c.hwnd, c.pid) {
            state
                .automation
                .saved()?
                .entry(c.pid)
                .or_insert((c.hwnd, before));
        }
        if window::is_minimized(c.hwnd) {
            window::show_no_activate(c.hwnd, c.pid);
        }
        if window::place(c.hwnd, c.pid, r) {
            placed += 1;
        }
    }
    Ok(placed)
}

/// Kembalikan posisi sebelum layout (client yang sudah keluar dilewati).
pub fn restore(app: &AppHandle) -> AppResult<usize> {
    let saved: Vec<(u32, (isize, Rect))> = app
        .state::<AppState>()
        .automation
        .saved()?
        .drain()
        .collect();
    Ok(saved
        .into_iter()
        .filter(|(pid, (hwnd, r))| window::place(*hwnd, *pid, *r))
        .count())
}

/// Minimize semua jendela client kecuali akun MAIN.
pub fn minimize_except_main(app: &AppHandle) -> AppResult<usize> {
    let mains: std::collections::HashSet<String> = app
        .state::<AppState>()
        .db()?
        .list_accounts()?
        .into_iter()
        .filter(|a| a.is_main)
        .map(|a| a.id)
        .collect();
    Ok(clients(app)
        .into_iter()
        .filter(|c| !c.headless && !mains.contains(&c.account_id))
        .filter(|c| window::minimize(c.hwnd, c.pid))
        .count())
}

fn title_of(app: &AppHandle, account_id: &str) -> Option<String> {
    let a = app
        .state::<AppState>()
        .db()
        .ok()?
        .get_account(account_id)
        .ok()?;
    Some(format!("{} — Roblox", a.alias.unwrap_or(a.username)))
}

pub fn set_title_for(app: &AppHandle, account_id: &str, pid: u32, hwnd: isize) {
    if let Some(t) = title_of(app, account_id) {
        window::set_title(hwnd, pid, &t);
    }
}

/// Nyalakan: judul = alias; matikan: kembali ke "Roblox".
pub fn apply_titles(app: &AppHandle, on: bool) -> usize {
    clients(app)
        .into_iter()
        .filter(|c| {
            if on {
                title_of(app, &c.account_id).is_some_and(|t| window::set_title(c.hwnd, c.pid, &t))
            } else {
                window::set_title(c.hwnd, c.pid, DEFAULT_TITLE)
            }
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 600,
    };

    #[test]
    fn grid_from_each_corner() {
        let tl = slots(AREA, 300, 200, 10, Corner::TopLeft, 4);
        assert_eq!((tl[0].x, tl[0].y), (0, 0));
        assert_eq!((tl[1].x, tl[1].y), (310, 0));
        assert_eq!((tl[3].x, tl[3].y), (0, 210), "3 kolom → baris kedua");
        let br = slots(AREA, 300, 200, 10, Corner::BottomRight, 2);
        assert_eq!((br[0].x, br[0].y), (700, 400));
        assert_eq!((br[1].x, br[1].y), (390, 400));
        let tr = slots(AREA, 300, 200, 10, Corner::TopRight, 1);
        assert_eq!((tr[0].x, tr[0].y), (700, 0));
    }

    #[test]
    fn overflow_wraps_and_stays_on_screen() {
        // 3x2 = 6 slot; jendela ke-7 kembali ke slot pertama.
        let g = slots(AREA, 300, 200, 10, Corner::TopLeft, 7);
        assert_eq!(g[6], g[0]);
        for r in &g {
            assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= 1000 && r.y + r.h <= 600);
        }
        // Jendela lebih besar dari area → dijepit ke area.
        let big = slots(AREA, 5000, 5000, 0, Corner::BottomLeft, 1);
        assert_eq!(big[0], AREA);
    }

    #[test]
    fn offset_monitor() {
        let left = Rect {
            x: -1080,
            y: -510,
            w: 1080,
            h: 1872,
        };
        let g = slots(left, 480, 270, 8, Corner::TopLeft, 3);
        assert_eq!((g[0].x, g[0].y), (-1080, -510));
        assert_eq!((g[1].x, g[1].y), (-592, -510));
        assert_eq!((g[2].x, g[2].y), (-1080, -232));
    }
}
