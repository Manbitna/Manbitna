//! Invitation delivery and the daily system jobs against the real migrations (feature 001 T029,
//! T030; research R5, R14, R16). Skips without `DATABASE_URL_OWNER` unless `MANBITNA_REQUIRE_DB=1`.

use std::sync::Arc;

use access_tests::{TestDb, seed::ids};
use app::http::{BoxFuture, Db, Holder, Lease, Source};
use app::jobs::{self, Delivery, JobError, UsageSource};
use app::mail::{
    DevMailer, Email, InvitationContent, MailError, Mailer, QueuedInvitation, Quota, SchoolIdentity,
};
use chrono::NaiveDate;
use db::tokio_postgres::Client;
use uuid::Uuid;

struct TestSource(Arc<TestDb>);
struct TestHolder(Client);

impl Holder for TestHolder {
    fn get(&self) -> &Client {
        &self.0
    }
    fn get_mut(&mut self) -> &mut Client {
        &mut self.0
    }
}

impl Source for TestSource {
    fn lease(&self) -> BoxFuture<'_, db::Result<Lease>> {
        Box::pin(async move { Ok(Lease::new(TestHolder(self.0.app().await))) })
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn message(school: Uuid, invitation: Uuid, to: &str, not_before_ms: u64) -> QueuedInvitation {
    QueuedInvitation {
        school_id: school,
        invitation_id: invitation,
        to: to.into(),
        content: InvitationContent {
            recipient_name: "سلمى".into(),
            school: SchoolIdentity {
                name_ar: "مدرسة السدر".into(),
                name_latin: None,
                palette_id: "sidr".into(),
                logo_url: None,
                contact_phone: None,
                contact_email: None,
                contact_address: None,
            },
            role: "teacher".into(),
            link: "https://manbitna.test/i/token".into(),
            school_install: false,
            expires_in_days: 7,
            lang: "ar".into(),
            digits: "latn".into(),
        },
        not_before_ms,
    }
}

/// A mailer that fails the way a provider does.
struct Failing(MailError);

impl Mailer for Failing {
    fn send<'a>(&'a self, _: &'a Email) -> BoxFuture<'a, Result<(), MailError>> {
        Box::pin(async move { Err(self.0.clone()) })
    }
}

async fn sent_at_is_set(db: &TestDb, invitation: Uuid) -> bool {
    db.owner
        .query_one(
            "SELECT sent_at IS NOT NULL FROM invitations WHERE id = $1",
            &[&invitation],
        )
        .await
        .unwrap()
        .get(0)
}

async fn queued_until_is_set(db: &TestDb, invitation: Uuid) -> bool {
    db.owner
        .query_one(
            "SELECT queued_until IS NOT NULL FROM invitations WHERE id = $1",
            &[&invitation],
        )
        .await
        .unwrap()
        .get(0)
}

async fn usage(db: &TestDb, metric: &str) -> Vec<(NaiveDate, i64)> {
    db.owner
        .query(
            "SELECT day, value FROM usage_daily WHERE metric = $1 ORDER BY day",
            &[&metric],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delivery_sends_once_records_it_and_counts_against_the_quota() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));
    let mailer = DevMailer::new(|_| {});
    let quota = Quota::default();
    let now = now_ms();
    let m = message(ids::SIDR, ids::INVITATION_SIDR, "salma@example.test", now);

    assert_eq!(
        jobs::deliver_invitation(&db, &mailer, &quota, &m, now)
            .await
            .unwrap(),
        Delivery::Sent
    );
    let outbox = mailer.outbox();
    assert_eq!(outbox.len(), 1);
    assert_eq!(outbox[0].to, "salma@example.test");
    assert_eq!(
        outbox[0].idempotency_key.as_deref(),
        Some(ids::INVITATION_SIDR.to_string().as_str())
    );
    assert!(sent_at_is_set(&test_db, ids::INVITATION_SIDR).await);
    assert_eq!(
        usage(&test_db, "emails_sent").await,
        vec![(jobs::quota_date(now), 1)]
    );

