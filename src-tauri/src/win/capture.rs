//! Tangkap isi jendela ke memori (thumbnail live & tracking Discord, spec §11).
//!
//! Diverifikasi 2026-12-13: `PrintWindow(hwnd, hdc, flags)` (winuser.h, crate windows
//! `Win32::Storage::Xps`), `PW_RENDERFULLCONTENT = 2` (konstanta crate windows 0.62),
//! `PW_CLIENTONLY = 1`. Gambar hanya ada di memori — tidak pernah ditulis ke disk.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, PW_RENDERFULLCONTENT};

use crate::error::{AppError, AppResult};

const PW_CLIENTONLY: u32 = 1;
/// Batas sisi gambar mentah (hindari alokasi raksasa dari jendela aneh).
const MAX_SIDE: i32 = 8192;

/// Gambar BGRA 8-bit, baris dari atas ke bawah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Area relatif 0..1 (mis. crop tracking per akun).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

struct ScreenDc(HDC);
impl Drop for ScreenDc {
    fn drop(&mut self) {
        // SAFETY: DC didapat dari GetDC(None) dan dilepas sekali.
        unsafe { ReleaseDC(None, self.0) };
    }
}

struct MemDc(HDC);
impl Drop for MemDc {
    fn drop(&mut self) {
        // SAFETY: DC dibuat oleh CreateCompatibleDC dan dihapus sekali.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: bitmap dibuat CreateCompatibleBitmap dan sudah tidak terpilih di DC mana pun.
        let _ = unsafe { DeleteObject(HGDIOBJ(self.0 .0)) };
    }
}

/// Kembalikan objek lama ke DC saat selesai (wajib sebelum bitmap dihapus).
struct Selected {
    dc: HDC,
    old: HGDIOBJ,
}
impl Drop for Selected {
    fn drop(&mut self) {
        // SAFETY: `old` adalah objek yang terpilih sebelumnya di DC yang sama.
        unsafe { SelectObject(self.dc, self.old) };
    }
}

/// Tangkap area klien jendela. Gagal bila jendela tidak punya ukuran atau hasilnya hitam total
/// (umumnya jendela tersembunyi/diminimize).
pub fn capture(raw: isize) -> AppResult<Frame> {
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    let mut rc = RECT::default();
    // SAFETY: GetClientRect hanya menulis ke `rc`; hwnd sudah divalidasi pemanggil.
    unsafe { GetClientRect(hwnd, &mut rc) }
        .map_err(|e| AppError::invalid(format!("Ukuran jendela tidak terbaca: {e}")))?;
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    if w <= 0 || h <= 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(AppError::invalid(
            "Jendela tidak punya area yang bisa ditangkap",
        ));
    }

    // SAFETY: setiap handle GDI dibungkus guard RAII di atas dan dilepas berurutan.
    unsafe {
        let screen = ScreenDc(GetDC(None));
        if screen.0.is_invalid() {
            return Err(AppError::invalid("GetDC gagal"));
        }
        let mem = MemDc(CreateCompatibleDC(Some(screen.0)));
        if mem.0.is_invalid() {
            return Err(AppError::invalid("CreateCompatibleDC gagal"));
        }
        let bmp = Bitmap(CreateCompatibleBitmap(screen.0, w, h));
        if bmp.0.is_invalid() {
            return Err(AppError::invalid("CreateCompatibleBitmap gagal"));
        }
        let selected = Selected {
            dc: mem.0,
            old: SelectObject(mem.0, HGDIOBJ(bmp.0 .0)),
        };
        let flags = PRINT_WINDOW_FLAGS(PW_CLIENTONLY | PW_RENDERFULLCONTENT);
        if !PrintWindow(hwnd, mem.0, flags).as_bool() {
            return Err(AppError::invalid("PrintWindow gagal"));
        }
        drop(selected); // bitmap harus lepas dari DC sebelum GetDIBits

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // negatif = top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let (wu, hu) = (w as u32, h as u32);
        let mut buf = vec![0u8; (wu as usize) * (hu as usize) * 4];
        let lines = GetDIBits(
            mem.0,
            bmp.0,
            0,
            hu,
            Some(buf.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        if lines != h {
            return Err(AppError::invalid("GetDIBits gagal"));
        }
        let frame = Frame {
            width: wu,
            height: hu,
            bgra: buf,
        };
        if is_blank(&frame) {
            return Err(AppError::invalid(
                "Isi jendela kosong (tersembunyi/diminimize?)",
            ));
        }
        Ok(frame)
    }
}

/// `true` bila (hampir) semua piksel hitam — sampel jarang agar murah.
pub fn is_blank(f: &Frame) -> bool {
    let px = f.bgra.as_chunks::<4>().0.iter().step_by(97);
    let mut total = 0usize;
    let mut dark = 0usize;
    for p in px {
        total += 1;
        if p[0] < 8 && p[1] < 8 && p[2] < 8 {
            dark += 1;
        }
    }
    total == 0 || dark * 1000 >= total * 998
}

/// Potong area relatif (0..1). Area tidak valid → gambar utuh.
pub fn crop(f: &Frame, r: RelRect) -> Frame {
    let clamp = |v: f64| v.clamp(0.0, 1.0);
    let (x0, y0) = (clamp(r.x), clamp(r.y));
    let (x1, y1) = (clamp(r.x + r.w), clamp(r.y + r.h));
    let px = |v: f64, max: u32| ((v * f64::from(max)).round() as u32).min(max);
    let (cx, cy) = (px(x0, f.width), px(y0, f.height));
    let (cw, ch) = (
        px(x1, f.width).saturating_sub(cx),
        px(y1, f.height).saturating_sub(cy),
    );
    if cw < 8 || ch < 8 {
        return f.clone();
    }
    let mut out = Vec::with_capacity((cw * ch * 4) as usize);
    for y in cy..cy + ch {
        let start = ((y * f.width + cx) * 4) as usize;
        let end = start + (cw * 4) as usize;
        if let Some(row) = f.bgra.get(start..end) {
            out.extend_from_slice(row);
        }
    }
    Frame {
        width: cw,
        height: ch,
        bgra: out,
    }
}

/// Perkecil (rata-rata kotak) agar lebar ≤ `max_w`. Gambar yang sudah kecil dikembalikan apa adanya.
pub fn downscale(f: &Frame, max_w: u32) -> Frame {
    if f.width <= max_w || max_w == 0 {
        return f.clone();
    }
    let nw = max_w;
    let nh = ((u64::from(f.height) * u64::from(nw)) / u64::from(f.width)).max(1) as u32;
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let sy0 = y * f.height / nh;
        let sy1 = ((y + 1) * f.height / nh).max(sy0 + 1);
        for x in 0..nw {
            let sx0 = x * f.width / nw;
            let sx1 = ((x + 1) * f.width / nw).max(sx0 + 1);
            let mut acc = [0u32; 3];
            let mut n = 0u32;
            for sy in sy0..sy1 {
                for sx in sx0..sx1 {
                    let i = ((sy * f.width + sx) * 4) as usize;
                    if let Some(p) = f.bgra.get(i..i + 3) {
                        acc[0] += u32::from(p[0]);
                        acc[1] += u32::from(p[1]);
                        acc[2] += u32::from(p[2]);
                        n += 1;
                    }
                }
            }
            let o = ((y * nw + x) * 4) as usize;
            for (k, sum) in acc.iter().enumerate() {
                if let Some(avg) = sum.checked_div(n) {
                    out[o + k] = avg as u8;
                }
            }
            out[o + 3] = 255;
        }
    }
    Frame {
        width: nw,
        height: nh,
        bgra: out,
    }
}

