//! `app.desired_sessions` against its pure Rust reference (feature 003 US4 T067; research R4).
//!
//! Generated timetables (regular versions that supersede each other, special versions, a withdrawn one
//! and a draft that govern nothing), slots (some removed), groups (one archived), terms, published
//! holidays and closures for all programmes or one, over weekends and across term ends: the SQL
//! function and `domain::timetable::desired_sessions` must return the same sessions. The generator is a
//! small deterministic linear congruential sequence, so a failure names its seed and repeats.

use access_tests::timetable::owner_change;
use access_tests::{TestDb, new_id};
use chrono::{Duration, NaiveDate, NaiveTime};
use db::timetable::today;
use domain::timetable::{DesiredSession, ExceptionData, GroupData, Kind, SlotData, VersionData, VersionSlot, desired_sessions};
use seed::ids;
use seed::scheduling::calendar::ids as cal;
use seed::scheduling::groups::ids as gid;
use uuid::Uuid;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo) as u64) as i64
    }
}

const GROUPS: [Uuid; 5] = [gid::SIDR_FIRST_A, gid::SIDR_SECOND_B, gid::SIDR_THIRD_A, gid::SIDR_ARABIC_BEGINNERS, gid::SIDR_QURAN_CIRCLE];

/// A draft with up to `n` random slots, some removed; the slots a clash would refuse are skipped.
async fn draft_with_slots(db: &TestDb, rng: &mut Lcg, kind: &str, label: &str, from: NaiveDate, to: Option<NaiveDate>, n: u64) -> Uuid {
    let id = new_id();
    db.owner
        .execute(
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, effective_to, created_by) VALUES ($1, $2, $3::text::timetable_kind, $4, $5, $6, $7)",
            &[&id, &ids::SIDR, &kind, &label, &from, &to, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    let change = owner_change(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    for _ in 0..n {
        let group = GROUPS[rng.below(5) as usize];
        let weekday = rng.range(1, 8) as i16;
        let hour = rng.range(7, 16) as u32;
        let (start, end) = (NaiveTime::from_hms_opt(hour, 0, 0).unwrap(), NaiveTime::from_hms_opt(hour + 1, 0, 0).unwrap());
        let removed = rng.below(6) == 0;
        // Some rows hold only for a while, as after a weekly change (064): from a date, to a date, or both.
        let valid_from = (rng.below(3) == 0).then(|| from + Duration::days(rng.range(-10, 60)));
        let valid_to = valid_from.filter(|_| rng.below(2) == 0).map(|f| f + Duration::days(rng.range(0, 30)));
        let _ = db
            .owner
            .execute(
                "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, removed_at, created_by, updated_by, \
                                              valid_from, valid_to, change_id, closed_by_change_id) \
                 VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, $4, $5, $6, CASE WHEN $7 THEN now() END, $8, $8, $9, $10, \
                         CASE WHEN $9::date IS NOT NULL THEN $11::uuid END, CASE WHEN $10::date IS NOT NULL THEN $11::uuid END)",
                &[&ids::SIDR, &id, &group, &weekday, &start, &end, &removed, &ids::MEMBERSHIP_SIDR_DIRECTOR, &valid_from, &valid_to, &change],
            )
            .await;
    }
    id
}

async fn set_status(db: &TestDb, id: Uuid, status: &str, to: Option<NaiveDate>, reason: Option<&str>) {
    db.owner
        .execute(
            "UPDATE timetables SET status = $2::text::timetable_status, effective_to = coalesce($3, effective_to), closed_reason = $4, \
                    published_by = CASE WHEN $2 IN ('published') THEN $5 ELSE published_by END, \
                    published_at = CASE WHEN $2 IN ('published') THEN now() ELSE published_at END WHERE id = $1",
            &[&id, &status, &to, &reason, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap_or_else(|e| panic!("status {status}: {e}"));
}

async fn generate(db: &TestDb, seed: u64, today: NaiveDate) -> Uuid {
    let mut rng = Lcg(seed);
    let day = |n: i64| today + Duration::days(n);

    // Regular versions: R1 superseded by R2 on a random day, R3 a draft, R4 withdrawn.
    let switch = day(rng.range(3, 25));
    let r1 = draft_with_slots(db, &mut rng, "regular", "ر١", day(-20), None, 8).await;
    set_status(db, r1, "published", None, None).await;
    set_status(db, r1, "superseded", Some(switch), None).await;
    let r2 = draft_with_slots(db, &mut rng, "regular", "ر٢", switch, None, 8).await;
    let year_group = new_id();
    db.owner
        .execute(
            "INSERT INTO groups (id, school_id, programme_id, academic_year_id, label, created_by) \
             VALUES ($1, $2, $3, $4, 'مجموعة السنة', $5)",
            &[&year_group, &ids::SIDR, &cal::SIDR_FULL_TIME, &cal::SIDR_YEAR, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    db.owner
        .execute(
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, 1, '06:00', '07:00', $4, $4)",
            &[&ids::SIDR, &r2, &year_group, &ids::MEMBERSHIP_SIDR_DIRECTOR],
        )
        .await
        .unwrap();
    set_status(db, r2, "published", None, None).await;
    draft_with_slots(db, &mut rng, "regular", "ر٣", day(40), None, 5).await;
    // (A second draft regular is refused by its unique index: the draft above is the one.)

    // Special versions: a published one, a withdrawn one over the same dates, a later published one.
    let s1_from = day(rng.range(5, 30));
    let s1_len = rng.range(5, 20);
    let s1 = draft_with_slots(db, &mut rng, "special", "خ١", s1_from, Some(s1_from + Duration::days(s1_len)), 6).await;
    let w = draft_with_slots(db, &mut rng, "special", "خ٢", s1_from, Some(s1_from + Duration::days(8)), 4).await;
    set_status(db, w, "published", None, None).await;
    set_status(db, w, "withdrawn", None, Some("اختبار")).await;
    set_status(db, s1, "published", None, None).await;
    let s3_from = day(rng.range(55, 70));
    let s3 = draft_with_slots(db, &mut rng, "special", "خ٣", s3_from, Some(s3_from + Duration::days(10)), 6).await;
    set_status(db, s3, "published", None, None).await;

    // One archived group.
    db.owner.execute("UPDATE groups SET archived_at = now() WHERE id = $1", &[&GROUPS[rng.below(5) as usize]]).await.unwrap();

    // Holidays and closures: published ones (a publication row each) and a draft; all programmes or one.
    let programmes = [cal::SIDR_FULL_TIME, cal::SIDR_ARABIC, cal::SIDR_QURAN];
    for i in 0..5 {
        let publication = new_id();
        db.owner
            .execute(
                "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) VALUES ($1, $2, 'changes', $3, $4, $5)",
                &[&publication, &ids::SIDR, &ids::MEMBERSHIP_SIDR_DIRECTOR, &today, &(today + Duration::days(1))],
            )
            .await
            .unwrap();
        let from = day(rng.range(0, 70));
        let length = rng.range(1, 8);
        let programme: Option<Uuid> = if rng.below(2) == 0 { None } else { Some(programmes[rng.below(3) as usize]) };
        let kind = if i % 2 == 0 { "holiday" } else { "closure" };
        let status = if i == 4 { "draft" } else { "published" };
        db.owner
            .execute(
                "INSERT INTO calendar_exceptions (id, school_id, kind, label, starts_on, ends_on, programme_id, status, publication_id, created_by) \
                 VALUES (app.uuid_v7(), $1, $2::text::exception_kind, 'عطلة', $3, $4, $5, $6::text::publishing_status, CASE WHEN $6 = 'published' THEN $7::uuid END, $8)",
                &[&ids::SIDR, &kind, &from, &(from + Duration::days(length)), &programme, &status, &publication, &ids::MEMBERSHIP_SIDR_DIRECTOR],
            )
            .await
            .unwrap();
    }
    year_group
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_sql_function_equals_the_pure_reference_over_generated_timetables() {
    for seed in [1u64, 2, 3, 4] {
        let Some(db) = TestDb::start().await else { return };
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let today_ = today(&req).await.unwrap();
        // The owner writes; the request reads in its own snapshot, started after the writes.
        drop(req);
        let year_group = generate(&db, seed, today_).await;
        let mut app = db.app().await;
        let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;

        let versions: Vec<VersionData> = db
            .owner
            .query("SELECT id, kind::text, status::text, effective_from, effective_to FROM timetables WHERE school_id = $1", &[&ids::SIDR])
            .await
            .unwrap()
            .iter()
            .map(|r| VersionData {
                id: r.get(0),
                kind: Kind::parse(&r.get::<_, String>(1)).unwrap(),
                governs: matches!(r.get::<_, String>(2).as_str(), "published" | "superseded"),
                effective_from: r.get(3),
                effective_to: r.get(4),
            })
            .collect();
        let slots: Vec<VersionSlot> = db
            .owner
            .query(
                "SELECT id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, valid_from, valid_to FROM timetable_slots WHERE school_id = $1 AND removed_at IS NULL",
                &[&ids::SIDR],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| VersionSlot {
                timetable_id: r.get(1),
                valid_from: r.get(9),
                valid_to: r.get(10),
                data: SlotData { id: r.get(0), slot_key: r.get(2), group_id: r.get(3), weekday: r.get(4), start: r.get(5), end: r.get(6), teacher_id: r.get(7), room_id: r.get(8) },
            })
            .collect();
        let groups: Vec<GroupData> = db
            .owner
            .query(
                "SELECT id, programme_id, active_from, active_until, archived_at IS NOT NULL FROM groups WHERE school_id = $1",
                &[&ids::SIDR],
            )
            .await
            .unwrap()
            .iter()
            .map(|r| GroupData { id: r.get(0), programme_id: r.get(1), term_starts: r.get(2), term_ends: r.get(3), archived: r.get(4) })
            .collect();
        let exceptions: Vec<ExceptionData> = db
            .owner
            .query("SELECT id, kind::text, starts_on, ends_on, programme_id FROM calendar_exceptions WHERE school_id = $1 AND status = 'published'", &[&ids::SIDR])
            .await
            .unwrap()
            .iter()
            .map(|r| ExceptionData { id: r.get(0), kind: r.get(1), starts_on: r.get(2), ends_on: r.get(3), programme_id: r.get(4) })
            .collect();

        for (from, to) in [(today_ - Duration::days(5), today_ + Duration::days(140)), (today_ + Duration::days(20), today_ + Duration::days(34))] {
            let want = desired_sessions(&versions, &slots, &groups, &exceptions, from, to);
            if from < today_ {
                let second_term = today_ + Duration::days(60);
                assert!(want.iter().any(|session| session.group_id == year_group && session.date < second_term));
                assert!(want.iter().any(|session| session.group_id == year_group && session.date >= second_term));
            }
            let got: Vec<DesiredSession> = req
                .tx
                .query(
                    "SELECT group_id, session_date, start_time, end_time, teacher_id, room_id, slot_key, timetable_slot_id, timetable_id, \
                            status = 'cancelled', cancel_reason::text, cancel_exception_id \
                       FROM app.desired_sessions($1, $2) ORDER BY session_date, slot_key",
                    &[&from, &to],
                )
                .await
                .unwrap()
                .iter()
                .map(|r| DesiredSession {
                    group_id: r.get(0),
                    date: r.get(1),
                    start: r.get(2),
                    end: r.get(3),
                    teacher_id: r.get(4),
                    room_id: r.get(5),
                    slot_key: r.get(6),
                    timetable_slot_id: r.get(7),
                    timetable_id: r.get(8),
                    cancelled: r.get(9),
                    cancel_reason: r.get(10),
                    cancel_exception_id: r.get(11),
                })
                .collect();
            assert!(!want.is_empty(), "seed {seed}: the generated data produced no sessions");
            assert_eq!(got.len(), want.len(), "seed {seed}, window {from}..{to}");
            for (g, w) in got.iter().zip(&want) {
                assert_eq!(g, w, "seed {seed}, window {from}..{to}");
            }
            // The data exercises the rule: some sessions are cancelled by an exception, and special versions govern.
            if from < today_ {
                assert!(want.iter().any(|s| s.cancelled), "seed {seed}: no holiday in the window");
                assert!(want.iter().any(|s| versions.iter().any(|v| v.id == s.timetable_id && v.kind == Kind::Special)), "seed {seed}: no special version in the window");
            }
        }
    }
}
