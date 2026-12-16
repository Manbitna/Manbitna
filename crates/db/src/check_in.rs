//! Attendance card scans (020 FR-001–FR-014).

use chrono::{DateTime, Utc};
use domain::{Permission, Role, attendance::check_in::Outcome, events::Event};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Error;
use crate::context::Request;
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::registers::{self, Refusal as RegisterRefusal};

/// Resolves only the active pupil's own card, in the verified school.
pub async fn own_card(
    req: &Request<'_>,
) -> crate::Result<Option<(Uuid, Option<String>, Option<String>)>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT st.id, p.name_ar, p.name_latin FROM students st \
           JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
           JOIN attendance_settings settings ON settings.school_id = st.school_id \
          WHERE st.school_id = (SELECT app.current_school_id()) \
            AND st.person_id = (SELECT app.current_person_id()) \
            AND st.status = 'enrolled' AND settings.self_check_in",
            &[],
        )
        .await?;
    rows.first()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?)))
        .transpose()
}

pub struct Scan<'a> {
    pub scan_id: Uuid,
    pub session_id: Uuid,
    pub code_text: &'a str,
    pub student: Option<Uuid>,
    pub available: bool,
    pub now: DateTime<Utc>,
    pub register_id: Uuid,
    pub mark_id: Uuid,
    pub attempt_id: Uuid,
    pub outbox_id: Uuid,
}

#[derive(Debug)]
pub struct Receipt {
    pub outcome: String,
    pub student_name: Option<String>,
    pub outbox_id: Option<Uuid>,
}

#[derive(Debug)]
pub enum Refusal {
    ScanIdReused,
    Register(RegisterRefusal),
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::Register(RegisterRefusal::Db(Error::from(e)))
    }
}

/// Where a scan came from. The write itself is the same (one lock, one mark, one attempt, one event).
#[derive(Clone, Copy)]
enum Kind {
    /// Inside one register (020): the teacher of record, or the office.
    Session,
    /// At the entrance (027): the operator's authority was decided against the resolver's candidates;
    /// `any_register` is true for the office and for a `card_scanning` grant.
    Entrance {
        any_register: bool,
        chosen: Option<Uuid>,
    },
}

pub async fn scan(req: &Request<'_>, s: &Scan<'_>) -> Result<Receipt, Refusal> {
    if !req.actor.role.is_office() && req.actor.role != Role::Teacher {
        return Err(Refusal::Register(RegisterRefusal::Forbidden));
    }
    record(req, s, Kind::Session).await
}

