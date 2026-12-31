//! Announced absences of pupils (059; data-model.md): the versions of a report, the announced pupils of a day and
//! the erasure of old reasons.
//!
//! Row-level security shows a report to the office and the pupil's verified guardians only; the caller has asked
//! the policy first. A write locks the pupil, so that two reports cannot take the same days. Nothing here touches
//! a mark (FR-002), and no audit event or alert holds the reason (FR-013).

use chrono::{DateTime, Days, NaiveDate, Utc};
use domain::Role;
use domain::notifications::Event as Alert;
use domain::pupil_absence::{self as rules, Cancelled, Category, Channel, DayError, Span};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::{Job, Request};
use crate::registers::SessionRefRow;
use crate::{Error, Result, notification_center, staff_alerts};

pub mod actions {
    pub const REPORTED: &str = "pupil_absence.reported";
    pub const CHANGED: &str = "pupil_absence.changed";
    pub const CANCELLED: &str = "pupil_absence.cancelled";

    pub const ALL: [&str; 3] = [REPORTED, CHANGED, CANCELLED];
}

/// The route of the staff alert: the pupil's reports.
pub const ROUTE: &str = "pupil_absence";

#[derive(Debug)]
pub enum Refusal {
    NotFound,
    Days(DayError),
    /// FR-003: the active report that already covers one of the days.
    Overlap(Box<Notice>),
    /// Someone changed it first; the report as it is now.
    Stale(Box<Notice>),
    ReasonRequired,
    Invalid,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::from(e))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Reported,
    Changed,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct Version {
    pub version: i16,
    pub span: Span,
    /// `None` once erased (FR-017).
    pub category: Option<Category>,
    pub cancelled: bool,
    pub office_reason: Option<String>,
    pub channel: Channel,
    pub actor_id: Uuid,
    pub actor_office: bool,
    pub actor_name: String,
    pub at: DateTime<Utc>,
    /// The school's day of `at`.
    made_on: NaiveDate,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub id: Uuid,
    pub student_id: Uuid,
    /// Latest first, never empty.
    pub versions: Vec<Version>,
}

impl Notice {
    pub fn current(&self) -> &Version {
        &self.versions[0]
    }

    /// What the `i`th version did. Cancelling a started report ends it on the day before (FR-004).
    pub fn event(&self, i: usize) -> Event {
        let v = &self.versions[i];
        let ended = self.versions.get(i + 1).is_some_and(|before| v.span.over(v.made_on) && !before.span.over(v.made_on));
        if v.version == 1 {
            Event::Reported
        } else if v.cancelled || ended {
            Event::Cancelled
        } else {
            Event::Changed
        }
    }

    /// Whether this person may still change or cancel it (FR-004, FR-005).
    pub fn open(&self, today: NaiveDate, office: bool) -> bool {
        !self.current().cancelled && rules::open(today, self.current().span, office)
    }
}

const SELECT: &str = "SELECT n.notice_id, n.student_id, n.version, n.starts_on, n.ends_on, n.category::text, n.cancelled, \
        n.office_reason, n.channel::text, n.actor_id, m.role IN ('director', 'administrator') AS office, \
        coalesce(p.name_ar, p.name_latin, ''), n.created_at, (n.created_at AT TIME ZONE school.timezone)::date \
   FROM pupil_absence_notices n \
   JOIN schools school ON school.id = n.school_id \
   JOIN memberships m ON m.school_id = n.school_id AND m.id = n.actor_id \
   JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
  WHERE n.school_id = (SELECT app.current_school_id())";

