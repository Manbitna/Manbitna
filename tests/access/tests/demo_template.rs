//! The template covers every shipped feature (feature 010 T043; FR-014, quickstart V15; research R7).
//!
//! After `seed demo-template`, every table that holds a school's data has at least one row of the
//! template school, except a short, commented allow-list. The tables come from the catalog (every
//! table of `public` with a `school_id`), and from the access suite's own lists, so a later feature
//! that adds a table without demo data fails here until its module under `tools/seed/src/demo/` writes
//! some. The template must also hold the content counts of data-model.md "Template content".

use std::collections::BTreeSet;

use access_tests::demo::TEMPLATE;
use access_tests::{DEMO_GLOBAL_TABLES, DEMO_TENANT_TABLES, TENANT_TABLES, TIMETABLE_TABLES, TestDb};
use tokio_postgres::GenericClient;
use uuid::Uuid;

/// Tables with a `school_id` that the template legitimately leaves empty. Keep this short: a feature
/// that ships school data adds its demo data instead of adding itself here (AGENTS.md).
const ALLOWED_EMPTY: [(&str, &str); 9] = [
    ("family_change_dismissals", "066: what a guardian closed with «فهمت», written by a visitor in a copy"),
    // A copy is never imported into, and the template is not a school anyone works in: a batch is
    // what a visitor starts in a copy (the sample rosters only, FR-013).
    ("import_batches", "the work of a visitor in a copy, never part of the template"),
    ("import_rows", "the rows of an import batch"),
    // Operators open a support window on a real school; a demo school has none to ask for.
    ("support_grants", "a platform operator's access to a real school"),
    ("operator_entry_tickets", "a 60 second ticket into a real school"),
    ("operator_access_notices", "waiting to be sent, about an access to a real school"),
    // 065: single-use connect handoff tokens into a real school; demo builds exclude /connect.
    ("connect_handoffs", "a 60 second ticket into a real school"),
    // The mailbox fills when a copy invites someone (FR-012); the template sends nothing.
    ("demo_mailbox", "filled by what a copy would send"),
    // Platform daily push rollup populated by the daily cron job.
    ("push_daily_stats", "platform daily push delivery rollup populated by the daily cron job"),
];

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saturday_arabic_reaches_teacher_guardian_and_office_reads() {
    use db::timetable::reads::{self, Filter, Reach};
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let today: chrono::NaiveDate = db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let visit = access_tests::demo::visit(913);
    let school = access_tests::demo::new_copy_at(&db.owner, &visit, today, "infinity").await;
    let mut app = db.app().await;
    for (i, persona) in ["teacher", "guardian", "director"].into_iter().enumerate() {
        let hash = vec![i as u8 + 90; 32];
        let (status, membership) = access_tests::demo::enter(&db.owner, &visit, persona, &hash).await;
        assert_eq!(status, "ok");
        let req = db::context::begin_request(&mut app, &hash, membership.unwrap(), access_tests::new_id()).await.unwrap().unwrap();
        assert_eq!(req.actor.school_id, school);
        let start = domain::calendar::week_start(&req.actor.school.weekend_days);
        let (from, to) = app::schedule::week_window(None, today, start);
        let views = match persona {
            "teacher" => reads::teacher_sessions(&req.tx, req.actor.person_id, from, to).await.unwrap(),
            "guardian" => {
                let children = db::relationships::guardian_children(&req.tx, req.actor.person_id, today).await.unwrap();
                let mut views = Vec::new();
                for child in children {
                    let week = reads::family_week(&req.tx, req.actor.person_id, Reach::Guardian, child.student_id, today, from, to).await.unwrap().unwrap();
                    views.extend(week.sessions);
                }
                views
            }
            _ => reads::office_sessions(&req.tx, from, to, &Filter::default()).await.unwrap(),
        };
        use chrono::Datelike;
        assert!(views.iter().any(|v| v.date.weekday().number_from_monday() == 6 && v.group_label == "العربية للمبتدئين"), "{persona}: Saturday Arabic is visible");
    }
}

