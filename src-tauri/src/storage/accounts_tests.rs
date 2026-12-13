//! Tes repository akun (dipisah agar `accounts.rs` tetap ringkas).

use super::*;
use crate::models::account::WindowMode;
use crate::models::target::Target;

fn db() -> Db {
    match Db::open_in_memory() {
        Ok(d) => d,
        Err(e) => panic!("db: {e}"),
    }
}

fn add(db: &Db, uid: u64, name: &str) -> Account {
    let new = NewAccount {
        roblox_user_id: uid,
        username: name.into(),
        display_name: name.into(),
        avatar_url: None,
        alias: None,
    };
    match db.insert_account(&new, b"blob", EncKind::Dpapi) {
        Ok(a) => a,
        Err(e) => panic!("insert: {e}"),
    }
}

#[test]
fn insert_list_and_first_is_main() {
    let db = db();
    let a = add(&db, 1, "Satu");
    let b = add(&db, 2, "Dua");
    assert!(a.is_main);
    assert!(!b.is_main);
    let list = db.list_accounts().unwrap_or_default();
    assert_eq!(
        list.iter().map(|a| a.username.as_str()).collect::<Vec<_>>(),
        ["Satu", "Dua"]
    );
    assert_eq!(db.find_by_roblox_id(2).ok().flatten(), Some(b.id));
}

#[test]
fn duplicate_user_rejected() {
    let db = db();
    add(&db, 1, "Satu");
    let new = NewAccount {
        roblox_user_id: 1,
        username: "x".into(),
        display_name: "x".into(),
        avatar_url: None,
        alias: None,
    };
    assert!(db.insert_account(&new, b"b", EncKind::Dpapi).is_err());
}

#[test]
fn update_persists_profile_target_and_main() {
    let mut db = db();
    let a = add(&db, 1, "Satu");
    let b = add(&db, 2, "Dua");
    let mut profile = b.profile.clone();
    profile.window_mode = WindowMode::Headless;
    profile.fps_cap = Some(30);
    profile.custom_affinity = Some(u64::MAX);
    let patch = AccountPatch {
        is_main: Some(true),
        alias: Some(Some("Farm".into())),
        target: Some(Some(Target::place(42))),
        profile: Some(profile),
        tags: Some(vec!["#farm".into(), "alt".into()]),
        ..Default::default()
    };
    let Ok(next) = db.update_account(&b.id, patch) else {
        panic!("update")
    };
    assert!(next.is_main);
    assert_eq!(next.alias.as_deref(), Some("Farm"));
    assert_eq!(next.target, Some(Target::place(42)));
    assert_eq!(next.profile.window_mode, WindowMode::Headless);
    assert_eq!(next.profile.custom_affinity, Some(u64::MAX));
    assert_eq!(next.tags, ["#farm", "alt"]);
    assert!(!db.get_account(&a.id).map(|a| a.is_main).unwrap_or(true));
}

#[test]
fn unknown_group_rejected() {
    let mut db = db();
    let a = add(&db, 1, "Satu");
    let patch = AccountPatch {
        group_ids: Some(vec!["nope".into()]),
        ..Default::default()
    };
    assert!(db.update_account(&a.id, patch).is_err());
}

#[test]
fn reorder_requires_permutation() {
    let mut db = db();
    let a = add(&db, 1, "Satu");
    let b = add(&db, 2, "Dua");
    assert!(db.reorder_accounts(std::slice::from_ref(&a.id)).is_err());
    assert!(db.reorder_accounts(&[b.id.clone(), a.id.clone()]).is_ok());
    let first = db
        .list_accounts()
        .ok()
        .and_then(|l| l.into_iter().next())
        .map(|a| a.id);
    assert_eq!(first, Some(b.id));
}

#[test]
fn cookie_status_and_replace() {
    let db = db();
    let a = add(&db, 1, "Satu");
    assert!(db.set_cookie_status(&a.id, CookieStatus::Expired).is_ok());
    assert_eq!(
        db.get_account(&a.id).map(|a| a.cookie_status).ok(),
        Some(CookieStatus::Expired)
    );
    assert!(db
        .replace_cookie(&a.id, b"baru", EncKind::Passphrase)
        .is_ok());
    let (blob, kind) = db.cookie_blob(&a.id).unwrap_or((vec![], EncKind::Dpapi));
    assert_eq!((blob.as_slice(), kind), (&b"baru"[..], EncKind::Passphrase));
    assert_eq!(
        db.get_account(&a.id).map(|a| a.cookie_status).ok(),
        Some(CookieStatus::Valid)
    );
}

#[test]
fn rekey_rewrites_all() {
    let mut db = db();
    add(&db, 1, "Satu");
    add(&db, 2, "Dua");
    let n = db
        .rekey_cookies(
            |b, _| Ok(([b, b"!"].concat(), EncKind::Passphrase)),
            ("vault", "x"),
        )
        .unwrap_or(0);
    assert_eq!(n, 2);
    assert_eq!(db.setting("vault").ok().flatten().as_deref(), Some("x"));
    for a in db.list_accounts().unwrap_or_default() {
        let (blob, kind) = db.cookie_blob(&a.id).unwrap_or((vec![], EncKind::Dpapi));
        assert_eq!(
            (blob.as_slice(), kind),
            (&b"blob!"[..], EncKind::Passphrase)
        );
    }
}

#[test]
fn failed_rekey_rolls_back_everything() {
    let mut db = db();
    add(&db, 1, "Satu");
    add(&db, 2, "Dua");
    let calls = std::cell::Cell::new(0);
    let r = db.rekey_cookies(
        |b, _| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                Err(AppError::Crypto("gagal".into()))
            } else {
                Ok(([b, b"!"].concat(), EncKind::Passphrase))
            }
        },
        ("vault", "baru"),
    );
    assert!(r.is_err());
    assert!(matches!(db.setting("vault"), Ok(None)));
    for a in db.list_accounts().unwrap_or_default() {
        assert_eq!(
            db.cookie_blob(&a.id).map(|(b, _)| b).unwrap_or_default(),
            b"blob"
        );
    }
}

#[test]
fn delete_cascades_and_missing_errors() {
    let db = db();
    let a = add(&db, 1, "Satu");
    assert!(db.delete_account(&a.id).is_ok());
    assert!(matches!(
        db.delete_account(&a.id),
        Err(AppError::NotFound(_))
    ));
}
