//! Keeping family relationships correct over time (feature 002 T088; quickstart V5, V14, V19; US4;
//! FR-007; research R2; data-model.md "Guardian link").
//!
//! The suites call the `db` functions the web pages and the API call, as the Sidr director, against
//! the real migrations and the 002 fixtures: a change from a date ends the current period and starts
//! the next; a pending period is replaced; a period replaced on the day it began is kept as an empty
//! one; a past date is refused; `payers_of` answers by date; the three flags are independent; the
//! desk stamp is copied unless the relationship or the payer flag changed; the contact order is
//! renumbered 1..n; the last guardian of an enrolled minor needs a confirmation; every write is
//! audited with actor, time and reason.

use access_tests::reach::today as db_today;
use access_tests::{TestDb, new_id};
use chrono::{Days, NaiveDate};
use db::audit::actions;
use db::guardians::{DeskCheck, GuardianSource, LinkSettings};
use db::links::{AddLink, ChangeLink, EndLink, LinkEdit, LinkOpError};
use domain::students::{ContactLanguage, LinkError, Relationship, VerificationDocument};
use seed::ids;
use seed::students::ids as sids;
use uuid::Uuid;

const DIRECTOR: Uuid = ids::MEMBERSHIP_SIDR_DIRECTOR;

fn plus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_add_days(Days::new(days)).unwrap()
}

fn minus(date: NaiveDate, days: u64) -> NaiveDate {
    date.checked_sub_days(Days::new(days)).unwrap()
}

async fn change(db: &TestDb, student: Uuid, guardian: Uuid, on: NaiveDate, reason: &str, edit: LinkEdit, today: NaiveDate) -> Result<db::links::Changed, LinkOpError> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    let done = db::links::change_from(
        &request.tx,
        &request.actor,
        request.request_id,
        &ChangeLink { student_id: student, guardian_id: guardian, effective_on: on, reason, edit, payer: db::links::PayerChoice::Nobody, today },
        &mut next,
    )
    .await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

async fn end(db: &TestDb, student: Uuid, guardian: Uuid, on: NaiveDate, reason: &str, confirmed: bool, today: NaiveDate) -> Result<db::links::Ended, LinkOpError> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let done = db::links::end_at(
        &request.tx,
        &request.actor,
        request.request_id,
        &EndLink { student_id: student, guardian_id: guardian, ends_on: on, reason, leave_without_guardian: confirmed, payer: db::links::PayerChoice::Nobody, today },
        &mut new_id,
    )
    .await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

async fn reorder(db: &TestDb, student: Uuid, order: &[Uuid], today: NaiveDate) -> Result<db::links::Reordered, LinkOpError> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    let done = db::links::reorder(&request.tx, &request.actor, request.request_id, student, order, today, &mut next).await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

async fn link_events(db: &TestDb) -> i64 {
    db.owner.query_one("SELECT count(*) FROM audit_events WHERE action LIKE 'guardian_link.%'", &[]).await.unwrap().get(0)
}

fn payer(is_payer: bool) -> LinkEdit {
    LinkEdit { is_payer: Some(is_payer), ..LinkEdit::default() }
}

/// (starts_on, ends_on, is_payer, receives_attendance, priority, reason, ended_reason, verified) of
/// every period of one guardian and one student, oldest first.
type Period = (NaiveDate, Option<NaiveDate>, bool, bool, i16, String, Option<String>, bool);

async fn periods(db: &TestDb, guardian: Uuid, student: Uuid) -> Vec<Period> {
    db.owner
        .query(
            "SELECT starts_on, ends_on, is_payer, receives_attendance, priority, reason, ended_reason, verified_at IS NOT NULL \
               FROM guardian_links WHERE guardian_id = $1 AND student_id = $2 ORDER BY starts_on, ends_on NULLS LAST, created_at, id",
            &[&guardian, &student],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5), r.get(6), r.get(7)))
        .collect()
}

async fn payers_on(db: &TestDb, student: Uuid, on: NaiveDate) -> Vec<Uuid> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::relationships::payers_of(&request.tx, student, on).await.unwrap()
}

