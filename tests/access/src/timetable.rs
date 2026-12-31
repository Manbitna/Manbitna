//! Rows of the 003 tables that the fixtures do not fill yet, for the 003 access suites (feature 003
//! T016). The calendar rows come from `seed::scheduling::calendar`; [`seed_both_schools`] adds, as the
//! owner (row-level security has an owner policy), a group with
//! its teaching assignment (the staff member is the one the staff fixtures seed) and one enrolled student, a draft timetable with one slot, a taught and a
//! scheduled session, a changes publication and a draft session change, in **both** schools. Everything
//! is invented.

use seed::ids;
use seed::scheduling::calendar::ids as cal;
use tokio_postgres::Client;
use uuid::Uuid;
// (The helpers of the timetable story are below `seed_both_schools`.)

use crate::new_id;

/// The ids of one school's rows.
#[derive(Clone, Copy, Debug)]
pub struct SchoolRows {
    pub school: Uuid,
    pub created_by: Uuid,
    pub staff: Uuid,
    pub group: Uuid,
    pub room: Uuid,
    pub timetable: Uuid,
    pub slot: Uuid,
    /// A scheduled session of the group, today.
    pub session: Uuid,
    /// A locked, taught session of the group, yesterday.
    pub taught_session: Uuid,
    pub student: Uuid,
}

/// Writes the rows into Sidr and Nour. Call once per database, after `seed::fixtures`.
pub async fn seed_both_schools(owner: &Client) -> (SchoolRows, SchoolRows) {
    let sidr = seed_school(owner, ids::SIDR, ids::MEMBERSHIP_SIDR_DIRECTOR, ids::PERSON_SIDR_AMINA, cal::SIDR_FULL_TIME, cal::SIDR_TERM_1, cal::SIDR_ROOM_1).await;
    let nour = seed_school(owner, ids::NOUR, ids::MEMBERSHIP_NOUR_DIRECTOR, ids::PERSON_NOUR_YUSUF, cal::NOUR_PROGRAMME, cal::NOUR_TERM_1, cal::NOUR_ROOM).await;
    (sidr, nour)
}

async fn seed_school(owner: &Client, school: Uuid, created_by: Uuid, person: Uuid, programme: Uuid, term: Uuid, room: Uuid) -> SchoolRows {
    // The staff directory fixtures (T049) already hold the person's stint, with its availability.
    let staff: Uuid = owner
        .query_one("SELECT id FROM staff WHERE school_id = $1 AND person_id = $2", &[&school, &person])
        .await
        .expect("the 003 staff fixtures hold this person")
        .get(0);
    let r = SchoolRows {
        school,
        created_by,
        staff,
        group: new_id(),
        room,
        timetable: new_id(),
        slot: new_id(),
        session: new_id(),
        taught_session: new_id(),
        student: owner
            .query_one("SELECT id FROM students WHERE school_id = $1 ORDER BY id LIMIT 1", &[&school])
            .await
            .expect("the 002 fixtures hold a student")
            .get(0),
    };
    let publication = new_id();
    let statements: Vec<(&str, Vec<&(dyn tokio_postgres::types::ToSql + Sync)>)> = vec![
        (
            "INSERT INTO groups (id, school_id, programme_id, term_id, label, capacity, created_by) VALUES ($1, $2, $3, $4, 'مجموعة الاختبار', 25, $5)",
            vec![&r.group, &school, &programme, &term, &created_by],
        ),
        (
            "INSERT INTO teaching_assignments (id, school_id, group_id, staff_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
            vec![&school, &r.group, &r.staff, &created_by],
        ),
        (
            "INSERT INTO group_enrolments (id, school_id, group_id, student_id, starts_on, created_by) \
             VALUES (app.uuid_v7(), $1, $2, $3, current_date - 30, $4)",
            vec![&school, &r.group, &r.student, &created_by],
        ),
        (
            "INSERT INTO timetables (id, school_id, kind, label, effective_from, created_by) VALUES ($1, $2, 'regular', 'جدول الاختبار', current_date + 7, $3)",
            vec![&r.timetable, &school, &created_by],
        ),
        (
            "INSERT INTO timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
             VALUES ($1, $2, $3, app.uuid_v7(), $4, 1, '08:00', '09:00', $5, $6, $7, $7)",
            vec![&r.slot, &school, &r.timetable, &r.group, &r.staff, &r.room, &created_by],
        ),
        (
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source) \
             VALUES ($1, $2, $3, current_date, '08:00', '09:00', $4, $5, 'one_off')",
            vec![&r.session, &school, &r.group, &r.staff, &r.room],
        ),
        (
            "INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source, status, locked_at, taught_at) \
             VALUES ($1, $2, $3, current_date - 1, '10:00', '11:00', $4, $5, 'one_off', 'taught', now(), now())",
            vec![&r.taught_session, &school, &r.group, &r.staff, &r.room],
        ),
        (
            "INSERT INTO timetable_publications (id, school_id, kind, published_by, affected_from, affected_to) \
             VALUES ($1, $2, 'changes', $3, current_date, current_date + 1)",
            vec![&publication, &school, &created_by],
        ),
        (
            "INSERT INTO session_changes (id, school_id, kind, session_id, reason, created_by) \
             VALUES (app.uuid_v7(), $1, 'cancel', $2, 'سبب الاختبار', $3)",
            vec![&school, &r.session, &created_by],
        ),
    ];
    for (sql, params) in statements {
        owner.execute(sql, &params).await.unwrap_or_else(|e| panic!("seeding `{sql}`: {e}"));
    }
    r
}