    // Redelivery of the same message (a retry after a lost ack) sends nothing more.
    assert_eq!(
        jobs::deliver_invitation(&db, &mailer, &quota, &m, now)
            .await
            .unwrap(),
        Delivery::NoLongerNeeded
    );
    assert_eq!(mailer.outbox().len(), 1);
    assert_eq!(
        usage(&test_db, "emails_sent").await,
        vec![(jobs::quota_date(now), 1)]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_used_quota_holds_the_invitation_and_records_queued_until() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));
    let mailer = DevMailer::new(|_| {});
    // One invitation a day, nothing reserved.
    let quota = Quota {
        daily_limit: 1,
        reserved_for_codes: 0,
    };
    let now = now_ms();

    let first = message(ids::SIDR, ids::INVITATION_SIDR, "salma@example.test", now);
    let second = message(ids::NOUR, ids::INVITATION_NOUR, "huda@example.test", now);
    assert_eq!(
        jobs::deliver_invitation(&db, &mailer, &quota, &first, now)
            .await
            .unwrap(),
        Delivery::Sent
    );

    match jobs::deliver_invitation(&db, &mailer, &quota, &second, now)
        .await
        .unwrap()
    {
        Delivery::Hold { retry_in_secs } => assert!((1..=12 * 3600).contains(&retry_in_secs)),
        other => panic!("{other:?}"),
    }
    assert_eq!(mailer.outbox().len(), 1, "the second was not sent");
    assert!(!sent_at_is_set(&test_db, ids::INVITATION_NOUR).await);
    assert!(
        queued_until_is_set(&test_db, ids::INVITATION_NOUR).await,
        "the office sees it as queued"
    );

    // The next day the quota is fresh: the same message goes out and clears the hold.
    let tomorrow = app::mail::next_quota_day_ms(now) + 1000;
    assert_eq!(
        jobs::deliver_invitation(
            &db,
            &mailer,
            &quota,
            &message(
                ids::NOUR,
                ids::INVITATION_NOUR,
                "huda@example.test",
                tomorrow
            ),
            tomorrow
        )
        .await
        .unwrap(),
        Delivery::Sent
    );
    assert!(sent_at_is_set(&test_db, ids::INVITATION_NOUR).await);
    assert!(
        !queued_until_is_set(&test_db, ids::INVITATION_NOUR).await,
        "sending clears the hold"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn not_due_revoked_and_failing_messages() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));
    let mailer = DevMailer::new(|_| {});
    let quota = Quota::default();
    let now = now_ms();

    // Not due yet: wait, send nothing.
    let later = message(
        ids::SIDR,
        ids::INVITATION_SIDR,
        "salma@example.test",
        now + 60_000,
    );
    assert_eq!(
        jobs::deliver_invitation(&db, &mailer, &quota, &later, now)
            .await
            .unwrap(),
        Delivery::Wait { retry_in_secs: 60 }
    );
    assert!(mailer.outbox().is_empty());

    // A transient provider failure: retry, and nothing is recorded as sent or counted.
    let due = message(ids::SIDR, ids::INVITATION_SIDR, "salma@example.test", now);
    let busy = Failing(MailError::Transient {
        retry_after_secs: Some(30),
        detail: "429".into(),
    });
    assert_eq!(
        jobs::deliver_invitation(&db, &busy, &quota, &due, now)
            .await
            .unwrap(),
        Delivery::Retry {
            retry_in_secs: Some(30)
        }
    );
    assert!(!sent_at_is_set(&test_db, ids::INVITATION_SIDR).await);
    assert!(usage(&test_db, "emails_sent").await.is_empty());

    // A permanent refusal: failed, not retried, nothing recorded.
    let refused = Failing(MailError::Permanent("invalid address".into()));
    assert_eq!(
        jobs::deliver_invitation(&db, &refused, &quota, &due, now)
            .await
            .unwrap(),
        Delivery::Failed("invalid address".into())
    );
    assert!(!sent_at_is_set(&test_db, ids::INVITATION_SIDR).await);

    // Revoked while queued: acknowledged without sending.
    test_db
        .owner
        .execute(
            "UPDATE invitations SET status = 'revoked', revoked_at = now() WHERE id = $1",
            &[&ids::INVITATION_SIDR],
        )
        .await
        .unwrap();
    assert_eq!(
        jobs::deliver_invitation(&db, &mailer, &quota, &due, now)
            .await
            .unwrap(),
        Delivery::NoLongerNeeded
    );
    assert!(mailer.outbox().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_daily_release_clears_only_stale_holds() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));

    // Sidr's invitation is still pending and held; Nour's was revoked while held.
    test_db
        .owner
        .execute(
            "UPDATE invitations SET queued_until = now() + interval '5 hours' WHERE id = ANY($1)",
            &[&vec![ids::INVITATION_SIDR, ids::INVITATION_NOUR]],
        )
        .await
        .unwrap();
    test_db
        .owner
        .execute(
            "UPDATE invitations SET status = 'revoked', revoked_at = now() WHERE id = $1",
            &[&ids::INVITATION_NOUR],
        )
        .await
        .unwrap();

    assert_eq!(jobs::release_quota_holds(&db, now_ms()).await.unwrap(), 1);
    assert!(
        queued_until_is_set(&test_db, ids::INVITATION_SIDR).await,
        "a live hold stays"
    );
    assert!(
        !queued_until_is_set(&test_db, ids::INVITATION_NOUR).await,
        "a stale label is gone"
    );
    assert_eq!(
        jobs::release_quota_holds(&db, now_ms()).await.unwrap(),
        0,
        "idempotent"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_daily_purge_removes_only_old_sign_in_codes() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));
    for (age, label) in [("30 hours", "old"), ("1 hour", "new")] {
        test_db
            .owner
            .execute(
                &format!(
                    "INSERT INTO sign_in_codes (id, email, code_hmac, created_at, expires_at) \
                     VALUES (app.uuid_v7(), $1, sha256('x'::bytea), now() - interval '{age}', now() - interval '{age}' + interval '10 minutes')"
                ),
                &[&format!("{label}@example.test")],
            )
            .await
            .unwrap();
    }
    assert_eq!(jobs::purge_sign_in_codes(&db).await.unwrap(), 1);
    let left: Vec<String> = test_db
        .owner
        .query("SELECT email::text FROM sign_in_codes", &[])
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect();
    assert_eq!(left, vec!["new@example.test".to_string()]);
}

