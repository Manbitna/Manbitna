//! Reconcile: making the sessions of a date window equal `app.desired_sessions` (feature 003 US4 T079;
//! research R4, R7, R9).
//!
//! [`reconcile_window`] is one statement that does the two idempotent steps of research R4:
//!
//! 1. every desired session that does not exist is inserted (`ON CONFLICT (school_id, slot_key,
//!    slot_date) DO NOTHING`, so a retried or concurrent message is harmless), and every one that
//!    exists and differs is updated, touching only the fields no published one-off change pinned
//!    (`overridden`: room, time, teacher);
//! 2. every timetable-sourced session of the window that is no longer desired is marked `withdrawn`.
//!
//! Only **reconcilable** sessions are touched (research R7): scheduled or changed, withdrawn (so a
//! slot that comes back gets its session back), or cancelled by a holiday or closure (so withdrawing
//! the exception restores it); and in every case not locked, not `taught` and not started. A session
//! cancelled by the office or by an absence is never touched. The group of a session never changes.
//!
//! The preview counts ([`dry_run`]) are the same statement without the writes: the shared text is the
//! `WITH` clause below, so what the office previewed is what the publish applies.

use chrono::NaiveDate;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// The common clause of the apply and the dry run: what should exist (`d`), the school-local clock
/// (`clock`), and for each desired session what to do with it (`diff.action`: `create`, `update`,
/// `same` or `skip`) and the values an update would write (`n_*`). `$1` and `$2` are the window.
macro_rules! diff_clause {
    () => {
        "d AS MATERIALIZED (SELECT * FROM app.desired_sessions($1::date, $2::date) WHERE $3::uuid[] IS NULL OR slot_key = ANY ($3)), \
         clock AS (SELECT (now() AT TIME ZONE sc.timezone) AS ts FROM schools sc WHERE sc.id = (SELECT app.current_school_id())), \
         diff AS MATERIALIZED ( \
           SELECT x.*, \
                  CASE \
                    WHEN x.sid IS NULL THEN 'create' \
                    WHEN x.s_locked IS NOT NULL OR x.s_taught IS NOT NULL \
                         OR NOT (x.s_status IN ('scheduled', 'changed', 'withdrawn') OR (x.s_status = 'cancelled' AND x.s_reason IN ('holiday', 'closure'))) \
                         OR x.s_group <> x.group_id \
                         OR x.s_starts_at <= (SELECT ts FROM clock) THEN 'skip' \
                    WHEN (x.n_start, x.n_end, x.n_teacher, x.n_room, x.timetable_slot_id, x.n_status, x.n_reason, x.n_exception) \
                         IS DISTINCT FROM (x.s_start, x.s_end, x.s_teacher, x.s_room, x.s_slot, x.s_status, x.s_reason, x.s_exception) THEN 'update' \
                    ELSE 'same' \
                  END AS action \
             FROM ( \
               SELECT d.*, s.id AS sid, s.status AS s_status, s.cancel_reason AS s_reason, s.cancel_exception_id AS s_exception, \
                      s.locked_at AS s_locked, s.taught_at AS s_taught, s.group_id AS s_group, \
                      (s.session_date + s.start_time) AS s_starts_at, s.start_time AS s_start, s.end_time AS s_end, \
                      s.teacher_id AS s_teacher, s.room_id AS s_room, s.timetable_slot_id AS s_slot, s.overridden AS s_overridden, \
                      CASE WHEN 'time' = ANY (s.overridden) THEN s.start_time ELSE d.start_time END AS n_start, \
                      CASE WHEN 'time' = ANY (s.overridden) THEN s.end_time ELSE d.end_time END AS n_end, \
                      CASE WHEN 'teacher' = ANY (s.overridden) THEN s.teacher_id ELSE d.teacher_id END AS n_teacher, \
                      CASE WHEN 'room' = ANY (s.overridden) THEN s.room_id ELSE d.room_id END AS n_room, \
                      CASE WHEN e.cancelled THEN 'cancelled'::session_status \
                           WHEN s.status IN ('scheduled', 'changed') THEN s.status \
                           ELSE 'scheduled'::session_status END AS n_status, \
                      CASE WHEN e.cancelled THEN e.reason END AS n_reason, \
                      CASE WHEN e.cancelled THEN e.exception_id END AS n_exception \
                 FROM d \
                 LEFT JOIN sessions s ON s.school_id = d.school_id AND s.slot_key = d.slot_key AND s.slot_date = d.session_date \
                 LEFT JOIN LATERAL ( \
                      SELECT c.id, c.kind FROM calendar_exceptions c \
                        JOIN groups g ON g.school_id = c.school_id AND g.id = d.group_id \
                       WHERE 'date' = ANY (s.overridden) AND c.school_id = d.school_id AND c.status = 'published' \
                         AND c.starts_on <= s.session_date AND s.session_date < c.ends_on \
                         AND (c.programme_id IS NULL OR c.programme_id = g.programme_id) \
                       ORDER BY c.starts_on, c.id LIMIT 1) moved ON true \
                 CROSS JOIN LATERAL ( \
                      SELECT CASE WHEN 'date' = ANY (s.overridden) THEN moved.id IS NOT NULL ELSE d.status = 'cancelled' END AS cancelled, \
                             CASE WHEN 'date' = ANY (s.overridden) THEN moved.kind::text::cancel_reason ELSE d.cancel_reason END AS reason, \
                             CASE WHEN 'date' = ANY (s.overridden) THEN moved.id ELSE d.cancel_exception_id END AS exception_id) e \
             ) x \
         )"
    };
}