async fn order_on(db: &TestDb, student: Uuid, on: NaiveDate) -> Vec<(Uuid, i16)> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::relationships::guardians_of(&request.tx, student, on).await.unwrap().iter().map(|g| (g.guardian_id, g.priority)).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_from_a_future_date_ends_the_current_period_and_starts_the_next() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let next_term = plus(today, 30);

    // V14: the payer of أمين changes from كريم to فاطمة from next term.
    let a = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, next_term, "الأب لم يعد الدافع", payer(false), today).await.unwrap();
    assert_eq!(a.starts_on, next_term);
    assert!(!a.closed_empty);
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, next_term, "الأم صارت الدافعة", payer(true), today).await.unwrap();

    let karim = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    assert_eq!(karim.len(), 2);
    let first = &karim[0];
    assert_eq!((first.1, first.2), (Some(next_term), true), "the first period ends on the date and was the payer's");
    assert_eq!(first.6.as_deref(), Some("الأب لم يعد الدافع"), "the reason of the change is on the closed period");
    let second = &karim[1];
    assert_eq!((second.0, second.1, second.2), (next_term, None, false), "the next period starts the same day, open, not a payer");
    assert_eq!(second.5, "الأب لم يعد الدافع");

    // `payers_of(أمين, today)` is كريم and `payers_of(أمين, that date)` is فاطمة; earlier charges stay.
    assert_eq!(payers_on(&db, sids::STUDENT_AMINE, today).await, [sids::PERSON_KARIM]);
    assert_eq!(payers_on(&db, sids::STUDENT_AMINE, minus(next_term, 1)).await, [sids::PERSON_KARIM], "the day before, still the father");
    assert_eq!(payers_on(&db, sids::STUDENT_AMINE, next_term).await, [sids::PERSON_FATIMA], "the half-open boundary: from the date, the mother");
    assert_eq!(payers_on(&db, sids::STUDENT_AMINE, plus(next_term, 400)).await, [sids::PERSON_FATIMA]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pending_period_is_replaced_and_a_period_changed_on_its_first_day_is_kept_empty() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let d = plus(today, 30);

    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, d, "أول جدولة", payer(false), today).await.unwrap();
    // The same date again replaces the pending period: it is closed at its own start, empty, kept.
    let again = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, d, "جدولة ثانية", LinkEdit { receives_attendance: Some(true), ..payer(false) }, today).await.unwrap();
    assert!(again.closed_empty);
    let rows = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    assert_eq!(rows.len(), 3, "the original, the replaced pending one and the new one: nothing was deleted");
    assert_eq!((rows[1].0, rows[1].1), (d, Some(d)), "the replaced period is empty");
    assert_eq!(rows[1].6.as_deref(), Some("جدولة ثانية"));
    assert_eq!((rows[2].0, rows[2].1, rows[2].3), (d, None, true), "the replacement carries the second change");
    // The empty period is never current and the order of the guardians is not disturbed.
    assert_eq!(order_on(&db, sids::STUDENT_AMINE, d).await.len(), 2);

    // A change from a date before the pending start replaces it too: the current period ends there.
    let sooner = plus(today, 10);
    let c = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, sooner, "أبكر", LinkEdit { can_see_charges: Some(true), ..LinkEdit::default() }, today).await.unwrap();
    assert_eq!(c.starts_on, sooner);
    let rows = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    let open: Vec<&Period> = rows.iter().filter(|r| r.1.is_none()).collect();
    assert_eq!(open.len(), 1, "one open period at any time: {rows:?}");
    assert_eq!(open[0].0, sooner);
    assert_eq!(payers_on(&db, sids::STUDENT_AMINE, plus(d, 1)).await, [sids::PERSON_KARIM], "the replaced plan (not a payer from d) was dropped; he is still the payer");

    // A link added today and changed today: the first period is closed empty on the day it began.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let mut next = new_id;
    let added = db::links::add(
        &request.tx,
        &request.actor,
        request.request_id,
        &AddLink {
            student_id: sids::STUDENT_LEILA,
            source: GuardianSource::New { name_ar: Some("جدّة ليلى"), name_latin: None, email: None, contact_language: ContactLanguage::Ar, phone_e164: None },
            link: LinkSettings { relationship: Relationship::Grandmother, priority: None, receives_attendance: true, can_see_charges: false, is_payer: false },
            starts_on: None,
            verification: None,
            today,
        },
        &db::students::Confirmations::default(),
        &mut next,
    )
    .await
    .unwrap();
    request.commit().await.unwrap();
    let corrected = change(&db, sids::STUDENT_LEILA, added.guardian_id, today, "تصحيح في اليوم نفسه", LinkEdit { receives_attendance: Some(false), ..LinkEdit::default() }, today).await.unwrap();
    assert!(corrected.closed_empty);
    let rows = periods(&db, added.guardian_id, sids::STUDENT_LEILA).await;
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].0, rows[0].1), (today, Some(today)), "an empty period, in the history");
    assert_eq!((rows[1].0, rows[1].1, rows[1].3), (today, None, false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_past_date_a_short_reason_and_an_unknown_link_are_refused_and_write_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let before = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    let events = link_events(&db).await;

    let past = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, minus(today, 1), "تاريخ ماضٍ", payer(false), today).await;
    assert!(matches!(past, Err(LinkOpError::Date(LinkError::EffectiveDateInPast))), "{past:?}");
    let short = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, today, "ab", payer(false), today).await;
    assert!(matches!(short, Err(LinkOpError::ReasonRequired)), "a reason of fewer than 3 characters: {short:?}");
    let nothing = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, today, "بلا تغيير", payer(true), today).await;
    assert!(matches!(nothing, Err(LinkOpError::NothingToChange)), "{nothing:?}");
    let stranger = change(&db, sids::STUDENT_LEILA, sids::GUARDIAN_KARIM, today, "ليس وليّها", payer(true), today).await;
    assert!(matches!(stranger, Err(LinkOpError::LinkNotFound)), "{stranger:?}");
    let past_end = end(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, minus(today, 1), "تاريخ ماضٍ", true, today).await;
    assert!(matches!(past_end, Err(LinkOpError::Date(LinkError::EffectiveDateInPast))), "{past_end:?}");
    let priority_later = change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, plus(today, 5), "ترتيب لاحق", LinkEdit { priority: Some(1), ..LinkEdit::default() }, today).await;
    assert!(matches!(priority_later, Err(LinkOpError::PriorityNeedsToday)), "{priority_later:?}");

    assert_eq!(periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await, before, "nothing was written");
    assert_eq!(link_events(&db).await, events, "and nothing was audited");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_flags_are_independent_and_the_stamp_follows_the_rule() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;

    // كريم: attendance off while still the payer (the fixture).
    let karim = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    assert_eq!((karim[0].2, karim[0].3), (true, false), "payer with attendance off");
    // Switching attendance on leaves the payer role alone; switching the payer off leaves attendance alone.
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, today, "تفعيل الحضور", LinkEdit { receives_attendance: Some(true), ..LinkEdit::default() }, today).await.unwrap();
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, today, "ليس دافعًا", payer(false), today).await.unwrap();
    let rows = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    let current = rows.iter().find(|r| r.1.is_none()).unwrap();
    assert_eq!((current.2, current.3), (false, true));

    // The desk stamps فاطمة's links; a change that keeps the relationship and the payer copies the stamp.
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let verified = db::guardians::verify(
        &request.tx,
        &request.actor,
        request.request_id,
        &DeskCheck { guardian_id: sids::GUARDIAN_FATIMA, document: VerificationDocument::FamilyBooklet, student_ids: None, verify_number: true, today },
    )
    .await
    .unwrap()
    .expect("the guardian exists");
    request.commit().await.unwrap();
    assert_eq!(verified.links, 2, "both of her links are stamped");
    assert!(periods(&db, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await.iter().all(|p| p.7));

    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, plus(today, 1), "حضور فقط", LinkEdit { receives_attendance: Some(false), ..LinkEdit::default() }, today).await.unwrap();
    let rows = periods(&db, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await;
    assert!(rows.last().unwrap().7, "an attendance change keeps the stamp");
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, plus(today, 2), "صارت دافعة", payer(true), today).await.unwrap();
    let rows = periods(&db, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await;
    assert!(rows.last().unwrap().7, "a payer change keeps the desk stamp (FR-028)");
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, plus(today, 3), "الصلة", LinkEdit { relationship: Some(Relationship::Grandmother), ..LinkEdit::default() }, today).await.unwrap();
    assert!(!periods(&db, sids::GUARDIAN_FATIMA, sids::STUDENT_AMINE).await.last().unwrap().7, "a relationship change starts an unverified period");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reorder_renumbers_the_current_links_and_every_reader_shows_the_new_order() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    assert_eq!(order_on(&db, sids::STUDENT_AMINE, today).await, [(sids::GUARDIAN_FATIMA, 1), (sids::GUARDIAN_KARIM, 2)]);

    let done = reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA], today).await.unwrap();
    assert_eq!(done.moved, 2);
    // The record, the call list and `GET …/guardians` are all `guardians_of`: the new order 1..n.
    assert_eq!(order_on(&db, sids::STUDENT_AMINE, today).await, [(sids::GUARDIAN_KARIM, 1), (sids::GUARDIAN_FATIMA, 2)]);
    // A link that moved was replaced by a copy from today: the flags came with it, nothing was edited in place.
    let karim = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    assert_eq!(karim.len(), 2);
    assert_eq!((karim[0].1, karim[0].5.as_str()), (Some(today), "enrolment"));
    assert_eq!((karim[1].0, karim[1].1, karim[1].2, karim[1].3, karim[1].4, karim[1].5.as_str()), (today, None, true, false, 1, "reorder"));

    // The same order again moves nothing and writes nothing; a list that misses someone is refused.
    let events: i64 = db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = $1", &[&actions::GUARDIAN_LINK_REORDERED]).await.unwrap().get(0);
    assert_eq!(reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA], today).await.unwrap().moved, 0);
    assert!(matches!(reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM], today).await, Err(LinkOpError::OrderMismatch)));
    assert!(matches!(reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM, sids::GUARDIAN_KARIM], today).await, Err(LinkOpError::OrderMismatch)));
    assert!(matches!(reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM, sids::GUARDIAN_OMAR], today).await, Err(LinkOpError::OrderMismatch)));
    let after: i64 = db.owner.query_one("SELECT count(*) FROM audit_events WHERE action = $1", &[&actions::GUARDIAN_LINK_REORDERED]).await.unwrap().get(0);
    assert_eq!(after, events);

    // A change of one link's place from today renumbers the others 1..n too.
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, today, "تقديم الأم", LinkEdit { priority: Some(1), ..LinkEdit::default() }, today).await.unwrap();
    assert_eq!(order_on(&db, sids::STUDENT_AMINE, today).await, [(sids::GUARDIAN_FATIMA, 1), (sids::GUARDIAN_KARIM, 2)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_the_last_guardian_of_an_enrolled_minor_needs_a_confirmation_and_flags_the_child() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;

    // ليلى has only فاطمة, and is an enrolled minor.
    let refused = end(&db, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, today, "انتهت الوصاية", false, today).await;
    assert!(matches!(refused, Err(LinkOpError::LastGuardian)), "{refused:?}");
    assert!(periods(&db, sids::GUARDIAN_FATIMA, sids::STUDENT_LEILA).await.iter().all(|p| p.1.is_none()), "nothing was written");
    // أمين has two guardians: ending one needs no confirmation.
    let one = end(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, today, "انتهت الوصاية", false, today).await.unwrap();
    assert!(!one.left_without_guardian);
    // Confirmed, the link ends; the child appears under `no_guardian`.
    let done = end(&db, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, today, "انتهت الوصاية", true, today).await.unwrap();
    assert!(done.left_without_guardian);
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let page = db::search::students(
        &request.tx,
        &db::search::StudentSearch {
            q: "",
            statuses: &[],
            attention: Some(db::search::Attention::NoGuardian),
            cursor: None,
            limit: 50,
            today,
            scope: db::search::Scope::School,
            through_guardians: true,
        },
    )
    .await
    .unwrap();
    assert!(page.items.iter().any(|h| h.student_id == sids::STUDENT_LEILA), "the child is listed under no_guardian");
    // An ended link cannot be ended or changed again.
    let again = end(&db, sids::STUDENT_LEILA, sids::GUARDIAN_FATIMA, plus(today, 1), "مرة ثانية", true, today).await;
    assert!(matches!(again, Err(LinkOpError::NotOpen)), "{again:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ending_from_a_future_date_cancels_a_scheduled_change_and_closes_the_link_on_the_date() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let d = plus(today, 30);
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, d, "جدولة", payer(false), today).await.unwrap();
    end(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, plus(today, 10), "انتهاء مجدول", false, today).await.unwrap();
    let rows = periods(&db, sids::GUARDIAN_KARIM, sids::STUDENT_AMINE).await;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].1, Some(plus(today, 10)), "the period in force ends on the date");
    assert_eq!((rows[1].0, rows[1].1), (d, Some(d)), "the pending period is cancelled as an empty one");
    // Current until the day before, gone from the date (the half-open boundary).
    assert!(order_on(&db, sids::STUDENT_AMINE, plus(today, 9)).await.iter().any(|(g, _)| *g == sids::GUARDIAN_KARIM));
    assert!(!order_on(&db, sids::STUDENT_AMINE, plus(today, 10)).await.iter().any(|(g, _)| *g == sids::GUARDIAN_KARIM));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_change_end_and_reorder_writes_its_event_with_actor_time_and_reason() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    change(&db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, plus(today, 20), "سبب التعديل", payer(false), today).await.unwrap();
    end(&db, sids::STUDENT_AMINE, sids::GUARDIAN_FATIMA, plus(today, 40), "سبب الإنهاء", false, today).await.unwrap();
    reorder(&db, sids::STUDENT_NOUR_DIN_1, &[], today).await.expect_err("an unknown student's guardians do not match");
    reorder(&db, sids::STUDENT_AMINE, &[sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA], today).await.unwrap();

    for (action, reason) in [
        (actions::GUARDIAN_LINK_CHANGED, Some("سبب التعديل")),
        (actions::GUARDIAN_LINK_ENDED, Some("سبب الإنهاء")),
        (actions::GUARDIAN_LINK_REORDERED, Some("reorder")),
    ] {
        let rows = db
            .owner
            .query(
                "SELECT actor_membership_id, occurred_at IS NOT NULL, reason, changes::text FROM audit_events WHERE action = $1 AND school_id = $2",
                &[&action, &ids::SIDR],
            )
            .await
            .unwrap();
        assert!(!rows.is_empty(), "{action} was written");
        for r in &rows {
            assert_eq!(r.get::<_, Option<Uuid>>(0), Some(DIRECTOR), "{action}: the actor");
            assert!(r.get::<_, bool>(1));
            assert_eq!(r.get::<_, Option<String>>(2).as_deref(), reason, "{action}: the reason");
        }
    }
    // The change event names what changed, old and new.
    let changes: String = db
        .owner
        .query_one("SELECT changes::text FROM audit_events WHERE action = $1 ORDER BY occurred_at LIMIT 1", &[&actions::GUARDIAN_LINK_CHANGED])
        .await
        .unwrap()
        .get(0);
    assert!(changes.contains("is_payer") && changes.contains("effective_on"), "{changes}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reorder_remains_in_effect_after_a_scheduled_permission_change() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let future = plus(today, 30);
    change(
        &db, sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, future,
        "تعديل الإشعارات", LinkEdit { receives_attendance: Some(true), ..LinkEdit::default() }, today,
    ).await.unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let original = db::links::current_links(&request.tx, sids::STUDENT_AMINE, today).await.unwrap();
    let expected: Vec<_> = original.iter().map(|link| link.id).collect();
    db::links::reorder_guarded(
        &request.tx, &request.actor, request.request_id, sids::STUDENT_AMINE,
        &[sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA], Some(&expected),
        "تصحيح ترتيب الاتصال", today, &mut new_id,
    ).await.unwrap();
    request.commit().await.unwrap();
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let stale = db::links::reorder_guarded(
        &request.tx, &request.actor, request.request_id, sids::STUDENT_AMINE,
        &[sids::GUARDIAN_FATIMA, sids::GUARDIAN_KARIM], Some(&expected),
        "ترتيب قديم", today, &mut new_id,
    ).await;
    assert!(matches!(stale, Err(LinkOpError::OrderMismatch)));
    drop(request);
    let audit: i64 = db.owner.query_one(
        "SELECT count(*) FROM audit_events WHERE action = $1 AND reason = $2",
        &[&actions::GUARDIAN_LINK_REORDERED, &"تصحيح ترتيب الاتصال"],
    ).await.unwrap().get(0);
    assert!(audit >= 2, "each moved link has the staff reason");
    assert_eq!(
        order_on(&db, sids::STUDENT_AMINE, future).await,
        [(sids::GUARDIAN_KARIM, 1), (sids::GUARDIAN_FATIMA, 2)]
    );
}

