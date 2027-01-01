//! 066 (FR-053): what the office changed from the week. One change of each kind, one undone, a day with eight
//! lessons at one hour, a lesson added every week, a change whose family card is up today, and a Ramadan
//! timetable being prepared. The rows are written directly: the rules of a change read the real clock, which the
//! template's dates do not follow.

use chrono::{Datelike, Duration, NaiveDate};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{ANCHOR, SCHOOL, TERM_1};
use super::Rows;
use crate::Result;

/// A published change of its own publication; `told` is when families heard, days from the anchor.
async fn change(tx: &Transaction<'_>, r: &Rows, action: &str, scope: &str, from: NaiveDate, told: i64, undoes: Option<Uuid>) -> Result<(Uuid, Uuid)> {
    let publication: Uuid = tx
        .query_one(
            "INSERT INTO public.timetable_publications (id, school_id, kind, published_by, published_at, affected_from, affected_to, materialised_until, materialised_at) \
             VALUES (app.uuid_v7(), $1, 'changes', $2, $3::date - 1 + time '10:00', $3, $3::date + 1, $3::date + 1, $3::date - 1 + time '10:00') RETURNING id",
            &[&SCHOOL, &r.director, &from],
        )
        .await?
        .get(0);
    let id: Uuid = tx
        .query_one(
            "INSERT INTO public.timetable_changes (id, school_id, client_id, action, scope, effective_from, timetable_id, publication_id, undoes_id, \
                 notify_families, notices_at, created_by, created_role, channel, created_at) \
             VALUES (app.uuid_v7(), $1, app.uuid_v7(), $2::text::timetable_change_action, $3::text::timetable_change_scope, $4, \
                 CASE WHEN $3 = 'weekly' THEN $5::uuid END, $6, $7, true, $8::date + time '09:05', $9, 'director', 'web', $8::date + time '09:00') RETURNING id",
            &[&SCHOOL, &action, &scope, &from, &r.timetable, &publication, &undoes, &(ANCHOR + Duration::days(told)), &r.director],
        )
        .await?
        .get(0);
    Ok((id, publication))
}

/// Changes one session once: the fields of `set` are pinned, and the dated change says what was before.
async fn once(tx: &Transaction<'_>, r: &Rows, to: (Uuid, Uuid), kind: &str, session: Uuid, set: &str, field: Option<&str>) -> Result<()> {
    let before: String = tx
        .query_one(
            "SELECT jsonb_build_object('room_id', room_id, 'teacher_id', teacher_id, 'session_date', session_date, \
                    'start_time', to_char(start_time, 'HH24:MI'), 'end_time', to_char(end_time, 'HH24:MI'))::text \
               FROM public.sessions WHERE school_id = $1 AND id = $2",
            &[&SCHOOL, &session],
        )
        .await?
        .get(0);
    let pinned = field.map(|f| format!(", overridden = '{{{f}}}', status = 'changed'")).unwrap_or_default();
    tx.execute(&format!("UPDATE public.sessions SET {set}{pinned} WHERE school_id = $1 AND id = $2"), &[&SCHOOL, &session]).await?;
    tx.execute(
        "INSERT INTO public.session_changes (id, school_id, kind, session_id, after, reason, status, publication_id, applied_before, created_by, change_id) \
         SELECT app.uuid_v7(), $1, $2::text::change_kind, s.id, \
                jsonb_build_object('room_id', s.room_id, 'teacher_id', s.teacher_id, 'session_date', s.session_date, \
                    'start_time', to_char(s.start_time, 'HH24:MI'), 'end_time', to_char(s.end_time, 'HH24:MI')), \
                '', 'published', $4, $5::text::jsonb, $6, $7 \
           FROM public.sessions s WHERE s.school_id = $1 AND s.id = $3",
        &[&SCHOOL, &kind, &session, &to.1, &before, &r.director, &to.0],
    )
    .await?;
    Ok(())
}

