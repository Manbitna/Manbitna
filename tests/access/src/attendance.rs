//! Harness of the 004 access suites (feature 004 T009): the cast, a test clock and rows in every 004 table
//! of both fixture schools.
//!
//! - [`start`] is [`TestDb::start`] with the 004 fixtures (`seed fixtures --with-attendance`) on top: the
//!   cover coordinators, the people who sign in for the scenarios and the per-school settings.
//! - [`Who`] names the cast and [`act_as`] enters as any of them through `app.begin_request`, the way the
//!   application does.
//! - [`Clock`] is the test clock: the suites read time from it and write it where the product takes it from
//!   the `Clock` port, so no test sleeps and none depends on the day it runs.
//! - [`seed_both_schools`] writes, as the owner, a row in each of the twelve 004 tables of **both** schools
//!   ([`ATTENDANCE_TABLES`]), through the guards the product's own writes meet (a register is made in
//!   progress, marked, then submitted), so the isolation suites mean something for each table.
//!
//! Everything is invented. The cast (Sidr unless it says Nour):
//!
//! | name | who |
//! |---|---|
//! | `Director`, `NourDirector` | the directors |
//! | `Coordinator` | the timetable manager: a teacher membership, the designated cover coordinator |
//! | `Amina`, `AminaGuardian` | the absent teacher of the scenarios, and the same person as a parent |
//! | `Morning` | 003's morning teacher: free at 08:00 on the test Sunday |
//! | `Busy` | the second teacher: a session at 08:00 |
//! | `Afternoon` | 003's afternoon teacher: available only in the afternoon |
//! | `DeskAdmin`, `Yusuf` | an administrator with `contact_visibility`, and one without |
//! | `NourAdmin`, `NourYusuf` | Nour's administrator (no `contact_visibility`) and its teacher, the coordinator there |
//! | `Fatima`, `Karim` | guardians of أمين, flagged and not flagged to receive attendance |
//! | `Khadija` | the guardian whose link to أمين ended |
//! | `Omar` | the adult learner, who signs in as a student |
//!
//! The external substitute (رشيدة) has no account: she is a staff member only
//! (`seed::scheduling::staff::ids::STAFF_SIDR_RACHIDA`).

use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, TimeZone, Utc};
use seed::attendance::ids as cast;
use seed::ids;
use seed::scheduling::staff::ids as staff;
use seed::students::ids as people;
use tokio_postgres::Client;
use uuid::Uuid;

use crate::timetable::{SchoolRows, seed_both_schools as seed_003_rows};
use crate::{TestDb, new_id};

/// The tenant tables of features 004 and 020 and the column that holds the school: not in
/// [`crate::TENANT_TABLES`], whose fixtures every suite relies on, but chained to it by the structural suites
/// (row-level security on, nothing without a context, nothing of the other school). The views
/// `student_attendance_effective`, `absence_evidence_v` and `cover_given_v` follow the same wall.
pub const ATTENDANCE_TABLES: [(&str, &str); 13] = [
    ("attendance_settings", "school_id"),
    ("attendance_mode_periods", "school_id"),
    ("cover_coordinators", "school_id"),
    ("teacher_absences", "school_id"),
    ("cover_decisions", "school_id"),
    ("cover_assignments", "school_id"),
    ("registers", "school_id"),
    ("attendance_marks", "school_id"),
    ("attendance_corrections", "school_id"),
    ("register_syncs", "school_id"),
    ("family_contact_attempts", "school_id"),
    ("attendance_outbox", "school_id"),
    ("check_in_attempts", "school_id"),
];

/// The read-only views of feature 004.
pub const ATTENDANCE_VIEWS: [&str; 3] = ["student_attendance_effective", "absence_evidence_v", "cover_given_v"];

/// The cast of the scenarios (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Director,
    Coordinator,
    Amina,
    AminaGuardian,
    Morning,
    Busy,
    Afternoon,
    DeskAdmin,
    Yusuf,
    Fatima,
    Karim,
    Khadija,
    Omar,
    NourDirector,
    NourAdmin,
    NourYusuf,
}

