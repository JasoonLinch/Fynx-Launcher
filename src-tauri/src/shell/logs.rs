//! Log aplikasi (spec §12.7 Logs): layer `tracing` yang menyimpan entri ke ring buffer di memori,
//! menulis ke file harian `%APPDATA%\FynxLauncher\logs\fynx-YYYY-MM-DD.log` (7 hari terakhir), dan
//! mengirim event `log:entry` ke UI. Rahasia (cookie, ticket, URI launch, accessCode, webhook)
//! memang tidak pernah dimasukkan ke log oleh kode mana pun.

use std::cell::Cell;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;

pub const EVT_LOG: &str = "log:entry";
const RING: usize = 5000;
const KEEP_DAYS: usize = 7;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: u64,
    /// RFC 3339 waktu lokal.
    pub ts: String,
    pub level: &'static str,
    pub target: String,
    pub message: String,
    pub account_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LogFilter {
    /// Level minimum: "error" | "warn" | "info" | "debug".
    pub level: Option<String>,
    pub account_id: Option<String>,
    pub query: Option<String>,
    pub limit: Option<usize>,
}

fn rank(level: &str) -> u8 {
    match level {
        "error" => 4,
        "warn" => 3,
        "info" => 2,
        "debug" => 1,
        _ => 0,
    }
}

impl LogFilter {
    pub fn matches(&self, e: &LogEntry) -> bool {
        if let Some(min) = &self.level {
            if rank(e.level) < rank(min) {
                return false;
            }
        }
        if let Some(acc) = self.account_id.as_deref().filter(|a| !a.is_empty()) {
            if e.account_id.as_deref() != Some(acc) {
                return false;
            }
        }
        if let Some(q) = self
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
        {
            let q = q.to_lowercase();
            return e.message.to_lowercase().contains(&q) || e.target.to_lowercase().contains(&q);
        }
        true
    }
}

struct FileSink {
    dir: PathBuf,
    day: String,
    file: Option<File>,
}

impl FileSink {
    fn write(&mut self, day: &str, line: &str) {
        if self.day != day || self.file.is_none() {
            self.day = day.to_string();
            self.file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.dir.join(format!("fynx-{day}.log")))
                .ok();
            prune(&self.dir);
        }
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// Hapus file log lebih tua dari 7 file terakhir.
fn prune(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = read
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("fynx-") && n.ends_with(".log"))
        })
        .collect();
    files.sort();
    let excess = files.len().saturating_sub(KEEP_DAYS);
    for p in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(p);
    }
}

#[derive(Default)]
struct Store {
    next_id: u64,
    ring: VecDeque<LogEntry>,
    sink: Option<FileSink>,
}

fn store() -> &'static Mutex<Store> {
    static S: OnceLock<Mutex<Store>> = OnceLock::new();
    S.get_or_init(Mutex::default)
}

static APP: OnceLock<AppHandle> = OnceLock::new();

thread_local! {
    /// Cegah rekursi bila `emit` sendiri menulis log.
    static IN_LOG: Cell<bool> = const { Cell::new(false) };
}

/// Folder log; dibuat bila belum ada. Dipanggil sekali saat start.
pub fn set_dir(dir: PathBuf) {
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    if let Ok(mut s) = store().lock() {
        s.sink = Some(FileSink {
            dir,
            day: String::new(),
            file: None,
        });
    }
}

pub fn log_dir() -> Option<PathBuf> {
    store().lock().ok()?.sink.as_ref().map(|s| s.dir.clone())
}

/// Mulai mengirim `log:entry` ke UI.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

pub fn query(filter: &LogFilter) -> Vec<LogEntry> {
    let Ok(s) = store().lock() else {
        return Vec::new();
    };
    let limit = filter.limit.unwrap_or(2000).min(RING);
    let mut out: Vec<LogEntry> = s
        .ring
        .iter()
        .rev()
        .filter(|e| filter.matches(e))
        .take(limit)
        .cloned()
        .collect();
    out.reverse();
    out
}

