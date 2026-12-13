//! Repository akun. Cookie hanya keluar sebagai blob terenkripsi (`cookie_blob`).

use std::collections::{HashMap, HashSet};

use rusqlite::{params, OptionalExtension, Row};

use super::codec::{
    decode_target, encode_target, enum_from_str, enum_to_str, from_json_opt, now_iso, to_json,
};
use super::Db;
use crate::crypto::vault::EncKind;
use crate::error::{AppError, AppResult};
use crate::models::account::{Account, AccountPatch, CookieStatus, PerfProfile};
use crate::models::validate::apply_patch;

const COLS: &str = "id, roblox_user_id, username, display_name, alias, avatar_url, is_main,
    target_kind, target_value, fps_cap, graphics_level, window_mode, ram_limit_mb, cpu_profile,
    custom_cpu_cap, custom_affinity, advanced_graphics, auto_relaunch, tracking_enabled,
    tracking_crop, tags, sort_order, created_at, last_used_at, cookie_status";

/// Data identitas dari Roblox untuk akun baru.
pub struct NewAccount {
    pub roblox_user_id: u64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub alias: Option<String>,
}

/// Nilai mentah satu baris sebelum dikonversi (konversi bisa gagal → AppError).
struct RawRow {
    id: String,
    user_id: i64,
    username: String,
    display_name: String,
    alias: Option<String>,
    avatar_url: Option<String>,
    is_main: bool,
    target_kind: Option<String>,
    target_value: Option<String>,
    fps_cap: Option<u32>,
    graphics_level: Option<u8>,
    window_mode: String,
    ram_limit_mb: Option<u32>,
    cpu_profile: String,
    custom_cpu_cap: Option<u8>,
    custom_affinity: Option<i64>,
    advanced: Option<String>,
    auto_relaunch: bool,
    tracking_enabled: bool,
    tracking_crop: Option<String>,
    tags: Option<String>,
    sort_order: i64,
    created_at: String,
    last_used_at: Option<String>,
    cookie_status: String,
}

fn raw(r: &Row<'_>) -> rusqlite::Result<RawRow> {
    Ok(RawRow {
        id: r.get(0)?,
        user_id: r.get(1)?,
        username: r.get(2)?,
        display_name: r.get(3)?,
        alias: r.get(4)?,
        avatar_url: r.get(5)?,
        is_main: r.get(6)?,
        target_kind: r.get(7)?,
        target_value: r.get(8)?,
        fps_cap: r.get(9)?,
        graphics_level: r.get(10)?,
        window_mode: r.get(11)?,
        ram_limit_mb: r.get(12)?,
        cpu_profile: r.get(13)?,
        custom_cpu_cap: r.get(14)?,
        custom_affinity: r.get(15)?,
        advanced: r.get(16)?,
        auto_relaunch: r.get(17)?,
        tracking_enabled: r.get(18)?,
        tracking_crop: r.get(19)?,
        tags: r.get(20)?,
        sort_order: r.get(21)?,
        created_at: r.get(22)?,
        last_used_at: r.get(23)?,
        cookie_status: r.get(24)?,
    })
}

impl Db {
    fn to_account(&self, r: RawRow, groups: Vec<String>) -> AppResult<Account> {
        let target = decode_target(r.target_kind.as_deref(), r.target_value.as_deref())?;
        let game_name = match target.as_ref().and_then(|t| t.place_id) {
            Some(p) => self.game_name(p)?,
            None => None,
        };
        Ok(Account {
            id: r.id,
            roblox_user_id: u64::try_from(r.user_id)
                .map_err(|_| AppError::Db("user id negatif".into()))?,
            username: r.username,
            display_name: r.display_name,
            alias: r.alias,
            avatar_url: r.avatar_url,
            is_main: r.is_main,
            target,
            game_name,
            group_ids: groups,
            profile: PerfProfile {
                fps_cap: r.fps_cap,
                graphics_level: r.graphics_level,
                window_mode: enum_from_str(&r.window_mode)?,
                ram_limit_mb: r.ram_limit_mb,
                cpu_profile: enum_from_str(&r.cpu_profile)?,
                custom_cpu_cap: r.custom_cpu_cap,
                // Bitmask disimpan sebagai i64 (pola bit sama).
                custom_affinity: r.custom_affinity.map(|v| v as u64),
                advanced: from_json_opt(r.advanced.as_deref())?,
            },
            auto_relaunch: r.auto_relaunch,
            tracking_enabled: r.tracking_enabled,
            tracking_crop: from_json_opt(r.tracking_crop.as_deref())?,
            tags: from_json_opt(r.tags.as_deref())?.unwrap_or_default(),
            sort_order: r.sort_order,
            created_at: r.created_at,
            last_used_at: r.last_used_at,
            cookie_status: enum_from_str(&r.cookie_status)?,
        })
    }

