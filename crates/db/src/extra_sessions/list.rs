//! Reading extra sessions (FR-019, FR-020, FR-024, FR-036).
//!
//! The direction reads every extra session of the school; a teacher only the ones she added (the caller
//! passes `only_added_by`). `seen` is per member (FR-021): a session the office added is never unseen; a
//! teacher's is seen when the member has a seen mark at or after its `review_reset_at`. `needs_decision`
//! (FR-024) is computed: added by a teacher whose session's teacher no longer has a staff stint and an
//! assignment to the group on the date.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::timetable::name_of;

/// The list's filter (openapi `filter`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Unseen,
    Teachers,
    Office,
    Cancelled,
}

impl Filter {
    pub fn parse(text: &str) -> Option<Filter> {
        Some(match text {
            "unseen" => Filter::Unseen,
            "teachers" => Filter::Teachers,
            "office" => Filter::Office,
            "cancelled" => Filter::Cancelled,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Filter::Unseen => "unseen",
            Filter::Teachers => "teachers",
            Filter::Office => "office",
            Filter::Cancelled => "cancelled",
        }
    }
}

/// What to list.
#[derive(Clone, Copy, Debug, Default)]
pub struct Query {
    /// Inclusive.
    pub from: Option<NaiveDate>,
    /// Exclusive.
    pub to: Option<NaiveDate>,
    pub filter: Option<Filter>,
    /// A teacher's own sessions only.
    pub only_added_by: Option<Uuid>,
    pub session_id: Option<Uuid>,
}

/// One extra session as every channel shows it.
#[derive(Clone, Debug)]
pub struct Row {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    pub teacher_id: Option<Uuid>,
    pub teacher_name: Option<String>,
    pub type_id: Uuid,
    pub type_default_key: Option<String>,
    pub type_label: Option<String>,
    pub type_active: bool,
    pub note: Option<String>,
    /// `scheduled`, `changed`, `cancelled`, `taught`.
    pub status: String,
    pub cancel_reason: Option<String>,
    pub cancel_note: Option<String>,
    pub added_by: Uuid,
    pub added_by_name: String,
    /// `teacher` or `office`.
    pub added_by_role: String,
    pub channel: String,
    /// The add reason, empty when none (direction and the adding teacher only).
    pub reason: String,
    pub seen: bool,
    pub needs_decision: bool,
    /// Scheduled or changed, unlocked, untaught, and not started.
    pub open: bool,
    pub created_at: DateTime<Utc>,
}

impl Row {
    pub fn minutes(&self) -> i64 {
        (self.end - self.start).num_minutes()
    }
}

const SELECT: &str = "SELECT s.id, s.group_id, g.label, s.session_date, s.start_time, s.end_time, s.room_id, r.name, \
        tor.staff_id, tp.name_ar, tp.name_latin, \
        x.type_id, t.default_key::text, t.label, t.active, x.note, s.status::text, s.cancel_reason::text, s.cancel_note, \
        x.added_by, ap.name_ar, ap.name_latin, x.added_by_role, x.channel::text, c.reason, \
        (x.added_by_role = 'office' OR EXISTS (SELECT 1 FROM extra_session_seen sn WHERE sn.session_id = x.session_id \
             AND sn.membership_id = $1 AND sn.seen_at >= x.review_reset_at)) AS seen, \
        (x.added_by_role = 'teacher' AND NOT EXISTS (SELECT 1 FROM staff st \
             JOIN teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id \
            WHERE st.id = s.teacher_id AND a.group_id = s.group_id \
              AND st.starts_on <= s.session_date AND (st.ends_on IS NULL OR s.session_date < st.ends_on) \
              AND a.starts_on <= s.session_date AND (a.ends_on IS NULL OR s.session_date < a.ends_on))) AS needs_decision, \
        (s.status IN ('scheduled', 'changed') AND s.locked_at IS NULL AND s.taught_at IS NULL \
             AND (s.session_date + s.start_time) > (now() AT TIME ZONE sc.timezone)) AS open, \
        x.created_at \
   FROM extra_sessions x \
   JOIN sessions s ON s.school_id = x.school_id AND s.id = x.session_id \
   JOIN schools sc ON sc.id = s.school_id \
   JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
   JOIN extra_session_types t ON t.school_id = x.school_id AND t.id = x.type_id \
   JOIN session_changes c ON c.school_id = x.school_id AND c.id = x.add_change_id \
   LEFT JOIN rooms r ON r.school_id = s.school_id AND r.id = s.room_id \
   LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id \
   LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = tor.staff_id \
   LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
   JOIN memberships am ON am.school_id = x.school_id AND am.id = x.added_by \
   JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id";

fn row_of(r: &tokio_postgres::Row) -> Result<Row> {
    let (tar, tlat): (Option<String>, Option<String>) = (r.try_get(9)?, r.try_get(10)?);
    Ok(Row {
        session_id: r.try_get(0)?,
        group_id: r.try_get(1)?,
        group_label: r.try_get(2)?,
        date: r.try_get(3)?,
        start: r.try_get(4)?,
        end: r.try_get(5)?,
        room_id: r.try_get(6)?,
        room_name: r.try_get(7)?,
        teacher_id: r.try_get(8)?,
        teacher_name: (tar.is_some() || tlat.is_some()).then(|| name_of(tar, tlat)),
        type_id: r.try_get(11)?,
        type_default_key: r.try_get(12)?,
        type_label: r.try_get(13)?,
        type_active: r.try_get(14)?,
        note: r.try_get(15)?,
        status: r.try_get(16)?,
        cancel_reason: r.try_get(17)?,
        cancel_note: r.try_get(18)?,
        added_by: r.try_get(19)?,
        added_by_name: name_of(r.try_get(20)?, r.try_get(21)?),
        added_by_role: r.try_get(22)?,
        channel: r.try_get(23)?,
        reason: r.try_get(24)?,
        seen: r.try_get(25)?,
        needs_decision: r.try_get(26)?,
        open: r.try_get(27)?,
        created_at: r.try_get(28)?,
    })
}

/// The sessions of `q` for the viewer `member`, unseen and newest first, then by date.
pub async fn list(tx: &impl GenericClient, member: Uuid, q: &Query) -> Result<Vec<Row>> {
    let filter = q.filter.map(Filter::as_str);
    let rows = tx
        .query_typed(
            &format!(
                "SELECT * FROM ({SELECT} \
                  WHERE ($2::date IS NULL OR s.session_date >= $2) AND ($3::date IS NULL OR s.session_date < $3) \
                    AND ($4::uuid IS NULL OR x.added_by = $4) AND ($5::uuid IS NULL OR x.session_id = $5)) l \
                  WHERE ($6::text IS NULL \
                     OR ($6 = 'unseen' AND NOT l.seen) OR ($6 = 'teachers' AND l.added_by_role = 'teacher') \
                     OR ($6 = 'office' AND l.added_by_role = 'office') OR ($6 = 'cancelled' AND l.status = 'cancelled')) \
                  ORDER BY l.seen, l.session_date, l.start_time, l.id"
            ),
            &[
                (&member, Type::UUID),
                (&q.from, Type::DATE),
                (&q.to, Type::DATE),
                (&q.only_added_by, Type::UUID),
                (&q.session_id, Type::UUID),
                (&filter, Type::TEXT),
            ],
        )
        .await?;
    rows.iter().map(row_of).collect()
}

/// The list for the request's actor: the direction reads every session, anyone else only the ones they
/// added (FR-036).
pub async fn list_for(req: &crate::context::Request<'_>, q: &Query) -> Result<Vec<Row>> {
    let only = if req.actor.role.is_office() { q.only_added_by } else { Some(req.actor.membership_id) };
    list(&req.tx, req.actor.membership_id, &Query { only_added_by: only, ..*q }).await
}

/// One session for the request's actor (see [`list_for`]).
pub async fn get_for(req: &crate::context::Request<'_>, session_id: Uuid) -> Result<Option<Row>> {
    Ok(list_for(req, &Query { session_id: Some(session_id), ..Query::default() }).await?.into_iter().next())
}

/// One session for the viewer, or `None` when it is not an extra session the viewer may read.
pub async fn get(tx: &impl GenericClient, member: Uuid, session_id: Uuid, only_added_by: Option<Uuid>) -> Result<Option<Row>> {
    Ok(list(tx, member, &Query { session_id: Some(session_id), only_added_by, ..Query::default() }).await?.into_iter().next())
}

/// The extra-session facts (type, note) of the sessions in `ids` that are extra sessions, for readers
/// that build their own session payload (the 004 register's `SessionRef`).
pub async fn infos(tx: &impl GenericClient, ids: &[Uuid]) -> Result<std::collections::HashMap<Uuid, crate::timetable::reads::ExtraInfo>> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let rows = tx
        .query_typed(
            "SELECT x.session_id, t.default_key::text, t.label, x.note FROM extra_sessions x \
               JOIN extra_session_types t ON t.school_id = x.school_id AND t.id = x.type_id WHERE x.session_id = ANY ($1)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|r| Ok((r.try_get(0)?, crate::timetable::reads::ExtraInfo { type_key: r.try_get(1)?, type_label: r.try_get(2)?, note: r.try_get(3)? })))
        .collect()
}
