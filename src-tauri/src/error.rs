//! Error aplikasi. Semua command mengembalikan `Result<T, AppError>` yang
//! diserialisasi ke frontend sebagai `{ code, message }`.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Jendela utama tidak ditemukan")]
    WindowNotFound,

    #[error("State aplikasi rusak (lock poisoned)")]
    StatePoisoned,

    #[error("{0} tidak ditemukan")]
    NotFound(&'static str),

    #[error("{0}")]
    Invalid(String),

    #[error("Kesalahan Tauri: {0}")]
    Tauri(#[from] tauri::Error),

    #[error("Enkripsi: {0}")]
    Crypto(String),

    #[error("Brankas terkunci. Buka dengan passphrase dulu.")]
    Locked,

    #[error("Passphrase salah")]
    WrongPassphrase,

    #[error("Database: {0}")]
    Db(String),

    #[error("Jaringan: {0}")]
    Network(String),

    /// Cookie ditolak Roblox (kedaluwarsa / tidak valid).
    #[error("Cookie tidak valid atau kedaluwarsa")]
    Unauthorized,

    #[error("File: {0}")]
    Io(#[from] std::io::Error),
}

impl AppError {
    /// Kode stabil yang bisa dicocokkan di frontend.
    pub fn code(&self) -> &'static str {
        match self {
            AppError::WindowNotFound => "window_not_found",
            AppError::StatePoisoned => "state_poisoned",
            AppError::NotFound(_) => "not_found",
            AppError::Invalid(_) => "invalid",
            AppError::Tauri(_) => "tauri",
            AppError::Crypto(_) => "crypto",
            AppError::Locked => "locked",
            AppError::WrongPassphrase => "wrong_passphrase",
            AppError::Db(_) => "db",
            AppError::Network(_) => "network",
            AppError::Unauthorized => "unauthorized",
            AppError::Io(_) => "io",
        }
    }

    pub fn invalid(msg: impl Into<String>) -> Self {
        AppError::Invalid(msg.into())
    }
}

impl<T> From<std::sync::PoisonError<T>> for AppError {
    fn from(_: std::sync::PoisonError<T>) -> Self {
        AppError::StatePoisoned
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Db(e.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("code", self.code())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_code_and_message() {
        let json = serde_json::to_value(AppError::WindowNotFound).unwrap_or_default();
        assert_eq!(json["code"], "window_not_found");
        assert_eq!(json["message"], "Jendela utama tidak ditemukan");
    }

    #[test]
    fn not_found_message_names_entity() {
        assert_eq!(
            AppError::NotFound("Akun").to_string(),
            "Akun tidak ditemukan"
        );
    }

    #[test]
    fn every_variant_has_snake_case_code() {
        for err in [
            AppError::WindowNotFound,
            AppError::StatePoisoned,
            AppError::NotFound("x"),
            AppError::invalid("x"),
            AppError::Crypto("x".into()),
            AppError::Locked,
            AppError::WrongPassphrase,
            AppError::Db("x".into()),
            AppError::Network("x".into()),
            AppError::Unauthorized,
        ] {
            let code = err.code();
            assert!(
                code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
                "{code}"
            );
        }
    }
}
