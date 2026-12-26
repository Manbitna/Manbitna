//! SC-001 and V14. Local database checks of snapshot size and bounded fanout.
use access_tests::{TestDb, new_id};
use db::context::begin_job;
use db::inbox::{self, dispatch};
use domain::inbox::{Content, Flags, Selection};
use seed::ids;
use std::collections::BTreeSet;
use std::time::Instant;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fanout_is_bounded_for_41_and_500_addressed_staff() {
    let Some(db) = TestDb::start().await else {
        return;
    };
    let staff: Vec<Uuid> = db.owner.query(
        "WITH samples AS MATERIALIZED (
            SELECT app.uuid_v7() AS person, app.uuid_v7() AS account, app.uuid_v7() AS membership, i
            FROM generate_series(1, 500) i
        ), people AS (
            INSERT INTO persons (id, school_id, name_latin, name_search)
            SELECT person, $1, 'Fictional recipient ' || i, 'fictional recipient ' || i FROM samples
        ), accounts_created AS (
            INSERT INTO accounts (id, email)
            SELECT account, 'inbox-load-' || i || '@example.test' FROM samples
        )
        INSERT INTO memberships (id, school_id, person_id, account_id, role, status, starts_on)
        SELECT membership, $1, person, account, 'teacher', 'active', current_date - 1 FROM samples RETURNING id",
        &[&ids::SIDR],
    ).await.unwrap().iter().map(|row| row.get(0)).collect();
    db.owner
        .execute(
            "INSERT INTO notification_email_preferences (school_id, membership_id, category, enabled)
        SELECT $1, m, 'school_notices', true FROM unnest($2::uuid[]) m",
            &[&ids::SIDR, &staff],
        )
        .await
        .unwrap();

    let mut conn = db.app().await;
    for size in [41, 500] {
        let req = db.act_as(&mut conn, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let draft = inbox::create_draft(
            &req,
            new_id(),
            &Content {
                title: None, body: "إعلان تجريبي".into(),
                flags: Flags::default(),
                selection: Selection::SelectedStaff(staff[..size].to_vec()),
            },
        )
        .await
        .unwrap();
        let start = Instant::now();
        let preview = inbox::preview(&req, draft.id).await.unwrap();
        assert_eq!(preview.recipient_count as usize, size);
        let published = inbox::publish(
            &req,
            draft.id,
            draft.revision,
            &preview.audience_digest,
            new_id(),
        )
        .await
        .unwrap();
        let intent = dispatch::intent_for_revision(&req, published.id, published.sequence)
            .await
            .unwrap()
            .unwrap();
        req.commit().await.unwrap();
        let publish_elapsed = start.elapsed();
        let start = Instant::now();
        let mut keys = BTreeSet::new();
        let mut pages = 0;
        loop {
            let job = begin_job(&mut conn, ids::SIDR, new_id()).await.unwrap();
            let page = dispatch::expand(&job, intent).await.unwrap();
            job.commit().await.unwrap();
            assert!(page.dispatches.len() <= 25);
            assert!(page.dispatches.into_iter().all(|id| keys.insert(id)));
            pages += 1;
            if !page.more {
                break;
            }
            assert!(pages <= size.div_ceil(25));
        }
        assert_eq!(keys.len(), size);
        eprintln!(
            "{size} recipients: preview plus publish {publish_elapsed:?}, {pages} fanout pages in {:?}",
            start.elapsed()
        );
    }
}
