//! Schema constraints of the student and family tables (feature 002 T024; data-model.md).
//!
//! Run as the owner: the constraints bind every role, and row-level security is not what is under
//! test here. Each rejected statement runs in its own savepoint, so one failure does not hide the
//! next. SQLSTATEs: 23P01 exclusion, 23514 check, 23505 unique, 23503 foreign key, 22P02 bad enum.

use access_tests::family::{FamilyRows, date, period_start, seed_family};
use access_tests::{TestDb, new_id, sqlstate};
use chrono::NaiveDate;
use seed::ids;
use tokio_postgres::GenericClient;
use uuid::Uuid;

/// Runs `$call` in a savepoint named by `$sp` and asserts that it fails with SQLSTATE `$code`.
macro_rules! reject {
    ($tx:ident, $sp:ident, $code:literal, $what:literal, $call:expr) => {{
        let $sp = $tx.savepoint("sp_case").await.unwrap();
        let err = $call.await.expect_err($what);
        assert_eq!(sqlstate(&err).as_deref(), Some($code), "{}: {err}", $what);
    }};
}

/// Runs `$call` in a savepoint named by `$sp` and asserts that it succeeds (then rolls it back).
macro_rules! accept {
    ($tx:ident, $sp:ident, $what:literal, $call:expr) => {{
        let $sp = $tx.savepoint("sp_case").await.unwrap();
        $call.await.unwrap_or_else(|e| panic!("{}: {e}", $what));
    }};
}

type Res = Result<u64, tokio_postgres::Error>;

#[allow(clippy::too_many_arguments)]
async fn link(
    c: &impl GenericClient,
    f: &FamilyRows,
    guardian: Uuid,
    student: Uuid,
    relationship: &str,
    starts: NaiveDate,
    ends: Option<NaiveDate>,
    ended_reason: Option<&str>,
    reason: &str,
) -> Res {
    c.execute(
        "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, ends_on, ended_reason, reason, created_by) \
         VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, 1, $6, $7, $8, $9, $10)",
        &[&new_id(), &f.school, &guardian, &student, &relationship, &starts, &ends, &ended_reason, &reason, &f.created_by],
    )
    .await
}

async fn number(
    c: &impl GenericClient,
    f: &FamilyRows,
    person: Uuid,
    e164: &str,
    starts: NaiveDate,
    ends: Option<NaiveDate>,
    ended_reason: Option<&str>,
) -> Res {
    c.execute(
        "INSERT INTO contact_numbers (id, school_id, person_id, number_e164, starts_on, ends_on, ended_reason, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        &[&new_id(), &f.school, &person, &e164, &starts, &ends, &ended_reason, &f.created_by],
    )
    .await
}

async fn person(c: &impl GenericClient, f: &FamilyRows, name: &str) -> Uuid {
    let id = new_id();
    db::persons::insert_person(
        c,
        f.school,
        &db::persons::NewPerson { id, name_ar: Some(name), name_latin: None, email: None },
    )
    .await
    .expect("insert person");
    id
}

async fn student(c: &impl GenericClient, f: &FamilyRows, person: Uuid, school_number: &str) -> Res {
    c.execute(
        "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
         VALUES ($1, $2, $3, $4, 'female', DATE '2016-05-05', $5, $6)",
        &[&new_id(), &f.school, &person, &school_number, &period_start(), &f.created_by],
    )
    .await
}