// ---------------------------------------------------------------------------------------------
// Helpers of the timetable story (feature 003 US4): drafting and publishing through the repository, as
// the web pages and the API do, and running generation windows the way the queue consumer does.

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use db::context::Request;
use db::timetable::preview::PublishInput;
use db::timetable::publish::Published;
use db::timetable::slots::{NewSlot, Saved};
use db::timetable::versions::{NewTimetable, TimetableRow};
use domain::timetable::Kind;

/// `HH:MM` as a time.
pub fn t(text: &str) -> NaiveTime {
    NaiveTime::parse_from_str(text, "%H:%M").expect("a time")
}

/// The first date on or after `from` that falls on the ISO weekday.
pub fn on_or_after(from: NaiveDate, iso_weekday: i16) -> NaiveDate {
    let mut day = from;
    while day.weekday().number_from_monday() as i16 != iso_weekday {
        day = day.checked_add_days(Days::new(1)).unwrap();
    }
    day
}

/// A slot to add, with fresh ids.
pub fn new_slot(timetable: Uuid, group: Uuid, weekday: i16, start: &str, end: &str, teacher: Option<Uuid>, room: Option<Uuid>) -> NewSlot {
    NewSlot { id: new_id(), slot_key: new_id(), timetable_id: timetable, group_id: group, weekday, start_time: t(start), end_time: t(end), teacher_id: teacher, room_id: room }
}

/// Adds a slot, panicking on a refusal.
pub async fn add_slot(req: &Request<'_>, today: NaiveDate, slot: NewSlot) -> Saved {
    db::timetable::slots::create(req, today, &slot).await.unwrap_or_else(|e| panic!("add slot: {e:?}"))
}

/// A blank or cloned draft of `kind` from `from` (and to, for a special one).
pub async fn draft(req: &Request<'_>, today: NaiveDate, kind: Kind, label: &str, from: NaiveDate, to: Option<NaiveDate>, clone_from: Option<Uuid>) -> TimetableRow {
    let new = NewTimetable { id: new_id(), kind, label: label.to_string(), effective_from: from, effective_to: to, clone_from };
    db::timetable::versions::create(req, today, &new).await.unwrap_or_else(|e| panic!("create draft: {e:?}"))
}

/// Publishes a draft in the request's transaction, panicking on a refusal.
pub async fn publish(req: &Request<'_>, id: Uuid, today: NaiveDate) -> Published {
    db::timetable::publish::publish(req, id, new_id(), today, &PublishInput::default()).await.unwrap_or_else(|e| panic!("publish: {e:?}"))
}