async fn record(req: &Request<'_>, s: &Scan<'_>, kind: Kind) -> Result<Receipt, Refusal> {
    let membership = req.actor.membership_id;
    // The same session row lock as manual marking and submission, taken before the draft is read: two
    // devices scanning one card serialise on it. Its own statement, so the context read after the wait sees
    // what the other device committed (one statement keeps the snapshot it took before it waited).
    let locked = req.tx.query_typed(
        "SELECT id FROM sessions WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
        &[(&s.session_id, Type::UUID)],
    ).await?;
    if locked.is_empty() {
        return Err(Refusal::Register(RegisterRefusal::NotFound));
    }
    let ctx = registers::load_context(&req.tx, membership, s.session_id, s.now, false)
        .await
        .map_err(Refusal::Register)?;
    let allowed = match kind {
        Kind::Session => req.actor.role.is_office(),
        Kind::Entrance { any_register, .. } => any_register,
    };
    if !allowed && !(req.actor.role == Role::Teacher && ctx.is_teacher_of_record) {
        if matches!(kind, Kind::Entrance { .. }) {
            // The operator lost the register between the resolution and the write.
            return Ok(receipt("not_authorised".into(), None, None));
        }
        let refusal = if ctx.had_ended_cover {
            RegisterRefusal::CoverAccessEnded
        } else {
            RegisterRefusal::Forbidden
        };
        return Err(Refusal::Register(refusal));
    }

    let canonical = match kind {
        Kind::Session => format!("card\n{membership}\n{}\n{}", s.session_id, s.code_text),
        // The request's own `session_id` (the confirmed choice), not the register it resolved to: the
        // hash must equal the one the resolver compares for a replay.
        Kind::Entrance { chosen, .. } => format!(
            "entrance\n{membership}\n{}\n{}",
            chosen.map(|c| c.to_string()).unwrap_or_default(),
            s.code_text
        ),
    }
    .into_bytes();
    let context = match kind {
        Kind::Session => "session",
        Kind::Entrance { .. } => "entrance",
    };
    let rows = req.tx.query_typed(
        "SELECT sha256($2), a.request_hash, a.outcome::text, st.id, \
                coalesce(nullif(btrim(p.name_ar), ''), p.name_latin), m.source::text, settings.arrival_notifications \
           FROM attendance_settings settings \
           LEFT JOIN check_in_attempts a ON a.school_id = settings.school_id AND a.scan_id = $1 \
           LEFT JOIN group_enrolments ge ON ge.school_id = settings.school_id AND ge.group_id = $3 \
                AND ge.student_id = $4 AND ge.starts_on <= $5 AND (ge.ends_on IS NULL OR $5 < ge.ends_on) \
           LEFT JOIN students st ON st.school_id = ge.school_id AND st.id = ge.student_id AND st.status = 'enrolled' \
           LEFT JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
           LEFT JOIN attendance_marks m ON m.school_id = st.school_id AND m.student_id = st.id AND m.register_id = $6 \
          WHERE settings.school_id = (SELECT app.current_school_id())",
        &[(&s.scan_id, Type::UUID), (&canonical, Type::BYTEA), (&ctx.session.group_id, Type::UUID),
          (&s.student, Type::UUID), (&ctx.session.session_date, Type::DATE), (&ctx.register_id, Type::UUID)],
    ).await?;
    let row = &rows[0];
    let hash: Vec<u8> = row.try_get(0)?;
    let student: Option<Uuid> = row.try_get(3)?;
    let name: Option<String> = row.try_get(4)?;
    if let Some(stored) = row.try_get::<_, Option<Vec<u8>>>(1)? {
        if stored != hash {
            return Err(Refusal::ScanIdReused);
        }
        let outcome: String = row.try_get(2)?;
        return Ok(receipt(outcome, name, None));
    }

    let status = registers::check_session_openable(&ctx);
    let mut register_id = ctx.register_id;
    let outcome = if !s.available || !ctx.self_check_in {
        Outcome::Disabled
    } else if status.is_err() || !ctx.card_scan_open(s.now) {
        Outcome::Closed
    } else if s.student.is_none() {
        Outcome::Invalid
    } else if student.is_some() {
        match row.try_get::<_, Option<String>>(5)?.as_deref() {
            Some("teacher") => Outcome::AlreadyTaken,
            Some(_) => Outcome::AlreadyRecorded,
            None => {
                let register = if let Some(id) = register_id {
                    id
                } else {
                    let scope = ctx.scope.as_str();
                    req.tx.execute_typed(
                        "WITH lock AS (SELECT app.lock_session($2, false)) \
                         INSERT INTO registers (id, school_id, session_id, group_id, register_date, scope, created_by, due_at) \
                         SELECT $1, (SELECT app.current_school_id()), $2, $3, $4, $5::text::register_scope, $6, $7 FROM lock",
                        &[(&s.register_id, Type::UUID), (&s.session_id, Type::UUID),
                          (&ctx.session.group_id, Type::UUID), (&ctx.session.session_date, Type::DATE),
                          (&scope, Type::TEXT), (&membership, Type::UUID), (&ctx.due_at, Type::TIMESTAMPTZ)],
                    ).await?;
                    s.register_id
                };
                register_id = Some(register);
                Outcome::Accepted
            }
        }
    } else {
        Outcome::NotOnRoster
    };

    let text = outcome.as_str();
    let mark_id = (outcome == Outcome::Accepted).then_some(s.mark_id);
    let logged = req.tx.execute_typed(
        "WITH mark AS ( \
             INSERT INTO attendance_marks \
                 (id, school_id, register_id, student_id, mark, marked_by, marked_at, batch_id, source) \
             SELECT $10, (SELECT app.current_school_id()), $6, $4, 'present', $3, $7, $2, 'check_in_card' \
              WHERE $10::uuid IS NOT NULL) \
         INSERT INTO check_in_attempts (id, school_id, scan_id, membership_id, student_id, session_id, register_id, \
                code_kind, scanned_at, received_at, outcome, request_hash, context) \
         VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, 'card', $7, $7, $8::text::check_in_outcome, $9, $11::text::check_in_context) \
         ON CONFLICT (school_id, scan_id) DO NOTHING",
        &[(&s.attempt_id, Type::UUID), (&s.scan_id, Type::UUID), (&membership, Type::UUID),
          (&student, Type::UUID), (&s.session_id, Type::UUID), (&register_id, Type::UUID),
          (&s.now, Type::TIMESTAMPTZ), (&text, Type::TEXT), (&hash, Type::BYTEA), (&mark_id, Type::UUID),
          (&context, Type::TEXT)],
    ).await?;
    if logged == 0 {
        // A concurrent request for another session claimed this ID. Reject and roll back the mark.
        return Err(Refusal::ScanIdReused);
    }

    let mut event = None;
    if outcome == Outcome::Accepted
        && row.try_get::<_, bool>(6)?
        && let (Some(register), Some(student)) = (register_id, student)
    {
        let arrival = Event::attendance_arrived(register, student);
        event = outbox::write(&req.tx, &[OutboxNewRow::new(s.outbox_id, arrival)])
            .await
            .map_err(|e| Refusal::Register(RegisterRefusal::Db(e)))?
            .first()
            .map(|w| w.id);
    }
    Ok(receipt(text.into(), name, event))
}