impl Who {
    /// The membership the person acts through.
    pub fn membership(self) -> Uuid {
        match self {
            Who::Director => ids::MEMBERSHIP_SIDR_DIRECTOR,
            Who::Coordinator => cast::MEMBERSHIP_SIDR_MANAGER,
            Who::Amina => ids::MEMBERSHIP_SIDR_AMINA_TEACHER,
            Who::AminaGuardian => ids::MEMBERSHIP_SIDR_AMINA_GUARDIAN,
            Who::Morning => cast::MEMBERSHIP_SIDR_KHALED,
            Who::Busy => people::MEMBERSHIP_SIDR_TEACHER2,
            Who::Afternoon => cast::MEMBERSHIP_SIDR_SAID,
            Who::DeskAdmin => people::MEMBERSHIP_SIDR_DESK,
            Who::Yusuf => ids::MEMBERSHIP_SIDR_YUSUF,
            Who::Fatima => people::MEMBERSHIP_SIDR_FATIMA,
            Who::Karim => people::MEMBERSHIP_SIDR_KARIM,
            Who::Khadija => cast::MEMBERSHIP_SIDR_KHADIJA_GUARDIAN,
            Who::Omar => cast::MEMBERSHIP_SIDR_OMAR_STUDENT,
            Who::NourDirector => ids::MEMBERSHIP_NOUR_DIRECTOR,
            Who::NourAdmin => people::MEMBERSHIP_NOUR_ADMIN,
            Who::NourYusuf => ids::MEMBERSHIP_NOUR_YUSUF,
        }
    }

    /// The school the membership belongs to.
    pub fn school(self) -> Uuid {
        match self {
            Who::NourDirector | Who::NourAdmin | Who::NourYusuf => ids::NOUR,
            _ => ids::SIDR,
        }
    }

    pub fn school_slug(self) -> &'static str {
        match self {
            Who::NourDirector | Who::NourAdmin | Who::NourYusuf => "al-nour",
            _ => "al-sidr",
        }
    }
}

/// A fresh database with the 001 to 003 fixtures and the 004 fixtures, or `None` when the suite skips.
pub async fn start() -> Option<TestDb> {
    let mut db = TestDb::start().await?;
    seed::attendance::load(&mut db.owner).await.unwrap_or_else(|e| panic!("access-tests: cannot load the 004 fixtures: {e}"));
    Some(db)
}

/// Enters as a member of the cast on the connection, through `app.begin_request`.
pub async fn act_as<'a>(db: &TestDb, app: &'a mut Client, who: Who) -> db::context::Request<'a> {
    db.act_as(app, who.membership()).await
}

/// The test clock. The suites read time from it and write it where the product takes it from the `Clock`
/// port, and move it to cross a window, a due time or a day. Cloning shares the clock.
#[derive(Clone, Debug)]
pub struct Clock(Arc<Mutex<DateTime<Utc>>>);

impl Clock {
    /// A clock at a UTC instant.
    pub fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> Clock {
        Clock(Arc::new(Mutex::new(Utc.with_ymd_and_hms(year, month, day, hour, minute, 0).single().expect("a valid instant"))))
    }

    /// A clock at the database server's now, for the suites that need the clock the database itself uses.
    pub async fn of_database(owner: &Client) -> Clock {
        let now: DateTime<Utc> = owner.query_one("SELECT now()", &[]).await.expect("the database clock").get(0);
        Clock(Arc::new(Mutex::new(now)))
    }

    pub fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("the clock")
    }

    pub fn set(&self, instant: DateTime<Utc>) {
        *self.0.lock().expect("the clock") = instant;
    }

    pub fn advance(&self, by: Duration) {
        let mut now = self.0.lock().expect("the clock");
        *now += by;
    }

    /// Unix milliseconds, for the places that take the clock as a number.
    pub fn millis(&self) -> u64 {
        u64::try_from(self.now().timestamp_millis()).unwrap_or(0)
    }
}

/// The ids of one school's 004 rows, as [`seed_both_schools`] writes them.
#[derive(Clone, Copy, Debug)]
pub struct School004 {
    /// The 003 rows the 004 rows hang on: the group, today's session, yesterday's taught session, the staff
    /// member who is absent and the pupil.
    pub rows: SchoolRows,
    /// The substitute's staff member (not the absent one).
    pub substitute: Uuid,
    pub absence: Uuid,
    pub decision: Uuid,
    pub assignment: Uuid,
    pub register: Uuid,
    pub mark: Uuid,
    pub correction: Uuid,
    pub batch: Uuid,
    pub contact_attempt: Uuid,
    pub outbox: Uuid,
}