/// Runs every window of `[from, to)` the way the queue consumer does, as system jobs of the school, one
/// transaction per window. Returns the counts added up.
pub async fn run_windows(db: &crate::TestDb, school: Uuid, from: NaiveDate, to: NaiveDate) -> db::timetable::reconcile::Counts {
    let mut app = db.app().await;
    let mut total = db::timetable::reconcile::Counts::default();
    for (a, b) in domain::timetable::windows(from, to) {
        let job = db::context::begin_job(&mut app, school, new_id()).await.expect("begin_job");
        total += db::timetable::reconcile::reconcile_window(&job.tx, a, b).await.expect("reconcile");
        job.commit().await.expect("commit");
    }
    total
}

/// The sessions of a school as `(date, group, start, status)`, as the owner reads them.
pub async fn sessions(owner: &Client, school: Uuid) -> Vec<(NaiveDate, Uuid, NaiveTime, String)> {
    owner
        .query("SELECT session_date, group_id, start_time, status::text FROM sessions WHERE school_id = $1 ORDER BY session_date, start_time, group_id, id", &[&school])
        .await
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
        .collect()
}

/// Sidr's week for the schedule and changes suites: Amina's 08:00 and 10:00 Sunday sessions and her Monday one,
/// the second teacher's 08:00 Sunday session, Arabic on Saturday and the Qur'an circle on Wednesday. Published as
/// the director from the first Sunday that is at least `from_offset` days ahead, with every window run.
/// Returns the draft id, the slot keys by name, the first day and today.
pub async fn published_sidr_week(db: &crate::TestDb, from_offset: i64) -> (Uuid, std::collections::BTreeMap<&'static str, Uuid>, NaiveDate, NaiveDate) {
    use seed::scheduling::groups::ids as gid;
    use seed::scheduling::staff::ids as staff;
    let mut app = db.app().await;
    let req = db.act_as(&mut app, ids::MEMBERSHIP_SIDR_DIRECTOR).await;
    let today_ = db::timetable::today(&req).await.unwrap();
    let from = on_or_after(today_ + Days::new(from_offset.max(0) as u64), 7);
    let tt = draft(&req, today_, Kind::Regular, "الأسبوع العادي", from, None, None).await;
    let mut keys = std::collections::BTreeMap::new();
    for (name, group, weekday, start, end, teacher, room) in [
        ("first_sun", gid::SIDR_FIRST_A, 7, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("first_mon", gid::SIDR_FIRST_A, 1, "08:00", "09:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("second_sun", gid::SIDR_SECOND_B, 7, "08:00", "09:00", Some(gid::STAFF_SIDR_HALA), cal::SIDR_ROOM_2),
        ("third_sun", gid::SIDR_THIRD_A, 7, "10:00", "11:00", Some(staff::STAFF_SIDR_AMINA), cal::SIDR_ROOM_1),
        ("arabic_sat", gid::SIDR_ARABIC_BEGINNERS, 6, "10:00", "11:00", Some(staff::STAFF_SIDR_KHALED), cal::SIDR_ROOM_3),
        ("quran_wed", gid::SIDR_QURAN_CIRCLE, 3, "14:00", "15:00", Some(staff::STAFF_SIDR_SAID), cal::SIDR_ROOM_QURAN),
    ] {
        let slot = new_slot(tt.id, group, weekday, start, end, teacher, Some(room));
        keys.insert(name, slot.slot_key);
        add_slot(&req, today_, slot).await;
    }
    publish(&req, tt.id, today_).await;
    req.commit().await.unwrap();
    let end: NaiveDate = db.owner.query_one("SELECT ends_on FROM terms WHERE id = $1", &[&cal::SIDR_TERM_1]).await.unwrap().get(0);
    run_windows(db, ids::SIDR, from, end).await;
    (tt.id, keys, from, today_)
}

/// A weekly change record written by the owner, for the tests that add or close slot rows of a published
/// timetable (066).
pub async fn owner_change(owner: &Client, school: Uuid, membership: Uuid) -> Uuid {
    let id = new_id();
    owner
        .execute(
            "INSERT INTO timetable_changes (id, school_id, client_id, action, scope, effective_from, notify_families, notices_at, created_by, created_role, channel) \
             VALUES ($1, $2, app.uuid_v7(), 'move', 'weekly', current_date, false, now(), $3, 'director', 'web')",
            &[&id, &school, &membership],
        )
        .await
        .expect("a change record");
    id
}
