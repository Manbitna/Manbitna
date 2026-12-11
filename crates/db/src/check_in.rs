//! A student's scan (feature 020; research R4 to R6, R8). One transaction, five statements at most: read
//! everything the checks need, open the register under the session's lock, put the mark, log the attempt,
//! and announce the arrival. The code's authenticity is the caller's job; the outcome order is
//! `domain::attendance::check_in::Outcome`'s.

use chrono::{DateTime, NaiveDate, Utc};
use domain::attendance::check_in::{Code, CodeKind, Outcome, check_time, step_start, window};
use domain::events::Event;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::Error;

pub struct Scan<'a> {
    pub scan_id: Uuid,
    /// The request as sent; with the membership, it identifies a replay of `scan_id`.
    pub code_text: &'a str,
    pub scanned_at: DateTime<Utc>,
    pub now: DateTime<Utc>,
    /// The code, only when it is readable and its MAC is right for this school.
    pub code: Option<Code>,
    /// False when the server cannot check codes (no secret).
    pub available: bool,
    /// The end of the offline grace for a session's date, in the school's time.
    pub grace_ends_at: &'a (dyn Fn(NaiveDate) -> Option<DateTime<Utc>> + Sync),
    pub register_id: Uuid,
    pub mark_id: Uuid,
    pub attempt_id: Uuid,
    pub outbox_id: Uuid,
}

#[derive(Debug)]
pub struct Receipt {
    pub outcome: String,
    /// The group's label and the session's start, for `accepted` and `already_recorded` only.
    pub session: Option<(String, DateTime<Utc>)>,
    /// The arrival event written by this call, to enqueue after the commit.
    pub outbox_id: Option<Uuid>,
}

#[derive(Debug)]
pub enum Refusal {
    ScanIdReused,
    /// The membership's person has no student record.
    NotAStudent,
    Db(Error),
}

impl<E: Into<Error>> From<E> for Refusal {
    fn from(e: E) -> Self {
        Refusal::Db(e.into())
    }
}

fn session_of(outcome: &str, label: Option<String>, starts_at: Option<DateTime<Utc>>) -> Option<(String, DateTime<Utc>)> {
    matches!(outcome, "accepted" | "already_recorded").then(|| label.zip(starts_at)).flatten()
}

