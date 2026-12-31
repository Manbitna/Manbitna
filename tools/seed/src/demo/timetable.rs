//! The timetable of the template (data-model.md "Template content": Timetable): a published regular
//! timetable with the term's sessions materialised, one drafted one-off change and an open exam-week draft.
//!
//! It goes through 003's own paths. The timetable is written as a draft with its slots (the guards
//! allow a draft), then published (draft to published, the transition the guard allows), with the
//! publication row 003 writes. Its sessions are not invented: they are the rows of
//! `app.desired_sessions` for the whole of term 1, applied by 003's `reconcile_window`, so the two
//! published breaks cancel their days exactly as a real publication would. No maintenance window is
//! used, so the template passes every guard and constraint a school's own data passes.
//!
//! The grid, Sunday to Thursday (ISO weekdays 7, 1, 2, 3, 4), 28 slots a week:
//! full-time groups in the mornings (P1 to P3, Sunday to Wednesday), the Arabic groups on Sunday,
//! Tuesday and Thursday afternoons, the Qur'an circle on Monday and Wednesday afternoons.

use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, Ids, Rows, SCHOOL, Slot, TERM_1, school, ts};
use crate::Result;

const P1: (&str, &str) = ("08:00", "09:00");
const P2: (&str, &str) = ("09:15", "10:15");
const P3: (&str, &str) = ("10:30", "11:30");
const A1: (&str, &str) = ("13:30", "14:30");
const A2: (&str, &str) = ("14:45", "15:45");

