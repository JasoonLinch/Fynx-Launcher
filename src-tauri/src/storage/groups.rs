//! Tabel `groups`, `group_members`, dan `games` (favorit + cache nama).

use std::collections::{HashMap, HashSet};

use rusqlite::OptionalExtension;

use super::codec::{enum_from_str, enum_to_str, now_iso};
use super::Db;
use crate::error::{AppError, AppResult};
use crate::models::{Group, GroupInput, JoinMode};

const NAME_MAX: usize = 40;
pub const DELAY_MIN_MS: u32 = 1_000;
pub const DELAY_MAX_MS: u32 = 60_000;

/// Game favorit yang tersimpan lokal.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedGame {
    pub place_id: u64,
    pub universe_id: Option<u64>,
    pub name: String,
    pub icon_url: Option<String>,
}

fn to_i64(v: u64) -> AppResult<i64> {
    i64::try_from(v).map_err(|_| AppError::invalid("ID terlalu besar"))
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

/// Validasi + normalisasi input form group.
pub fn clean_input(g: &GroupInput) -> AppResult<GroupInput> {
    let name = g.name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("Nama group tidak boleh kosong"));
    }
    if name.chars().count() > NAME_MAX {
        return Err(AppError::invalid(format!(
            "Nama group maksimal {NAME_MAX} karakter"
        )));
    }
    if !valid_color(&g.color) {
        return Err(AppError::invalid("Warna group tidak valid"));
    }
    if g.place_id == Some(0) {
        return Err(AppError::invalid("Place ID tidak valid"));
    }
    if g.join_mode != JoinMode::Same && g.place_id.is_none() {
        return Err(AppError::invalid(
            "Join mode acak/terdekat/private butuh Place ID group",
        ));
    }
    let mut seen = HashSet::new();
    let members = g
        .member_ids
        .iter()
        .filter(|m| seen.insert(m.as_str()))
        .cloned()
        .collect();
    Ok(GroupInput {
        id: g.id.clone().filter(|i| !i.is_empty()),
        name: name.to_string(),
        color: g.color.to_ascii_lowercase(),
        place_id: g.place_id,
        join_mode: g.join_mode,
        launch_delay_ms: g.launch_delay_ms.clamp(DELAY_MIN_MS, DELAY_MAX_MS),
        member_ids: members,
    })
}