fn receipt(outcome: String, name: Option<String>, outbox_id: Option<Uuid>) -> Receipt {
    let student_name = if matches!(
        outcome.as_str(),
        "accepted" | "already_recorded" | "already_taken"
    ) {
        name
    } else {
        None
    };
    Receipt {
        outcome,
        student_name,
        outbox_id,
    }
}

// ---------------------------------------------------------------------------------------------
// Entrance scanning (027 FR-014–FR-023; research R6, R7, R8)

/// What an operator may see of a register: the choice labels of FR-020.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub session_id: Uuid,
    pub group: String,
    pub teacher: Option<String>,
    pub room: Option<String>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

pub struct Entrance<'a> {
    pub scan_id: Uuid,
    pub code_text: &'a str,
    /// The confirmed choice (a new request with a new `scan_id`).
    pub chosen: Option<Uuid>,
    pub student: Option<Uuid>,
    pub available: bool,
    pub now: DateTime<Utc>,
    pub register_id: Uuid,
    pub mark_id: Uuid,
    pub attempt_id: Uuid,
    pub outbox_id: Uuid,
}

#[derive(Debug, Default)]
pub struct EntranceReceipt {
    pub outcome: String,
    pub student_name: Option<String>,
    pub target: Option<Place>,
    pub choices: Vec<Place>,
    pub outbox_id: Option<Uuid>,
}

/// The operator's authority, from the verified membership and its active grants.
pub fn operator(req: &Request<'_>) -> domain::attendance::check_in::Operator {
    operator_of(&req.actor)
}

pub fn operator_of(actor: &crate::context::Actor) -> domain::attendance::check_in::Operator {
    let role = actor.role;
    domain::attendance::check_in::Operator {
        office: role.is_office(),
        teacher: role == Role::Teacher,
        grant: !matches!(role, Role::Student | Role::Guardian)
            && actor.has_permission(Permission::CardScanning),
    }
}

/// The school's scanning switch (020 FR-004).
pub async fn scan_enabled(req: &Request<'_>) -> crate::Result<bool> {
    let rows = req.tx.query_typed(
        "SELECT self_check_in FROM attendance_settings WHERE school_id = (SELECT app.current_school_id())",
        &[],
    ).await?;
    Ok(rows
        .first()
        .map(|r| r.try_get(0))
        .transpose()?
        .unwrap_or(false))
}

/// The scheduled registers of the pupil on the school's date, with the replay check and the settings:
/// one round trip (research R6). Registers come from `app.expected_registers` (mode, anchor and due time),
/// plus the day's cancelled sessions so a known closed target can be told from no target. Rows exist even
/// when the pupil has no register or the card names no pupil, so the replay is always seen.
const RESOLVE: &str = "\
WITH base AS ( \
    SELECT settings.self_check_in, settings.check_in_lead_minutes, settings.arrival_notifications, sc.timezone, \
           ($4::timestamptz AT TIME ZONE sc.timezone)::date AS today, \
           st.id AS student_id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin) AS student_name \
      FROM attendance_settings settings \
      JOIN schools sc ON sc.id = settings.school_id \
      LEFT JOIN students st ON st.school_id = settings.school_id AND st.id = $3 AND st.status = 'enrolled' \
      LEFT JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
     WHERE settings.school_id = (SELECT app.current_school_id())), \
