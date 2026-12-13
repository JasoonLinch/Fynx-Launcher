//! Pembungkus Win32 kecil & aman. Setiap `unsafe` diberi komentar alasan,
//! dan setiap HANDLE dimiliki `OwnedHandle` (ditutup otomatis lewat `Drop`).

pub mod audio;
pub mod capture;
pub mod gpu;
pub mod handle;
pub mod input;
pub mod job;
pub mod process;
pub mod registry;
pub mod singleton;
pub mod spawn;
pub mod sysinfo;
pub mod tune;
pub mod window;
