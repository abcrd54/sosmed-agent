//! Unit test: password, isolasi multi-user, alur task publish.
//! (DB temp per test — migrasi embedded, jadi tidak butuh file eksternal.)

use crate::auth;
use crate::social;
use crate::store;
use crate::tasks;

fn temp_db() -> (rusqlite::Connection, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("oa-test-{}.db", uuid::Uuid::new_v4()));
    let conn = store::open(&path).expect("membuka db test");
    (conn, path)
}

fn cleanup(path: std::path::PathBuf) {
    let _ = std::fs::remove_file(path);
}

#[test]
fn password_roundtrip() {
    let hash = auth::hash_password("rahasia-123").unwrap();
    assert!(auth::verify_password("rahasia-123", &hash));
    assert!(!auth::verify_password("salah", &hash));
}

#[test]
fn user_pertama_adalah_owner() {
    let (conn, path) = temp_db();
    let a = auth::create_user(&conn, "alice", "password123").unwrap();
    let b = auth::create_user(&conn, "bob", "password123").unwrap();
    assert_eq!(a.role, "owner");
    assert_eq!(b.role, "user");
    // username unik
    assert!(auth::create_user(&conn, "alice", "password123").is_err());
    cleanup(path);
}

#[test]
fn isolasi_data_antar_user() {
    let (conn, path) = temp_db();
    let alice = auth::create_user(&conn, "alice", "password123").unwrap();
    let bob = auth::create_user(&conn, "bob", "password123").unwrap();

    let acc = social::create_account(
        &conn,
        &alice.id,
        &social::AccountInput {
            platform: "instagram".into(),
            handle: "@alicebrand".into(),
            display_name: String::new(),
            brand: String::new(),
            status: None,
        },
    )
    .unwrap();

    // Bob tidak melihat akun Alice
    assert!(social::list_accounts(&conn, &bob.id).unwrap().is_empty());
    assert!(social::get_account(&conn, &bob.id, &acc.id).unwrap().is_none());
    // Bob tidak bisa mengubah/menghapus akun Alice
    assert!(social::delete_account(&conn, &bob.id, &acc.id).unwrap() == false);
    // Alice tetap punya
    assert!(social::get_account(&conn, &alice.id, &acc.id).unwrap().is_some());
    cleanup(path);
}

#[test]
fn agent_token_roundtrip_dan_isolasi() {
    let (conn, path) = temp_db();
    let alice = auth::create_user(&conn, "alice", "password123").unwrap();
    let bob = auth::create_user(&conn, "bob", "password123").unwrap();

    let (meta, raw) = auth::create_agent_token(&conn, &alice.id, "Muse VM").unwrap();
    assert!(raw.starts_with(auth::AGENT_TOKEN_PREFIX));
    // token mentah memetakan ke alice
    assert_eq!(auth::agent_token_user(&conn, &raw).unwrap().id, alice.id);
    // token asing tidak dikenal
    assert!(auth::agent_token_user(&conn, "muse_bukantoken").is_none());
    // list berisi 1 token (metadata saja, tanpa hash/mentah)
    let list = auth::list_agent_tokens(&conn, &alice.id).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, meta.id);
    assert!(list[0].revoked_at.is_none());
    // bob tidak bisa mencabut token alice
    assert!(!auth::revoke_agent_token(&conn, &bob.id, &meta.id).unwrap());
    // alice cabut → token tak berlaku lagi
    assert!(auth::revoke_agent_token(&conn, &alice.id, &meta.id).unwrap());
    assert!(auth::agent_token_user(&conn, &raw).is_none());
    cleanup(path);
}

#[test]
fn rate_limiter_memblokir_setelah_batas() {
    let lim = crate::auth::RateLimiter::new();
    for _ in 0..10 {
        assert!(lim.check("login:1.2.3.4"));
    }
    assert!(!lim.check("login:1.2.3.4"), "percobaan ke-11 harus diblokir");
    assert!(lim.check("login:5.6.7.8"), "IP lain tidak terpengaruh");
    lim.reset("login:1.2.3.4");
    assert!(lim.check("login:1.2.3.4"), "reset mengizinkan lagi");
}

#[test]
fn template_roles_gabungan_dan_dedupe() {
    let (roles, skills) =
        crate::profile::derive_for_templates(&["brand".into(), "creator".into()]);
    assert!(roles.iter().any(|r| r.id == "brand-manager"));
    assert!(roles.iter().any(|r| r.id == "editor"));
    assert!(roles.iter().any(|r| r.id == "publisher"));
    assert!(roles.iter().any(|r| r.id == "analyst"));
    // content-creator ada di kedua template — harus tidak dobel
    assert_eq!(roles.iter().filter(|r| r.id == "content-creator").count(), 1);
    assert!(!skills.is_empty());
}

#[test]
fn task_publish_menyelesaikan_konten() {
    let (conn, path) = temp_db();
    let alice = auth::create_user(&conn, "alice", "password123").unwrap();
    let acc = social::create_account(
        &conn,
        &alice.id,
        &social::AccountInput {
            platform: "instagram".into(),
            handle: "@alicebrand".into(),
            display_name: String::new(),
            brand: String::new(),
            status: None,
        },
    )
    .unwrap();
    let content = social::create_content(
        &conn,
        &alice.id,
        &social::ContentInput {
            account_id: acc.id.clone(),
            kind: "image".into(),
            title: "Promo".into(),
            caption: "Halo".into(),
            hashtags: "#promo".into(),
            status: Some("scheduled".into()),
            scheduled_at: Some(store::now() - 10),
            source_task_id: None,
        },
    )
    .unwrap();

    let task = tasks::create_task(
        &conn,
        &alice.id,
        &tasks::TaskInput {
            kind: Some("publish".into()),
            title: Some("Publish: Promo".into()),
            brief: Some("publish ke IG".into()),
            status: None,
            content_id: Some(content.id.clone()),
        },
    )
    .unwrap();
    // Idempotensi: task publish terbuka terdeteksi
    assert!(tasks::open_publish_task(&conn, &alice.id, &content.id).unwrap().is_some());

    let done = tasks::complete_task(
        &conn,
        &alice.id,
        &task.id,
        &tasks::TaskCompleteInput {
            status: "done".into(),
            result: r#"{"external_id": "ig-123"}"#.into(),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(done.status, "done");

    let c = social::get_content(&conn, &alice.id, &content.id).unwrap().unwrap();
    assert_eq!(c.status, "published");
    assert_eq!(c.external_id.as_deref(), Some("ig-123"));
    assert!(c.published_at.is_some());
    // Task publish terbuka sudah tidak ada
    assert!(tasks::open_publish_task(&conn, &alice.id, &content.id).unwrap().is_none());
    cleanup(path);
}