/// Writes a row into each of the twelve 004 tables of Sidr and Nour. Call once per database, after
/// [`start`]. (`attendance_settings`, the mode period and the cover coordinators are the fixtures'; this adds
/// the rest, on the 003 rows of `timetable::seed_both_schools`.)
pub async fn seed_both_schools(owner: &Client) -> (School004, School004) {
    let (sidr, nour) = seed_003_rows(owner).await;
    // Nour has one staff member, who is the absent one: a second, for the substitute.
    let nour_substitute = extra_staff(owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR).await;
    let sidr_004 = seed_school(owner, sidr, staff::STAFF_SIDR_KHALED).await;
    let nour_004 = seed_school(owner, nour, nour_substitute).await;
    (sidr_004, nour_004)
}

/// A second regular staff member for a school that has one.
async fn extra_staff(owner: &Client, school: Uuid, created_by: Uuid) -> Uuid {
    let person = new_id();
    db::persons::insert_person(owner, school, &db::persons::NewPerson { id: person, name_ar: Some("معلّم بديل"), name_latin: Some("Substitute Teacher"), email: None })
        .await
        .expect("a person");
    let id = new_id();
    owner
        .execute(
            "INSERT INTO staff (id, school_id, person_id, kind, starts_on, created_by) VALUES ($1, $2, $3, 'regular', current_date - 60, $4)",
            &[&id, &school, &person, &created_by],
        )
        .await
        .expect("a staff member");
    id
}