/// 044 FR-022: Spotlight has something to tell apart, and a register still to take.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_has_two_pupils_with_one_first_name() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let shared: i64 = db
        .owner
        .query_one(
            "SELECT count(*) FROM (SELECT split_part(p.name_ar, ' ', 1) FROM students s \
               JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = $1 AND s.status = 'enrolled' GROUP BY 1 HAVING count(*) > 1) names",
            &[&TEMPLATE],
        )
        .await
        .unwrap()
        .get(0);
    assert!(shared > 0, "two pupils share a first name");
}

/// 044 T025, FR-022: the stage 2 scenarios have their data. A pupil with two lessons on one day, one
/// register submitted and one not (a dated absence); a pupil with two payers (an amount asks which); two
/// groups of one year (a notice to the year offers each and both).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_has_dated_lessons_two_payers_and_a_year_of_two_groups() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let count = |sql: &'static str| {
        let owner = &db.owner;
        async move { owner.query_one(sql, &[&TEMPLATE]).await.unwrap().get::<_, i64>(0) }
    };
    let dated = count(
        "SELECT count(*) FROM group_enrolments e1 \
           JOIN group_enrolments e2 ON e2.school_id = e1.school_id AND e2.student_id = e1.student_id AND e2.group_id <> e1.group_id \
           JOIN sessions s1 ON s1.school_id = e1.school_id AND s1.group_id = e1.group_id \
           JOIN sessions s2 ON s2.school_id = e2.school_id AND s2.group_id = e2.group_id AND s2.session_date = s1.session_date \
           JOIN registers r1 ON r1.school_id = s1.school_id AND r1.session_id = s1.id AND r1.status = 'submitted' \
          WHERE e1.school_id = $1 AND s1.status <> 'cancelled' AND s2.status <> 'cancelled' \
            AND NOT EXISTS (SELECT FROM registers r2 WHERE r2.school_id = s2.school_id AND r2.session_id = s2.id AND r2.status = 'submitted')",
    )
    .await;
    assert!(dated > 0, "a pupil has a submitted and an open register on one day");
    let payers = count(
        "SELECT count(*) FROM (SELECT student_id FROM guardian_links WHERE school_id = $1 AND is_payer AND ends_on IS NULL \
          GROUP BY student_id HAVING count(*) > 1) two",
    )
    .await;
    assert!(payers > 0, "a pupil has two payers");
    let year = count(
        "SELECT count(*) FROM (SELECT split_part(label, ' ', 1) FROM groups WHERE school_id = $1 AND archived_at IS NULL \
          GROUP BY 1 HAVING count(*) > 1) years",
    )
    .await;
    assert!(year > 0, "two groups share their year");
}

async fn tables_with_school(client: &impl GenericClient) -> BTreeSet<String> {
    client
        .query(
            "SELECT c.relname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
               JOIN pg_attribute a ON a.attrelid = c.oid AND a.attname = 'school_id' AND NOT a.attisdropped \
              WHERE n.nspname = 'public' AND c.relkind = 'r'",
            &[],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| r.get(0))
        .collect()
}

async fn count(client: &impl GenericClient, table: &str, school: Uuid) -> i64 {
    let key = if table == "schools" { "id" } else { "school_id" };
    client.query_one(&format!("SELECT count(*) FROM public.{table} WHERE {key} = $1"), &[&school]).await.unwrap().get(0)
}

