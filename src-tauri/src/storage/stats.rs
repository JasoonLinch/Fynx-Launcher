//! Statistik pemakaian (spec §13 `get_stats`): durasi main, jumlah sesi, crash, rata-rata
//! metrik — dihitung dari tabel `sessions` untuk rentang hari / minggu / bulan.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, Local, Utc};
use serde::{Deserialize, Serialize};

use super::Db;
use crate::error::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatsRange {
    Day,
    Week,
    Month,
}

impl StatsRange {
    fn days(self) -> i64 {
        match self {
            Self::Day => 1,
            Self::Week => 7,
            Self::Month => 30,
        }
    }
}

/// Satu baris sesi mentah.
#[derive(Debug, Clone)]
pub struct SessionRow {
    pub account_id: String,
    pub place_id: Option<i64>,
    pub game: Option<String>,
    pub started: DateTime<Utc>,
    pub ended: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub avg_cpu: Option<f64>,
    pub avg_ram: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountStat {
    pub account_id: String,
    pub sessions: u32,
    pub seconds: u64,
    pub crashes: u32,
    pub avg_cpu: Option<f64>,
    pub avg_ram_mb: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameStat {
    pub place_id: i64,
    pub name: Option<String>,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DayStat {
    /// "YYYY-MM-DD" lokal.
    pub day: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub sessions: u32,
    pub seconds: u64,
    pub crashes: u32,
    pub relaunches: u32,
    pub accounts: Vec<AccountStat>,
    pub games: Vec<GameStat>,
    pub days: Vec<DayStat>,
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| (v.iter().sum::<f64>() / v.len() as f64 * 10.0).round() / 10.0)
}

/// Agregasi murni (mudah diuji). Durasi dipotong ke dalam rentang `[now - range, now]`.
pub fn summarize(rows: &[SessionRow], now: DateTime<Utc>, range: StatsRange) -> StatsSummary {
    let from = now - Duration::days(range.days());
    let mut out = StatsSummary::default();
    let mut per_acc: HashMap<&str, (AccountStat, Vec<f64>, Vec<f64>)> = HashMap::new();
    let mut per_game: HashMap<i64, GameStat> = HashMap::new();
    let mut per_day: BTreeMap<String, u64> = BTreeMap::new();
    // Hari kosong tetap tampil di grafik.
    for d in 0..range.days().min(30) {
        let day = (now - Duration::days(d))
            .with_timezone(&Local)
            .format("%Y-%m-%d");
        per_day.insert(day.to_string(), 0);
    }

    for r in rows {
        let end = r.ended.unwrap_or(now).min(now);
        let start = r.started.max(from);
        if end <= from {
            continue;
        }
        let secs = u64::try_from((end - start).num_seconds().max(0)).unwrap_or(0);
        let crashed = r.reason.as_deref() == Some("crash");
        out.sessions += 1;
        out.seconds += secs;
        out.crashes += u32::from(crashed);
        out.relaunches += u32::from(r.reason.as_deref() == Some("governor_restart"));

        let acc = per_acc.entry(&r.account_id).or_insert_with(|| {
            (
                AccountStat {
                    account_id: r.account_id.clone(),
                    ..Default::default()
                },
                Vec::new(),
                Vec::new(),
            )
        });
        acc.0.sessions += 1;
        acc.0.seconds += secs;
        acc.0.crashes += u32::from(crashed);
        acc.1.extend(r.avg_cpu);
        acc.2.extend(r.avg_ram);

        if let Some(p) = r.place_id {
            let g = per_game.entry(p).or_insert_with(|| GameStat {
                place_id: p,
                name: r.game.clone(),
                seconds: 0,
            });
            g.seconds += secs;
        }
        let day = start.with_timezone(&Local).format("%Y-%m-%d").to_string();
        if let Some(v) = per_day.get_mut(&day) {
            *v += secs;
        }
    }

    out.accounts = per_acc
        .into_values()
        .map(|(mut a, cpu, ram)| {
            a.avg_cpu = mean(&cpu);
            a.avg_ram_mb = mean(&ram).map(f64::round);
            a
        })
        .collect();
    out.accounts.sort_by_key(|a| std::cmp::Reverse(a.seconds));
    out.games = per_game.into_values().collect();
    out.games.sort_by_key(|a| std::cmp::Reverse(a.seconds));
    out.games.truncate(8);
    out.days = per_day
        .into_iter()
        .map(|(day, seconds)| DayStat { day, seconds })
        .collect();
    out
}

fn parse(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

impl Db {
    pub fn stats(&self, range: StatsRange) -> AppResult<StatsSummary> {
        let now = Utc::now();
        let from =
            (now - Duration::days(range.days())).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let mut stmt = self.conn.prepare(
            "SELECT s.account_id, s.place_id, g.name, s.started_at, s.ended_at, s.end_reason, s.avg_cpu, s.avg_ram_mb
             FROM sessions s LEFT JOIN games g ON g.place_id = s.place_id
             WHERE s.ended_at IS NULL OR s.ended_at >= ?1",
        )?;
        let rows = stmt.query_map([from], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<f64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
            ))
        })?;
        let mut list = Vec::new();
        for row in rows {
            let (account_id, place_id, game, started, ended, reason, avg_cpu, avg_ram) = row?;
            let Some(started) = parse(&started) else {
                continue;
            };
            list.push(SessionRow {
                account_id,
                place_id,
                game,
                started,
                ended: ended.as_deref().and_then(parse),
                reason,
                avg_cpu,
                avg_ram,
            });
        }
        Ok(summarize(&list, now, range))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(
        acc: &str,
        place: Option<i64>,
        start_h: i64,
        dur_h: Option<i64>,
        reason: &str,
    ) -> SessionRow {
        let now = now();
        let started = now - Duration::hours(start_h);
        SessionRow {
            account_id: acc.into(),
            place_id: place,
            game: place.map(|p| format!("G{p}")),
            started,
            ended: dur_h.map(|d| started + Duration::hours(d)),
            reason: Some(reason.into()),
            avg_cpu: Some(10.0),
            avg_ram: Some(500.0),
        }
    }

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-13T12:00:00Z")
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_default()
    }

    #[test]
    fn aggregates_and_clips() {
        let rows = vec![
            row("a", Some(1), 5, Some(2), "closed"),
            row("a", Some(1), 3, Some(1), "crash"),
            row("b", None, 2, None, "running"),
            // Mulai 30 jam lalu, durasi 5 jam → selesai 25 jam lalu: di luar rentang hari.
            row("b", Some(2), 30, Some(5), "closed"),
            // Mulai 26 jam lalu, durasi 4 jam → hanya 2 jam di dalam rentang.
            row("c", Some(2), 26, Some(4), "user_stop"),
        ];
        let s = summarize(&rows, now(), StatsRange::Day);
        assert_eq!(s.sessions, 4);
        assert_eq!(s.crashes, 1);
        assert_eq!(s.seconds, (2 + 1 + 2 + 2) * 3600);
        assert_eq!(s.accounts[0].account_id, "a");
        assert_eq!(s.accounts[0].seconds, 3 * 3600);
        assert_eq!(s.accounts[0].avg_cpu, Some(10.0));
        assert_eq!(s.games[0].place_id, 1);
        assert_eq!(s.days.len(), 1);
        let week = summarize(&rows, now(), StatsRange::Week);
        assert_eq!(week.sessions, 5);
        assert_eq!(week.days.len(), 7);
    }
}