async fn seed_school(owner: &Client, r: SchoolRows, substitute: Uuid) -> School004 {
    let s = School004 {
        rows: r,
        substitute,
        absence: new_id(),
        decision: new_id(),
        assignment: new_id(),
        register: new_id(),
        mark: new_id(),
        correction: new_id(),
        batch: new_id(),
        contact_attempt: new_id(),
        outbox: new_id(),
    };
    let school = r.school;
    let by = r.created_by;
    // The absent person's confirmed absence over a wide range, so today's session is affected whatever the hour.
    owner
        .execute(
            "INSERT INTO teacher_absences (id, school_id, staff_id, starts_at, ends_at, reason, status, reported_by, reported_at, entered_after_start) \
             VALUES ($1, $2, $3, now() - interval '30 hours', now() + interval '30 hours', 'سبب الاختبار', 'reported', $4, now(), true)",
            &[&s.absence, &school, &r.staff, &by],
        )
        .await
        .expect("an absence");
    owner
        .execute(
            "UPDATE teacher_absences SET status = 'confirmed', confirmed_by = $3, confirmed_at = now() WHERE school_id = $1 AND id = $2",
            &[&school, &s.absence, &by],
        )
        .await
        .expect("a confirmation");
    owner
        .execute(
            "INSERT INTO cover_decisions (id, school_id, session_id, absence_id, kind, decided_by) VALUES ($1, $2, $3, $4, 'assigned', $5)",
            &[&s.decision, &school, &r.session, &s.absence, &by],
        )
        .await
        .expect("a decision");
    owner
        .execute(
            "INSERT INTO cover_assignments (id, school_id, decision_id, session_id, substitute_staff_id) VALUES ($1, $2, $3, $4, $5)",
            &[&s.assignment, &school, &s.decision, &r.session, &substitute],
        )
        .await
        .expect("an assignment");

    // Yesterday's taught session: a register made in progress, marked, then submitted and released.
    owner
        .execute(
            "INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
             VALUES ($1, $2, $3, $4, current_date - 1, 'session', $5, now())",
            &[&s.register, &school, &r.taught_session, &r.group, &by],
        )
        .await
        .expect("a register");
    owner
        .execute(
            "INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id) \
             VALUES ($1, $2, $3, $4, 'present', $5, now(), $6)",
            &[&s.mark, &school, &s.register, &r.student, &by, &s.batch],
        )
        .await
        .expect("a mark");
    owner
        .execute(
            "UPDATE registers SET status = 'submitted', roster_size = 1, submitted_at = now(), submitted_by = $3, submitted_batch_id = $4, \
                    released_at = now(), release_kind = 'automatic' WHERE school_id = $1 AND id = $2",
            &[&school, &s.register, &by, &s.batch],
        )
        .await
        .expect("a submit");
    owner
        .execute(
            "INSERT INTO attendance_corrections (id, school_id, mark_id, register_id, student_id, seq, from_mark, to_mark, reason, corrected_by, marked_at, batch_id, op_id) \
             VALUES ($1, $2, $3, $4, $5, 1, 'present', 'late', 'تصحيح من الإدارة', $6, now(), $7, $8)",
            &[&s.correction, &school, &s.mark, &s.register, &r.student, &by, &new_id(), &new_id()],
        )
        .await
        .expect("a correction");
    owner
        .execute(
            "INSERT INTO register_syncs (school_id, batch_id, session_id, kind, request_hash, response, received_by) \
             VALUES ($1, $2, $3, 'marks', decode(repeat('ab', 32), 'hex'), '{}'::jsonb, $4)",
            &[&school, &s.batch, &r.taught_session, &by],
        )
        .await
        .expect("a receipt");

    // A call to a guardian of a pupil of the school who has a number.
    let (student, guardian, number): (Uuid, Uuid, Uuid) = {
        let row = owner
            .query_one(
                "SELECT l.student_id, g.id, n.id FROM guardian_links l \
                   JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                   JOIN contact_numbers n ON n.school_id = g.school_id AND n.person_id = g.person_id AND n.ends_on IS NULL \
                  WHERE l.school_id = $1 AND l.ends_on IS NULL ORDER BY l.student_id LIMIT 1",
                &[&school],
            )
            .await
            .expect("a pupil with a guardian who has a number");
        (row.get(0), row.get(1), row.get(2))
    };
    owner
        .execute(
            "INSERT INTO family_contact_attempts (id, school_id, student_id, guardian_id, contact_number_id, purpose, attendance_mark_id, started_by) \
             VALUES ($1, $2, $3, $4, $5, 'absence_follow_up', $6, $7)",
            &[&s.contact_attempt, &school, &student, &guardian, &number, &s.mark, &by],
        )
        .await
        .expect("a contact attempt");
    owner
        .execute(
            "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
             VALUES ($1, $2, 'cover.decided', $3, jsonb_build_object('decision_id', $4::uuid::text, 'session_id', $5::uuid::text))",
            &[&s.outbox, &school, &format!("cover.decided:{}", s.decision), &s.decision, &r.session],
        )
        .await
        .expect("an outbox row");
    // Feature 020: a refused scan, which needs no register.
    owner
        .execute(
            "INSERT INTO check_in_attempts (id, school_id, scan_id, membership_id, student_id, scanned_at, outcome, request_hash) \
             VALUES ($1, $2, $3, $4, $5, now(), 'invalid', decode(repeat('cd', 32), 'hex'))",
            &[&new_id(), &school, &new_id(), &by, &r.student],
        )
        .await
        .expect("a check-in attempt");
    s
}

/// Adds `n` enrolled pupils to a group, from 30 days ago, as the owner (the budget spike and the suites that need a
/// full roster). Returns their ids.
pub async fn enrol_pupils(owner: &Client, school: Uuid, group: Uuid, created_by: Uuid, n: usize) -> Vec<Uuid> {
    let mut students = Vec::new();
    for i in 0..n {
        let (person, student) = (new_id(), new_id());
        db::persons::insert_person(
            owner,
            school,
            &db::persons::NewPerson { id: person, name_ar: Some("تلميذ تجريبي"), name_latin: Some("Extra Pupil"), email: None },
        )
        .await
        .expect("a person");
        owner
            .execute(
                "INSERT INTO students (id, school_id, person_id, school_number, sex, date_of_birth, status, status_since, created_by) \
                 VALUES ($1, $2, $3, $4, 'male', DATE '2015-03-02', 'enrolled', current_date - 60, $5)",
                &[&student, &school, &person, &format!("X{}-{i}", &student.simple().to_string()[20..]), &created_by],
            )
            .await
            .expect("a student");
        owner
            .execute(
                "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
                 VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
                &[&school, &group, &student, &created_by],
            )
            .await
            .expect("an enrolment");
        students.push(student);
    }
    students
}