/// The tables of `tables` with no template row that the allow-list does not excuse.
async fn uncovered(client: &impl GenericClient, tables: &BTreeSet<String>) -> Vec<String> {
    let allowed: BTreeSet<&str> = ALLOWED_EMPTY.iter().map(|(t, _)| *t).collect();
    let mut empty = Vec::new();
    for table in tables {
        if count(client, table, TEMPLATE).await == 0 && !allowed.contains(table.as_str()) {
            empty.push(table.clone());
        }
    }
    empty
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_tenant_table_holds_template_rows_except_the_commented_allow_list() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let pending: i64 = db
        .owner
        .query_one(
            "SELECT (SELECT count(*) FROM inbox_alert_intents WHERE school_id = $1 AND NOT complete)
           + (SELECT count(*) FROM inbox_dispatches WHERE school_id = $1 AND state IN ('pending', 'leased'))
           + (SELECT count(*) FROM demo_mailbox WHERE school_id = $1)",
            &[&TEMPLATE],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(pending, 0, "seeded inbox notices must never enqueue alerts");

    // The tables to check: the catalog's, so a table nobody listed is checked too...
    let mut tables = tables_with_school(&db.owner).await;
    tables.insert("schools".to_string());
    // ...and the access suite's lists must be inside it, so the two cannot drift apart.
    for (table, _) in TENANT_TABLES.iter().chain(TIMETABLE_TABLES.iter()).chain(DEMO_TENANT_TABLES.iter()) {
        assert!(tables.contains(*table), "`{table}` is listed by the access suite but has no school_id in the catalog");
    }
    // The demo's platform tables are not the school's data: none of them is the template's.
    for table in DEMO_GLOBAL_TABLES {
        tables.remove(table);
    }
    // The allow-list names real tables, so it cannot silently outlive them.
    for (table, why) in ALLOWED_EMPTY {
        assert!(tables.contains(table), "the allow-list names `{table}` ({why}), which is not a tenant table");
    }

    let empty = uncovered(&db.owner, &tables).await;
    assert!(empty.is_empty(), "the demo template has no rows in {empty:?}: a feature that adds school data adds its demo data in `tools/seed/src/demo/` in the same change (AGENTS.md)");
    // The allow-list is short on purpose.
    assert!(ALLOWED_EMPTY.len() <= 9, "the allow-list is for exceptions, not for features without demo data");
    // And an allowed table that does hold rows is a stale exception.
    for (table, why) in ALLOWED_EMPTY {
        if table != "demo_mailbox" {
            let n = count(&db.owner, table, TEMPLATE).await;
            assert_eq!(n, 0, "`{table}` ({why}) now holds template rows: take it off the allow-list");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_later_features_table_without_demo_data_is_caught() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    // What a later feature's migration does: a tenant table the template does not fill.
    db.owner.batch_execute("CREATE TABLE zz_later_feature (school_id uuid NOT NULL REFERENCES schools (id), note text)").await.unwrap();
    let mut tables = tables_with_school(&db.owner).await;
    for table in DEMO_GLOBAL_TABLES {
        tables.remove(table);
    }
    assert_eq!(uncovered(&db.owner, &tables).await, vec!["zz_later_feature".to_string()]);
    // Its demo data is what makes the check pass again.
    db.owner.batch_execute(&format!("INSERT INTO zz_later_feature (school_id, note) VALUES ('{TEMPLATE}', 'demo')")).await.unwrap();
    assert!(uncovered(&db.owner, &tables).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_holds_the_content_of_the_data_model() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let n = |table: &'static str, filter: &'static str| {
        let c = &db.owner;
        async move { c.query_one(&format!("SELECT count(*) FROM public.{table} WHERE school_id = $1 {filter}"), &[&TEMPLATE]).await.unwrap().get::<_, i64>(0) }
    };
    // data-model.md "Template content".
    assert_eq!(n("terms", "").await, 6, "three terms this year and three the year before");
    assert_eq!(n("programmes", "").await, 3, "full-time, Arabic and Qur'an");
    assert_eq!(n("rooms", "").await, 6, "six rooms");
    assert_eq!(n("staff", " AND (ends_on IS NULL OR ends_on > '2026-09-01')").await, 13, "thirteen staff");
    assert_eq!(n("staff", "").await, 15, "and others for the staff views (046 FR-031)");
    assert_eq!(n("groups", " AND archived_at IS NULL").await, 8, "eight groups");
    assert_eq!(n("groups", " AND archived_at IS NOT NULL").await, 1, "and one archived (046 archived view)");
    assert_eq!(n("demo_personas", "").await, 7, "seven personas");
    // 020: three pupils with accounts, two checked in, and a guardian who is told.
    assert_eq!(n("memberships", " AND role = 'student' AND account_id IS NOT NULL").await, 4, "the persona, two classmates and the adult learner");
    assert_eq!(n("attendance_marks", " AND source = 'check_in_card'").await, 2);
    assert_eq!(n("check_in_attempts", "").await, 3);
    assert!(
        n("guardian_links", " AND receives_attendance AND student_id IN (SELECT student_id FROM check_in_attempts WHERE outcome = 'accepted')").await > 0,
        "a flagged guardian of a pupil who checked in"
    );
    let students = n("students", "").await;
    assert!((90..=110).contains(&students), "about 100 students, found {students}");
    // About 60 families: their guardians are at least as many (a family has one or two).
    let guardians = n("guardians", "").await;
    assert!(guardians >= 60, "about 60 families, found {guardians} guardians");
    assert!(n("students", "AND status::text = 'withdrawn'").await >= 1, "a withdrawn student");
    assert!(n("students", "AND status::text = 'applicant'").await >= 3, "three applicants");
    assert!(n("students", "AND adult_learner").await >= 1, "an adult learner");
    assert!(n("timetables", "AND status::text = 'published'").await >= 1, "a published timetable");
    assert!(n("sessions", "").await > 0, "the term's sessions are materialised");
    assert!(n("contact_numbers", "AND verified_at IS NULL").await >= 1, "unverified numbers");
    // 060 FR-026: printable layout-1 sheet plus a past submitted register read from a photo.
    assert!(n("paper_sheets", "AND layout = 1").await >= 2, "two layout-1 paper sheets");
    assert!(n("registers", "AND status = 'submitted' AND sheet_id IS NOT NULL AND from_photo").await >= 1, "one photo-read submitted register");
    assert!(n("paper_sheet_events", "AND kind = 'entered' AND from_photo").await >= 1, "one photo-entered sheet event");
    // A copy shifts times with the dates: an event left at the build's clock lands ahead of the visitor's
    // own, and «printed» then undoes what they receive.
    assert_eq!(n("paper_sheet_events", "AND at >= date '2026-11-29' + 7").await, 0, "sheet events are dated in the anchor week");
}

/// 019 FR-017: the demo shows every timetable view with something in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_has_what_the_timetable_views_show() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let anchor = seed::demo::ANCHOR;
    let count = |sql: &'static str| {
        let c = &db.owner;
        async move { c.query_one(sql, &[&TEMPLATE, &anchor]).await.unwrap().get::<_, i64>(0) }
    };
    let shared_rooms = count(
        "SELECT count(*) FROM (SELECT s.room_id FROM timetable_slots s JOIN timetables t ON t.id = s.timetable_id AND t.status = 'published' \
          WHERE s.school_id = $1 AND $2::date IS NOT NULL GROUP BY s.room_id HAVING count(DISTINCT s.group_id) >= 2) x",
    )
    .await;
    assert!(shared_rooms >= 1, "a room used by two groups");
    let two_groups = count(
        "SELECT count(*) FROM (SELECT student_id FROM group_enrolments WHERE school_id = $1 AND starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on) \
          GROUP BY student_id HAVING count(DISTINCT group_id) >= 2) x",
    )
    .await;
    assert!(two_groups >= 1, "a student enrolled in two groups");
    assert!(count("SELECT count(*) FROM cover_assignments WHERE school_id = $1 AND $2::date IS NOT NULL").await >= 1, "a cover session");
    let children = count(
        "SELECT count(DISTINCT l.student_id) FROM demo_personas p JOIN memberships m ON m.id = p.membership_id \
           JOIN guardians g ON g.school_id = p.school_id AND g.person_id = m.person_id \
           JOIN guardian_links l ON l.school_id = p.school_id AND l.guardian_id = g.id AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
          WHERE p.school_id = $1 AND p.key = 'guardian'",
    )
    .await;
    assert!(children >= 2, "the guardian persona has two current children, found {children}");
    // The open exam-week draft differs from the timetable in force by a moved day and a changed room.
    let differences = db
        .owner
        .query_one(
            "SELECT count(*) FILTER (WHERE d.weekday <> p.weekday), count(*) FILTER (WHERE d.room_id IS DISTINCT FROM p.room_id), min(t.effective_from) \
               FROM timetables t JOIN timetable_slots d ON d.timetable_id = t.id \
               JOIN timetable_slots p ON p.timetable_id = t.based_on_id AND p.slot_key = d.slot_key \
              WHERE t.school_id = $1 AND t.kind = 'special' AND t.status = 'draft'",
            &[&TEMPLATE],
        )
        .await
        .unwrap();
    let (moved, rooms, from): (i64, i64, Option<chrono::NaiveDate>) = (differences.get(0), differences.get(1), differences.get(2));
    assert_eq!((moved, rooms), (1, 1), "one class moved to another day, one room changed");
    assert!(from.is_some_and(|f| f > anchor), "the draft starts after the visit");
}

/// The first session of every group-day of `[from, from + 7)` that has no submitted register: the registers
/// the school still owes, as `(date, group label)`. Cancelled sessions are not expected (the product's own
/// `app.expected_registers` needs a request context, so the same rule is read here as the owner).
async fn registers_owed(client: &impl GenericClient, from: chrono::NaiveDate) -> Vec<(chrono::NaiveDate, String)> {
    client
        .query(
            "WITH firsts AS ( \
                 SELECT DISTINCT ON (s.group_id, s.session_date) s.id, s.group_id, s.session_date \
                   FROM sessions s \
                  WHERE s.school_id = $1 AND s.session_date >= $2 AND s.session_date < $2 + 7 \
                    AND s.status IN ('scheduled', 'changed', 'taught') \
                  ORDER BY s.group_id, s.session_date, s.start_time, s.id) \
             SELECT f.session_date, g.label FROM firsts f JOIN groups g ON g.school_id = $1 AND g.id = f.group_id \
               LEFT JOIN registers r ON r.school_id = $1 AND r.session_id = f.id \
              WHERE r.status IS DISTINCT FROM 'submitted' ORDER BY 1, 2",
            &[&TEMPLATE, &from],
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect()
}

/// Feature 012 FR-043: the demo school fills every home block at any hour of a visit.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_template_fills_the_blocks_of_every_home() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let anchor = access_tests::demo::ANCHOR;
    let days = |n: i64| anchor + chrono::Duration::days(n);
    let one = |sql: &'static str| {
        let c = &db.owner;
        async move { c.query_one(sql, &[&TEMPLATE]).await.unwrap().get::<_, i64>(0) }
    };

    // The palette of the demo school.
    let palette: String = db.owner.query_one("SELECT palette_id FROM schools WHERE id = $1", &[&TEMPLATE]).await.unwrap().get(0);
    assert_eq!(palette, "sidr");

    // Every group-day of the anchor week has its submitted register, except the teacher persona's two groups
    // on the Wednesday of her unconfirmed absence.
    let owed = registers_owed(&db.owner, anchor).await;
    assert_eq!(owed.iter().map(|(d, _)| *d).collect::<Vec<_>>(), vec![days(3), days(3)], "only the absent teacher's two registers of Wednesday are missing: {owed:?}");
    // A realistic mix: mostly present, and each other mark appears.
    let marks = db
        .owner
        .query(
            "SELECT m.mark::text, count(*) FROM attendance_marks m JOIN registers r ON r.school_id = m.school_id AND r.id = m.register_id \
              WHERE m.school_id = $1 AND r.register_date >= $2 AND r.register_date < $2 + 7 GROUP BY 1",
            &[&TEMPLATE, &anchor],
        )
        .await
        .unwrap();
    let mark = |kind: &str| marks.iter().find(|r| r.get::<_, String>(0) == kind).map_or(0, |r| r.get::<_, i64>(1));
    let total: i64 = marks.iter().map(|r| r.get::<_, i64>(1)).sum();
    assert!(total > 300 && mark("present") * 10 >= total * 8, "mostly present: {marks:?}");
    assert!(mark("absent") > 0 && mark("late") > 0 && mark("excused") > 0, "every mark appears: {marks:?}");

    // Three registers of the week before were never sent: they are what the director's count shows.
    let owed_before = registers_owed(&db.owner, days(-7)).await;
    assert_eq!(owed_before.len(), 3, "{owed_before:?}");
    assert!(owed_before.iter().all(|(d, _)| *d < anchor && *d >= days(-7)));

    // The latest notice reaches every guardian the audience resolves, and about four in five opened it.
    let notice: uuid::Uuid = db.owner.query_one("SELECT id FROM inbox_notices WHERE school_id = $1 AND audience_kind = 'all_guardians' ORDER BY published_at DESC, id LIMIT 1", &[&TEMPLATE]).await.unwrap().get(0);
    let reach: (String, i64, i64, i64) = {
        let r = db
            .owner
            .query_one(
                "SELECT n.audience_kind, \
                        (SELECT count(*) FROM inbox_recipients WHERE school_id = $1 AND notice_id = n.id), \
                        (SELECT count(*) FROM inbox_recipients r WHERE r.school_id = $1 AND r.notice_id = n.id AND EXISTS ( \
                             SELECT FROM inbox_recipient_receipts c WHERE c.school_id = $1 AND c.recipient_id = r.id AND c.event_kind = 'opened')), \
                        (SELECT count(DISTINCT g.person_id) FROM guardian_links l JOIN guardians g ON g.school_id = $1 AND g.id = l.guardian_id \
                           JOIN students s ON s.school_id = $1 AND s.id = l.student_id AND s.status = 'enrolled' \
                          WHERE l.school_id = $1 AND l.verified_at IS NOT NULL AND l.starts_on <= $3 AND (l.ends_on IS NULL OR l.ends_on > $3)) \
                   FROM inbox_notices n WHERE n.school_id = $1 AND n.id = $2",
                &[&TEMPLATE, &notice, &anchor],
            )
            .await
            .unwrap();
        (r.get(0), r.get(1), r.get(2), r.get(3))
    };
    assert_eq!(reach.0, "all_guardians");
    assert_eq!(reach.1, reach.3, "every guardian with a verified current link to an enrolled student is a recipient");
    assert!(reach.1 >= 50, "{} recipients", reach.1);
    assert!(reach.2 * 100 >= reach.1 * 75 && reach.2 * 100 <= reach.1 * 85, "about four in five opened it: {} of {}", reach.2, reach.1);
    // Each recipient has a path the product counts as live (a verified link to an enrolled child).
    assert_eq!(one("SELECT count(*) FROM inbox_recipients r WHERE r.school_id = $1 AND NOT EXISTS (SELECT FROM inbox_recipient_paths p WHERE p.school_id = $1 AND p.recipient_id = r.id)").await, 0);

    // Two contracts end inside the director home's 120 days: a teacher's and an employee's (046 FR-031).
    let ending: Vec<chrono::NaiveDate> = db.owner.query("SELECT ends_on FROM staff WHERE school_id = $1 AND ends_on > $2 AND ends_on <= $2 + 120 ORDER BY 1", &[&TEMPLATE, &anchor]).await.unwrap().iter().map(|r| r.get(0)).collect();
    assert_eq!(ending, vec![days(60), days(91)]);

    // Every adult of the template has a form of address that agrees with the name; a child has none.
    assert_eq!(
        one("SELECT count(*) FROM persons p WHERE p.school_id = $1 AND p.form_of_address IS NULL \
                AND (EXISTS (SELECT FROM staff s WHERE s.school_id = $1 AND s.person_id = p.id) \
                     OR EXISTS (SELECT FROM guardians g WHERE g.school_id = $1 AND g.person_id = p.id) \
                     OR EXISTS (SELECT FROM students s WHERE s.school_id = $1 AND s.person_id = p.id AND s.adult_learner))")
        .await,
        0,
        "an adult without a form of address"
    );
    assert_eq!(
        one("SELECT count(*) FROM persons p JOIN students s ON s.school_id = $1 AND s.person_id = p.id \
              WHERE p.school_id = $1 AND NOT s.adult_learner AND p.form_of_address IS NOT NULL")
        .await,
        0,
        "a child keeps students.sex and has no form of address"
    );
    let director: String = db
        .owner
        .query_one(
            "SELECT p.form_of_address FROM demo_personas d JOIN memberships m ON m.school_id = d.school_id AND m.id = d.membership_id \
               JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id WHERE d.school_id = $1 AND d.key = 'director'",
            &[&TEMPLATE],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(director, "f", "the director's name is feminine");
}

/// A template rewritten over an older version is the template a first write makes: the erase's maintenance
/// window must not stay open for the rewrite, or the school's insert would skip its attendance settings and
/// mode period and a copy would expect no register at all.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rewritten_template_has_its_attendance_settings_like_a_first_write() {
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    db.owner.execute("UPDATE demo_template SET version = version - 1", &[]).await.unwrap();
    let outcome = seed::demo::demo_template(&mut db.owner, &seed::demo::Options::default()).await.unwrap();
    assert!(matches!(outcome, seed::demo::Outcome::Rewritten { .. }), "{outcome:?}");
    let settings: i64 = db.owner.query_one("SELECT count(*) FROM attendance_settings WHERE school_id = $1", &[&TEMPLATE]).await.unwrap().get(0);
    let periods: i64 = db.owner.query_one("SELECT count(*) FROM attendance_mode_periods WHERE school_id = $1", &[&TEMPLATE]).await.unwrap().get(0);
    assert_eq!((settings, periods), (1, 1));
    assert_eq!(registers_owed(&db.owner, access_tests::demo::ANCHOR).await.len(), 2);
}

/// 006 T035: a copy made today shows the finance persona families who are behind, and its three
/// billing months stay three months, each on the first.
#[tokio::test]
async fn a_copy_has_overdue_families_and_whole_billing_months() {
    use db::tuition::reads;
    let Some(mut db) = TestDb::start_demo().await else {
        return;
    };
    db.write_template().await;
    let today: chrono::NaiveDate = db.owner.query_one("SELECT current_date", &[]).await.unwrap().get(0);
    let visit = access_tests::demo::visit(914);
    let school = access_tests::demo::new_copy_at(&db.owner, &visit, today, "infinity").await;
    let months: (i64, bool) = {
        let row = db
            .owner
            .query_one(
                "SELECT count(DISTINCT period_month), bool_and(extract(day FROM period_month) = 1) FROM charges \
                  WHERE school_id = $1 AND period_month IS NOT NULL",
                &[&school],
            )
            .await
            .unwrap();
        (row.get(0), row.get(1))
    };
    assert_eq!(months, (3, true));

    let mut app = db.app().await;
    let hash = vec![96; 32];
    let (status, membership) = access_tests::demo::enter(&db.owner, &visit, "finance_officer", &hash).await;
    assert_eq!(status, "ok");
    let req = db::context::begin_request(&mut app, &hash, membership.unwrap(), access_tests::new_id()).await.unwrap().unwrap();
    let on = req.actor.school.today;
    let summary = reads::summary(&req.tx, on).await.unwrap();
    assert!(summary.overdue_payers >= 3 && summary.overdue > 0, "{summary:?}");
    let page = reads::follow_up(&req.tx, on, &reads::FollowUpFilter { status: Some("overdue".into()), ..Default::default() }).await.unwrap();
    assert!(!page.rows.is_empty() && page.overdue == summary.overdue);
}
