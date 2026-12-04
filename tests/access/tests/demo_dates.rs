//! A school that looks real on any date (feature 010 T042; FR-011, quickstart V11; research R3).
//!
//! A copy is made around the visitor's day: its dates move by whole weeks, so the template's anchor
//! week (a Sunday to Thursday teaching week, then the Friday and Saturday weekend, with the Arabic
//! programme teaching on Saturday, 013 FR-009) lands on the week of
//! the visit. Copies made on a Sunday, a Thursday, a Friday, a day in August and a day two years ahead
//! each have:
//!
//! - the visit's week as a teaching week of a term, inside an academic year whose label is recomputed;
//! - sessions on the teaching days of that week, the same days as the template's anchor week, and none
//!   on a Friday, in any week;
//! - the anchor week's alignment: the shifted anchor is the first day (a Sunday) of the visit's week, so
//!   a Friday or Saturday visit gets the week just ended and the homes show the next teaching day.

use access_tests::TestDb;
use access_tests::demo::{ANCHOR, TEMPLATE, new_copy, visit};
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use tokio_postgres::GenericClient;
use uuid::Uuid;

async fn ready() -> Option<TestDb> {
    let mut db = TestDb::start_demo().await?;
    db.write_template().await;
    Some(db)
}

/// The Sunday that starts the week of `day` (the school's week runs Sunday to Saturday).
fn week_start(day: NaiveDate) -> NaiveDate {
    day - Duration::days(i64::from(day.weekday().num_days_from_sunday()))
}

/// The days of the week of `from` that hold at least one session, as offsets from `from`.
async fn teaching_offsets(client: &impl GenericClient, school: Uuid, from: NaiveDate) -> Vec<i32> {
    client
        .query(
            "SELECT DISTINCT (session_date - $2::date) FROM sessions WHERE school_id = $1 AND session_date >= $2 AND session_date < $2 + 7 ORDER BY 1",
            &[&school, &from],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_copy_made_on_any_day_has_a_current_teaching_week_with_sessions() {
    let Some(db) = ready().await else { return };
    let date = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let days = [
        ("a Sunday", date(2027, 3, 7)),
        ("a Thursday", date(2027, 3, 11)),
        ("a Friday", date(2027, 3, 12)),
        ("a Saturday", date(2027, 3, 13)),
        ("a day in August", date(2027, 8, 18)),
        ("two years ahead", date(2028, 12, 5)),
        ("the anchor week itself", ANCHOR + Duration::days(2)),
    ];
    assert_eq!(ANCHOR.weekday(), Weekday::Sun, "the anchor week starts on a Sunday");
    let template_days = teaching_offsets(&db.owner, TEMPLATE, ANCHOR).await;
    assert_eq!(template_days, vec![0, 1, 2, 3, 4, 6], "the template teaches Sunday to Thursday, and the Arabic programme on Saturday (013 FR-009)");

    for (n, (what, today)) in days.into_iter().enumerate() {
        let copy = new_copy(&db.owner, &visit(100 + n as u32), today).await;
        let start = week_start(today);

        // The anchor week's alignment is kept: the shifted anchor is the first day of the visit's week.
        let shift: i32 = db.owner.query_one("SELECT week_shift FROM demo_copies WHERE school_id = $1", &[&copy]).await.unwrap().get(0);
        assert_eq!(ANCHOR + Duration::weeks(i64::from(shift)), start, "{what}: the week of {today}");
        assert_eq!(start.weekday(), Weekday::Sun, "{what}");

        // A term contains the whole teaching week, inside an academic year that contains it too.
        let term: i64 = db
            .owner
            .query_one("SELECT count(*) FROM terms WHERE school_id = $1 AND starts_on <= $2 AND ends_on > $2 + 4", &[&copy, &start])
            .await
            .unwrap()
            .get(0);
        assert_eq!(term, 1, "{what}: exactly one term contains the week of {start}");
        let year = db
            .owner
            .query_one("SELECT label, starts_on, ends_on FROM academic_years WHERE school_id = $1 AND starts_on <= $2 AND ends_on > $2 + 4", &[&copy, &start])
            .await
            .unwrap();
        // The label is recomputed from the moved dates: "2028/2029", not the template's "2026/2027".
        let (label, from, to): (String, NaiveDate, NaiveDate) = (year.get(0), year.get(1), year.get(2));
        assert_eq!(label, format!("{}/{}", from.year(), to.year()), "{what}: the academic year's label follows its dates");
        assert!(to.year() == from.year() + 1, "{what}: a school year spans two calendar years: {from} to {to}");

        // Sessions on the same teaching days as the template's anchor week, and none on the Friday rest day.
        assert_eq!(teaching_offsets(&db.owner, copy, start).await, template_days, "{what}: the sessions of the week of {start}");
        let weekend: i64 = db
            .owner
            .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND extract(dow FROM session_date) = 5", &[&copy])
            .await
            .unwrap()
            .get(0);
        assert_eq!(weekend, 0, "{what}: no session on a Friday");
        // The copy has as many sessions as the template: the dates moved, nothing was dropped.
        let total = |school: Uuid| {
            let c = &db.owner;
            async move { c.query_one("SELECT count(*) FROM sessions WHERE school_id = $1", &[&school]).await.unwrap().get::<_, i64>(0) }
        };
        assert_eq!(total(copy).await, total(TEMPLATE).await, "{what}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_next_teaching_day_after_a_weekend_visit_is_a_teaching_day_of_the_copy() {
    let Some(db) = ready().await else { return };
    // Friday and Saturday map to the week just ended: the copy's first teaching day after the visit
    // (the next Sunday) has sessions too, because the term runs on past the week.
    for (n, today) in [NaiveDate::from_ymd_opt(2027, 3, 12).unwrap(), NaiveDate::from_ymd_opt(2027, 3, 13).unwrap()].into_iter().enumerate() {
        let copy = new_copy(&db.owner, &visit(200 + n as u32), today).await;
        let next_sunday = week_start(today) + Duration::days(7);
        let sessions: i64 = db
            .owner
            .query_one("SELECT count(*) FROM sessions WHERE school_id = $1 AND session_date = $2", &[&copy, &next_sunday])
            .await
            .unwrap()
            .get(0);
        assert!(sessions > 0, "the next teaching day, {next_sunday}, has sessions");
    }
}