/// The first lesson of a group on or after a day, later than `after` when given.
async fn lesson(tx: &Transaction<'_>, group: Uuid, on_or_after: NaiveDate) -> Result<Uuid> {
    Ok(tx
        .query_opt(
            "SELECT id FROM public.sessions WHERE school_id = $1 AND group_id = $2 AND session_date >= $3 AND source = 'timetable' \
              AND status = 'scheduled' AND overridden = '{}' ORDER BY session_date, start_time, id LIMIT 1",
            &[&SCHOOL, &group, &on_or_after],
        )
        .await?
        .ok_or("the template has no session to change")?
        .get(0))
}

pub async fn write(tx: &Transaction<'_>, r: &Rows) -> Result<()> {
    let day = |n: i64| ANCHOR + Duration::days(n);
    let group = |i: usize| r.groups[i % r.groups.len()].id;

    // Moved later the same day; the family card of this one is up today.
    let c = change(tx, r, "move", "once", day(1), 0, None).await?;
    once(tx, r, c, "time", lesson(tx, group(super::groups::FIRST_A), day(1)).await?, "start_time = '18:30', end_time = '19:30'", Some("time")).await?;

    let c = change(tx, r, "room", "once", day(2), -1, None).await?;
    once(tx, r, c, "room", lesson(tx, group(1), day(2)).await?, "room_id = NULL", Some("room")).await?;

    let c = change(tx, r, "teacher", "once", day(3), -1, None).await?;
    once(tx, r, c, "teacher", lesson(tx, group(2), day(3)).await?, "teacher_id = NULL", Some("teacher")).await?;

    // Two lessons exchange their hours: one goes to a free evening hour first, so neither ever overlaps.
    let (a, b) = (lesson(tx, group(3), day(8)).await?, lesson(tx, group(4), day(8)).await?);
    let c = change(tx, r, "swap", "once", day(8), -1, None).await?;
    once(tx, r, c, "time", a, "start_time = '19:30', end_time = '20:30'", Some("time")).await?;
    once(tx, r, c, "time", b, "start_time = '20:30', end_time = '21:30'", Some("time")).await?;

    let c = change(tx, r, "cancel", "once", day(9), -1, None).await?;
    once(tx, r, c, "cancel", lesson(tx, group(5), day(9)).await?, "status = 'cancelled', cancel_reason = 'office'", None).await?;

    // A move the office took back: both records stay, the lesson is where it was.
    let (first, _) = change(tx, r, "move", "once", day(10), -2, None).await?;
    change(tx, r, "undo", "once", day(10), -2, Some(first)).await?;

    // Every week from the second week on: one lesson moves to the evening, and one is added. The template's dates
    // are behind the real clock, which the slot guard reads, so these two writes are a maintenance window.
    tx.execute("SELECT app.begin_school_maintenance($1)", &[&SCHOOL]).await?;
    let from = day(14);
    let slot: (Uuid, Uuid) = {
        let row = tx
            .query_one(
                "SELECT id, slot_key FROM public.timetable_slots WHERE school_id = $1 AND timetable_id = $2 AND group_id = $3 ORDER BY weekday, start_time LIMIT 1",
                &[&SCHOOL, &r.timetable, &group(6)],
            )
            .await?;
        (row.get(0), row.get(1))
    };
    let (moved, _) = change(tx, r, "move", "weekly", from, -3, None).await?;
    tx.execute("UPDATE public.timetable_slots SET valid_to = $3, closed_by_change_id = $4 WHERE school_id = $1 AND id = $2", &[&SCHOOL, &slot.0, &from, &moved]).await?;
    tx.execute(
        "INSERT INTO public.timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, \
             created_by, updated_by, valid_from, change_id) \
         SELECT app.uuid_v7(), school_id, timetable_id, slot_key, group_id, weekday, '18:30', '19:30', teacher_id, room_id, $3, $3, $4, $5 \
           FROM public.timetable_slots WHERE school_id = $1 AND id = $2",
        &[&SCHOOL, &slot.0, &r.director, &from, &moved],
    )
    .await?;
    let (added, _) = change(tx, r, "add", "weekly", from, -3, None).await?;
    let added_key: Uuid = tx
        .query_one(
            "INSERT INTO public.timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, created_by, updated_by, valid_from, change_id) \
             VALUES (app.uuid_v7(), $1, $2, app.uuid_v7(), $3, $4, '20:30', '21:30', $5, $5, $6, $7) RETURNING slot_key",
            &[&SCHOOL, &r.timetable, &group(7), &(day(16).weekday().number_from_monday() as i16), &r.director, &from, &added],
        )
        .await?
        .get(0);
    tx.execute("DELETE FROM app.school_maintenance WHERE xid = pg_current_xact_id() AND school_id = $1", &[&SCHOOL]).await?;
    db::timetable::reconcile::reconcile_slots(tx, from, TERM_1.1, &[slot.1, added_key]).await?;

    // A day with eight lessons at one hour: extra sessions of every group. A teacher holds one of them only.
    let mut busy = Vec::new();
    for g in r.groups.iter().take(8) {
        let teacher = (!busy.contains(&g.teacher)).then_some(g.teacher);
        busy.push(g.teacher);
        tx.execute(
            "INSERT INTO public.sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source) \
             VALUES (app.uuid_v7(), $1, $2, $3, '17:00', '18:00', $4, 'one_off')",
            &[&SCHOOL, &g.id, &day(18), &teacher],
        )
        .await?;
    }

    // 067 (FR-030): five concurrent lessons inside the default current demo week (anchor + 2 days)
    // with mixed normal, modified, and cancelled states so cluster cards and day focus appear immediately.
    let mut busy_now = Vec::new();
    for (idx, g) in r.groups.iter().take(5).enumerate() {
        let teacher = (!busy_now.contains(&g.teacher)).then_some(g.teacher);
        busy_now.push(g.teacher);
        let (status, cancelled_reason, overridden): (&str, Option<&str>, &[&str]) = match idx {
            1 => ("changed", None, &["time"]),
            4 => ("cancelled", Some("office"), &[]),
            _ => ("scheduled", None, &[]),
        };
        tx.execute(
            "INSERT INTO public.sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, source, status, cancel_reason, overridden) \
             VALUES (app.uuid_v7(), $1, $2, $3, '17:00', '18:00', $4, 'one_off', $5::text::session_status, $6::text::cancel_reason, $7::text[]::override_field[])",
            &[&SCHOOL, &g.id, &day(2), &teacher, &status, &cancelled_reason, &overridden],
        )
        .await?;
    }

    // Ramadan, being prepared: the regular timetable with three differences.
    tx.execute(
        "WITH t AS ( \
             INSERT INTO public.timetables (id, school_id, kind, label, status, effective_from, effective_to, based_on_id, created_by) \
             VALUES (app.uuid_v7(), $1, 'special', 'جدول رمضان', 'draft', $3, $4, $2, $5) RETURNING id), \
         base AS (SELECT s.*, row_number() OVER (ORDER BY s.weekday, s.start_time, s.group_id) AS n FROM public.timetable_slots s \
                   WHERE s.school_id = $1 AND s.timetable_id = $2 AND s.valid_to IS NULL AND s.valid_from IS NULL) \
         INSERT INTO public.timetable_slots (id, school_id, timetable_id, slot_key, group_id, weekday, start_time, end_time, teacher_id, room_id, created_by, updated_by) \
         SELECT app.uuid_v7(), b.school_id, t.id, b.slot_key, b.group_id, b.weekday, \
                CASE WHEN b.n <= 3 THEN time '21:30' + (b.n - 1) * interval '45 minutes' ELSE b.start_time END, \
                CASE WHEN b.n <= 3 THEN time '22:10' + (b.n - 1) * interval '45 minutes' ELSE b.end_time END, \
                b.teacher_id, b.room_id, $5, $5 \
           FROM base b, t",
        &[&SCHOOL, &r.timetable, &day(70), &day(100), &r.director],
    )
    .await?;
    Ok(())
}