// ---------------------------------------------------------------------------------------------
// The only payer (FR-028) and the merge of a duplicate (FR-026)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_only_payer_leaves_only_with_a_new_payer_or_an_explicit_nobody() {
    use db::links::PayerChoice;
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let (amine, karim, fatima) = (sids::STUDENT_AMINE, sids::GUARDIAN_KARIM, sids::GUARDIAN_FATIMA);
    let before = (periods(&db, karim, amine).await, periods(&db, fatima, amine).await);
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let ending = |payer| EndLink { student_id: amine, guardian_id: karim, ends_on: today, reason: "انتقل", leave_without_guardian: false, payer, today };
    let change = |payer| ChangeLink { student_id: amine, guardian_id: karim, effective_on: today, reason: "لم يعد يدفع", edit: self::payer(false), payer, today };
    let mut next = new_id;
    // Not said: refused, for an end and for a change.
    let asked = db::links::end_at(&request.tx, &request.actor, request.request_id, &ending(PayerChoice::Ask), &mut next).await;
    assert!(matches!(asked, Err(LinkOpError::NoPayerLeft)), "{asked:?}");
    let asked = db::links::change_from(&request.tx, &request.actor, request.request_id, &change(PayerChoice::Ask), &mut next).await;
    assert!(matches!(asked, Err(LinkOpError::NoPayerLeft)), "{asked:?}");
    drop(request);
    assert_eq!((periods(&db, karim, amine).await, periods(&db, fatima, amine).await), before, "nothing was written");
    // Someone who is not linked to the pupil cannot be chosen.
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let stranger = db::links::end_at(&request.tx, &request.actor, request.request_id, &ending(PayerChoice::Guardian(sids::GUARDIAN_AMINA)), &mut next).await;
    assert!(matches!(stranger, Err(LinkOpError::PayerInvalid)), "{stranger:?}");
    drop(request);
    // The mother: she pays and sees charges from the same day, and keeps what she had.
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::links::end_at(&request.tx, &request.actor, request.request_id, &ending(PayerChoice::Guardian(fatima)), &mut next).await.unwrap();
    let row = request.tx.query_one("SELECT is_payer, can_see_charges, starts_on, ended_reason FROM guardian_links WHERE guardian_id = $1 AND student_id = $2 AND ends_on IS NULL", &[&fatima, &amine]).await.unwrap();
    assert_eq!((row.get::<_, bool>(0), row.get::<_, bool>(1), row.get::<_, NaiveDate>(2)), (true, true, today));
    drop(request);
    // Or nobody, on purpose.
    let request = db.act_as(&mut conn, DIRECTOR).await;
    db::links::end_at(&request.tx, &request.actor, request.request_id, &ending(PayerChoice::Nobody), &mut next).await.unwrap();
    let payers: i64 = request.tx.query_one("SELECT count(*) FROM guardian_links WHERE student_id = $1 AND is_payer AND ends_on IS NULL", &[&amine]).await.unwrap().get(0);
    assert_eq!(payers, 0);
}