    fn memberships(&self) -> AppResult<HashMap<String, Vec<String>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT account_id, group_id FROM group_members ORDER BY group_id")?;
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (acc, grp) = row?;
            map.entry(acc).or_default().push(grp);
        }
        Ok(map)
    }

    pub fn list_accounts(&self) -> AppResult<Vec<Account>> {
        let mut members = self.memberships()?;
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLS} FROM accounts ORDER BY sort_order, created_at"
        ))?;
        let rows: Vec<RawRow> = stmt.query_map([], raw)?.collect::<Result<_, _>>()?;
        rows.into_iter()
            .map(|r| {
                let groups = members.remove(&r.id).unwrap_or_default();
                self.to_account(r, groups)
            })
            .collect()
    }

    pub fn get_account(&self, id: &str) -> AppResult<Account> {
        let r = self
            .conn
            .query_row(
                &format!("SELECT {COLS} FROM accounts WHERE id = ?1"),
                [id],
                raw,
            )
            .optional()?
            .ok_or(AppError::NotFound("Akun"))?;
        let groups = self.memberships()?.remove(id).unwrap_or_default();
        self.to_account(r, groups)
    }

    pub fn find_by_roblox_id(&self, user_id: u64) -> AppResult<Option<String>> {
        let uid = i64::try_from(user_id).map_err(|_| AppError::invalid("User ID tidak valid"))?;
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM accounts WHERE roblox_user_id = ?1",
                [uid],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn insert_account(
        &self,
        new: &NewAccount,
        blob: &[u8],
        kind: EncKind,
    ) -> AppResult<Account> {
        let id = uuid::Uuid::new_v4().to_string();
        let uid = i64::try_from(new.roblox_user_id)
            .map_err(|_| AppError::invalid("User ID tidak valid"))?;
        let next_order: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(sort_order) + 1, 0) FROM accounts",
            [],
            |r| r.get(0),
        )?;
        // Akun pertama otomatis jadi MAIN.
        let is_first: bool = self
            .conn
            .query_row("SELECT COUNT(*) = 0 FROM accounts", [], |r| r.get(0))?;
        self.conn.execute(
            "INSERT INTO accounts (id, roblox_user_id, username, display_name, alias, avatar_url,
                cookie_enc, enc_kind, is_main, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id,
                uid,
                new.username,
                new.display_name,
                new.alias,
                new.avatar_url,
                blob,
                kind.as_str(),
                is_first,
                next_order,
                now_iso()
            ],
        )?;
        self.get_account(&id)
    }

    /// Validasi & normalisasi dulu (atomik), baru tulis. MAIN eksklusif.
    pub fn update_account(&mut self, id: &str, patch: AccountPatch) -> AppResult<Account> {
        if let Some(groups) = &patch.group_ids {
            for g in groups {
                if !self.group_exists(g)? {
                    return Err(AppError::invalid(format!("Group '{g}' tidak ada")));
                }
            }
        }
        let current = self.get_account(id)?;
        let next = apply_patch(&current, patch, |p| self.game_name(p).ok().flatten())?;
        let (tk, tv) = match &next.target {
            Some(t) => {
                let (k, v) = encode_target(t);
                (Some(k), Some(v))
            }
            None => (None, None),
        };
        let p = &next.profile;
        let tx = self.conn.transaction()?;
        if next.is_main {
            tx.execute("UPDATE accounts SET is_main = 0 WHERE id <> ?1", [id])?;
        }
        tx.execute(
            "UPDATE accounts SET alias=?1, is_main=?2, target_kind=?3, target_value=?4, fps_cap=?5,
                graphics_level=?6, window_mode=?7, ram_limit_mb=?8, cpu_profile=?9, custom_cpu_cap=?10,
                custom_affinity=?11, advanced_graphics=?12, auto_relaunch=?13, tracking_enabled=?14,
                tracking_crop=?15, tags=?16
             WHERE id=?17",
            params![
                next.alias,
                next.is_main,
                tk,
                tv,
                p.fps_cap,
                p.graphics_level,
                enum_to_str(&p.window_mode)?,
                p.ram_limit_mb,
                enum_to_str(&p.cpu_profile)?,
                p.custom_cpu_cap,
                p.custom_affinity.map(|v| v as i64),
                p.advanced.as_ref().map(to_json).transpose()?,
                next.auto_relaunch,
                next.tracking_enabled,
                next.tracking_crop.as_ref().map(to_json).transpose()?,
                to_json(&next.tags)?,
                id
            ],
        )?;
        tx.execute("DELETE FROM group_members WHERE account_id = ?1", [id])?;
        for g in &next.group_ids {
            tx.execute(
                "INSERT INTO group_members (group_id, account_id) VALUES (?1, ?2)",
                [g.as_str(), id],
            )?;
        }
        tx.commit()?;
        self.get_account(id)
    }

    pub fn delete_account(&self, id: &str) -> AppResult<()> {
        if self
            .conn
            .execute("DELETE FROM accounts WHERE id = ?1", [id])?
            == 0
        {
            return Err(AppError::NotFound("Akun"));
        }
        Ok(())
    }

    /// `ids` harus permutasi persis semua akun.
    pub fn reorder_accounts(&mut self, ids: &[String]) -> AppResult<()> {
        let existing: HashSet<String> = self.list_accounts()?.into_iter().map(|a| a.id).collect();
        let given: HashSet<String> = ids.iter().cloned().collect();
        if given.len() != ids.len() || given != existing {
            return Err(AppError::invalid(
                "Urutan akun tidak cocok dengan daftar akun",
            ));
        }
        let tx = self.conn.transaction()?;
        for (pos, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE accounts SET sort_order = ?1 WHERE id = ?2",
                params![pos as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Perbarui identitas dari Roblox (nama bisa berubah) dan tandai cookie valid.
    pub fn set_identity(
        &self,
        id: &str,
        username: &str,
        display: &str,
        avatar: Option<&str>,
    ) -> AppResult<()> {
        self.conn.execute(
            "UPDATE accounts SET username=?1, display_name=?2,
                avatar_url=COALESCE(?3, avatar_url), cookie_status='valid'
             WHERE id=?4",
            params![username, display, avatar, id],
        )?;
        Ok(())
    }

    pub fn set_cookie_status(&self, id: &str, status: CookieStatus) -> AppResult<()> {
        self.conn.execute(
            "UPDATE accounts SET cookie_status=?1 WHERE id=?2",
            params![enum_to_str(&status)?, id],
        )?;
        Ok(())
    }

    /// Ganti cookie (login ulang) — status otomatis valid.
    pub fn replace_cookie(&self, id: &str, blob: &[u8], kind: EncKind) -> AppResult<()> {
        self.conn.execute(
            "UPDATE accounts SET cookie_enc=?1, enc_kind=?2, cookie_status='valid' WHERE id=?3",
            params![blob, kind.as_str(), id],
        )?;
        Ok(())
    }

    pub fn cookie_blob(&self, id: &str) -> AppResult<(Vec<u8>, EncKind)> {
        let (blob, kind): (Vec<u8>, String) = self
            .conn
            .query_row(
                "SELECT cookie_enc, enc_kind FROM accounts WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(AppError::NotFound("Akun"))?;
        Ok((blob, EncKind::parse(&kind)?))
    }

    /// Enkripsi ulang semua cookie dan simpan setting `(key, value)` dalam SATU transaksi
    /// (ganti mode/passphrase) — DB tidak pernah setengah ter-rekey.
    pub fn rekey_cookies(
        &mut self,
        f: impl Fn(&[u8], EncKind) -> AppResult<(Vec<u8>, EncKind)>,
        setting: (&str, &str),
    ) -> AppResult<usize> {
        let rows: Vec<(String, Vec<u8>, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT id, cookie_enc, enc_kind FROM accounts")?;
            let collected = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<Result<_, _>>()?;
            collected
        };
        let tx = self.conn.transaction()?;
        for (id, blob, kind) in &rows {
            let (nb, nk) = f(blob, EncKind::parse(kind)?)?;
            tx.execute(
                "UPDATE accounts SET cookie_enc=?1, enc_kind=?2 WHERE id=?3",
                params![nb, nk.as_str(), id],
            )?;
        }
        tx.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [setting.0, setting.1],
        )?;
        tx.commit()?;
        Ok(rows.len())
    }
}

#[cfg(test)]
#[path = "accounts_tests.rs"]
mod tests;