att AS ( \
    SELECT a.request_hash, a.outcome::text AS outcome, a.session_id, \
           g.label AS group_label, rm.name AS room_name, \
           (s.session_date + s.start_time) AT TIME ZONE b.timezone AS starts_at, \
           (s.session_date + s.end_time) AT TIME ZONE b.timezone AS ends_at \
      FROM check_in_attempts a \
      CROSS JOIN base b \
      LEFT JOIN sessions s ON s.school_id = a.school_id AND s.id = a.session_id \
      LEFT JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
      LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
     WHERE a.school_id = (SELECT app.current_school_id()) AND a.scan_id = $1), \
day AS ( \
    SELECT s.id AS session_id, s.group_id, s.session_date, s.start_time, s.end_time, s.room_id, \
           (s.status = 'cancelled') AS cancelled, e.scope::text AS scope, e.due_at \
      FROM base b \
      JOIN app.expected_registers(b.today, b.today + 1) e ON b.student_id IS NOT NULL \
      JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.id = e.session_id \
                     AND s.status IN ('scheduled', 'changed') \
    UNION ALL \
    SELECT s.id, s.group_id, s.session_date, s.start_time, s.end_time, s.room_id, true, \
           CASE app.mode_on(s.school_id, s.session_date) WHEN 'daily' THEN 'day' ELSE 'session' END, \
           (s.session_date + s.end_time) AT TIME ZONE b.timezone \
      FROM base b \
      JOIN sessions s ON s.school_id = (SELECT app.current_school_id()) AND s.session_date = b.today \
                     AND s.status = 'cancelled' AND b.student_id IS NOT NULL), \
cand AS ( \
    SELECT d.session_id, g.label AS group_label, rm.name AS room_name, d.cancelled, d.scope, d.due_at, \
           (d.session_date + d.start_time) AT TIME ZONE b.timezone AS starts_at, \
           (d.session_date + d.end_time) AT TIME ZONE b.timezone AS ends_at, \
           (r.status = 'submitted') AS submitted, \
           coalesce(nullif(btrim(tp.name_ar), ''), tp.name_latin) AS teacher_name, \
           coalesce(ts.person_id = $5, false) AS taught \
      FROM day d \
      CROSS JOIN base b \
      JOIN group_enrolments ge ON ge.school_id = (SELECT app.current_school_id()) AND ge.group_id = d.group_id \
                              AND ge.student_id = b.student_id \
                              AND ge.starts_on <= d.session_date AND (ge.ends_on IS NULL OR d.session_date < ge.ends_on) \
      JOIN groups g ON g.school_id = ge.school_id AND g.id = d.group_id \
      LEFT JOIN rooms rm ON rm.school_id = g.school_id AND rm.id = d.room_id \
      LEFT JOIN registers r ON r.school_id = g.school_id AND r.session_id = d.session_id \
      LEFT JOIN app.session_teacher_of_record sor ON sor.school_id = g.school_id AND sor.session_id = d.session_id \
      LEFT JOIN staff ts ON ts.school_id = sor.school_id AND ts.id = sor.staff_id \
      LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id) \
SELECT b.self_check_in, b.check_in_lead_minutes, b.student_id, b.student_name, \
       sha256($2), att.request_hash, att.outcome, att.session_id, att.group_label, att.room_name, att.starts_at, att.ends_at, \
       c.session_id, c.group_label, c.room_name, c.cancelled, c.scope, c.due_at, c.starts_at, c.ends_at, c.submitted, \
       c.teacher_name, c.taught \
  FROM base b \
  LEFT JOIN att ON true \
  LEFT JOIN cand c ON true \
 ORDER BY c.starts_at, c.session_id";