/// (group position, period, weekdays, room position).
// 012 FR-043: the morning groups meet on Thursday too, so a Thursday visit (the founder's showing)
// sees today's registers from the first session on, as in the Waha reference.
type GridRow = (usize, (&'static str, &'static str), &'static [i16], usize);

const GRID: [GridRow; 9] = [
    (0, P1, &[7, 1, 2, 3, 4], 0),
    (1, P1, &[7, 1, 2, 3, 4], 1),
    (2, P2, &[7, 1, 2, 3, 4], 2),
    (3, P2, &[7, 1, 2, 3, 4], 3),
    (4, P3, &[7, 1, 2, 3, 4], 4),
    (5, A1, &[7, 2, 4], 5),
    (6, A2, &[7, 2, 4], 5),
    (7, A1, &[1, 3], 4),
    (5, P1, &[6], 5),
];

pub fn build(r: &mut Rows, ids: &mut Ids) {
    r.timetable = ids.id();
    r.publication = ids.id();
    r.changes_publication = ids.id();
    for (group, (start, end), weekdays, room) in GRID {
        for weekday in weekdays {
            r.slots.push(Slot {
                id: ids.id(),
                key: ids.id(),
                group: r.groups[group].id,
                weekday: *weekday,
                start,
                end,
                teacher: r.groups[group].teacher,
                room: r.rooms[room].0,
            });
        }
    }
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    // The calendar's own publication and the two breaks it published come first: the sessions read them.
    school::write_exceptions(tx, r).await?;

    let published_at = ts(super::day(2026, 8, 30), "09:00:00");
    tx.execute(
        "INSERT INTO public.timetables (id, school_id, kind, label, status, effective_from, created_by) \
         VALUES ($1, $2, 'regular', 'الجدول العادي: الفصل الأول', 'draft', $3, $4)",
        &[&r.timetable, &SCHOOL, &TERM_1.0, &r.director],
    )
    .await?;
    for s in &r.slots {
        tx.execute(
            "INSERT INTO public.timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, \
                 teacher_id, room_id, created_by, updated_by) \
             VALUES ($1, $2, $3, $4, $5, $6, $7::text::time, $8::text::time, $9, $10, $11, $11)",
            &[&s.id, &SCHOOL, &r.timetable, &s.key, &s.group, &s.weekday, &s.start, &s.end, &s.teacher, &s.room, &r.director],
        )
        .await?;
    }
    let groups: Vec<Uuid> = r.groups.iter().map(|g| g.id).collect();
    let teachers: Vec<Uuid> = {
        let mut t: Vec<Uuid> = r.groups.iter().map(|g| g.teacher).collect();
        t.sort();
        t.dedup();
        t
    };
    tx.execute(
        "INSERT INTO public.timetable_publications (id, school_id, kind, timetable_id, published_by, published_at, \
             affected_from, affected_to, affected_group_ids, affected_staff_ids, summary) \
         VALUES ($1, $2, 'timetable', $3, $4, $5::text::timestamptz, $6, $7, $8, $9, '{}'::jsonb)",
        &[&r.publication, &SCHOOL, &r.timetable, &r.director, &published_at, &TERM_1.0, &TERM_1.1, &groups, &teachers],
    )
    .await?;
    tx.execute(
        "UPDATE public.timetables SET status = 'published', published_by = $3, published_at = $4::text::timestamptz, publication_id = $5 \
          WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &r.timetable, &r.director, &published_at, &r.publication],
    )
    .await?;

    // 019 research R9: an open special period draft, the exam week two weeks after the visit, copied from
    // the published timetable with the Qur'an circle's Monday class moved to Thursday and the first
    // class's Sunday class in the hall, so the office's draft switch shows a difference. Its ids come from
    // the database: the generator's fixed ids stay as they are.
    let exams = (ANCHOR + chrono::Duration::days(14), ANCHOR + chrono::Duration::days(21));
    tx.execute(
        "WITH t AS ( \
             INSERT INTO public.timetables (id, school_id, kind, label, status, effective_from, effective_to, based_on_id, created_by) \
             VALUES (app.uuid_v7(), $1, 'special', 'أسبوع الامتحانات', 'draft', $3, $4, $2, $5) RETURNING id) \
         INSERT INTO public.timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, \
                 teacher_id, room_id, created_by, updated_by) \
         SELECT app.uuid_v7(), s.school_id, t.id, s.slot_key, s.group_id, \
                CASE WHEN s.group_id = $6 AND s.weekday = 1 THEN 4 ELSE s.weekday END, s.start_time, s.end_time, s.teacher_id, \
                CASE WHEN s.group_id = $7 AND s.weekday = 7 THEN $8 ELSE s.room_id END, $5, $5 \
           FROM public.timetable_slots s, t WHERE s.school_id = $1 AND s.timetable_id = $2",
        &[&SCHOOL, &r.timetable, &exams.0, &exams.1, &r.director, &r.groups[super::groups::QURAN_CIRCLE].id, &r.groups[super::groups::FIRST_A].id, &r.rooms[5].0],
    )
    .await?;

    // The sessions of the term: the rows of app.desired_sessions, applied by 003's reconcile. The
    // owner needs a system context for it, which the template (not active, so no begin_job) gets
    // directly from the private writer.
    tx.execute("SELECT app.set_request_context($1::uuid, NULL, NULL, NULL, 'system', ARRAY[]::text[], 'system')", &[&SCHOOL]).await?;
    let counts = db::timetable::reconcile::reconcile_window(tx, TERM_1.0, TERM_1.1).await?;
    let summary = format!(
        "{{\"teachers\": {}, \"groups\": {}, \"students\": {}, \"guardians\": {}, \"sessions\": {{\"created\": {}, \"updated\": {}, \"withdrawn\": {}, \"cancelled\": {}}}}}",
        teachers.len(),
        groups.len(),
        r.students.iter().filter(|s| s.status == "enrolled").count(),
        r.guardians.len(),
        counts.created,
        counts.updated,
        counts.withdrawn,
        counts.cancelled
    );
    tx.execute(
        "UPDATE public.timetable_publications SET summary = $3::text::jsonb, materialised_until = $4, materialised_at = $5::text::timestamptz \
          WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &r.publication, &summary, &TERM_1.1, &published_at],
    )
    .await?;

    // A drafted one-off change the office has not published: the room of the first class's session
    // of the Tuesday after next. `after` names a room, so a copy has to map the id inside the JSON.
    let session_day = ANCHOR + chrono::Duration::days(9);
    let session: Option<Uuid> = tx
        .query_opt(
            "SELECT id FROM public.sessions WHERE school_id = $1 AND group_id = $2 AND session_date = $3",
            &[&SCHOOL, &r.groups[0].id, &session_day],
        )
        .await?
        .map(|row| row.get(0));
    let session = session.ok_or("the template has no session for the drafted change")?;
    let after = format!("{{\"room_id\": \"{}\"}}", r.rooms[5].0);
    tx.execute(
        "INSERT INTO public.session_changes (id, school_id, kind, session_id, after, reason, status, created_by) \
         VALUES (app.uuid_v7(), $1, 'room', $2, $3::text::jsonb, 'صيانة القاعة', 'draft', $4)",
        &[&SCHOOL, &session, &after, &r.director],
    )
    .await?;
    super::timetable_changes::write(tx, r).await
}