struct Figures(Vec<(&'static str, i64)>);

impl UsageSource for Figures {
    fn figures<'a>(
        &'a self,
        _day: NaiveDate,
    ) -> BoxFuture<'a, Result<Vec<(&'static str, i64)>, JobError>> {
        Box::pin(async move { Ok(self.0.clone()) })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_daily_usage_job_records_yesterdays_figures_as_a_system_job() {
    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let test_db = Arc::new(test_db);
    let db = Db::new(TestSource(test_db.clone()));
    let now = now_ms();
    let yesterday = jobs::quota_date(now).pred_opt().unwrap();

    assert_eq!(
        jobs::record_daily_usage(&db, &Figures(vec![]), now)
            .await
            .unwrap(),
        0
    );
    assert!(usage(&test_db, "worker_requests").await.is_empty());

    let source = Figures(vec![
        ("worker_requests", 1200),
        ("hyperdrive_queries", 4800),
    ]);
    assert_eq!(
        jobs::record_daily_usage(&db, &source, now).await.unwrap(),
        2
    );
    assert_eq!(
        usage(&test_db, "worker_requests").await,
        vec![(yesterday, 1200)]
    );
    // A second run replaces the figure.
    let source = Figures(vec![("worker_requests", 1300)]);
    jobs::record_daily_usage(&db, &source, now).await.unwrap();
    assert_eq!(
        usage(&test_db, "worker_requests").await,
        vec![(yesterday, 1300)]
    );

    // An unknown metric is refused before it reaches the database.
    let bad = Figures(vec![("page_views", 1)]);
    assert!(jobs::record_daily_usage(&db, &bad, now).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inbox_and_invitation_reservations_compete_for_one_non_otp_slot() {
    use access_tests::new_id;
    use db::context::begin_job;
    use db::usage::{self as usage_db, MailKind};

    let Some(test_db) = TestDb::start().await else {
        return;
    };
    let day = jobs::quota_date(now_ms());
    let quota = Quota {
        daily_limit: 2,
        reserved_for_codes: 1,
    };
    let capacity = quota.daily_limit - quota.reserved_for_codes;
    let first = new_id();
    let second = new_id();
    let (mut a, mut b) = (test_db.app().await, test_db.app().await);
    let (one, two) = tokio::join!(
        async {
            let job = begin_job(&mut a, ids::SIDR, new_id()).await.unwrap();
            let held = usage_db::reserve_mail(&job.tx, day, MailKind::Inbox, first, capacity)
                .await
                .unwrap();
            job.commit().await.unwrap();
            held
        },
        async {
            let job = begin_job(&mut b, ids::NOUR, new_id()).await.unwrap();
            let held = usage_db::reserve_mail(&job.tx, day, MailKind::Invitation, second, capacity)
                .await
                .unwrap();
            job.commit().await.unwrap();
            held
        },
    );
    assert_ne!(one, two);
    let (winner, key) = if one {
        (MailKind::Inbox, first)
    } else {
        (MailKind::Invitation, second)
    };
    let job = begin_job(&mut a, ids::SIDR, new_id()).await.unwrap();
    assert!(
        usage_db::reserve_mail(&job.tx, day, winner, key, capacity)
            .await
            .unwrap()
    );
    usage_db::confirm_mail(&job.tx, day, winner, key)
        .await
        .unwrap();
    usage_db::confirm_mail(&job.tx, day, winner, key)
        .await
        .unwrap();
    assert!(
        !usage_db::reserve_mail(&job.tx, day, MailKind::Inbox, new_id(), capacity)
            .await
            .unwrap()
    );
    job.commit().await.unwrap();
    assert_eq!(usage(&test_db, "emails_sent").await, vec![(day, 1)]);
}
