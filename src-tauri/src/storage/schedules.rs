//! Tabel `schedules` (spec §11 Scheduler): start/stop akun atau group pada jam tertentu.

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::codec::{enum_from_str, enum_to_str};
use super::Db;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleAction {
    Start,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleTarget {
    Account,
    Group,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub action: ScheduleAction,
    pub target_kind: ScheduleTarget,
    pub target_id: String,
    /// Jam lokal "HH:MM".
    pub time: String,
    /// Bitmask hari: Senin = 1 … Minggu = 64.
    pub days: u8,
    pub enabled: bool,
    /// "YYYY-MM-DD HH:MM" lokal saat terakhir dijalankan.
    pub last_run: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScheduleInput {
    pub id: Option<String>,
    pub name: String,
    pub action: ScheduleAction,
    pub target_kind: ScheduleTarget,
    pub target_id: String,
    pub time: String,
    pub days: u8,
    pub enabled: bool,
}

/// "HH:MM" → menit sejak tengah malam.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn clean(input: &ScheduleInput) -> AppResult<ScheduleInput> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(AppError::invalid("Nama jadwal harus 1–40 karakter"));
    }
    if parse_hhmm(&input.time).is_none() {
        return Err(AppError::invalid("Jam tidak valid (format HH:MM)"));
    }
    if input.days & 0x7F == 0 {
        return Err(AppError::invalid("Pilih minimal satu hari"));
    }
    let mut c = input.clone();
    c.name = name.to_string();
    c.days &= 0x7F;
    c.id = c.id.filter(|i| !i.is_empty());
    Ok(c)
}

impl Db {
    pub fn list_schedules(&self) -> AppResult<Vec<Schedule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, action, target_kind, target_id, time, days, enabled, last_run
             FROM schedules ORDER BY time, name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, bool>(7)?,
                r.get::<_, Option<String>>(8)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, action, kind, target_id, time, days, enabled, last_run) = row?;
            out.push(Schedule {
                id,
                name,
                action: enum_from_str(&action)?,
                target_kind: enum_from_str(&kind)?,
                target_id,
                time,
                days: u8::try_from(days & 0x7F).unwrap_or(0x7F),
                enabled,
                last_run,
            });
        }
        Ok(out)
    }

    pub fn save_schedule(&self, input: &ScheduleInput) -> AppResult<Schedule> {
        let s = clean(input)?;
        let exists = match &s.target_kind {
            ScheduleTarget::Account => self
                .conn
                .query_row(
                    "SELECT 1 FROM accounts WHERE id = ?1",
                    [&s.target_id],
                    |_| Ok(()),
                )
                .optional()?
                .is_some(),
            ScheduleTarget::Group => self.group_exists(&s.target_id)?,
        };
        if !exists {
            return Err(AppError::NotFound("Target jadwal"));
        }
        let action = enum_to_str(&s.action)?;
        let kind = enum_to_str(&s.target_kind)?;
        let id = match &s.id {
            Some(id) => {
                let n = self.conn.execute(
                    "UPDATE schedules SET name=?2, action=?3, target_kind=?4, target_id=?5, time=?6, days=?7, enabled=?8 WHERE id=?1",
                    rusqlite::params![id, s.name, action, kind, s.target_id, s.time, s.days, s.enabled],
                )?;
                if n == 0 {
                    return Err(AppError::NotFound("Jadwal"));
                }
                id.clone()
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                self.conn.execute(
                    "INSERT INTO schedules (id, name, action, target_kind, target_id, time, days, enabled)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    rusqlite::params![id, s.name, action, kind, s.target_id, s.time, s.days, s.enabled],
                )?;
                id
            }
        };
        self.list_schedules()?
            .into_iter()
            .find(|x| x.id == id)
            .ok_or(AppError::NotFound("Jadwal"))
    }

    pub fn delete_schedule(&self, id: &str) -> AppResult<()> {
        let n = self
            .conn
            .execute("DELETE FROM schedules WHERE id = ?1", [id])?;
        if n == 0 {
            return Err(AppError::NotFound("Jadwal"));
        }
        Ok(())
    }

    pub fn mark_schedule_run(&self, id: &str, stamp: &str) -> AppResult<()> {
        self.conn.execute(
            "UPDATE schedules SET last_run = ?2 WHERE id = ?1",
            [id, stamp],
        )?;
        Ok(())
    }

    /// Jadwal yang menunjuk akun/group yang sudah dihapus ikut dibersihkan.
    pub fn prune_schedules(&self) -> AppResult<usize> {
        Ok(self.conn.execute(
            "DELETE FROM schedules WHERE
               (target_kind = 'account' AND target_id NOT IN (SELECT id FROM accounts)) OR
               (target_kind = 'group' AND target_id NOT IN (SELECT id FROM groups))",
            [],
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hhmm() {
        assert_eq!(parse_hhmm("22:00"), Some(1320));
        assert_eq!(parse_hhmm("00:05"), Some(5));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("7:00"), None);
        assert_eq!(parse_hhmm("07:60"), None);
    }

    #[test]
    fn schedule_crud() {
        let Ok(mut db) = Db::open_in_memory() else {
            panic!("db")
        };
        let group = crate::models::GroupInput {
            id: None,
            name: "Farm".into(),
            color: "#30d158".into(),
            place_id: None,
            join_mode: crate::models::JoinMode::Same,
            launch_delay_ms: 4000,
            member_ids: vec![],
        };
        let Ok(g) = db.save_group(&group) else {
            panic!("group")
        };
        let mut input = ScheduleInput {
            id: None,
            name: " Malam ".into(),
            action: ScheduleAction::Start,
            target_kind: ScheduleTarget::Group,
            target_id: g.id.clone(),
            time: "22:00".into(),
            days: 0xFF,
            enabled: true,
        };
        let Ok(s) = db.save_schedule(&input) else {
            panic!("save")
        };
        assert_eq!((s.name.as_str(), s.days), ("Malam", 0x7F));
        assert!(db.mark_schedule_run(&s.id, "2026-12-13 22:00").is_ok());
        input.id = Some(s.id.clone());
        input.time = "9:00".into();
        assert!(db.save_schedule(&input).is_err());
        input.target_id = "nope".into();
        input.time = "09:00".into();
        assert!(db.save_schedule(&input).is_err());
        assert!(db.delete_group(&g.id).is_ok());
        assert_eq!(db.prune_schedules().ok(), Some(1));
        assert!(db.list_schedules().unwrap_or_default().is_empty());
    }
}
