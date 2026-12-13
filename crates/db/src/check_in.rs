//! Attendance card scans (020 FR-001–FR-014).

use chrono::{DateTime, Utc};
use domain::{Role, attendance::check_in::Outcome, events::Event};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::outbox::{self, NewRow as OutboxNewRow};
use crate::registers::{self, Refusal as RegisterRefusal};
use crate::Error;

/// Resolves only the active pupil's own card, in the verified school.
pub async fn own_card(req: &Request<'_>) -> crate::Result<Option<(Uuid, Option<String>, Option<String>)>> {
    let rows = req.tx.query_typed(
        "SELECT st.id, p.name_ar, p.name_latin FROM students st \
           JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
           JOIN attendance_settings settings ON settings.school_id = st.school_id \
          WHERE st.school_id = (SELECT app.current_school_id()) \
            AND st.person_id = (SELECT app.current_person_id()) \
            AND st.status = 'enrolled' AND settings.self_check_in",
        &[],
    ).await?;
    rows.first().map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?))).transpose()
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

pub async fn scan(req: &Request<'_>, s: &Scan<'_>) -> Result<Receipt, Refusal> {
    let membership = req.actor.membership_id;
    let office = req.actor.role.is_office();
    if !office && req.actor.role != Role::Teacher {
        return Err(Refusal::Register(RegisterRefusal::Forbidden));
    }

    // Take the same session row lock as manual marking and submission before reading the draft.
    let locked = req.tx.query_typed(
        "SELECT id FROM sessions WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
        &[(&s.session_id, Type::UUID)],
    ).await?;
    if locked.is_empty() {
        return Err(Refusal::Register(RegisterRefusal::NotFound));
    }
    let ctx = registers::load_context(&req.tx, membership, s.session_id, s.now, false)
        .await.map_err(Refusal::Register)?;
    if !office && !ctx.is_teacher_of_record {
        let refusal = if ctx.had_ended_cover { RegisterRefusal::CoverAccessEnded } else { RegisterRefusal::Forbidden };
        return Err(Refusal::Register(refusal));
    }

    let canonical = format!("card\n{membership}\n{}\n{}", s.session_id, s.code_text).into_bytes();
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
                code_kind, scanned_at, received_at, outcome, request_hash) \
         VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, $6, 'card', $7, $7, $8::text::check_in_outcome, $9) \
         ON CONFLICT (school_id, scan_id) DO NOTHING",
        &[(&s.attempt_id, Type::UUID), (&s.scan_id, Type::UUID), (&membership, Type::UUID),
          (&student, Type::UUID), (&s.session_id, Type::UUID), (&register_id, Type::UUID),
          (&s.now, Type::TIMESTAMPTZ), (&text, Type::TEXT), (&hash, Type::BYTEA), (&mark_id, Type::UUID)],
    ).await?;
    if logged == 0 {
        // A concurrent request for another session claimed this ID. Reject and roll back the mark.
        return Err(Refusal::ScanIdReused);
    }

    let mut event = None;
    if outcome == Outcome::Accepted && row.try_get::<_, bool>(6)?
        && let (Some(register), Some(student)) = (register_id, student)
    {
        let arrival = Event::attendance_arrived(register, student);
        event = outbox::write(&req.tx, &[OutboxNewRow::new(s.outbox_id, arrival)])
            .await.map_err(|e| Refusal::Register(RegisterRefusal::Db(e)))?.first().map(|w| w.id);
    }
    Ok(receipt(text.into(), name, event))
}

fn receipt(outcome: String, name: Option<String>, outbox_id: Option<Uuid>) -> Receipt {
    let student_name = if matches!(outcome.as_str(), "accepted" | "already_recorded" | "already_taken") { name } else { None };
    Receipt { outcome, student_name, outbox_id }
}