impl Db {
    pub fn list_groups(&self) -> AppResult<Vec<Group>> {
        // Anggota diurutkan mengikuti urutan akun di dashboard.
        let mut stmt = self.conn.prepare(
            "SELECT m.group_id, m.account_id FROM group_members m
             JOIN accounts a ON a.id = m.account_id
             ORDER BY a.sort_order, a.created_at",
        )?;
        let mut members: HashMap<String, Vec<String>> = HashMap::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (g, a) = row?;
            members.entry(g).or_default().push(a);
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, name, color, place_id, join_mode, launch_delay_ms, sort_order
             FROM groups ORDER BY sort_order, name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, name, color, place, mode, delay, sort) = row?;
            out.push(Group {
                member_ids: members.remove(&id).unwrap_or_default(),
                id,
                name,
                color: color.unwrap_or_else(|| "#8e8e93".into()),
                place_id: place.and_then(|v| u64::try_from(v).ok()),
                join_mode: enum_from_str(&mode).unwrap_or(JoinMode::Same),
                launch_delay_ms: u32::try_from(delay).unwrap_or(4_000),
                sort_order: sort,
            });
        }
        Ok(out)
    }

    pub fn get_group(&self, id: &str) -> AppResult<Group> {
        self.list_groups()?
            .into_iter()
            .find(|g| g.id == id)
            .ok_or(AppError::NotFound("Group"))
    }

    pub fn group_exists(&self, id: &str) -> AppResult<bool> {
        Ok(self
            .conn
            .query_row("SELECT 1 FROM groups WHERE id = ?1", [id], |_| Ok(()))
            .optional()?
            .is_some())
    }

    /// Buat atau ubah group beserta anggotanya (satu transaksi).
    pub fn save_group(&mut self, input: &GroupInput) -> AppResult<Group> {
        let g = clean_input(input)?;
        let id = match &g.id {
            Some(id) if self.group_exists(id)? => id.clone(),
            Some(_) => return Err(AppError::NotFound("Group")),
            None => uuid::Uuid::new_v4().to_string(),
        };
        let place = g.place_id.map(to_i64).transpose()?;
        let mode = enum_to_str(&g.join_mode)?;
        let tx = self.conn.transaction()?;
        for m in &g.member_ids {
            let ok = tx
                .query_row("SELECT 1 FROM accounts WHERE id = ?1", [m], |_| Ok(()))
                .optional()?
                .is_some();
            if !ok {
                return Err(AppError::NotFound("Akun anggota"));
            }
        }
        if g.id.is_some() {
            tx.execute(
                "UPDATE groups SET name=?2, color=?3, place_id=?4, join_mode=?5, launch_delay_ms=?6 WHERE id=?1",
                rusqlite::params![id, g.name, g.color, place, mode, g.launch_delay_ms],
            )?;
        } else {
            tx.execute(
                "INSERT INTO groups (id, name, color, place_id, join_mode, launch_delay_ms, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT COALESCE(MAX(sort_order), -1) + 1 FROM groups))",
                rusqlite::params![id, g.name, g.color, place, mode, g.launch_delay_ms],
            )?;
        }
        tx.execute("DELETE FROM group_members WHERE group_id = ?1", [&id])?;
        for m in &g.member_ids {
            tx.execute(
                "INSERT INTO group_members (group_id, account_id) VALUES (?1, ?2)",
                [&id, m],
            )?;
        }
        tx.commit()?;
        self.get_group(&id)
    }

    pub fn delete_group(&self, id: &str) -> AppResult<()> {
        // group_members ikut terhapus (ON DELETE CASCADE).
        let n = self
            .conn
            .execute("DELETE FROM groups WHERE id = ?1", [id])?;
        if n == 0 {
            return Err(AppError::NotFound("Group"));
        }
        Ok(())
    }

    // ---- games ----

    /// Simpan/perbarui cache nama game (dipakai juga untuk nama target akun).
    pub fn upsert_game(&self, g: &SavedGame) -> AppResult<()> {
        self.conn.execute(
            "INSERT INTO games (place_id, universe_id, name, icon_url) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(place_id) DO UPDATE SET
               universe_id = COALESCE(excluded.universe_id, games.universe_id),
               name = excluded.name,
               icon_url = COALESCE(excluded.icon_url, games.icon_url)",
            rusqlite::params![
                to_i64(g.place_id)?,
                g.universe_id.map(to_i64).transpose()?,
                g.name,
                g.icon_url
            ],
        )?;
        Ok(())
    }

    pub fn set_favorite_game(&self, place_id: u64, fav: bool) -> AppResult<()> {
        let n = self.conn.execute(
            "UPDATE games SET favorite = ?2 WHERE place_id = ?1",
            rusqlite::params![to_i64(place_id)?, fav],
        )?;
        if n == 0 {
            return Err(AppError::NotFound("Game"));
        }
        Ok(())
    }

    pub fn favorite_games(&self) -> AppResult<Vec<SavedGame>> {
        let mut stmt = self.conn.prepare(
            "SELECT place_id, universe_id, name, icon_url FROM games WHERE favorite = 1 ORDER BY name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SavedGame {
                place_id: u64::try_from(r.get::<_, i64>(0)?).unwrap_or_default(),
                universe_id: r
                    .get::<_, Option<i64>>(1)?
                    .and_then(|v| u64::try_from(v).ok()),
                name: r.get(2)?,
                icon_url: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn favorite_place_ids(&self) -> AppResult<HashSet<u64>> {
        Ok(self
            .favorite_games()?
            .into_iter()
            .map(|g| g.place_id)
            .collect())
    }

    pub fn touch_game_played(&self, place_id: u64) -> AppResult<()> {
        self.conn.execute(
            "UPDATE games SET last_played_at = ?2 WHERE place_id = ?1",
            rusqlite::params![to_i64(place_id)?, now_iso()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, members: Vec<String>) -> GroupInput {
        GroupInput {
            id: None,
            name: name.into(),
            color: "#30D158".into(),
            place_id: Some(1818),
            join_mode: JoinMode::Random,
            launch_delay_ms: 100,
            member_ids: members,
        }
    }

    #[test]
    fn group_crud_with_members() {
        let Ok(mut db) = Db::open_in_memory() else {
            panic!("db")
        };
        let new = crate::storage::accounts::NewAccount {
            roblox_user_id: 7,
            username: "a".into(),
            display_name: "a".into(),
            avatar_url: None,
            alias: None,
        };
        let Ok(acc) = db.insert_account(&new, b"x", crate::crypto::vault::EncKind::Dpapi) else {
            panic!("acc")
        };
        let Ok(g) = db.save_group(&input(" Farm ", vec![acc.id.clone(), acc.id.clone()])) else {
            panic!("save")
        };
        assert_eq!(g.name, "Farm");
        assert_eq!(g.color, "#30d158");
        assert_eq!(g.launch_delay_ms, DELAY_MIN_MS);
        assert_eq!(g.member_ids, vec![acc.id.clone()]);
        assert!(db
            .get_account(&acc.id)
            .is_ok_and(|a| a.group_ids == vec![g.id.clone()]));

        let mut edit = input("Farm 2", vec![]);
        edit.id = Some(g.id.clone());
        edit.join_mode = JoinMode::Same;
        edit.place_id = None;
        let Ok(g2) = db.save_group(&edit) else {
            panic!("edit")
        };
        assert!(g2.member_ids.is_empty());
        assert_eq!(g2.join_mode, JoinMode::Same);

        assert!(db.save_group(&input("x", vec!["nope".into()])).is_err());
        assert!(db.delete_group(&g.id).is_ok());
        assert!(db.delete_group(&g.id).is_err());
    }

    #[test]
    fn input_rules() {
        assert!(clean_input(&input("", vec![])).is_err());
        let mut bad = input("ok", vec![]);
        bad.color = "red".into();
        assert!(clean_input(&bad).is_err());
        let mut no_place = input("ok", vec![]);
        no_place.place_id = None;
        assert!(clean_input(&no_place).is_err());
        no_place.join_mode = JoinMode::Same;
        assert!(clean_input(&no_place).is_ok());
    }

    #[test]
    fn favorites() {
        let Ok(db) = Db::open_in_memory() else {
            panic!("db")
        };
        assert!(db.set_favorite_game(5, true).is_err());
        let g = SavedGame {
            place_id: 5,
            universe_id: Some(9),
            name: "G".into(),
            icon_url: None,
        };
        assert!(db.upsert_game(&g).is_ok());
        assert!(db.set_favorite_game(5, true).is_ok());
        assert_eq!(db.favorite_games().unwrap_or_default(), vec![g]);
        assert_eq!(db.game_name(5).ok().flatten().as_deref(), Some("G"));
        assert!(db.set_favorite_game(5, false).is_ok());
        assert!(db.favorite_place_ids().unwrap_or_default().is_empty());
    }
}