/// The timetable-sourced sessions of the window that are no longer desired and may be withdrawn:
/// reconcilable, and not started. `s` is `sessions`; `d` and `clock` come from [`diff_clause`].
macro_rules! withdraw_where {
    () => {
        "s.school_id = (SELECT app.current_school_id()) AND s.slot_date >= $1::date AND s.slot_date < $2::date AND s.source = 'timetable' \
         AND ($3::uuid[] IS NULL OR s.slot_key = ANY ($3)) \
         AND (s.status IN ('scheduled', 'changed') OR (s.status = 'cancelled' AND s.cancel_reason IN ('holiday', 'closure'))) \
         AND s.locked_at IS NULL AND s.taught_at IS NULL \
         AND (s.session_date + s.start_time) > (SELECT ts FROM clock) \
         AND NOT EXISTS (SELECT 1 FROM d WHERE d.slot_key = s.slot_key AND d.session_date = s.slot_date)"
    };
}

/// What one window did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub created: i64,
    pub updated: i64,
    pub withdrawn: i64,
    /// Sessions created or updated as cancelled (a holiday or closure covers them).
    pub cancelled: i64,
}

impl std::ops::AddAssign for Counts {
    fn add_assign(&mut self, other: Counts) {
        self.created += other.created;
        self.updated += other.updated;
        self.withdrawn += other.withdrawn;
        self.cancelled += other.cancelled;
    }
}