/// Resolves a student card at the entrance and, when it names exactly one register the operator may scan
/// into, records it through the same write as a scoped scan.
pub async fn entrance(req: &Request<'_>, e: &Entrance<'_>) -> Result<EntranceReceipt, Refusal> {
    use domain::attendance::check_in::{Resolution, resolve};

    let membership = req.actor.membership_id;
    let op = operator(req);
    let chosen_text = e.chosen.map(|id| id.to_string()).unwrap_or_default();
    let canonical = format!("entrance\n{membership}\n{chosen_text}\n{}", e.code_text).into_bytes();
    let rows = req
        .tx
        .query_typed(
            RESOLVE,
            &[
                (&e.scan_id, Type::UUID),
                (&canonical, Type::BYTEA),
                (&e.student, Type::UUID),
                (&e.now, Type::TIMESTAMPTZ),
                (&req.actor.person_id, Type::UUID),
            ],
        )
        .await?;
    let first = &rows[0];
    let switch: bool = first.try_get(0)?;
    let lead: i16 = first.try_get(1)?;
    let student: Option<Uuid> = first.try_get(2)?;
    let name: Option<String> = first.try_get(3)?;
    let hash: Vec<u8> = first.try_get(4)?;

    if let Some(stored) = first.try_get::<_, Option<Vec<u8>>>(5)? {
        if stored != hash {
            return Err(Refusal::ScanIdReused);
        }
        let outcome: String = first.try_get(6)?;
        let target = match (
            first.try_get::<_, Option<Uuid>>(7)?,
            first.try_get::<_, Option<String>>(8)?,
        ) {
            (Some(session_id), Some(group)) => Some(Place {
                session_id,
                group,
                teacher: None,
                room: first.try_get(9)?,
                starts_at: first.try_get(10)?,
                ends_at: first.try_get(11)?,
            }),
            _ => None,
        };
        let mut out = entrance_receipt(outcome, name, target, None);
        // A replayed choice shows the choices as they are now; it writes nothing.
        if matches!(out.outcome.as_str(), "choose" | "stale_choice") {
            let (candidates, places) = candidates_of(&rows)?;
            let idx = eligible_indexes(&candidates, op, e.now, lead);
            out.choices = idx.iter().map(|&i| places[i].clone()).collect();
            out.student_name = op
                .sees_name(&candidates, &idx)
                .then(|| name_of(&rows))
                .flatten();
        }
        return Ok(out);
    }

    let log = |outcome: &'static str, student: Option<Uuid>| {
        log_attempt(req, e, student, None, None, outcome, &hash)
    };
    if !op.authorised() {
        log("not_authorised", None).await?;
        return Ok(entrance_receipt("not_authorised".into(), None, None, None));
    }
    if !e.available || !switch {
        log("disabled", None).await?;
        return Ok(entrance_receipt("disabled".into(), None, None, None));
    }
    let Some(student) = student else {
        log("invalid", None).await?;
        return Ok(entrance_receipt("invalid".into(), None, None, None));
    };

    let (candidates, places) = candidates_of(&rows)?;
    match resolve(op, &candidates, e.chosen, lead as u8, e.now) {
        Resolution::Target(i) => {
            let place = places[i].clone();
            let scan = Scan {
                scan_id: e.scan_id,
                session_id: place.session_id,
                code_text: e.code_text,
                student: Some(student),
                available: e.available,
                now: e.now,
                register_id: e.register_id,
                mark_id: e.mark_id,
                attempt_id: e.attempt_id,
                outbox_id: e.outbox_id,
            };
            let r = record(
                req,
                &scan,
                Kind::Entrance {
                    any_register: op.office || op.grant,
                    chosen: e.chosen,
                },
            )
            .await?;
            Ok(entrance_receipt(
                r.outcome,
                r.student_name,
                Some(place),
                r.outbox_id,
            ))
        }
        Resolution::Choose(idx) | Resolution::StaleChoice(idx) => {
            let stale = e.chosen.is_some();
            let outcome = if stale { "stale_choice" } else { "choose" };
            log(outcome, Some(student)).await?;
            let shown = op.sees_name(&candidates, &idx);
            let mut out = entrance_receipt(outcome.into(), name.filter(|_| shown), None, None);
            out.choices = idx.iter().map(|&i| places[i].clone()).collect();
            Ok(out)
        }
        Resolution::Closed => {
            log("closed", Some(student)).await?;
            Ok(entrance_receipt("closed".into(), None, None, None))
        }
        Resolution::NoSession => {
            log("no_session", Some(student)).await?;
            Ok(entrance_receipt("no_session".into(), None, None, None))
        }
    }
}

fn name_of(rows: &[tokio_postgres::Row]) -> Option<String> {
    rows.first()
        .and_then(|r| r.try_get::<_, Option<String>>(3).ok().flatten())
}

fn eligible_indexes(
    candidates: &[domain::attendance::check_in::Candidate],
    op: domain::attendance::check_in::Operator,
    now: DateTime<Utc>,
    lead: i16,
) -> Vec<usize> {
    use domain::attendance::check_in::Resolution;
    // Resolving without a choice lists the eligible registers when there are several; a single one or
    // none is listed through the same call so a replayed choice sees the present state.
    match domain::attendance::check_in::resolve(op, candidates, None, lead as u8, now) {
        Resolution::Choose(idx) | Resolution::StaleChoice(idx) => idx,
        Resolution::Target(i) => vec![i],
        Resolution::Closed | Resolution::NoSession => Vec::new(),
    }
}