/// Encode JPEG (kualitas 1–100).
pub fn to_jpeg(f: &Frame, quality: u8) -> AppResult<Vec<u8>> {
    let (w, h) = (
        u16::try_from(f.width).map_err(|_| AppError::invalid("Gambar terlalu lebar"))?,
        u16::try_from(f.height).map_err(|_| AppError::invalid("Gambar terlalu tinggi"))?,
    );
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100))
        .encode(&f.bgra, w, h, jpeg_encoder::ColorType::Bgra)
        .map_err(|e| AppError::invalid(format!("Encode JPEG gagal: {e}")))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, v: u8) -> Frame {
        Frame {
            width: w,
            height: h,
            bgra: vec![v; (w * h * 4) as usize],
        }
    }

    #[test]
    fn blank_detection() {
        assert!(is_blank(&solid(64, 64, 0)));
        assert!(!is_blank(&solid(64, 64, 120)));
    }

    #[test]
    fn crop_and_scale() {
        let f = solid(200, 100, 50);
        let c = crop(
            &f,
            RelRect {
                x: 0.5,
                y: 0.0,
                w: 0.5,
                h: 0.5,
            },
        );
        assert_eq!((c.width, c.height, c.bgra.len()), (100, 50, 100 * 50 * 4));
        // Area kecil/tidak valid → gambar utuh.
        let whole = crop(
            &f,
            RelRect {
                x: 0.99,
                y: 0.99,
                w: 0.5,
                h: 0.5,
            },
        );
        assert_eq!(whole.width, 200);
        let s = downscale(&f, 50);
        assert_eq!((s.width, s.height), (50, 25));
        assert_eq!(s.bgra[0], 50);
        assert_eq!(downscale(&f, 400).width, 200);
    }

    #[test]
    fn jpeg_has_magic() {
        let j = to_jpeg(&solid(32, 16, 90), 80).unwrap_or_default();
        assert!(j.starts_with(&[0xFF, 0xD8]), "SOI marker");
    }

    /// Tangkap jendela foreground sungguhan: `cargo test live_capture -- --ignored --nocapture`.
    #[test]
    #[ignore = "butuh desktop interaktif"]
    fn live_capture_foreground() {
        let raw = crate::win::input::foreground_raw();
        let f = capture(raw);
        let Ok(f) = f else { panic!("capture: {f:?}") };
        let small = downscale(&f, 320);
        let jpg = to_jpeg(&small, 70).unwrap_or_default();
        println!(
            "{}x{} -> {}x{} jpeg {} B",
            f.width,
            f.height,
            small.width,
            small.height,
            jpg.len()
        );
        println!("monitors: {:?}", crate::win::window::monitors());
        assert!(jpg.len() > 500);
    }
}
