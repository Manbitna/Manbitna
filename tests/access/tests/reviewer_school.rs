//! Regression test for feature 036 FR-008: `seed::demo::reviewer_school` must remain idempotent
//! even if demo seed counter UUIDs shift between releases.

use access_tests::{TestDb, new_id};
use seed::demo::{ReviewerOutcome, SCHOOL, reviewer_school};
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reviewer_school_is_idempotent_even_when_demo_ids_shift() {
    let Some(mut db) = TestDb::start_product().await else { return };

    let initial = reviewer_school(&mut db.owner, "store-reviewer@example.test").await.unwrap();
    assert_eq!(initial, ReviewerOutcome::Written);

    // Simulate an earlier seed run where the director account had a different UUID than `build()`.
    let old_account: Uuid = db
        .owner
        .query_one(
            "SELECT account_id FROM public.memberships \
              WHERE school_id = $1 AND role = 'director' AND status = 'active' AND account_id IS NOT NULL \
              ORDER BY created_at, id LIMIT 1",
            &[&SCHOOL],
        )
        .await
        .unwrap()
        .get(0);
    let shifted_account = new_id();
    db.owner
        .execute(
            "INSERT INTO public.accounts (id, email) VALUES ($1, 'shifted-temp@demo.manbitna.invalid'::citext)",
            &[&shifted_account],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "UPDATE public.memberships SET account_id = $2 \
              WHERE school_id = $1 AND role = 'director' AND status = 'active' AND account_id = $3",
            &[&SCHOOL, &shifted_account, &old_account],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "UPDATE public.accounts SET email = 'shifted-other@demo.manbitna.invalid'::citext WHERE id = $1",
            &[&old_account],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "UPDATE public.accounts SET email = 'store-reviewer@example.test'::citext WHERE id = $1",
            &[&shifted_account],
        )
        .await
        .unwrap();

    // Must not hit accounts_email_key (23505) on the shifted old UUID.
    let rerun = reviewer_school(&mut db.owner, "store-reviewer@example.test").await.unwrap();
    assert_eq!(rerun, ReviewerOutcome::AlreadyThere);

    // Changing the reviewer email must update the actual active director account, not the old UUID.
    let updated = reviewer_school(&mut db.owner, "store-reviewer-2@example.test").await.unwrap();
    assert_eq!(updated, ReviewerOutcome::AlreadyThere);

    let actual_email: String = db
        .owner
        .query_one("SELECT email::text FROM public.accounts WHERE id = $1", &[&shifted_account])
        .await
        .unwrap()
        .get(0);
    let old_email: String = db
        .owner
        .query_one("SELECT email::text FROM public.accounts WHERE id = $1", &[&old_account])
        .await
        .unwrap()
        .get(0);
    assert_eq!(actual_email, "store-reviewer-2@example.test");
    assert_eq!(old_email, "shifted-other@demo.manbitna.invalid");
}