/// Reconciles the sessions of `[from, to)` with `app.desired_sessions`, in the caller's transaction (a
/// request's or a job's school). Idempotent: running it again changes nothing.
pub async fn reconcile_window(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> Result<Counts> {
    reconcile(tx, from, to, None).await
}

/// [`reconcile_window`] for some slots only, in one statement whatever the range: what a weekly change
/// applies to the end of the year (066, research R2).
pub async fn reconcile_slots(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, slot_keys: &[Uuid]) -> Result<Counts> {
    reconcile(tx, from, to, Some(slot_keys)).await
}

async fn reconcile(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate, slot_keys: Option<&[Uuid]>) -> Result<Counts> {
    let rows = tx
        .query_typed(
            concat!(
                "WITH ",
                diff_clause!(),
                ", ins AS ( \
                     INSERT INTO sessions (id, school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, source, slot_key, \
                                           timetable_slot_id, status, cancel_reason, cancel_exception_id) \
                     SELECT app.uuid_v7(), school_id, group_id, session_date, start_time, end_time, teacher_id, room_id, 'timetable', slot_key, \
                            timetable_slot_id, status, cancel_reason, cancel_exception_id \
                       FROM diff WHERE action = 'create' \
                     ON CONFLICT (school_id, slot_key, slot_date) WHERE slot_key IS NOT NULL DO NOTHING \
                     RETURNING status \
                 ), upd AS ( \
                     UPDATE sessions s \
                        SET start_time = diff.n_start, end_time = diff.n_end, teacher_id = diff.n_teacher, room_id = diff.n_room, \
                            timetable_slot_id = diff.timetable_slot_id, status = diff.n_status, \
                            cancel_reason = diff.n_reason, cancel_exception_id = diff.n_exception, updated_at = now() \
                       FROM diff \
                      WHERE diff.action = 'update' AND s.id = diff.sid AND s.locked_at IS NULL AND s.taught_at IS NULL \
                     RETURNING s.status \
                 ), wd AS ( \
                     UPDATE sessions s SET status = 'withdrawn', cancel_reason = NULL, cancel_exception_id = NULL, updated_at = now() \
                      WHERE ",
                withdraw_where!(),
                " RETURNING s.id \
                 ) \
                 SELECT (SELECT count(*) FROM ins), (SELECT count(*) FROM upd), (SELECT count(*) FROM wd), \
                        (SELECT count(*) FROM ins WHERE status = 'cancelled') + (SELECT count(*) FROM upd WHERE status = 'cancelled')"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&slot_keys, Type::UUID_ARRAY)],
        )
        .await?;
    let r = &rows[0];
    Ok(Counts { created: r.try_get(0)?, updated: r.try_get(1)?, withdrawn: r.try_get(2)?, cancelled: r.try_get(3)? })
}

/// What reconciling `[from, to)` would do, without doing it (the publish preview, research R9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DryRun {
    pub counts: Counts,
    /// Sessions with a published one-off change (`overridden`) that stay, keeping their pinned fields.
    pub kept_one_offs: i64,
    /// Sessions with a published one-off change whose slot is no longer desired: they would be withdrawn.
    pub orphaned_one_offs: i64,
}

/// The same statement as [`reconcile_window`], counting instead of writing.
pub async fn dry_run(tx: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> Result<DryRun> {
    let rows = tx
        .query_typed(
            concat!(
                "WITH ",
                diff_clause!(),
                " SELECT count(*) FILTER (WHERE action = 'create'), \
                         count(*) FILTER (WHERE action = 'update'), \
                         (SELECT count(*) FROM sessions s WHERE ",
                withdraw_where!(),
                "), \
                         count(*) FILTER (WHERE action IN ('create', 'update') AND n_status = 'cancelled'), \
                         count(*) FILTER (WHERE action IN ('update', 'same') AND s_overridden <> '{}'), \
                         (SELECT count(*) FROM sessions s WHERE ",
                withdraw_where!(),
                " AND s.overridden <> '{}') \
                    FROM diff"
            ),
            &[(&from, Type::DATE), (&to, Type::DATE), (&None::<&[Uuid]>, Type::UUID_ARRAY)],
        )
        .await?;
    let r = &rows[0];
    Ok(DryRun {
        counts: Counts { created: r.try_get(0)?, updated: r.try_get(1)?, withdrawn: r.try_get(2)?, cancelled: r.try_get(3)? },
        kept_one_offs: r.try_get(4)?,
        orphaned_one_offs: r.try_get(5)?,
    })
}

/// The exclusive end of the furthest term of the school that has groups (not archived) and ends after
/// `from`: the range a catch-up reconciles. `None` when no such term exists.
pub async fn furthest_term_end(tx: &impl GenericClient, from: NaiveDate) -> Result<Option<NaiveDate>> {
    let rows = tx
        .query_typed(
            "SELECT max(g.active_until) FROM groups g \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.active_until > $1 AND g.archived_at IS NULL",
            &[(&from, Type::DATE)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}