/// A second record of a person, linked to `students` like a second enrolment form would: payer.
async fn duplicate_of(db: &TestDb, name: &str, students: &[Uuid], today: NaiveDate) -> (Uuid, Uuid) {
    let (person, guardian) = (new_id(), new_id());
    db::persons::insert_person(&db.owner, ids::SIDR, &db::persons::NewPerson { id: person, name_ar: Some(name), name_latin: None, email: None }).await.unwrap();
    db.owner.execute("INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)", &[&guardian, &ids::SIDR, &person, &DIRECTOR]).await.unwrap();
    for student in students {
        db.owner
            .execute(
                "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, can_see_charges, is_payer, starts_on, reason, \
                                             verified_at, verified_by, verification_document, created_by) \
                 VALUES (app.uuid_v7(), $1, $2, $3, 'mother', 3, true, true, $4, 'enrolment', now(), $5, 'id_card', $5)",
                &[&ids::SIDR, &guardian, student, &minus(today, 30), &DIRECTOR],
            )
            .await
            .unwrap();
    }
    (person, guardian)
}

async fn merge(db: &TestDb, duplicate: Uuid, keep: Uuid, unite: Option<bool>, verified: bool, today: NaiveDate) -> Result<usize, db::links::MergeError> {
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let verification = verified.then_some(db::guardians::DeskVerification { document: VerificationDocument::IdCard });
    let merge = db::links::Merge { duplicate_id: duplicate, keep_id: keep, reason: "سُجّلت مرتين", unite_flags: unite, verification, today };
    let done = db::links::merge(&request, &merge).await;
    if done.is_ok() {
        request.commit().await.unwrap();
    }
    done
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_merge_ends_and_starts_links_and_rewrites_nothing() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let fatima = sids::GUARDIAN_FATIMA;
    // The copy is linked to سلمى, whom فاطمة does not have, and to أمين, whom both have.
    let (_, copy) = duplicate_of(&db, "فاطمة بن علي", &[sids::STUDENT_SALMA, sids::STUDENT_AMINE], today).await;
    let charge = access_tests::tuition::insert_charge(&db.owner, ids::SIDR, sids::STUDENT_SALMA, copy, 1_200_000, today, DIRECTOR).await;
    let totals = || async { db.owner.query("SELECT payer_guardian_id, sum(amount)::bigint FROM charges GROUP BY 1 ORDER BY 1", &[]).await.unwrap().iter().map(|r| (r.get(0), r.get(1))).collect::<Vec<(Uuid, i64)>>() };
    let totals_before = totals().await;
    let rows_before: i64 = db.owner.query_one("SELECT count(*) FROM guardian_links", &[]).await.unwrap().get(0);
    let fatima_before = periods(&db, fatima, sids::STUDENT_AMINE).await;

    // أمين's flags differ (the copy pays): that must be said first, and nothing is written before.
    let asked = merge(&db, copy, fatima, None, false, today).await;
    assert!(matches!(asked, Err(db::links::MergeError::FlagsDiffer)), "{asked:?}");
    assert_eq!(merge(&db, copy, fatima, Some(false), false, today).await.unwrap(), 1, "one link moves, the shared one only ends");

    // سلمى: the copy's period is closed as it was, and an equal, unverified one starts today.
    let old = periods(&db, copy, sids::STUDENT_SALMA).await;
    assert_eq!((old.len(), old[0].0, old[0].1, old[0].2, old[0].7), (1, minus(today, 30), Some(today), true, true));
    assert_eq!(old[0].6.as_deref(), Some("سُجّلت مرتين"));
    let new = periods(&db, fatima, sids::STUDENT_SALMA).await;
    assert_eq!((new.len(), new[0].0, new[0].1, new[0].2, new[0].4, new[0].7), (1, today, None, true, 3, false), "the stamp is not copied");
    // أمين: only the copy's link ended; فاطمة's own periods are untouched.
    assert_eq!(periods(&db, copy, sids::STUDENT_AMINE).await[0].1, Some(today));
    assert_eq!(periods(&db, fatima, sids::STUDENT_AMINE).await, fatima_before);
    // Nothing deleted, no charge moved, the same totals.
    let rows_after: i64 = db.owner.query_one("SELECT count(*) FROM guardian_links", &[]).await.unwrap().get(0);
    assert_eq!(rows_after, rows_before + 1);
    assert_eq!(totals().await, totals_before);
    let payer: Uuid = db.owner.query_one("SELECT payer_guardian_id FROM charges WHERE id = $1", &[&charge]).await.unwrap().get(0);
    assert_eq!(payer, copy);
    // Marked, audited, and no longer offered anywhere.
    let event = db.owner.query_one("SELECT reason, actor_membership_id FROM audit_events WHERE action = 'guardian.merged' AND entity_id = $1", &[&copy]).await.unwrap();
    assert_eq!((event.get::<_, Option<String>>(0).as_deref(), event.get::<_, Option<Uuid>>(1)), (Some("سُجّلت مرتين"), Some(DIRECTOR)));
    let mut conn = db.app().await;
    let request = db.act_as(&mut conn, DIRECTOR).await;
    let offered = db::guardians::candidates(&request.tx, "فاطمة بن علي", today, 10).await.unwrap();
    assert!(offered.iter().any(|c| c.guardian_id == Some(fatima) && c.children_names.len() == 3) && offered.iter().all(|c| c.guardian_id != Some(copy)), "{offered:?}");
    let listed = db::search::guardians(&request.tx, &db::search::GuardianSearch { q: "فاطمة", cursor: None, limit: 50, today }).await.unwrap();
    assert!(listed.items.iter().all(|g| g.guardian_id != copy));
    let add = db::links::AddLink {
        student_id: sids::STUDENT_LEILA,
        source: db::guardians::GuardianSource::Existing { guardian_id: copy },
        link: db::guardians::LinkSettings { relationship: Relationship::Mother, priority: None, receives_attendance: true, can_see_charges: false, is_payer: false },
        starts_on: None,
        verification: None,
        today,
    };
    let refused = db::links::add(&request.tx, &request.actor, request.request_id, &add, &Default::default(), &mut { new_id }).await;
    assert!(matches!(refused, Err(db::links::AddError::NoSuchGuardian)), "{refused:?}");
    drop(request);
    // Once is enough, and a merged record keeps nothing for others.
    assert!(matches!(merge(&db, copy, fatima, None, false, today).await, Err(db::links::MergeError::AlreadyMerged)));
    assert!(matches!(merge(&db, sids::GUARDIAN_KARIM, copy, None, false, today).await, Err(db::links::MergeError::KeepInvalid)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_merge_unites_flags_on_request_keeps_scheduled_changes_and_revokes_the_pending_invitation() {
    let Some(db) = TestDb::start().await else { return };
    let today = db_today(&db.owner).await;
    let fatima = sids::GUARDIAN_FATIMA;
    let (person, copy) = duplicate_of(&db, "فاطمة بن علي", &[sids::STUDENT_SALMA, sids::STUDENT_AMINE], today).await;
    // The copy's link to سلمى is planned to change in ten days.
    change(&db, sids::STUDENT_SALMA, copy, plus(today, 10), "حضور فقط", LinkEdit { receives_attendance: Some(false), ..LinkEdit::default() }, today).await.unwrap();
    // A pending invitation of the copy.
    let (membership, invitation) = (new_id(), new_id());
    db.owner.execute("INSERT INTO memberships (id, school_id, person_id, role, status, starts_on, created_by) VALUES ($1, $2, $3, 'guardian', 'invited', $4, $5)", &[&membership, &ids::SIDR, &person, &today, &DIRECTOR]).await.unwrap();
    db.owner
        .execute(
            "INSERT INTO invitations (id, school_id, membership_id, email, token_hash, status, expires_at, created_by) \
             VALUES ($1, $2, $3, 'copy@example.test', $4, 'pending', now() + interval '7 days', $5)",
            &[&invitation, &ids::SIDR, &membership, &vec![7u8; 32], &DIRECTOR],
        )
        .await
        .unwrap();

    merge(&db, copy, fatima, Some(true), true, today).await.unwrap();
    let amine = periods(&db, fatima, sids::STUDENT_AMINE).await;
    let last = amine.last().unwrap();
    assert_eq!((last.0, last.1, last.2), (today, None, true), "she pays for أمين from today, in a new period");
    let salma = periods(&db, fatima, sids::STUDENT_SALMA).await;
    assert_eq!(salma.iter().map(|p| (p.0, p.1, p.3, p.7)).collect::<Vec<_>>(), [(today, Some(plus(today, 10)), true, true), (plus(today, 10), None, false, true)]);
    let copy_left: i64 = db.owner.query_one("SELECT count(*) FROM guardian_links WHERE guardian_id = $1 AND (ends_on IS NULL OR ends_on > greatest(starts_on, $2))", &[&copy, &today]).await.unwrap().get(0);
    assert_eq!(copy_left, 0);
    let states: (String, String) = {
        let r = db.owner.query_one("SELECT i.status::text, m.status::text FROM invitations i JOIN memberships m ON m.id = i.membership_id WHERE i.id = $1", &[&invitation]).await.unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(states, ("revoked".to_string(), "ended".to_string()));
}
