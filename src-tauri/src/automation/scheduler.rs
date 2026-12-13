//! Scheduler (spec §11): start/stop akun atau group pada jam lokal tertentu.
//! Jadwal yang terlewat ≤ 5 menit (mis. app baru dibuka) tetap dijalankan sekali.

use chrono::{Datelike, Local, NaiveDateTime, Timelike};
use tauri::{AppHandle, Manager};

use super::notify;
use crate::launch::{group, pipeline};
use crate::state::AppState;
use crate::storage::schedules::{parse_hhmm, Schedule, ScheduleAction, ScheduleTarget};

const GRACE_MIN: i64 = 5;

/// Stempel slot hari ini bila jadwal jatuh tempo sekarang (dan belum dijalankan).
pub fn due_stamp(s: &Schedule, now: NaiveDateTime) -> Option<String> {
    if !s.enabled {
        return None;
    }
    let day_bit = 1u8 << now.weekday().num_days_from_monday();
    if s.days & day_bit == 0 {
        return None;
    }
    let slot = parse_hhmm(&s.time)?;
    let cur = now.hour() * 60 + now.minute();
    let late = i64::from(cur) - i64::from(slot);
    if !(0..=GRACE_MIN).contains(&late) {
        return None;
    }
    let stamp = format!("{} {}", now.format("%Y-%m-%d"), s.time);
    (s.last_run.as_deref() != Some(stamp.as_str())).then_some(stamp)
}

pub fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let list = match state.db().and_then(|db| db.list_schedules()) {
        Ok(l) => l,
        Err(err) => {
            tracing::warn!(%err, "jadwal tidak terbaca");
            return;
        }
    };
    let now = Local::now().naive_local();
    for s in list {
        let Some(stamp) = due_stamp(&s, now) else {
            continue;
        };
        // Tandai dulu agar tidak terulang walau aksinya gagal.
        if let Err(err) = state
            .db()
            .and_then(|db| db.mark_schedule_run(&s.id, &stamp))
        {
            tracing::warn!(%err, "gagal menandai jadwal");
            continue;
        }
        let result = run(app, &s);
        tracing::info!(schedule = %s.name, ok = result.is_ok(), "jadwal dijalankan");
        match result {
            Ok(()) => notify(app, "info", format!("Jadwal “{}” dijalankan", s.name)),
            Err(err) => notify(app, "warning", format!("Jadwal “{}” gagal: {err}", s.name)),
        }
    }
}

fn run(app: &AppHandle, s: &Schedule) -> crate::error::AppResult<()> {
    let state = app.state::<AppState>();
    match (s.action, s.target_kind) {
        (ScheduleAction::Start, ScheduleTarget::Account) => {
            state.launcher.relaunch.lock()?.reset(&s.target_id);
            pipeline::start(app, &s.target_id, pipeline::Goal::Saved).map(|_| ())
        }
        (ScheduleAction::Start, ScheduleTarget::Group) => {
            group::launch(app, &s.target_id).map(|_| ())
        }
        (ScheduleAction::Stop, ScheduleTarget::Account) => {
            state.launcher.stop(app, &s.target_id).map(|_| ())
        }
        (ScheduleAction::Stop, ScheduleTarget::Group) => group::kill(app, &s.target_id).map(|_| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn sched(time: &str, days: u8, last: Option<&str>) -> Schedule {
        Schedule {
            id: "s".into(),
            name: "x".into(),
            action: ScheduleAction::Start,
            target_kind: ScheduleTarget::Group,
            target_id: "g".into(),
            time: time.into(),
            days,
            enabled: true,
            last_run: last.map(Into::into),
        }
    }

    fn at(h: u32, m: u32) -> NaiveDateTime {
        // 2026-12-14 = Senin.
        NaiveDate::from_ymd_opt(2026, 12, 14)
            .and_then(|d| d.and_hms_opt(h, m, 0))
            .unwrap_or_default()
    }

    #[test]
    fn due_rules() {
        let s = sched("22:00", 0x7F, None);
        assert_eq!(
            due_stamp(&s, at(22, 0)).as_deref(),
            Some("2026-12-14 22:00")
        );
        assert!(due_stamp(&s, at(22, 5)).is_some(), "masih dalam grace");
        assert!(due_stamp(&s, at(22, 6)).is_none(), "lewat grace");
        assert!(due_stamp(&s, at(21, 59)).is_none());
        let done = sched("22:00", 0x7F, Some("2026-12-14 22:00"));
        assert!(
            due_stamp(&done, at(22, 1)).is_none(),
            "sudah jalan hari ini"
        );
        let yesterday = sched("22:00", 0x7F, Some("2026-12-13 22:00"));
        assert!(due_stamp(&yesterday, at(22, 0)).is_some());
        let weekend = sched("22:00", 0b110_0000, None);
        assert!(
            due_stamp(&weekend, at(22, 0)).is_none(),
            "Senin bukan akhir pekan"
        );
        let mut off = sched("22:00", 0x7F, None);
        off.enabled = false;
        assert!(due_stamp(&off, at(22, 0)).is_none());
    }
}