fn notices(rows: &[tokio_postgres::Row]) -> Result<Vec<Notice>> {
    let mut out: Vec<Notice> = Vec::new();
    for r in rows {
        let id: Uuid = r.try_get(0)?;
        let channel: String = r.try_get(8)?;
        let version = Version {
            version: r.try_get(2)?,
            span: Span { first: r.try_get(3)?, last: r.try_get::<_, NaiveDate>(4)? - Days::new(1) },
            category: r.try_get::<_, Option<String>>(5)?.as_deref().and_then(Category::parse),
            cancelled: r.try_get(6)?,
            office_reason: r.try_get(7)?,
            channel: Channel::parse(&channel).ok_or_else(|| Error::Data(format!("unknown channel `{channel}`")))?,
            actor_id: r.try_get(9)?,
            actor_office: r.try_get(10)?,
            actor_name: r.try_get(11)?,
            at: r.try_get(12)?,
            made_on: r.try_get(13)?,
        };
        match out.last_mut().filter(|n| n.id == id) {
            Some(notice) => notice.versions.push(version),
            None => out.push(Notice { id, student_id: r.try_get(1)?, versions: vec![version] }),
        }
    }
    Ok(out)
}

/// The pupil's reports, the latest days first (story 6).
pub async fn of_student(tx: &impl GenericClient, student: Uuid) -> Result<Vec<Notice>> {
    let rows = tx
        .query_typed(&format!("{SELECT} AND n.student_id = $1 ORDER BY n.notice_id, n.version DESC"), &[(&student, Type::UUID)])
        .await?;
    let mut list = notices(&rows)?;
    list.sort_by_key(|n| std::cmp::Reverse((n.current().span.first, n.versions[n.versions.len() - 1].at)));
    Ok(list)
}

pub async fn get(tx: &impl GenericClient, notice: Uuid) -> Result<Option<Notice>> {
    let rows = tx.query_typed(&format!("{SELECT} AND n.notice_id = $1 ORDER BY n.version DESC"), &[(&notice, Type::UUID)]).await?;
    Ok(notices(&rows)?.pop())
}

pub struct Report {
    /// Chosen by the client: the same id again is the same report.
    pub id: Uuid,
    pub student: Uuid,
    pub span: Span,
    pub category: Category,
    pub channel: Channel,
}

pub struct Change<'a> {
    pub id: Uuid,
    /// The version the person saw.
    pub version: i16,
    pub channel: Channel,
    /// Required from the office (FR-006), refused from a guardian.
    pub reason: Option<&'a str>,
}

/// A written report and the staff alerts to announce after the commit.
#[derive(Debug)]
pub struct Written {
    pub notice: Notice,
    /// False when the request had already been carried out.
    pub new: bool,
    pub alerts: Vec<Uuid>,
}

impl Written {
    fn again(notice: Notice) -> Written {
        Written { notice, new: false, alerts: Vec::new() }
    }
}

/// Locks the pupil until the commit. `None` when the school has no such pupil; otherwise whether they are enrolled.
async fn lock(req: &Request<'_>, student: Uuid) -> Result<Option<bool>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT status = 'enrolled' FROM students WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&student, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?)
}

/// FR-003.
async fn free(req: &Request<'_>, student: Uuid, notice: Uuid, span: Span) -> std::result::Result<(), Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT notice_id FROM active_pupil_absences WHERE school_id = (SELECT app.current_school_id()) AND student_id = $1 \
                AND notice_id <> $2 AND starts_on <= $4 AND $3 < ends_on ORDER BY starts_on LIMIT 1",
            &[(&student, Type::UUID), (&notice, Type::UUID), (&span.first, Type::DATE), (&span.last, Type::DATE)],
        )
        .await?;
    let Some(row) = rows.first() else { return Ok(()) };
    let other = get(&req.tx, row.try_get(0)?).await?.ok_or(Refusal::NotFound)?;
    Err(Refusal::Overlap(Box::new(other)))
}

struct Row<'a> {
    notice: Uuid,
    version: i16,
    student: Uuid,
    span: Span,
    category: Option<Category>,
    cancelled: bool,
    reason: Option<&'a str>,
    channel: Channel,
}

