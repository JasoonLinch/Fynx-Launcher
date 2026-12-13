//! Normalisasi input cookie `.ROBLOSECURITY` (tempel cookie / import).

use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

pub const COOKIE_NAME: &str = ".ROBLOSECURITY";
const MIN_LEN: usize = 100;
const MAX_LEN: usize = 8192;

/// Terima cookie mentah, `.ROBLOSECURITY=…`, atau dengan tanda kutip/spasi di tepi.
/// Tolak karakter yang tidak boleh ada di nilai cookie (spasi, `;`, `,`, kontrol, non-ASCII).
pub fn normalize(input: &str) -> AppResult<Zeroizing<String>> {
    let mut s = input.trim();
    if let Some(rest) = s.strip_prefix(COOKIE_NAME) {
        s = rest.trim_start().strip_prefix('=').unwrap_or(rest).trim();
    }
    let s = s.trim_matches(|c| c == '"' || c == '\'').trim();
    if s.is_empty() {
        return Err(AppError::invalid("Cookie kosong"));
    }
    if s.len() < MIN_LEN || s.len() > MAX_LEN {
        return Err(AppError::invalid(
            "Panjang cookie tidak wajar — pastikan menyalin nilai .ROBLOSECURITY lengkap",
        ));
    }
    if !s
        .bytes()
        .all(|b| b.is_ascii_graphic() && b != b';' && b != b',' && b != b'"')
    {
        return Err(AppError::invalid("Cookie berisi karakter yang tidak valid"));
    }
    Ok(Zeroizing::new(s.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> String {
        format!(
            "_|WARNING:-DO-NOT-SHARE-THIS.--Sharing-this-will-allow-someone-to-log-in-as-you.|_{}",
            "A1B2".repeat(40)
        )
    }

    #[test]
    fn accepts_raw_and_prefixed_forms() {
        let c = sample();
        for input in [
            c.clone(),
            format!("  {c}\n"),
            format!(".ROBLOSECURITY={c}"),
            format!(".ROBLOSECURITY = \"{c}\""),
            format!("'{c}'"),
        ] {
            assert_eq!(
                normalize(&input).map(|z| z.to_string()).ok().as_deref(),
                Some(c.as_str()),
                "{input}"
            );
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(normalize("").is_err());
        assert!(normalize("pendek").is_err());
        assert!(normalize(&format!("{}; path=/", sample())).is_err());
        assert!(normalize(&format!("{} ekor", sample())).is_err());
        assert!(normalize(&format!("{}é", sample())).is_err());
        assert!(normalize(&"x".repeat(MAX_LEN + 1)).is_err());
    }
}