fn candidates_of(
    rows: &[tokio_postgres::Row],
) -> Result<(Vec<domain::attendance::check_in::Candidate>, Vec<Place>), tokio_postgres::Error> {
    let mut candidates = Vec::new();
    let mut places = Vec::new();
    for row in rows {
        let Some(session_id) = row.try_get::<_, Option<Uuid>>(12)? else {
            continue;
        };
        let scope: String = row.try_get(16)?;
        candidates.push(domain::attendance::check_in::Candidate {
            session_id,
            starts_at: row.try_get(18)?,
            ends_at: row.try_get(19)?,
            due_at: row.try_get(17)?,
            day_scope: scope == "day",
            cancelled: row.try_get(15)?,
            submitted: row.try_get::<_, Option<bool>>(20)?.unwrap_or(false),
            taught: row.try_get(22)?,
        });
        places.push(Place {
            session_id,
            group: row.try_get(13)?,
            teacher: row.try_get(21)?,
            room: row.try_get(14)?,
            starts_at: row.try_get(18)?,
            ends_at: row.try_get(19)?,
        });
    }
    Ok((candidates, places))
}

fn entrance_receipt(
    outcome: String,
    name: Option<String>,
    target: Option<Place>,
    outbox_id: Option<Uuid>,
) -> EntranceReceipt {
    // Race outcomes of the shared write answer in the entrance vocabulary.
    let outcome = match outcome.as_str() {
        "not_on_roster" | "expired" | "not_in_charge" => "no_session".to_string(),
        _ => outcome,
    };
    let shown = matches!(
        outcome.as_str(),
        "accepted" | "already_recorded" | "already_taken"
    );
    EntranceReceipt {
        student_name: name
            .filter(|_| shown || matches!(outcome.as_str(), "choose" | "stale_choice")),
        target: target.filter(|_| shown),
        choices: Vec::new(),
        outbox_id,
        outcome,
    }
}

async fn log_attempt(
    req: &Request<'_>,
    e: &Entrance<'_>,
    student: Option<Uuid>,
    session: Option<Uuid>,
    register: Option<Uuid>,
    outcome: &str,
    hash: &[u8],
) -> Result<(), Refusal> {
    let membership = req.actor.membership_id;
    let logged = req.tx.execute_typed(
        "INSERT INTO check_in_attempts (id, school_id, scan_id, membership_id, student_id, session_id, register_id, \
                code_kind, scanned_at, received_at, outcome, request_hash, context) \
         VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, 'card', $7, $7, $8::text::check_in_outcome, $9, 'entrance') \
         ON CONFLICT (school_id, scan_id) DO NOTHING",
        &[(&e.attempt_id, Type::UUID), (&e.scan_id, Type::UUID), (&membership, Type::UUID), (&student, Type::UUID),
          (&session, Type::UUID), (&register, Type::UUID), (&e.now, Type::TIMESTAMPTZ), (&outcome, Type::TEXT),
          (&hash, Type::BYTEA)],
    ).await?;
    if logged == 0 {
        return Err(Refusal::ScanIdReused);
    }
    Ok(())
}

pub struct RecentItem {
    pub student_name: String,
    pub group: String,
    pub operator: String,
    pub at: DateTime<Utc>,
    pub session_id: Option<Uuid>,
}

pub struct Recent {
    pub count: i64,
    pub items: Vec<RecentItem>,
}

pub enum RecentScope {
    /// Today's accepted entrance scans the operator may see.
    Entrance,
    /// One register (named by its session): accepted scans of any origin.
    Register(Uuid),
}

/// Who recorded a scanned mark, when and where: the operator's name, the scan time and `entrance` or `session`.
pub struct ScanOrigin {
    pub operator: String,
    pub at: DateTime<Utc>,
    pub context: String,
}