/// Writes one version, its audit event and, for a guardian's, what the direction is told (FR-011).
async fn write(req: &Request<'_>, row: Row<'_>, before: Option<Span>, event: Event) -> std::result::Result<Written, Refusal> {
    // The first version is the report: its id is the one the client chose.
    let id: Uuid = if row.version == 1 { row.notice } else { req.tx.query_typed("SELECT app.uuid_v7()", &[]).await?[0].try_get(0)? };
    let inserted = req
        .tx
        .execute_typed(
            "INSERT INTO pupil_absence_notices (id, school_id, notice_id, version, student_id, starts_on, ends_on, category, \
                    cancelled, office_reason, channel, actor_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, $7::text::pupil_absence_category, $8, $9, \
                    $10::text::pupil_absence_channel, $11) \
             ON CONFLICT DO NOTHING",
            &[
                (&id, Type::UUID),
                (&row.notice, Type::UUID),
                (&row.version, Type::INT2),
                (&row.student, Type::UUID),
                (&row.span.first, Type::DATE),
                (&(row.span.last + Days::new(1)), Type::DATE),
                (&row.category.map(Category::code), Type::TEXT),
                (&row.cancelled, Type::BOOL),
                (&row.reason, Type::TEXT),
                (&row.channel.code(), Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if inserted == 0 {
        // The id names another pupil's report, which this person may not see.
        return Err(Refusal::Invalid);
    }
    let (action, alert) = match event {
        Event::Reported => (actions::REPORTED, Alert::PupilAbsenceReported),
        Event::Changed => (actions::CHANGED, Alert::PupilAbsenceChanged),
        Event::Cancelled => (actions::CANCELLED, Alert::PupilAbsenceCancelled),
    };
    let day = |d: Option<NaiveDate>| d.map_or(Value::Null, |d| json!(d.to_string()));
    let ev = AuditEvent::new(action, "student", row.student)
        .change("first_day", day(before.map(|s| s.first)), day(Some(row.span.first)))
        .change("last_day", day(before.map(|s| s.last)), day(Some(row.span.last)))
        .change("channel", Value::Null, json!(row.channel.code()));
    audit(&req.tx, req, req.request_id, &ev).await?;

    let mut alerts = Vec::new();
    if req.actor.role == Role::Guardian {
        let direction = crate::session_cancel::direction(req).await?;
        notification_center::project(&req.tx, &direction, notification_center::Kind::PupilAbsence, id, &[row.student]).await?;
        let target = staff_alerts::StaffAlertTarget { route: ROUTE, id: row.student };
        alerts = staff_alerts::enqueue_staff_alert(req, &direction, alert, target).await.map_err(|e| match e {
            crate::inbox::Refusal::Db(e) => Refusal::Db(e),
            _ => Refusal::Db(Error::Data("the direction is not active staff".into())),
        })?;
        // 037 (2026-12-30): also alert active teacher(s) of record / assigned teachers for this pupil across the span.
        let teacher_rows = req
            .tx
            .query_typed(
                "WITH span AS (SELECT daterange($2::date, $3::date, '[]') AS r),
                      enrol AS (
                          SELECT e.group_id FROM group_enrolments e, span
                          WHERE e.school_id = app.current_school_id() AND e.student_id = $1
                            AND daterange(e.starts_on, e.ends_on) && span.r
                      ),
                      upcoming AS (
                          SELECT s.id AS session_id, coalesce(tor.staff_id, s.teacher_id) AS staff_id,
                                 s.session_date, s.start_time
                          FROM sessions s
                          JOIN enrol e ON e.group_id = s.group_id
                          LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id
                          WHERE s.school_id = app.current_school_id() AND s.status <> 'cancelled' AND s.status <> 'withdrawn'
                            AND s.session_date BETWEEN $2::date AND $3::date
                            AND coalesce(tor.staff_id, s.teacher_id) IS NOT NULL
                      ),
                      assigned AS (
                          SELECT DISTINCT t.staff_id FROM teaching_assignments t
                          JOIN enrol e ON e.group_id = t.group_id, span
                          WHERE t.school_id = app.current_school_id()
                            AND daterange(t.starts_on, t.ends_on) && span.r
                      ),
                      teacher_staff AS (
                          SELECT staff_id FROM assigned
                          UNION
                          SELECT staff_id FROM upcoming
                      )
                 SELECT DISTINCT ON (m.id) m.id AS membership_id,
                        (SELECT u.session_id FROM upcoming u WHERE u.staff_id = st.id
                         ORDER BY u.session_date, u.start_time, u.session_id LIMIT 1) AS session_id
                 FROM teacher_staff ts
                 JOIN staff st ON st.school_id = app.current_school_id() AND st.id = ts.staff_id
                 JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id
                   AND m.role = 'teacher' AND m.status = 'active'
                   AND daterange(m.starts_on, m.ends_on) @> $4::date
                 WHERE m.id <> app.current_membership_id()
                 ORDER BY m.id",
                &[
                    (&row.student, Type::UUID),
                    (&row.span.first, Type::DATE),
                    (&row.span.last, Type::DATE),
                    (&req.actor.school.today, Type::DATE),
                ],
            )
            .await?;
        for tr in teacher_rows {
            let member: Uuid = tr.get(0);
            let session: Option<Uuid> = tr.get(1);
            let target = match session {
                Some(session_id) => staff_alerts::StaffAlertTarget { route: crate::session_cancel::ROUTE, id: session_id },
                None => staff_alerts::StaffAlertTarget { route: "student", id: row.student },
            };
            let added = staff_alerts::enqueue_staff_alert(req, &[member], alert, target).await.map_err(|e| match e {
                crate::inbox::Refusal::Db(e) => Refusal::Db(e),
                _ => Refusal::Db(Error::Data("affected teacher is not active staff".into())),
            })?;
            alerts.extend(added);
        }
    }
    let notice = get(&req.tx, row.notice).await?.ok_or(Refusal::NotFound)?;
    Ok(Written { notice, new: true, alerts })
}

/// FR-001, FR-005: a new report.
pub async fn report(req: &Request<'_>, new: Report) -> std::result::Result<Written, Refusal> {
    if lock(req, new.student).await? != Some(true) {
        return Err(Refusal::NotFound);
    }
    if let Some(existing) = get(&req.tx, new.id).await? {
        return if existing.student_id == new.student { Ok(Written::again(existing)) } else { Err(Refusal::Invalid) };
    }
    rules::check(req.actor.school.today, new.span, req.actor.role.is_office()).map_err(Refusal::Days)?;
    free(req, new.student, new.id, new.span).await?;
    let row = Row {
        notice: new.id,
        version: 1,
        student: new.student,
        span: new.span,
        category: Some(new.category),
        cancelled: false,
        reason: None,
        channel: new.channel,
    };
    write(req, row, None, Event::Reported).await
}

/// The report, its pupil locked, and the reason to keep with the new version.
async fn begin<'a>(req: &Request<'_>, c: &Change<'a>) -> std::result::Result<(Notice, Option<&'a str>), Refusal> {
    let seen = get(&req.tx, c.id).await?.ok_or(Refusal::NotFound)?;
    lock(req, seen.student_id).await?;
    let notice = get(&req.tx, c.id).await?.ok_or(Refusal::NotFound)?;
    let reason = match (req.actor.role.is_office(), c.reason) {
        (true, text) => Some(rules::office_reason(text).ok_or(Refusal::ReasonRequired)?),
        (false, None) => None,
        (false, Some(_)) => return Err(Refusal::Invalid),
    };
    Ok((notice, reason))
}

/// Whether the current version is this person's own answer to the version they saw: a retry.
fn mine(req: &Request<'_>, notice: &Notice, seen: i16) -> bool {
    notice.current().version == seen + 1 && notice.current().actor_id == req.actor.membership_id
}

/// FR-004, FR-005: other days or another reason.
pub async fn change(req: &Request<'_>, c: Change<'_>, span: Span, category: Category) -> std::result::Result<Written, Refusal> {
    let (notice, reason) = begin(req, &c).await?;
    let now = notice.current();
    if mine(req, &notice, c.version) && !now.cancelled && now.span == span && now.category == Some(category) {
        return Ok(Written::again(notice));
    }
    if now.version != c.version || now.cancelled {
        return Err(Refusal::Stale(Box::new(notice)));
    }
    rules::check_change(req.actor.school.today, now.span, span, req.actor.role.is_office()).map_err(Refusal::Days)?;
    free(req, notice.student_id, notice.id, span).await?;
    let row = Row {
        notice: notice.id,
        version: now.version + 1,
        student: notice.student_id,
        span,
        category: Some(category),
        cancelled: false,
        reason,
        channel: c.channel,
    };
    write(req, row, Some(now.span), Event::Changed).await
}

/// FR-004, FR-005: withdraws a report, or ends one that has started on the day before today.
pub async fn cancel(req: &Request<'_>, c: Change<'_>) -> std::result::Result<Written, Refusal> {
    let (notice, reason) = begin(req, &c).await?;
    let now = notice.current();
    if mine(req, &notice, c.version) && notice.event(0) == Event::Cancelled {
        return Ok(Written::again(notice));
    }
    if now.version != c.version || now.cancelled {
        return Err(Refusal::Stale(Box::new(notice)));
    }
    let left = rules::cancel(req.actor.school.today, now.span, req.actor.role.is_office()).ok_or(Refusal::Days(DayError::Past))?;
    let (span, cancelled) = match left {
        Cancelled::Whole => (now.span, true),
        Cancelled::EndsOn(last) => (Span { last, ..now.span }, false),
    };
    let row = Row {
        notice: notice.id,
        version: now.version + 1,
        student: notice.student_id,
        span,
        category: now.category,
        cancelled,
        reason,
        channel: c.channel,
    };
    write(req, row, Some(now.span), Event::Cancelled).await
}

/// Whether an active report covers the entry `e` (of `student_attendance_effective`), for the office's queries.
pub(crate) const ANNOUNCED_ENTRY: &str = "EXISTS (SELECT 1 FROM active_pupil_absences n WHERE n.school_id = e.school_id \
    AND n.student_id = e.student_id AND n.starts_on <= e.register_date AND e.register_date < n.ends_on)";

/// The enrolled pupils announced absent on `$1` who have a session that day (FR-009): one row each, with the
/// marked session if a sent register has one, else the first. The rule behind the list and the Home count.
const OF_DAY: &str = "FROM active_pupil_absences a \
   JOIN students st ON st.school_id = a.school_id AND st.id = a.student_id AND st.status = 'enrolled' \
   JOIN LATERAL ( \
        SELECT s.id, s.group_id, s.start_time, s.end_time, s.room_id, s.status, e.effective_mark, e.mark_id \
          FROM group_enrolments ge \
          JOIN sessions s ON s.school_id = ge.school_id AND s.group_id = ge.group_id AND s.session_date = $1 \
               AND s.status IN ('scheduled', 'changed', 'taught') \
          LEFT JOIN student_attendance_effective e ON e.school_id = s.school_id AND e.session_id = s.id AND e.student_id = st.id \
         WHERE ge.school_id = st.school_id AND ge.student_id = st.id \
           AND ge.starts_on <= $1 AND (ge.ends_on IS NULL OR $1 < ge.ends_on) \
         ORDER BY e.mark_id IS NULL, s.start_time, s.id LIMIT 1) d ON true \
  WHERE a.school_id = (SELECT app.current_school_id()) AND a.starts_on <= $1 AND $1 < a.ends_on";

/// One pupil of the «مُبلَّغ عنهم» view. No reason: the list is also printed and read by the assistant (FR-013).
#[derive(Clone, Debug)]
pub struct AnnouncedPupil {
    pub notice_id: Uuid,
    pub version: i16,
    pub span: Span,
    pub student_id: Uuid,
    pub student_name: String,
    pub session: SessionRefRow,
    /// The effective mark of a sent register.
    pub mark: Option<String>,
    pub mark_id: Option<Uuid>,
    pub attempts: i64,
    pub last_attempt_at: Option<DateTime<Utc>>,
    pub last_outcome: Option<String>,
    pub concluded: bool,
}

/// The announced pupils of `date`, by group and name, and whether there are more than `limit`.
pub async fn announced(tx: &impl GenericClient, date: NaiveDate, limit: i64) -> Result<(Vec<AnnouncedPupil>, bool)> {
    let sql = format!(
        "WITH announced AS ( \
            SELECT a.notice_id, a.version, a.starts_on, a.ends_on, a.school_id, st.id AS student_id, st.person_id, d.id AS session_id, \
                   d.group_id, d.start_time, d.end_time, d.room_id, d.status, d.effective_mark, d.mark_id {OF_DAY}) \
         SELECT x.notice_id, x.version, x.starts_on, x.ends_on, x.student_id, coalesce(p.name_ar, p.name_latin, ''), \
                x.session_id, x.group_id, g.label, x.start_time, x.end_time, x.room_id, r.name, x.status::text, \
                x.effective_mark::text, x.mark_id, calls.n, calls.last_at, calls.last_outcome, coalesce(calls.concluded, false) \
           FROM announced x \
           JOIN persons p ON p.school_id = x.school_id AND p.id = x.person_id \
           JOIN groups g ON g.school_id = x.school_id AND g.id = x.group_id \
           JOIN schools school ON school.id = x.school_id \
           LEFT JOIN rooms r ON r.school_id = x.school_id AND r.id = x.room_id \
           CROSS JOIN LATERAL ( \
                SELECT count(*) AS n, max(f.started_at) AS last_at, (array_agg(f.outcome::text ORDER BY f.started_at DESC))[1] AS last_outcome, \
                       bool_or(f.outcome IN ('reached', 'left_message')) AS concluded \
                  FROM family_contact_attempts f \
                 WHERE f.school_id = x.school_id AND f.student_id = x.student_id \
                   AND (f.attendance_mark_id = x.mark_id \
                        OR f.attendance_mark_id IS NULL AND (f.started_at AT TIME ZONE school.timezone)::date = $1)) calls \
          ORDER BY g.label, p.name_ar, p.name_latin, x.student_id LIMIT $2"
    );
    let rows = tx.query_typed(&sql, &[(&date, Type::DATE), (&(limit + 1), Type::INT8)]).await?;
    let more = rows.len() as i64 > limit;
    let items = rows
        .iter()
        .take(limit as usize)
        .map(|r| {
            Ok(AnnouncedPupil {
                notice_id: r.try_get(0)?,
                version: r.try_get(1)?,
                span: Span { first: r.try_get(2)?, last: r.try_get::<_, NaiveDate>(3)? - Days::new(1) },
                student_id: r.try_get(4)?,
                student_name: r.try_get(5)?,
                session: SessionRefRow {
                    id: r.try_get(6)?,
                    group_id: r.try_get(7)?,
                    group_label: r.try_get(8)?,
                    session_date: date,
                    start_time: r.try_get(9)?,
                    end_time: r.try_get(10)?,
                    room_id: r.try_get(11)?,
                    room_name: r.try_get(12)?,
                    status: r.try_get(13)?,
                },
                mark: r.try_get(14)?,
                mark_id: r.try_get(15)?,
                attempts: r.try_get(16)?,
                last_attempt_at: r.try_get(17)?,
                last_outcome: r.try_get(18)?,
                concluded: r.try_get(19)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((items, more))
}

/// How many pupils are announced absent on `date` (FR-010): the rows of [`announced`].
pub async fn count(tx: &impl GenericClient, date: NaiveDate) -> Result<i64> {
    Ok(tx.query_typed(&format!("SELECT count(*) {OF_DAY}"), &[(&date, Type::DATE)]).await?[0].try_get(0)?)
}

/// FR-017, daily: erases the reason of the versions whose last day is [`rules::REASON_KEPT_DAYS`] days past.
pub async fn retention(job: &Job<'_>) -> Result<u64> {
    Ok(job
        .tx
        .execute_typed(
            "UPDATE pupil_absence_notices SET category = NULL WHERE school_id = (SELECT app.current_school_id()) \
                AND category IS NOT NULL AND ends_on + $1 <= (SELECT (now() AT TIME ZONE s.timezone)::date FROM schools s WHERE s.id = app.current_school_id())",
            &[(&rules::REASON_KEPT_DAYS, Type::INT4)],
        )
        .await?)
}