async fn fixture() -> Option<(TestDb, FamilyRows)> {
    let db = TestDb::start().await?;
    let f = seed_family(&db.owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, "+213555112233", "1001").await;
    Some((db, f))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overlapping_link_periods_are_rejected_and_adjacent_ones_are_not() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let (g, s) = (f.guardian, f.student);
    // The seeded link is [2026-09-01, infinity). Anything that overlaps it is refused.
    reject!(tx, sp, "23P01", "an open period over the open period", link(&sp, &f, g, s, "mother", date(2026, 10, 1), None, None, "تغيير"));
    reject!(tx, sp, "23P01", "a closed period inside the open period", link(&sp, &f, g, s, "mother", date(2026, 10, 1), Some(date(2026, 11, 1)), Some("x"), "تغيير"));
    reject!(tx, sp, "23P01", "a period that starts before and runs into it", link(&sp, &f, g, s, "mother", date(2026, 1, 1), Some(date(2026, 9, 2)), Some("x"), "تغيير"));
    // Periods of another guardian, or of another student, never collide with it.
    let other_guardian = person(&tx, &f, "عمة").await;
    tx.execute(
        "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
        &[&new_id(), &f.school, &other_guardian, &f.created_by],
    )
    .await
    .unwrap();
    accept!(tx, sp, "the same guardian and another student", link(&sp, &f, g, f.other_student, "mother", date(2026, 10, 1), None, None, "تسجيل"));

    // A period that ends on D and the next one that starts on D are adjacent, not overlapping.
    let mut sp = tx.savepoint("adjacent").await.unwrap();
    sp.execute(
        "UPDATE guardian_links SET ends_on = $2, ended_reason = 'تغيير الدافع' WHERE id = $1",
        &[&f.link, &date(2027, 9, 1)],
    )
    .await
    .unwrap();
    link(&sp, &f, g, s, "mother", date(2027, 9, 1), None, None, "تغيير الدافع").await.expect("the next period starts on the day the first ends");
    // ... but one day earlier would overlap.
    let overlap = sp.savepoint("overlap").await.unwrap();
    let err = link(&overlap, &f, g, s, "mother", date(2027, 8, 31), Some(date(2027, 9, 2)), Some("x"), "تغيير").await.expect_err("one day too early");
    assert_eq!(sqlstate(&err).as_deref(), Some("23P01"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_period_may_end_on_the_day_it_began_and_never_before() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let (g, s) = (f.guardian, f.other_student);
    reject!(tx, sp, "23514", "a link that ends before it starts", link(&sp, &f, g, s, "mother", date(2026, 10, 2), Some(date(2026, 10, 1)), Some("x"), "تسجيل"));
    reject!(tx, sp, "23514", "a link that ends without a reason", link(&sp, &f, g, s, "mother", date(2026, 10, 1), Some(date(2026, 10, 2)), None, "تسجيل"));
    reject!(tx, sp, "23514", "a link that ends with a blank reason", link(&sp, &f, g, s, "mother", date(2026, 10, 1), Some(date(2026, 10, 2)), Some("  "), "تسجيل"));
    reject!(tx, sp, "23514", "a link whose own reason is shorter than 3 characters", link(&sp, &f, g, s, "mother", date(2026, 10, 1), None, None, "ab"));

    // ends_on = starts_on is an empty period: accepted, overlaps nothing, even inside an open one.
    let sp = tx.savepoint("empty").await.unwrap();
    link(&sp, &f, g, s, "mother", date(2026, 10, 1), None, None, "تسجيل").await.unwrap();
    link(&sp, &f, g, s, "father", date(2026, 10, 15), Some(date(2026, 10, 15)), Some("تصحيح في اليوم نفسه"), "تسجيل")
        .await
        .expect("an empty period inside an open one");
    // It is never current: on its own day and after, only the open period answers.
    let current: i64 = sp
        .query_one(
            "SELECT count(*) FROM guardian_links WHERE student_id = $1 AND starts_on <= $2 AND (ends_on IS NULL OR $2 < ends_on)",
            &[&s, &date(2026, 10, 15)],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(current, 1, "the empty period must never be current");
    drop(sp);

    // The same holds for a number: closed on the day it began, then replaced the same day.
    let p = f.guardian_person;
    let mut sp = tx.savepoint("numbers").await.unwrap();
    sp.execute(
        "UPDATE contact_numbers SET ends_on = $2, ended_reason = 'رقم جديد' WHERE id = $1",
        &[&f.number, &date(2026, 10, 1)],
    )
    .await
    .unwrap();
    number(&sp, &f, p, "+213555000001", date(2026, 10, 1), Some(date(2026, 10, 1)), Some("تصحيح في اليوم نفسه")).await.expect("an empty number period");
    number(&sp, &f, p, "+213555000002", date(2026, 10, 1), None, None).await.expect("the replacement the same day");
    reject!(sp, sp2, "23514", "a number that ends before it starts", number(&sp2, &f, p, "+213555000003", date(2026, 10, 2), Some(date(2026, 10, 1)), Some("x")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_current_number_per_person_and_only_e164() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let p = f.guardian_person;
    // The seeded number is open from 2026-09-01: a second current number overlaps it.
    reject!(tx, sp, "23P01", "a second open number", number(&sp, &f, p, "+213555000004", date(2026, 10, 1), None, None));
    reject!(tx, sp, "23P01", "a closed number inside the open one", number(&sp, &f, p, "+213555000004", date(2026, 10, 1), Some(date(2026, 10, 9)), Some("x")));
    reject!(tx, sp, "23514", "a number that ends without a reason", number(&sp, &f, p, "+213555000004", date(2026, 1, 1), Some(date(2026, 2, 1)), None));
    // Another person may hold the same number: a shared family phone is allowed (confirmed in the app).
    let other = f.other_student_person;
    accept!(tx, sp, "the same number on another person", number(&sp, &f, other, "+213555112233", date(2026, 10, 1), None, None));

    for bad in ["0555112233", "+0555112233", "+1234567", "+1234567890123456", "213555112233", "+21355511223x", "+213 555 112233", ""] {
        let sp = tx.savepoint("bad").await.unwrap();
        let err = number(&sp, &f, other, bad, date(2026, 10, 1), None, None).await.expect_err(bad);
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "`{bad}`: {err}");
    }
    for good in ["+12345678", "+123456789012345", "+33612345678"] {
        let sp = tx.savepoint("good").await.unwrap();
        number(&sp, &f, other, good, date(2026, 10, 1), None, None).await.unwrap_or_else(|e| panic!("`{good}`: {e}"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_self_relationship_needs_the_guardian_to_be_the_student() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;

    // The mother cannot be `self` of the student: refused when the deferred trigger runs.
    let mut tx = owner.transaction().await.unwrap();
    {
        let sp = tx.savepoint("sp_wrong").await.unwrap();
        link(&sp, &f, f.guardian, f.other_student, "self", date(2026, 10, 1), None, None, "تسجيل").await.expect("the insert itself is accepted: the check is deferred");
        let err = sp.batch_execute("SET CONSTRAINTS guardian_links_self_is_the_student IMMEDIATE").await.expect_err("self for another person");
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
    }
    // The guardian whose person is the student's person is.
    {
        let sp = tx.savepoint("sp_right").await.unwrap();
        let guardian = new_id();
        sp.execute(
            "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
            &[&guardian, &f.school, &f.other_student_person, &f.created_by],
        )
        .await
        .unwrap();
        link(&sp, &f, guardian, f.other_student, "self", date(2026, 10, 1), None, None, "تسجيل").await.unwrap();
        sp.batch_execute("SET CONSTRAINTS guardian_links_self_is_the_student IMMEDIATE").await.expect("the learner as their own guardian");
    }
    drop(tx);

    // Deferred means the transaction fails at COMMIT when nothing forced the check earlier.
    let tx = owner.transaction().await.unwrap();
    link(&tx, &f, f.guardian, f.other_student, "self", date(2026, 10, 1), None, None, "تسجيل").await.unwrap();
    let err = tx.commit().await.expect_err("commit with a wrong self link");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_verification_columns_are_set_together_or_not_at_all() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let m = f.created_by;
    for (table, id, stamp) in [
        ("guardians", f.guardian, ["identity_verified_at", "identity_verified_by", "identity_verification_document"]),
        ("contact_numbers", f.number, ["verified_at", "verified_by", "verification_document"]),
        ("guardian_links", f.link, ["verified_at", "verified_by", "verification_document"]),
    ] {
        let [at, by, doc] = stamp;
        // One column, or two, without the third: refused.
        for set in [
            format!("{at} = now()"),
            format!("{by} = $2"),
            format!("{doc} = 'id_card'"),
            format!("{at} = now(), {by} = $2"),
            format!("{at} = now(), {doc} = 'id_card'"),
            format!("{by} = $2, {doc} = 'id_card'"),
        ] {
            let sp = tx.savepoint("partial").await.unwrap();
            let sql = format!("UPDATE {table} SET {set} WHERE id = $1");
            let params: [&(dyn tokio_postgres::types::ToSql + Sync); 2] = [&id, &m];
            let n = if set.contains("$2") { 2 } else { 1 };
            let err = sp.execute(&sql, &params[..n]).await.expect_err(&sql);
            assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{sql}: {err}");
        }
        // All three, and none, are accepted (and the document kind is an enumeration: no number fits).
        let sp = tx.savepoint("whole").await.unwrap();
        sp.execute(&format!("UPDATE {table} SET {at} = now(), {by} = $2, {doc} = 'family_booklet' WHERE id = $1"), &[&id, &m])
            .await
            .unwrap_or_else(|e| panic!("{table}: {e}"));
        sp.execute(&format!("UPDATE {table} SET {at} = NULL, {by} = NULL, {doc} = NULL WHERE id = $1"), &[&id]).await.unwrap();
        let err = sp
            .execute(&format!("UPDATE {table} SET {at} = now(), {by} = $2, {doc} = '12345678' WHERE id = $1"), &[&id, &m])
            .await
            .expect_err("a document number in the document kind");
        assert_eq!(sqlstate(&err).as_deref(), Some("22P02"), "{table}: {err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_status_history_is_append_only() {
    let Some((db, f)) = fixture().await else { return };
    let owner = db.owner_connection().await;
    for statement in [
        "UPDATE student_status_changes SET reason = 'تعديل'",
        "DELETE FROM student_status_changes",
        "TRUNCATE student_status_changes",
    ] {
        let err = owner.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
        let message = err.as_db_error().map(|d| d.message().to_string()).unwrap_or_default();
        assert!(message.contains("append-only"), "{statement}: {message}");
    }
    // The app role may only insert and read: it has no UPDATE or DELETE privilege at all.
    let mut app = db.app().await;
    let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let n: i64 = request.tx.query_one("SELECT count(*) FROM student_status_changes", &[]).await.unwrap().get(0);
    let own: i64 = db
        .owner
        .query_one("SELECT count(*) FROM student_status_changes WHERE school_id = $1", &[&ids::SIDR])
        .await
        .unwrap()
        .get(0);
    assert_eq!(n, own, "the app role reads its own school's rows");
    drop(request);
    for statement in ["UPDATE student_status_changes SET reason = 'تعديل'", "DELETE FROM student_status_changes"] {
        let mut app = db.app().await;
        let request = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
        let err = request.tx.batch_execute(statement).await.expect_err(statement);
        assert_eq!(sqlstate(&err).as_deref(), Some("42501"), "{statement}: {err}");
    }
    // The rows are untouched, and the shape of a row is checked.
    // The fixtures write the first row of every student (`enrolment`) and the withdrawal of `هدى` (US5).
    let n: i64 = db
        .owner
        .query_one("SELECT count(*) FROM student_status_changes WHERE reason IN ('enrolment', 'انتقلت الأسرة إلى مدينة أخرى')", &[])
        .await
        .unwrap()
        .get(0);
    let all: i64 = db.owner.query_one("SELECT count(*) FROM student_status_changes", &[]).await.unwrap().get(0);
    assert_eq!(n, all, "every row is still the one that was written");
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    for (from, to, reason, what) in [
        (Some("enrolled"), "enrolled", "انسحاب", "a change to the same status"),
        (Some("enrolled"), "withdrawn", "ab", "a reason shorter than 3 characters"),
    ] {
        let sp = tx.savepoint("shape").await.unwrap();
        let err = sp
            .execute(
                "INSERT INTO student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
                 VALUES ($1, $2, $3, $4::text::student_status, $5::text::student_status, $6, $7, $8)",
                &[&new_id(), &f.school, &f.student, &from, &to, &date(2026, 10, 1), &reason, &f.created_by],
            )
            .await
            .expect_err(what);
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{what}: {err}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_duplicate_pair_is_ordered_and_unique() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let (a, b) = if f.student < f.other_student { (f.student, f.other_student) } else { (f.other_student, f.student) };
    for (x, y, what, code) in [
        (b, a, "a pair in the wrong order", "23514"),
        (a, a, "a student paired with themselves", "23514"),
        (a, b, "the same pair twice", "23505"),
    ] {
        let sp = tx.savepoint("pair").await.unwrap();
        let err = sp
            .execute(
                "INSERT INTO duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
                 VALUES ($1, $2, $3, $4, 'name_dob', 'scan', 'distinct', 'ولدان مختلفان', $5)",
                &[&new_id(), &f.school, &x, &y, &f.created_by],
            )
            .await
            .expect_err(what);
        assert_eq!(sqlstate(&err).as_deref(), Some(code), "{what}: {err}");
    }
    // The basis, the way it was found, the status and the reason are all closed sets.
    let third_person = person(&tx, &f, "ثالث").await;
    student(&tx, &f, third_person, "1003").await.unwrap();
    let third: Uuid = tx.query_one("SELECT id FROM students WHERE person_id = $1", &[&third_person]).await.unwrap().get(0);
    let (x, y) = if a < third { (a, third) } else { (third, a) };
    for (basis, via, status, reason, what, code) in [
        ("other", "scan", "distinct", "ولدان مختلفان", "an unknown basis", "23514"),
        ("name_dob", "guess", "distinct", "ولدان مختلفان", "an unknown way of finding it", "23514"),
        ("name_dob", "scan", "merged", "ولدان مختلفان", "an unknown status", "22P02"),
        ("name_dob", "scan", "distinct", "ab", "a reason shorter than 3 characters", "23514"),
    ] {
        let sp = tx.savepoint("closed").await.unwrap();
        let err = sp
            .execute(
                "INSERT INTO duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7::text::duplicate_status, $8, $9)",
                &[&new_id(), &f.school, &x, &y, &basis, &via, &status, &reason, &f.created_by],
            )
            .await
            .expect_err(what);
        assert_eq!(sqlstate(&err).as_deref(), Some(code), "{what}: {err}");
    }
    accept!(tx, sp, "a well-formed pair", sp.execute(
        "INSERT INTO duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
         VALUES ($1, $2, $3, $4, 'similar_name_dob', 'enrolment', 'duplicate_archived', 'confirmed_distinct_at_enrolment', $5)",
        &[&new_id(), &f.school, &x, &y, &f.created_by],
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_school_number_is_unique_per_school_and_has_its_pattern() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    let p = person(&tx, &f, "طالب جديد").await;
    reject!(tx, sp, "23505", "a taken school number", student(&sp, &f, p, "1001"));
    for bad in ["", "A B", "ab@c", "ا1", "123456789012345678901", "a\nb", "a,b"] {
        let sp = tx.savepoint("pattern").await.unwrap();
        let err = student(&sp, &f, p, bad).await.expect_err(bad);
        assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "`{bad}`: {err}");
    }
    for good in ["7", "A-1/2.x_9", "12345678901234567890", "S2026-0001"] {
        let sp = tx.savepoint("pattern_ok").await.unwrap();
        student(&sp, &f, p, good).await.unwrap_or_else(|e| panic!("`{good}`: {e}"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_shape_of_a_student_and_a_guardian() {
    let Some((db, f)) = fixture().await else { return };
    let mut owner = db.owner_connection().await;
    let mut tx = owner.transaction().await.unwrap();
    // One student and one guardian per person.
    reject!(tx, sp, "23505", "a second student for the same person", student(&sp, &f, f.student_person, "9001"));
    reject!(tx, sp, "23505", "a second guardian for the same person", sp.execute(
        "INSERT INTO guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
        &[&new_id(), &f.school, &f.guardian_person, &f.created_by],
    ));
    // The enumerations and the date of birth.
    let p = person(&tx, &f, "طالبة").await;
    reject!(tx, sp, "22P02", "an unknown sex", sp.execute(
        "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
         VALUES ($1, $2, $3, 'S9', 'other', DATE '2016-01-01', $4, $5)",
        &[&new_id(), &f.school, &p, &period_start(), &f.created_by],
    ));
    reject!(tx, sp, "23514", "a date of birth before 1930", sp.execute(
        "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status_since, created_by) \
         VALUES ($1, $2, $3, 'S9', 'male', DATE '1929-12-31', $4, $5)",
        &[&new_id(), &f.school, &p, &period_start(), &f.created_by],
    ));
    reject!(tx, sp, "22P02", "an unknown relationship", link(&sp, &f, f.guardian, f.other_student, "cousin", date(2026, 10, 1), None, None, "تسجيل"));
    reject!(tx, sp, "22P02", "an unknown contact language", sp.execute("UPDATE guardians SET contact_language = 'de' WHERE id = $1", &[&f.guardian]));
    // Defaults: a student is an applicant who is not an adult learner; a guardian writes Arabic.
    let sp = tx.savepoint("defaults").await.unwrap();
    student(&sp, &f, p, "S10").await.unwrap();
    let row = sp.query_one("SELECT status::text, adult_learner FROM students WHERE person_id = $1", &[&p]).await.unwrap();
    assert_eq!((row.get::<_, String>(0), row.get::<_, bool>(1)), ("applicant".to_string(), false));
    let language: String = sp.query_one("SELECT contact_language::text FROM guardians WHERE id = $1", &[&f.guardian]).await.unwrap().get(0);
    assert_eq!(language, "ar");
    // A link's flags default to attendance on, charges off, payer off, and its priority is at least 1.
    let l = new_id();
    sp.execute(
        "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by) \
         VALUES ($1, $2, $3, $4, 'father', 2, $5, 'تسجيل', $6)",
        &[&l, &f.school, &f.guardian, &f.other_student, &date(2026, 10, 1), &f.created_by],
    )
    .await
    .unwrap();
    let flags = sp.query_one("SELECT receives_attendance, can_see_charges, is_payer FROM guardian_links WHERE id = $1", &[&l]).await.unwrap();
    assert_eq!((flags.get::<_, bool>(0), flags.get::<_, bool>(1), flags.get::<_, bool>(2)), (true, false, false));
    drop(sp);
    let err = tx
        .execute(
            "INSERT INTO guardian_links (id, school_id, guardian_id, student_id, relationship, priority, starts_on, reason, created_by) \
             VALUES ($1, $2, $3, $4, 'father', 0, $5, 'تسجيل', $6)",
            &[&new_id(), &f.school, &f.guardian, &f.other_student, &date(2026, 10, 1), &f.created_by],
        )
        .await
        .expect_err("a priority below 1");
    assert_eq!(sqlstate(&err).as_deref(), Some("23514"), "{err}");
}