/// The accepted scan behind each scanned mark of a register (027 FR-013), newest per pupil. Only the office reads
/// it: the register page that shows attribution is the office's.
pub async fn register_origins(
    req: &Request<'_>,
    session_id: Uuid,
) -> crate::Result<std::collections::HashMap<Uuid, ScanOrigin>> {
    if !req.actor.role.is_office() {
        return Ok(Default::default());
    }
    let rows = req.tx.query_typed(
        "SELECT DISTINCT ON (a.student_id) a.student_id, coalesce(nullif(btrim(op.name_ar), ''), op.name_latin), a.received_at, a.context::text \
           FROM check_in_attempts a \
           JOIN memberships mm ON mm.school_id = a.school_id AND mm.id = a.membership_id \
           JOIN persons op ON op.school_id = mm.school_id AND op.id = mm.person_id \
          WHERE a.school_id = (SELECT app.current_school_id()) AND a.session_id = $1 AND a.outcome = 'accepted' \
          ORDER BY a.student_id, a.received_at DESC, a.id DESC",
        &[(&session_id, Type::UUID)],
    ).await?;
    rows.iter()
        .map(|r| {
            Ok((
                r.try_get(0)?,
                ScanOrigin {
                    operator: r.try_get(1)?,
                    at: r.try_get(2)?,
                    context: r.try_get(3)?,
                },
            ))
        })
        .collect()
}

/// Newest-first accepted scans (FR-023). `None` when the register is not readable by the caller.
pub async fn recent(
    req: &Request<'_>,
    scope: RecentScope,
    limit: i64,
    now: DateTime<Utc>,
) -> crate::Result<Option<Recent>> {
    let op = operator(req);
    let session = match scope {
        RecentScope::Entrance => None,
        RecentScope::Register(id) => Some(id),
    };
    if session.is_some() && !register_readable(req, op, session).await? {
        return Ok(None);
    }
    let rows = req.tx.query_typed(
        "SELECT count(*) OVER (), coalesce(nullif(btrim(sp.name_ar), ''), sp.name_latin), g.label, \
                coalesce(nullif(btrim(op.name_ar), ''), op.name_latin), a.received_at, \
                CASE WHEN $3 OR mine.taught THEN a.session_id END \
           FROM check_in_attempts a \
           JOIN schools sc ON sc.id = a.school_id \
           JOIN sessions s ON s.school_id = a.school_id AND s.id = a.session_id \
           JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
           JOIN students st ON st.school_id = a.school_id AND st.id = a.student_id \
           JOIN persons sp ON sp.school_id = st.school_id AND sp.id = st.person_id \
           JOIN memberships mm ON mm.school_id = a.school_id AND mm.id = a.membership_id \
           JOIN persons op ON op.school_id = mm.school_id AND op.id = mm.person_id \
           CROSS JOIN LATERAL ( \
               SELECT EXISTS (SELECT 1 FROM app.session_teacher_of_record sor \
                                JOIN staff t ON t.school_id = sor.school_id AND t.id = sor.staff_id \
                               WHERE sor.school_id = s.school_id AND sor.session_id = s.id AND t.person_id = $5) AS taught) mine \
          WHERE a.school_id = (SELECT app.current_school_id()) AND a.outcome = 'accepted' \
            AND (CASE WHEN $4::uuid IS NULL \
                      THEN a.context = 'entrance' \
                           AND a.received_at >= ((($1::timestamptz AT TIME ZONE sc.timezone)::date)::timestamp AT TIME ZONE sc.timezone) \
                           AND ($3 OR $6 OR mine.taught) \
                      ELSE a.session_id = $4 END) \
          ORDER BY a.received_at DESC, a.id DESC LIMIT $2",
        &[(&now, Type::TIMESTAMPTZ), (&limit, Type::INT8), (&op.office, Type::BOOL), (&session, Type::UUID),
          (&req.actor.person_id, Type::UUID), (&op.grant, Type::BOOL)],
    ).await?;
    let count = rows
        .first()
        .map(|r| r.try_get::<_, i64>(0))
        .transpose()?
        .unwrap_or(0);
    let items = rows
        .iter()
        .map(|r| {
            Ok(RecentItem {
                student_name: r.try_get(1)?,
                group: r.try_get(2)?,
                operator: r.try_get(3)?,
                at: r.try_get(4)?,
                session_id: r.try_get(5)?,
            })
        })
        .collect::<crate::Result<Vec<_>>>()?;
    Ok(Some(Recent { count, items }))
}