pub async fn scan(req: &Request<'_>, s: &Scan<'_>) -> std::result::Result<Receipt, Refusal> {
    let membership = req.actor.membership_id;
    let canonical = format!("{membership}\n{}\n{}", s.scanned_at.to_rfc3339(), s.code_text).into_bytes();
    let session_id = s.code.map(|c| c.session);
    let teacher = s.code.and_then(|c| c.teacher);
    let shown_at = s.code.and_then(|c| c.step).and_then(step_start);

    let rows = req
        .tx
        .query_typed(
            "SELECT sha256($2), a.request_hash, a.outcome::text, st.id, att.self_check_in, att.check_in_lead_minutes, \
                    att.arrival_notifications, s.id, s.group_id, g.label, s.session_date, s.status::text, \
                    (s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                    (s.session_date + s.end_time) AT TIME ZONE sc.timezone, \
                    r.status::text, \
                    coalesce(r.scope::text, CASE app.mode_on(s.school_id, s.session_date) WHEN 'daily' THEN 'day' ELSE 'session' END), \
                    coalesce(r.due_at, CASE app.mode_on(s.school_id, s.session_date) \
                        WHEN 'daily' THEN (s.session_date + att.daily_cutoff_time) AT TIME ZONE sc.timezone \
                        ELSE ((s.session_date + s.end_time) AT TIME ZONE sc.timezone) + make_interval(mins => att.session_grace_minutes::integer) END), \
                    CASE WHEN app.mode_on(s.school_id, s.session_date) = 'daily' THEN coalesce( \
                         (SELECT dr.session_id FROM registers dr WHERE dr.school_id = s.school_id AND dr.group_id = s.group_id AND dr.register_date = s.session_date AND dr.scope = 'day' LIMIT 1), \
                         (SELECT fs.id FROM sessions fs WHERE fs.school_id = s.school_id AND fs.group_id = s.group_id AND fs.session_date = s.session_date AND fs.status IN ('scheduled', 'changed', 'taught') ORDER BY fs.start_time, fs.id LIMIT 1)) \
                         ELSE s.id END, \
                    EXISTS (SELECT 1 FROM group_enrolments ge WHERE ge.school_id = s.school_id AND ge.group_id = s.group_id \
                             AND ge.student_id = st.id AND st.status = 'enrolled' \
                             AND ge.starts_on <= s.session_date AND (ge.ends_on IS NULL OR s.session_date < ge.ends_on)), \
                    /* In charge while the code was on screen: the cover running during its 10 seconds, else the planned teacher. */ \
                    EXISTS (SELECT 1 FROM memberships tm JOIN staff ts ON ts.school_id = tm.school_id AND ts.person_id = tm.person_id \
                             WHERE tm.school_id = s.school_id AND tm.id = $4 AND tm.role = 'teacher' AND ( \
                                   EXISTS (SELECT 1 FROM cover_assignments ca WHERE ca.school_id = s.school_id AND ca.session_id = s.id \
                                            AND ca.substitute_staff_id = ts.id AND ca.published_at < $5 + interval '10 seconds' \
                                            AND (ca.ended_at IS NULL OR $5 < ca.ended_at)) \
                                OR (s.teacher_id = ts.id AND NOT EXISTS (SELECT 1 FROM cover_assignments ca WHERE ca.school_id = s.school_id \
                                            AND ca.session_id = s.id AND ca.published_at <= $5 AND (ca.ended_at IS NULL OR $5 + interval '10 seconds' < ca.ended_at))))) \
               FROM students st \
               JOIN schools sc ON sc.id = st.school_id \
               JOIN attendance_settings att ON att.school_id = st.school_id \
               LEFT JOIN check_in_attempts a ON a.school_id = st.school_id AND a.scan_id = $1 \
               LEFT JOIN sessions s ON s.school_id = st.school_id AND s.id = $3 AND s.status <> 'withdrawn' \
               LEFT JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               LEFT JOIN registers r ON r.school_id = s.school_id AND r.session_id = s.id \
              WHERE st.school_id = (SELECT app.current_school_id()) AND st.person_id = (SELECT app.current_person_id())",
            &[
                (&s.scan_id, Type::UUID),
                (&canonical, Type::BYTEA),
                (&session_id, Type::UUID),
                (&teacher, Type::UUID),
                (&shown_at, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(Refusal::NotAStudent);
    };
    let hash: Vec<u8> = row.try_get(0)?;
    let label: Option<String> = row.try_get(9)?;
    let starts_at: Option<DateTime<Utc>> = row.try_get(12)?;
    if let Some(stored) = row.try_get::<_, Option<Vec<u8>>>(1)? {
        if stored != hash {
            return Err(Refusal::ScanIdReused);
        }
        let outcome: String = row.try_get(2)?;
        return Ok(Receipt { session: session_of(&outcome, label, starts_at), outcome, outbox_id: None });
    }
    let student: Uuid = row.try_get(3)?;
    let found: Option<Uuid> = row.try_get(7)?;

    // Every check that writes nothing but the log, in the order of `Outcome`.
    let refused = (|| -> std::result::Result<Option<Outcome>, tokio_postgres::Error> {
        if !s.available || !row.try_get::<_, bool>(4)? {
            return Ok(Some(Outcome::Disabled));
        }
        let (Some(code), Some(session)) = (s.code, found) else { return Ok(Some(Outcome::Invalid)) };
        // In daily mode only the day's first session carries a code.
        if row.try_get::<_, String>(15)? == "day" && row.try_get::<_, Option<Uuid>>(17)?.is_some_and(|a| a != session) {
            return Ok(Some(Outcome::Invalid));
        }
        let lead = u8::try_from(row.try_get::<_, i16>(5)?).unwrap_or(0);
        let cancelled = row.try_get::<_, String>(11)? == "cancelled";
        let open = starts_at.zip(row.try_get::<_, Option<DateTime<Utc>>>(13)?);
        let open = open.and_then(|(from, to)| window(from, to, lead, None, cancelled));
        let submitted = row.try_get::<_, Option<String>>(14)?.as_deref() == Some("submitted");
        let Some(grace) = (s.grace_ends_at)(row.try_get::<_, NaiveDate>(10)?) else { return Ok(Some(Outcome::Invalid)) };
        if let Err(outcome) = check_time(&code, open, submitted, s.scanned_at, s.now, grace) {
            return Ok(Some(outcome));
        }
        if code.kind == CodeKind::Phone && !row.try_get::<_, bool>(19)? {
            return Ok(Some(Outcome::NotInCharge));
        }
        Ok((!row.try_get::<_, bool>(18)?).then_some(Outcome::NotOnRoster))
    })()?;

    let mut register_id = None;
    let outcome = match (refused, found, s.code) {
        (Some(outcome), _, _) => outcome,
        (None, Some(session), Some(code)) => {
            let group: Uuid = row.try_get(8)?;
            let date: NaiveDate = row.try_get(10)?;
            let scope: String = row.try_get(15)?;
            let due_at: DateTime<Utc> = row.try_get(16)?;
            req.tx
                .execute_typed(
                    "WITH lock AS (SELECT app.lock_session_for_check_in($2)) \
                     INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
                     SELECT $1, (SELECT app.current_school_id()), $2, $3, $4, $5::text::register_scope, $6, $7 FROM lock \
                     ON CONFLICT DO NOTHING",
                    &[
                        (&s.register_id, Type::UUID),
                        (&session, Type::UUID),
                        (&group, Type::UUID),
                        (&date, Type::DATE),
                        (&scope, Type::TEXT),
                        (&membership, Type::UUID),
                        (&due_at, Type::TIMESTAMPTZ),
                    ],
                )
                .await?;
            // A scan only fills a pupil nobody has written (research R5). The lock above keeps the
            // teacher's sync and submit out until the commit.
            let source = match code.kind {
                CodeKind::Phone => "check_in_phone",
                CodeKind::Print => "check_in_print",
            };
            let at = s.scanned_at.min(s.now);
            let put = req
                .tx
                .query_typed(
                    "WITH reg AS (SELECT r.id, r.school_id, r.status::text AS status FROM registers r \
                                   WHERE r.school_id = (SELECT app.current_school_id()) AND r.session_id = $1), \
                     prior AS (SELECT m.source::text AS source FROM attendance_marks m JOIN reg ON reg.school_id = m.school_id AND reg.id = m.register_id \
                                WHERE m.student_id = $2), \
                     put AS (INSERT INTO attendance_marks (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id, source) \
                             SELECT $3, reg.school_id, reg.id, $2, 'present', $4, $5, $6, $7::text::mark_source FROM reg \
                              WHERE reg.status <> 'submitted' \
                             ON CONFLICT DO NOTHING RETURNING id) \
                     SELECT reg.id, reg.status, EXISTS (SELECT 1 FROM put), (SELECT source FROM prior) FROM reg",
                    &[
                        (&session, Type::UUID),
                        (&student, Type::UUID),
                        (&s.mark_id, Type::UUID),
                        (&membership, Type::UUID),
                        (&at, Type::TIMESTAMPTZ),
                        (&s.scan_id, Type::UUID),
                        (&source, Type::TEXT),
                    ],
                )
                .await?;
            // No register under this session: the day's register is anchored elsewhere.
            match put.first() {
                None => Outcome::Invalid,
                Some(p) => {
                    register_id = Some(p.try_get::<_, Uuid>(0)?);
                    if p.try_get::<_, String>(1)? == "submitted" {
                        Outcome::Closed
                    } else if p.try_get::<_, bool>(2)? {
                        Outcome::Accepted
                    } else if p.try_get::<_, Option<String>>(3)?.as_deref() == Some("teacher") {
                        Outcome::AlreadyTaken
                    } else {
                        Outcome::AlreadyRecorded
                    }
                }
            }
        }
        (None, _, _) => Outcome::Invalid,
    };

    // The log keeps what the code said only when the code was genuine (its ids are then ours).
    let kind = s.code.map(|c| c.kind.as_str());
    let step = s.code.and_then(|c| c.step);
    let text = outcome.as_str();
    req.tx
        .execute_typed(
            "INSERT INTO check_in_attempts (id, school_id, scan_id, membership_id, student_id, session_id, register_id, \
                    code_kind, code_step, teacher_membership_id, scanned_at, received_at, outcome, request_hash) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, $7::text::check_in_code_kind, $8, $9, $10, $11, \
                     $12::text::check_in_outcome, $13)",
            &[
                (&s.attempt_id, Type::UUID),
                (&s.scan_id, Type::UUID),
                (&membership, Type::UUID),
                (&student, Type::UUID),
                (&found, Type::UUID),
                (&register_id, Type::UUID),
                (&kind, Type::TEXT),
                (&step, Type::INT8),
                (&teacher, Type::UUID),
                (&s.scanned_at, Type::TIMESTAMPTZ),
                (&s.now, Type::TIMESTAMPTZ),
                (&text, Type::TEXT),
                (&hash, Type::BYTEA),
            ],
        )
        .await?;

    let mut announced = None;
    if outcome == Outcome::Accepted
        && row.try_get::<_, bool>(6)?
        && let Some(register) = register_id
    {
        let event = Event::attendance_arrived(register, student);
        announced = outbox::write(&req.tx, &[OutboxNewRow::new(s.outbox_id, event)]).await?.first().map(|w| w.id);
    }
    Ok(Receipt { session: session_of(text, label, starts_at), outcome: text.to_string(), outbox_id: announced })
}
