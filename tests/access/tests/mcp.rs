//! Scoped director MCP Personal Access Tokens (feature 026): creation, listing, audit trail,
//! single-membership/single-school isolation, non-director refusal, interactive-only account
//! boundary, immediate revocation, and two-school parity.

use access_tests::{TestDb, new_id, new_token_hash};
use chrono::{Duration, Utc};
use db::account::{my_account, my_sessions};
use db::context::{begin_request, my_memberships};
use db::mcp::{create_token, list_tokens, resolve_token, revoke_token};
use seed::ids;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn director_pat_lifecycle_isolation_and_revocation() {
    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;

    let sidr_session = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let nour_session = db.session_for(ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let teacher_session = db.session_for(ids::MEMBERSHIP_SIDR_AMINA_TEACHER).await;
    let admin_session = db.session_for(ids::MEMBERSHIP_SIDR_YUSUF).await;
    let expires = Utc::now() + Duration::days(30);

    // 1. Non-director roles cannot create an MCP token.
    for (sess, mem, who) in [
        (&teacher_session, ids::MEMBERSHIP_SIDR_AMINA_TEACHER, "teacher"),
        (&teacher_session, ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN, "guardian"),
        (&admin_session, ids::MEMBERSHIP_SIDR_YUSUF, "administrator"),
    ] {
        let got = create_token(&app, sess, mem, &new_token_hash(), "Nope", expires, new_id())
            .await
            .unwrap();
        assert!(got.is_none(), "{who} must not be allowed to create a director MCP token");
    }

    // 2. Director of School A cannot create a token for School B's director membership.
    let cross = create_token(
        &app,
        &sidr_session,
        ids::MEMBERSHIP_NOUR_DIRECTOR,
        &new_token_hash(),
        "Cross",
        expires,
        new_id(),
    )
    .await
    .unwrap();
    assert!(cross.is_none(), "cross-school token creation must fail");

    // 3. Sidr director creates a valid PAT; it is listed, audited, and resolves to Sidr only.
    let pat_hash = new_token_hash();
    let token_id = create_token(
        &app,
        &sidr_session,
        ids::MEMBERSHIP_SIDR_DIRECTOR,
        &pat_hash,
        "Claude Desktop",
        expires,
        new_id(),
    )
    .await
    .unwrap()
    .expect("director creates PAT");

    let listed = list_tokens(&app, &sidr_session).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, token_id);
    assert_eq!(listed[0].label, "Claude Desktop");
    assert_eq!(listed[0].school_id, ids::SIDR);

    let resolved = resolve_token(&app, &pat_hash)
        .await
        .unwrap()
        .expect("PAT resolves");
    assert_eq!(resolved.session_id, token_id);
    assert_eq!(resolved.membership_id, ids::MEMBERSHIP_SIDR_DIRECTOR);
    assert_eq!(resolved.school_id, ids::SIDR);

    // Interactive session token must NOT resolve as an MCP token.
    assert!(resolve_token(&app, &sidr_session).await.unwrap().is_none());

    // 4. PAT can open begin_request for its bound director membership, and NOTHING else.
    let req = begin_request(&mut app, &pat_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id())
        .await
        .unwrap()
        .expect("PAT opens its bound membership");
    assert_eq!(req.actor.school_id, ids::SIDR);
    assert_eq!(req.actor.role, domain::Role::Director);
    req.commit().await.unwrap();

    for other in [
        ids::MEMBERSHIP_NOUR_DIRECTOR,
        ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
        ids::MEMBERSHIP_SIDR_YUSUF,
    ] {
        let denied = begin_request(&mut app, &pat_hash, other, new_id())
            .await
            .unwrap();
        assert!(denied.is_none(), "PAT must never open another membership ({other})");
    }

    // 5. PAT cannot access interactive account endpoints or mint/revoke tokens.
    assert!(my_account(&app, &pat_hash).await.unwrap().is_none());
    assert!(my_sessions(&app, &pat_hash).await.unwrap().is_empty());
    assert!(my_memberships(&app, &pat_hash).await.unwrap().is_empty());
    assert!(
        create_token(
            &app,
            &pat_hash,
            ids::MEMBERSHIP_SIDR_DIRECTOR,
            &new_token_hash(),
            "Nested",
            expires,
            new_id()
        )
        .await
        .unwrap()
        .is_none()
    );

    // 6. Audit trail recorded creation in Sidr.
    let created_audit: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events \
              WHERE school_id = $1 AND action = 'mcp_token.created' AND entity_id = $2",
            &[&ids::SIDR, &token_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(created_audit, 1);

    // 7. Another school's director cannot revoke Sidr's token.
    assert!(!revoke_token(&app, &nour_session, token_id, "nope", new_id()).await.unwrap());

    // 8. Owner revokes PAT: immediately unusable and audited.
    assert!(revoke_token(&app, &sidr_session, token_id, "done", new_id()).await.unwrap());
    assert!(resolve_token(&app, &pat_hash).await.unwrap().is_none());
    assert!(
        begin_request(&mut app, &pat_hash, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id())
            .await
            .unwrap()
            .is_none()
    );
    assert!(list_tokens(&app, &sidr_session).await.unwrap().is_empty());

    let revoked_audit: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM audit_events \
              WHERE school_id = $1 AND action = 'mcp_token.revoked' AND entity_id = $2",
            &[&ids::SIDR, &token_id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(revoked_audit, 1);

    // 9. Second fixture school (Nour) works identically with zero pilot hard-coding.
    let nour_pat = new_token_hash();
    let nour_id = create_token(
        &app,
        &nour_session,
        ids::MEMBERSHIP_NOUR_DIRECTOR,
        &nour_pat,
        "Nour Assistant",
        expires,
        new_id(),
    )
    .await
    .unwrap()
    .expect("Nour director creates PAT");
    let nour_res = resolve_token(&app, &nour_pat).await.unwrap().unwrap();
    assert_eq!(nour_res.session_id, nour_id);
    assert_eq!(nour_res.school_id, ids::NOUR);
}

// 040 behaviour notes
/// 040 FR-038 under 026 FR-004 and FR-005: a director's MCP token writes and reads behaviour notes
/// in its own school only; an administrator is refused every note action and reads none.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn behaviour_notes_over_a_director_pat_and_the_administrator_refused() {
    use db::behaviour::{self as bn, Audience, Kind, Refusal, read, send};

    let Some(db) = TestDb::start().await else { return };
    let mut app = db.app().await;
    let sidr_session = db.session_for(ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let pat = new_token_hash();
    create_token(&app, &sidr_session, ids::MEMBERSHIP_SIDR_DIRECTOR, &pat, "Notes", Utc::now() + Duration::days(30), new_id())
        .await
        .unwrap()
        .expect("director creates PAT");
    let pupil: uuid::Uuid = db
        .owner
        .query_one("SELECT id FROM students WHERE school_id = $1 AND status = 'enrolled' ORDER BY id LIMIT 1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    let notes = send::NewNotes {
        pupils: vec![send::NewPupil { client_note_id: new_id(), student_id: pupil }],
        kind: Kind::Concern,
        motives: vec!["concern.talking".into()],
        body: Some("نص للإدارة فقط".into()),
        audience: Audience::Direction,
        group_id: None,
        session_ref: None,
        written_by: None,
    };
    let keys = send::Keys { draft: new_id(), publish: new_id(), batch: new_id() };

    let req = begin_request(&mut app, &pat, ids::MEMBERSHIP_SIDR_DIRECTOR, new_id()).await.unwrap().expect("PAT opens its membership");
    let sent = send::send(&req, &notes, keys, "ملاحظة").await.expect("the director writes over MCP");
    let note = sent.notes[0].id;
    let feed = read::list(&req, &read::Filter::default()).await.unwrap();
    assert!(feed.rows.iter().any(|r| r.id == note));
    req.commit().await.unwrap();

    // The administrator: no feed, no note, no write.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_YUSUF).await;
    assert!(matches!(read::list(&req, &read::Filter::default()).await, Err(Refusal::Forbidden)));
    assert!(matches!(send::check(&req, &notes).await, Err(Refusal::Forbidden)));
    assert!(matches!(bn::note(&req, note).await, Err(Refusal::Missing)));
    drop(req);

    // Another school's director reads nothing of it.
    let req = db.act_as(&mut app, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    assert!(matches!(bn::note(&req, note).await, Err(Refusal::Missing)));
    assert!(read::list(&req, &read::Filter::default()).await.unwrap().rows.is_empty());
}