async fn register_readable(
    req: &Request<'_>,
    op: domain::attendance::check_in::Operator,
    session: Option<Uuid>,
) -> crate::Result<bool> {
    if op.office {
        let rows = req.tx.query_typed(
            "SELECT 1 FROM sessions WHERE school_id = (SELECT app.current_school_id()) AND id = $1 AND status <> 'withdrawn'",
            &[(&session, Type::UUID)],
        ).await?;
        return Ok(!rows.is_empty());
    }
    let rows = req.tx.query_typed(
        "SELECT 1 FROM sessions s \
          WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.status <> 'withdrawn' \
            AND (EXISTS (SELECT 1 FROM app.session_teacher_of_record sor JOIN staff t ON t.school_id = sor.school_id AND t.id = sor.staff_id \
                          WHERE sor.school_id = s.school_id AND sor.session_id = s.id AND t.person_id = $2) \
              OR EXISTS (SELECT 1 FROM staff t JOIN teaching_assignments ta ON ta.school_id = t.school_id AND ta.staff_id = t.id \
                          WHERE t.school_id = s.school_id AND t.person_id = $2 AND ta.group_id = s.group_id \
                            AND ta.starts_on <= s.session_date AND (ta.ends_on IS NULL OR s.session_date < ta.ends_on)))",
        &[(&session, Type::UUID), (&req.actor.person_id, Type::UUID)],
    ).await?;
    Ok(op.teacher && !rows.is_empty())
}

/// What the scoped scanner of one register shows: the register's identity and whether it takes scans now.
pub struct SessionScan {
    pub place: Place,
    pub session_date: chrono::NaiveDate,
    /// Whether a scan is accepted now (020 FR-005 window, the school's switch, not submitted or cancelled).
    pub open: bool,
    /// When the scan window opens (the lead minutes before the start).
    pub opens_at: DateTime<Utc>,
    pub cancelled: bool,
    pub submitted: bool,
    /// When the scan window ends (the later of the end and the cutoff in a daily register).
    pub closes_at: DateTime<Utc>,
}

/// The register a caller may scan into, or `None` when they may not: the office, or the teacher of record
/// (planned or cover). The same authority the scan itself checks, so the page and the write agree.
pub async fn session_scan(
    req: &Request<'_>,
    session_id: Uuid,
    now: DateTime<Utc>,
) -> crate::Result<Option<SessionScan>> {
    let ctx =
        match registers::load_context(&req.tx, req.actor.membership_id, session_id, now, false)
            .await
        {
            Ok(ctx) => ctx,
            Err(RegisterRefusal::NotFound) => return Ok(None),
            Err(RegisterRefusal::Db(e)) => return Err(e),
            Err(_) => return Ok(None),
        };
    let allowed =
        req.actor.role.is_office() || (req.actor.role == Role::Teacher && ctx.is_teacher_of_record);
    // In a daily register only the anchor session is scanned (the others answer `closed`).
    let anchored = !matches!(
        registers::check_session_openable(&ctx),
        Err(RegisterRefusal::NoRegisterForSession(_))
    );
    if !allowed || !anchored {
        return Ok(None);
    }
    let day = ctx.scope == domain::attendance::Scope::Day;
    Ok(Some(SessionScan {
        place: Place {
            session_id,
            group: ctx.session.group_label.clone(),
            teacher: None,
            room: ctx.session.room_name.clone(),
            starts_at: ctx.starts_at,
            ends_at: ctx.ends_at,
        },
        session_date: ctx.session.session_date,
        open: ctx.card_scan_open(now),
        opens_at: ctx.starts_at - chrono::Duration::minutes(i64::from(ctx.check_in_lead_minutes)),
        cancelled: ctx.session.status == "cancelled",
        submitted: ctx.register_status == Some(domain::attendance::RegisterStatus::Submitted),
        closes_at: if day {
            ctx.due_at.max(ctx.ends_at)
        } else {
            ctx.ends_at
        },
    }))
}

/// How many of a session's pupils have a mark, and how many are enrolled (the class scanner's progress line).
pub async fn session_progress(req: &Request<'_>, session_id: Uuid) -> crate::Result<(i64, i64)> {
    let row = req
        .tx
        .query_one(
            "SELECT (SELECT count(DISTINCT m.student_id) FROM attendance_marks m JOIN registers r ON r.id = m.register_id \
                      WHERE r.session_id = s.id AND m.mark IS NOT NULL), \
                    (SELECT count(*) FROM group_enrolments ge WHERE ge.group_id = s.group_id AND ge.starts_on <= s.session_date \
                        AND (ge.ends_on IS NULL OR s.session_date < ge.ends_on)) \
               FROM sessions s WHERE s.id = $1",
            &[&session_id],
        )
        .await?;
    Ok((row.get(0), row.get(1)))
}