pub fn format_line(e: &LogEntry) -> String {
    let acc = e
        .account_id
        .as_deref()
        .map(|a| format!(" [{a}]"))
        .unwrap_or_default();
    format!(
        "{} {:>5} {}{acc}: {}",
        e.ts,
        e.level.to_uppercase(),
        e.target,
        e.message
    )
}

#[derive(Default)]
struct Fields {
    message: String,
    extra: String,
    account: Option<String>,
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "message" => self.message = value.to_string(),
            "account" => self.account = Some(value.to_string()),
            name => {
                let _ = write!(self.extra, " {name}={value}");
            }
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "message" => self.message = format!("{value:?}"),
            "account" => self.account = Some(format!("{value:?}").trim_matches('"').to_string()),
            name => {
                let _ = write!(self.extra, " {name}={value:?}");
            }
        }
    }
}

fn level_str(l: &Level) -> &'static str {
    match *l {
        Level::ERROR => "error",
        Level::WARN => "warn",
        Level::INFO => "info",
        Level::DEBUG => "debug",
        Level::TRACE => "trace",
    }
}

/// Layer yang dipasang di `init_tracing`.
pub struct AppLogLayer;

impl<S: Subscriber> Layer<S> for AppLogLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        // Log dari crate pihak ketiga hanya WARN ke atas.
        let ours = meta.target().starts_with("fynx_launcher");
        if !ours && *meta.level() > Level::WARN {
            return;
        }
        if IN_LOG.with(Cell::get) {
            return;
        }
        IN_LOG.with(|f| f.set(true));
        let mut fields = Fields::default();
        event.record(&mut fields);
        let now = chrono::Local::now();
        let target = meta
            .target()
            .strip_prefix("fynx_launcher_lib::")
            .unwrap_or(meta.target())
            .to_string();
        let entry = {
            let Ok(mut s) = store().lock() else {
                IN_LOG.with(|f| f.set(false));
                return;
            };
            s.next_id += 1;
            let entry = LogEntry {
                id: s.next_id,
                ts: now.to_rfc3339_opts(chrono::SecondsFormat::Millis, false),
                level: level_str(meta.level()),
                target,
                message: format!("{}{}", fields.message, fields.extra),
                account_id: fields.account,
            };
            if s.ring.len() >= RING {
                s.ring.pop_front();
            }
            s.ring.push_back(entry.clone());
            let day = now.format("%Y-%m-%d").to_string();
            let line = format_line(&entry);
            if let Some(sink) = s.sink.as_mut() {
                sink.write(&day, &line);
            }
            entry
        };
        if let Some(app) = APP.get() {
            let _ = app.emit(EVT_LOG, &entry);
        }
        IN_LOG.with(|f| f.set(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: &'static str, msg: &str, acc: Option<&str>) -> LogEntry {
        LogEntry {
            id: 1,
            ts: "2026-12-13T08:00:00.000+07:00".into(),
            level,
            target: "launch::pipeline".into(),
            message: msg.into(),
            account_id: acc.map(Into::into),
        }
    }

    #[test]
    fn filter_level_account_query() {
        let e = entry("warn", "Roblox keluar pid=4", Some("a1"));
        assert!(LogFilter::default().matches(&e));
        let f = |level: Option<&str>, acc: Option<&str>, q: Option<&str>| LogFilter {
            level: level.map(Into::into),
            account_id: acc.map(Into::into),
            query: q.map(Into::into),
            limit: None,
        };
        assert!(f(Some("info"), None, None).matches(&e));
        assert!(!f(Some("error"), None, None).matches(&e));
        assert!(f(None, Some("a1"), None).matches(&e));
        assert!(!f(None, Some("a2"), None).matches(&e));
        assert!(f(None, None, Some("KELUAR")).matches(&e));
        assert!(f(None, None, Some("pipeline")).matches(&e));
        assert!(!f(None, None, Some("tidak ada")).matches(&e));
    }

    #[test]
    fn line_format() {
        let line = format_line(&entry("info", "halo", Some("a1")));
        assert!(line.contains(" INFO launch::pipeline [a1]: halo"));
    }
}
