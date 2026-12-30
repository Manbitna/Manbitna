//! Guardian links (feature 002; data-model.md Guardian link): effective-dated periods.
//!
//! One row is one **period** in which a guardian's relationship to a student had one fixed set of
//! values (research R2). The flags of a period never change in place: a change closes the row and
//! inserts the next one, so "payer on date D" is a query. Ranges are half-open and a period
//! replaced on the day it began is closed empty (`ends_on = starts_on`), never edited or deleted.
//!
//! This module has [`add`] (a new link for an existing student, user story 1) and the period
//! replacement it uses to renumber priorities ([`replace_for_priority`]); the change, end and
//! reorder operations of user story 4 extend it.
//!
//! "Current" is always evaluated with the school-local date the caller passes, never the database
//! clock.

use chrono::NaiveDate;
use domain::students::{self, LinkError, Period, Ranked, Relationship, StoredPeriod, StudentStatus, VerificationDocument};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit_many, validate_many};
use crate::context::Actor;
use crate::guardians::{DeskVerification, GuardianSource, LinkSettings, ResolveError, phone_matches, resolve};
use crate::students::{Confirmations, Findings};
use crate::{Error, Result};

/// Why the first period of a link exists, for a guardian added to an existing student.
pub const REASON_ADDED: &str = "added";
/// Why a period was replaced by one with another priority.
pub const REASON_REORDER: &str = "reorder";

/// A link to add to an existing student.
#[derive(Clone, Debug)]
pub struct AddLink<'a> {
    pub student_id: Uuid,
    pub source: GuardianSource<'a>,
    pub link: LinkSettings,
    /// Defaults to today; may be earlier only for the first period of the link.
    pub starts_on: Option<NaiveDate>,
    pub verification: Option<DeskVerification>,
    /// The school-local date of the request.
    pub today: NaiveDate,
}

/// What [`add`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub link_id: Uuid,
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub new_guardian: bool,
    /// The priority the link got after renumbering.
    pub priority: i16,
    /// `email_in_use`, `phone_unchanged`.
    pub warnings: Vec<&'static str>,
}

/// Why nothing was added.
#[derive(Debug)]
pub enum AddError {
    /// No such student in this school (404).
    StudentNotFound,
    NoSuchGuardian,
    NoSuchPerson,
    /// The guardian already has a link to the student that overlaps (`link_overlap`).
    Overlap,
    /// A date the rules refuse (`starts_on`).
    Date(LinkError),
    /// `self` for someone who is not the student (`self_link_invalid`).
    SelfLinkInvalid,
    /// A number already registered to another guardian: confirm `shared_phone` (409).
    Conflict(Findings),
    Db(Error),
}

impl From<Error> for AddError {
    fn from(e: Error) -> Self {
        AddError::Db(e)
    }
}

impl From<tokio_postgres::Error> for AddError {
    fn from(e: tokio_postgres::Error) -> Self {
        AddError::Db(Error::Postgres(e))
    }
}

/// A current link as the renumbering needs it in full, to copy it into its next period.
#[derive(Clone, Debug)]
pub struct CurrentLink {
    pub id: Uuid,
    pub guardian_id: Uuid,
    pub relationship: String,
    pub priority: i16,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    pub starts_on: NaiveDate,
    pub verified_at: Option<chrono::DateTime<chrono::Utc>>,
    pub verified_by: Option<Uuid>,
    pub verification_document: Option<String>,
    /// A scheduled end: the period is current today and ends on this later date.
    pub ends_on: Option<NaiveDate>,
    pub ended_reason: Option<String>,
    pub ended_by: Option<Uuid>,
}

/// The links of a student current on `on`, locked, in priority order.
pub async fn current_links(tx: &impl GenericClient, student_id: Uuid, on: NaiveDate) -> Result<Vec<CurrentLink>> {
    let rows = tx
        .query_typed(
            "SELECT l.id, l.guardian_id, l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer, \
                    l.starts_on, l.verified_at, l.verified_by, l.verification_document::text, \
                    l.ends_on, l.ended_reason, l.ended_by \
               FROM public.guardian_links l \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
              ORDER BY l.priority, l.starts_on, l.id \
                FOR UPDATE",
            &[(&student_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(current_link_from_row).collect()
}

fn current_link_from_row(r: &tokio_postgres::Row) -> Result<CurrentLink> {
    Ok(CurrentLink {
        id: r.try_get(0)?,
        guardian_id: r.try_get(1)?,
        relationship: r.try_get(2)?,
        priority: r.try_get(3)?,
        receives_attendance: r.try_get(4)?,
        can_see_charges: r.try_get(5)?,
        is_payer: r.try_get(6)?,
        starts_on: r.try_get(7)?,
        verified_at: r.try_get(8)?,
        verified_by: r.try_get(9)?,
        verification_document: r.try_get(10)?,
        ends_on: r.try_get(11)?,
        ended_reason: r.try_get(12)?,
        ended_by: r.try_get(13)?,
    })

}

/// Replaces a current link by a copy with another priority, from today: the old period is closed
/// at today (empty when it began today) and the next one inserted with the same flags and the same
/// verification stamp (the relationship and the payer did not change, research R4). A scheduled end
/// of the old period moves to the copy, so reordering never cancels it. Both rows keep the actor and
/// the reason.
pub async fn replace_for_priority(
    tx: &impl GenericClient,
    actor: &Actor,
    student_id: Uuid,
    link: &CurrentLink,
    new_priority: i16,
    today: NaiveDate,
    new_id: Uuid,
) -> Result<()> {
    let period = Period { starts_on: link.starts_on, ends_on: None };
    let plan = students::change_period(&period, today, today).map_err(|e| Error::Data(format!("cannot replace the period: {e:?}")))?;
    tx.execute_typed(
        "UPDATE public.guardian_links SET ends_on = $2, ended_reason = $3, ended_by = $4 WHERE id = $1",
        &[(&link.id, Type::UUID), (&plan.close_ends_on, Type::DATE), (&REASON_REORDER, Type::TEXT), (&actor.membership_id, Type::UUID)],
    )
    .await?;
    let starts_on = plan.next_starts_on.unwrap_or(today);
    tx.execute_typed(
        "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by, \
                ends_on, ended_reason, ended_by) \
         VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::verification_document, $15, \
                 $16, $17, $18)",
        &[
            (&new_id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&link.guardian_id, Type::UUID),
            (&student_id, Type::UUID),
            (&link.relationship, Type::TEXT),
            (&new_priority, Type::INT2),
            (&link.receives_attendance, Type::BOOL),
            (&link.can_see_charges, Type::BOOL),
            (&link.is_payer, Type::BOOL),
            (&starts_on, Type::DATE),
            (&REASON_REORDER, Type::TEXT),
            (&link.verified_at, Type::TIMESTAMPTZ),
            (&link.verified_by, Type::UUID),
            (&link.verification_document, Type::TEXT),
            (&actor.membership_id, Type::UUID),
            (&link.ends_on, Type::DATE),
            (&link.ended_reason, Type::TEXT),
            (&link.ended_by, Type::UUID),
        ],
    )
    .await?;
    Ok(())
}

/// Adds a guardian link to an existing student, in the request's transaction.
///
/// The guardian is an existing guardian, a person of the school (a teacher who is a parent) or a
/// new person. Whatever it needs is created first (person, guardian, number), then the link with
/// its priority: the current links are renumbered 1..n, and a link that moves is replaced by the
/// next period (a flag never changes in place). The guardian's identity and, when a number is
/// registered with it, the number are stamped when verified at the desk. Everything is audited in
/// the same transaction.
pub async fn add(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    add: &AddLink<'_>,
    confirmations: &Confirmations,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Added, AddError> {
    let student = tx
        .query_typed(
            "SELECT person_id FROM public.students WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&add.student_id, Type::UUID)],
        )
        .await?;
    let Some(student_row) = student.first() else { return Err(AddError::StudentNotFound) };
    let student_person: Uuid = student_row.try_get(0)?;

    let mut taken = Vec::new();
    let r = match resolve(tx, &add.source, &mut taken, new_id).await? {
        Ok(r) => r,
        Err(ResolveError::NoSuchGuardian) => return Err(AddError::NoSuchGuardian),
        Err(ResolveError::NoSuchPerson) => return Err(AddError::NoSuchPerson),
    };
    students::check_self_link(add.link.relationship, r.person_id, student_person).map_err(|_| AddError::SelfLinkInvalid)?;
    let mut warnings: Vec<&'static str> = Vec::new();
    if r.email_dropped {
        warnings.push("email_in_use");
    }

    // The earlier periods of this guardian and this student decide the dates.
    let earlier = tx
        .query_typed(
            "SELECT starts_on, ends_on FROM public.guardian_links \
              WHERE school_id = (SELECT app.current_school_id()) AND guardian_id = $1 AND student_id = $2",
            &[(&r.guardian_id, Type::UUID), (&add.student_id, Type::UUID)],
        )
        .await?;
    let starts_on = students::add_period(add.starts_on, add.today, earlier.is_empty()).map_err(AddError::Date)?;
    for row in &earlier {
        let existing = Period { starts_on: row.try_get(0)?, ends_on: row.try_get(1)? };
        // Overlaps [starts_on, infinity): open, or ending after the new start (an empty one never).
        if !existing.is_empty() && existing.ends_on.is_none_or(|end| end > starts_on) {
            return Err(AddError::Overlap);
        }
    }

    // A number is registered only to a person with no current number.
    let mut register_number: Option<&str> = None;
    if let Some(number) = r.phone_e164.as_deref() {
        let has_current = if r.new_person {
            false
        } else {
            !tx
                .query_typed(
                    "SELECT 1 FROM public.contact_numbers WHERE school_id = (SELECT app.current_school_id()) \
                        AND person_id = $1 AND ends_on IS NULL",
                    &[(&r.person_id, Type::UUID)],
                )
                .await?
                .is_empty()
        };
        if has_current {
            warnings.push("phone_unchanged");
        } else {
            if !confirmations.shared_phone {
                let matches = phone_matches(tx, number, Some(r.person_id), add.today).await?;
                if !matches.is_empty() {
                    return Err(AddError::Conflict(Findings { duplicates: Vec::new(), phones: matches }));
                }
            }
            register_number = Some(number);
        }
    }

    let mut events: Vec<AuditEvent> = Vec::new();
    if r.new_person {
        crate::persons::insert_person(
            tx,
            actor.school_id,
            &crate::persons::NewPerson {
                id: r.person_id,
                name_ar: r.name_ar.as_deref(),
                name_latin: r.name_latin.as_deref(),
                email: r.email.as_deref(),
            },
        )
        .await?;
    }
    if r.new_guardian {
        tx.execute_typed(
            "INSERT INTO public.guardians (id, school_id, person_id, contact_language, created_by) \
             VALUES ($1, $2, $3, $4::text::contact_language, $5)",
            &[
                (&r.guardian_id, Type::UUID),
                (&actor.school_id, Type::UUID),
                (&r.person_id, Type::UUID),
                (&r.contact_language.as_str(), Type::TEXT),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await?;
        events.push(
            AuditEvent::new(actions::GUARDIAN_CREATED, "guardian", r.guardian_id)
                .change("contact_language", Value::Null, json!(r.contact_language.as_str()))
                .change("student_id", Value::Null, json!(add.student_id.to_string()))
                .change("has_email", Value::Null, json!(r.email.is_some())),
        );
    }
    let mut number_id = None;
    if let Some(number) = register_number {
        // change_number audits `contact_number.added` with the number as its last four digits.
        let id = new_id();
        crate::numbers::change_number(
            tx,
            actor,
            request_id,
            &crate::numbers::NumberChange { id, person_id: r.person_id, number_e164: number, today: add.today, reason: None },
        )
        .await?;
        number_id = Some(id);
    }

    // The priority: the current links are numbered 1..n; the new one takes its place and those
    // behind it move down by one, each through a new period.
    let current = current_links(tx, add.student_id, add.today).await?;
    let n = current.len();
    let wanted = usize::try_from(add.link.priority.unwrap_or(i16::MAX).max(1)).unwrap_or(1).min(n + 1);
    let link_id = new_id();
    let ranked: Vec<Ranked> = current.iter().map(|l| Ranked { id: l.id, priority: l.priority, starts_on: l.starts_on }).collect();
    let mut sorted: Vec<&CurrentLink> = current.iter().collect();
    sorted.sort_by_key(|l| (l.priority, l.starts_on, l.id));
    let mut placed: Vec<Uuid> = sorted.iter().map(|l| l.id).collect();
    placed.insert(wanted - 1, link_id);
    let mut with_new = ranked.clone();
    with_new.push(Ranked { id: link_id, priority: i16::try_from(wanted).unwrap_or(1), starts_on: add.today });
    for (id, new_priority) in students::renumber(&with_new, &placed) {
        if id == link_id {
            continue;
        }
        if let Some(link) = current.iter().find(|l| l.id == id) {
            let replacement = new_id();
            replace_for_priority(tx, actor, add.student_id, link, new_priority, add.today, replacement).await?;
            events.push(
                AuditEvent::new(actions::GUARDIAN_LINK_REORDERED, "guardian_link", replacement)
                    .reason(REASON_REORDER)
                    .change("priority", json!(link.priority), json!(new_priority))
                    .change("previous_id", Value::Null, json!(link.id.to_string())),
            );
        }
    }

    let doc = add.verification.map(|v| v.document);
    let doc_text = doc.map(VerificationDocument::as_str);
    tx.execute_typed(
        "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by) \
         VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, $11, \
                 CASE WHEN $12::text IS NULL THEN NULL ELSE now() END, CASE WHEN $12::text IS NULL THEN NULL ELSE $13::uuid END, \
                 $12::text::verification_document, $13)",
        &[
            (&link_id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&r.guardian_id, Type::UUID),
            (&add.student_id, Type::UUID),
            (&add.link.relationship.as_str(), Type::TEXT),
            (&i16::try_from(wanted).unwrap_or(1), Type::INT2),
            (&add.link.receives_attendance, Type::BOOL),
            (&add.link.can_see_charges, Type::BOOL),
            (&add.link.is_payer, Type::BOOL),
            (&starts_on, Type::DATE),
            (&REASON_ADDED, Type::TEXT),
            (&doc_text, Type::TEXT),
            (&actor.membership_id, Type::UUID),
        ],
    )
    .await?;
    let wanted_priority = i16::try_from(wanted).unwrap_or(1);
    events.push(
        AuditEvent::new(actions::GUARDIAN_LINK_CREATED, "guardian_link", link_id)
            .change("student_id", Value::Null, json!(add.student_id.to_string()))
            .change("guardian_id", Value::Null, json!(r.guardian_id.to_string()))
            .change("relationship", Value::Null, json!(add.link.relationship.as_str()))
            .change("priority", Value::Null, json!(wanted_priority))
            .change("receives_attendance", Value::Null, json!(add.link.receives_attendance))
            .change("can_see_charges", Value::Null, json!(add.link.can_see_charges))
            .change("is_payer", Value::Null, json!(add.link.is_payer))
            .change("starts_on", Value::Null, json!(starts_on.to_string())),
    );

    // The desk check: the guardian's identity once, and the number when it was registered now.
    if let Some(document) = doc {
        let stamped = if r.new_guardian {
            crate::guardians::stamp_identity(tx, r.guardian_id, actor.membership_id, document).await?
        } else {
            tx.execute_typed(
                "UPDATE public.guardians SET identity_verified_at = now(), identity_verified_by = $2, \
                        identity_verification_document = $3::text::verification_document \
                  WHERE id = $1 AND identity_verified_at IS NULL",
                &[(&r.guardian_id, Type::UUID), (&actor.membership_id, Type::UUID), (&document.as_str(), Type::TEXT)],
            )
            .await?
                == 1
        };
        if stamped {
            events.push(
                AuditEvent::new(actions::GUARDIAN_VERIFIED, "guardian", r.guardian_id).change("document", Value::Null, json!(document.as_str())),
            );
        }
        if let Some(id) = number_id {
            crate::numbers::stamp_verified(tx, id, actor.membership_id, document).await?;
        }
    }

    audit_many(tx, actor, request_id, &events).await?;
    Ok(Added { link_id, guardian_id: r.guardian_id, person_id: r.person_id, new_guardian: r.new_guardian, priority: wanted_priority, warnings })
}

// ---------------------------------------------------------------------------------------------
// Change, end and reorder (user story 4; research R2)

/// What a change edits. `None` keeps the value of the period in force on the date.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinkEdit {
    pub relationship: Option<Relationship>,
    /// A new place in the contact order, from today only.
    pub priority: Option<i16>,
    pub receives_attendance: Option<bool>,
    pub can_see_charges: Option<bool>,
    pub is_payer: Option<bool>,
}

/// Who pays after the only payer leaves (FR-028).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PayerChoice {
    /// Not said: the operation is refused with [`LinkOpError::NoPayerLeft`] when it matters.
    #[default]
    Ask,
    /// Another current guardian, who also sees charges from that date.
    Guardian(Uuid),
    /// `confirmations.leave_without_payer`: nobody is billed.
    Nobody,
}

/// A change of a link from a date.
#[derive(Clone, Debug)]
pub struct ChangeLink<'a> {
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    /// Today or later.
    pub effective_on: NaiveDate,
    pub reason: &'a str,
    pub edit: LinkEdit,
    /// Who pays when this takes the flag from the only payer.
    pub payer: PayerChoice,
    /// The school-local date of the request.
    pub today: NaiveDate,
}

/// An end of a link from a date.
#[derive(Clone, Debug)]
pub struct EndLink<'a> {
    pub student_id: Uuid,
    pub guardian_id: Uuid,
    /// The first day the link no longer applies: today or later.
    pub ends_on: NaiveDate,
    pub reason: &'a str,
    /// `confirmations.leave_without_guardian`.
    pub leave_without_guardian: bool,
    /// Who pays when this ends the link of the only payer.
    pub payer: PayerChoice,
    pub today: NaiveDate,
}

/// Why a change, an end or a reorder wrote nothing.
#[derive(Debug)]
pub enum LinkOpError {
    /// No such student in this school (404).
    StudentNotFound,
    /// The guardian has never been linked to the student (404).
    LinkNotFound,
    /// Every period of the link has ended (`link_ended`).
    NotOpen,
    /// A date the rules refuse (`effective_date_in_past`).
    Date(LinkError),
    /// The reason is shorter than 3 characters.
    ReasonRequired,
    /// Ending the last current guardian of an enrolled minor needs `leave_without_guardian` (409).
    LastGuardian,
    /// Nobody would pay from that date: name a new payer or confirm `leave_without_payer` (409).
    NoPayerLeft,
    /// The new payer is not another guardian linked to the student on that date.
    PayerInvalid,
    /// Every value sent equals the one in force (`nothing_to_change`).
    NothingToChange,
    /// A new place in the order applies from today only (`priority`).
    PriorityNeedsToday,
    /// `guardian_ids` is not the set of the student's current guardians.
    OrderMismatch,
    Db(Error),
}

impl From<Error> for LinkOpError {
    fn from(e: Error) -> Self {
        LinkOpError::Db(e)
    }
}

impl From<tokio_postgres::Error> for LinkOpError {
    fn from(e: tokio_postgres::Error) -> Self {
        LinkOpError::Db(Error::Postgres(e))
    }
}

/// What [`change_from`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    /// The period that starts on the effective date.
    pub link_id: Uuid,
    pub starts_on: NaiveDate,
    pub priority: i16,
    /// A period was replaced on the day it began and is kept as an empty one.
    pub closed_empty: bool,
}

/// What [`end_at`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// The period in force on the date, now closed.
    pub link_id: Uuid,
    pub ends_on: NaiveDate,
    /// The student is now (from that date) without a current guardian, and the office confirmed it.
    pub left_without_guardian: bool,
}

/// What [`reorder`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reordered {
    /// The links that got a new number (each through a new period).
    pub moved: usize,
}

/// A stored period with the values a change copies.
#[derive(Clone, Debug)]
struct Stored {
    id: Uuid,
    starts_on: NaiveDate,
    ends_on: Option<NaiveDate>,
    relationship: String,
    priority: i16,
    receives_attendance: bool,
    can_see_charges: bool,
    is_payer: bool,
    verified_at: Option<chrono::DateTime<chrono::Utc>>,
    verified_by: Option<Uuid>,
    verification_document: Option<String>,
}

fn reason_of(reason: &str) -> std::result::Result<&str, LinkOpError> {
    let reason = reason.trim();
    if reason.chars().count() < 3 { Err(LinkOpError::ReasonRequired) } else { Ok(reason) }
}

/// Locks the student and fetches every period of `(student_id, guardian_id)` (plus the count of
/// other guardians, and of other payers, current on `count_others_on`, when supplied) in one statement.
async fn lock_student_and_periods(
    tx: &impl GenericClient,
    student_id: Uuid,
    guardian_id: Uuid,
    count_others_on: Option<NaiveDate>,
) -> std::result::Result<(String, bool, Vec<Stored>, usize, usize), LinkOpError> {
    let rows = tx
        .query_typed(
            "SELECT s.status::text, s.adult_learner, \
                    coalesce(( \
                        SELECT jsonb_agg(jsonb_build_object( \
                            'id', l.id, 'starts_on', l.starts_on, 'ends_on', l.ends_on, \
                            'relationship', l.relationship::text, 'priority', l.priority, \
                            'receives_attendance', l.receives_attendance, 'can_see_charges', l.can_see_charges, \
                            'is_payer', l.is_payer, 'verified_at', l.verified_at, \
                            'verified_by', l.verified_by, 'verification_document', l.verification_document::text \
                        ) ORDER BY l.starts_on, l.id) \
                        FROM public.guardian_links l \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id AND l.guardian_id = $2 \
                    ), '[]'::jsonb), \
                    CASE WHEN $3::date IS NULL THEN 0::bigint ELSE ( \
                        SELECT count(DISTINCT l.guardian_id) FROM public.guardian_links l \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id AND l.guardian_id <> $2 \
                          AND l.starts_on <= $3 AND (l.ends_on IS NULL OR $3 < l.ends_on)) END, \
                    CASE WHEN $3::date IS NULL THEN 0::bigint ELSE ( \
                        SELECT count(DISTINCT l.guardian_id) FROM public.guardian_links l \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id AND l.guardian_id <> $2 AND l.is_payer \
                          AND l.starts_on <= $3 AND (l.ends_on IS NULL OR $3 < l.ends_on)) END \
               FROM public.students s \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 FOR UPDATE OF s",
            &[(&student_id, Type::UUID), (&guardian_id, Type::UUID), (&count_others_on, Type::DATE)],
        )
        .await?;
    let Some(row) = rows.first() else { return Err(LinkOpError::StudentNotFound) };
    let status: String = row.try_get(0)?;
    let adult: bool = row.try_get(1)?;
    let periods_val: Value = row.try_get(2)?;
    let others = usize::try_from(row.try_get::<_, i64>(3)?).unwrap_or(0);
    let other_payers = usize::try_from(row.try_get::<_, i64>(4)?).unwrap_or(0);
    let mut periods = Vec::new();
    for item in periods_val.as_array().into_iter().flatten() {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| Error::Data("missing period id".into()))?;
        let starts_on = item
            .get("starts_on")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .ok_or_else(|| Error::Data("missing period starts_on".into()))?;
        let ends_on = item
            .get("ends_on")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        let verified_at = item
            .get("verified_at")
            .and_then(Value::as_str)
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&chrono::Utc));
        let verified_by = item.get("verified_by").and_then(Value::as_str).and_then(|s| Uuid::parse_str(s).ok());
        periods.push(Stored {
            id,
            starts_on,
            ends_on,
            relationship: item.get("relationship").and_then(Value::as_str).unwrap_or_default().to_string(),
            priority: item.get("priority").and_then(Value::as_i64).unwrap_or(1) as i16,
            receives_attendance: item.get("receives_attendance").and_then(Value::as_bool).unwrap_or(false),
            can_see_charges: item.get("can_see_charges").and_then(Value::as_bool).unwrap_or(false),
            is_payer: item.get("is_payer").and_then(Value::as_bool).unwrap_or(false),
            verified_at,
            verified_by,
            verification_document: item.get("verification_document").and_then(Value::as_str).map(str::to_string),
        });
    }
    Ok((status, adult, periods, others, other_payers))
}

/// Locks the student and returns `(status, adult_learner)`.
async fn lock_student(tx: &impl GenericClient, student_id: Uuid) -> std::result::Result<(String, bool), LinkOpError> {
    let rows = tx
        .query_typed(
            "SELECT status::text, adult_learner FROM public.students WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else { return Err(LinkOpError::StudentNotFound) };
    Ok((row.try_get(0)?, row.try_get(1)?))
}

fn stored_periods(periods: &[Stored]) -> Vec<StoredPeriod> {
    periods.iter().map(|p| StoredPeriod { id: p.id, starts_on: p.starts_on, ends_on: p.ends_on }).collect()
}

/// Closes the periods of a replacement, in one statement: the one in force ends on the date, a
/// pending one is closed at its own start. Run before the next period is inserted, so the exclusion
/// constraint never sees an overlap.
async fn close_periods(tx: &impl GenericClient, actor: &Actor, close: &[(Uuid, NaiveDate)], reason: &str) -> Result<()> {
    let ids: Vec<Uuid> = close.iter().map(|(id, _)| *id).collect();
    let ends: Vec<NaiveDate> = close.iter().map(|(_, d)| *d).collect();
    tx.execute_typed(
        "UPDATE public.guardian_links l SET ends_on = c.ends_on, ended_reason = $3, ended_by = $4 \
           FROM unnest($1::uuid[], $2::date[]) AS c(id, ends_on) WHERE l.id = c.id",
        &[(&ids, Type::UUID_ARRAY), (&ends, Type::DATE_ARRAY), (&reason, Type::TEXT), (&actor.membership_id, Type::UUID)],
    )
    .await?;
    Ok(())
}

/// Changes a link from a date (data-model.md Guardian link "Operations"): the period in force on the
/// date ends there and the next one starts the same day with the edited values, so there is no gap
/// and no overlap. A period pending after it (an earlier scheduled change) is replaced. A period that
/// began today and is changed today is kept as an empty period. The relationship changing makes the new
/// period unverified; otherwise the desk stamp is copied (research R4), also when the payer changes.
/// Taking the payer flag from the only payer needs [`ChangeLink::payer`] (FR-028).
///
/// A new place in the contact order applies from today only, and renumbers the other current links
/// 1..n through new periods. The audit event `guardian_link.changed` carries the reason, the changed
/// fields and the date.
pub async fn change_from(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    change: &ChangeLink<'_>,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Changed, LinkOpError> {
    let changed = change_one(tx, actor, request_id, change, new_id).await?;
    if change.edit.is_payer == Some(false) {
        hand_payer_to(tx, actor, request_id, (change.student_id, change.guardian_id), change.payer, change.effective_on, change.reason, change.today, new_id).await?;
    }
    Ok(changed)
}

/// Makes the chosen guardian the payer from `on`, and lets them see charges. One who pays already is
/// left alone.
#[allow(clippy::too_many_arguments)]
async fn hand_payer_to(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    (student_id, from): (Uuid, Uuid),
    payer: PayerChoice,
    on: NaiveDate,
    reason: &str,
    today: NaiveDate,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<(), LinkOpError> {
    let PayerChoice::Guardian(guardian_id) = payer else { return Ok(()) };
    if guardian_id == from {
        return Err(LinkOpError::PayerInvalid);
    }
    let edit = LinkEdit { is_payer: Some(true), can_see_charges: Some(true), ..LinkEdit::default() };
    let change = ChangeLink { student_id, guardian_id, effective_on: on, reason, edit, payer: PayerChoice::Ask, today };
    match change_one(tx, actor, request_id, &change, new_id).await {
        Ok(_) | Err(LinkOpError::NothingToChange) => Ok(()),
        Err(LinkOpError::LinkNotFound | LinkOpError::NotOpen) => Err(LinkOpError::PayerInvalid),
        Err(e) => Err(e),
    }
}

async fn change_one(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    change: &ChangeLink<'_>,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Changed, LinkOpError> {
    let reason = reason_of(change.reason)?;
    let (_, _, periods, _, other_payers) = lock_student_and_periods(tx, change.student_id, change.guardian_id, Some(change.effective_on)).await?;
    if periods.is_empty() {
        return Err(LinkOpError::LinkNotFound);
    }
    let replacement = students::replace_from(&stored_periods(&periods), change.effective_on, change.today, true).map_err(|e| match e {
        LinkError::NotOpen => LinkOpError::NotOpen,
        other => LinkOpError::Date(other),
    })?;
    let base = periods.iter().find(|p| p.id == replacement.base).ok_or_else(|| Error::Data("the base period vanished".into()))?.clone();

    let edit = &change.edit;
    let relationship = edit.relationship.map_or_else(|| base.relationship.clone(), |r| r.as_str().to_string());
    let attendance = edit.receives_attendance.unwrap_or(base.receives_attendance);
    let charges = edit.can_see_charges.unwrap_or(base.can_see_charges);
    let payer = edit.is_payer.unwrap_or(base.is_payer);
    let wants_priority = edit.priority.filter(|p| *p != base.priority);
    let unchanged = relationship == base.relationship
        && attendance == base.receives_attendance
        && charges == base.can_see_charges
        && payer == base.is_payer
        && wants_priority.is_none();
    if unchanged {
        return Err(LinkOpError::NothingToChange);
    }
    if wants_priority.is_some() && change.effective_on != change.today {
        return Err(LinkOpError::PriorityNeedsToday);
    }
    if base.is_payer && !payer && other_payers == 0 && change.payer == PayerChoice::Ask {
        return Err(LinkOpError::NoPayerLeft);
    }

    // The contact order: the target takes its place and the others follow, each through a new period.
    let mut moved_others: Vec<(CurrentLink, i16)> = Vec::new();
    let mut priority = base.priority;
    if let Some(wanted) = wants_priority {
        let current = current_links(tx, change.student_id, change.today).await?;
        let mut sorted: Vec<&CurrentLink> = current.iter().collect();
        sorted.sort_by_key(|l| (l.priority, l.starts_on, l.id));
        let mut placed: Vec<Uuid> = sorted.iter().filter(|l| l.guardian_id != change.guardian_id).map(|l| l.id).collect();
        let target = sorted.iter().find(|l| l.guardian_id == change.guardian_id).map(|l| l.id);
        let at = usize::try_from(wanted.max(1)).unwrap_or(1).min(placed.len() + 1) - 1;
        let target_id = target.unwrap_or_else(Uuid::nil);
        placed.insert(at, target_id);
        priority = i16::try_from(at + 1).unwrap_or(1);
        let ranked: Vec<Ranked> = current.iter().map(|l| Ranked { id: l.id, priority: l.priority, starts_on: l.starts_on }).collect();
        for (id, number) in students::renumber(&ranked, &placed) {
            if id != target_id
                && let Some(link) = current.iter().find(|l| l.id == id)
            {
                moved_others.push((link.clone(), number));
            }
        }
    }

    let keep_stamp = relationship == base.relationship;
    let link_id = new_id();
    let starts_on = replacement.next_starts_on.unwrap_or(change.effective_on);
    let (verified_at, verified_by, document) =
        if keep_stamp { (base.verified_at, base.verified_by, base.verification_document.clone()) } else { (None, None, None) };

    let mut events: Vec<AuditEvent> = Vec::new();
    let mut event = AuditEvent::new(actions::GUARDIAN_LINK_CHANGED, "guardian_link", link_id)
        .reason(reason)
        .change("student_id", Value::Null, json!(change.student_id.to_string()))
        .change("guardian_id", Value::Null, json!(change.guardian_id.to_string()))
        .change("previous_id", Value::Null, json!(replacement.base.to_string()))
        .change("effective_on", Value::Null, json!(starts_on.to_string()));
    if relationship != base.relationship {
        event = event.change("relationship", json!(base.relationship), json!(relationship));
    }
    if priority != base.priority {
        event = event.change("priority", json!(base.priority), json!(priority));
    }
    if attendance != base.receives_attendance {
        event = event.change("receives_attendance", json!(base.receives_attendance), json!(attendance));
    }
    if charges != base.can_see_charges {
        event = event.change("can_see_charges", json!(base.can_see_charges), json!(charges));
    }
    if payer != base.is_payer {
        event = event.change("is_payer", json!(base.is_payer), json!(payer));
    }
    events.push(event);

    if moved_others.is_empty() {
        validate_many(&events)?;
        // Close the replaced periods first (the GiST exclusion constraint is non-deferrable),
        // then insert the next period and the audit event in one statement.
        close_periods(tx, actor, &replacement.close, reason).await?;
        tx.execute_typed(
            "WITH ins AS ( \
                INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                        can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by) \
                VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::verification_document, $15) \
                RETURNING id) \
             INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                                              action, entity_type, entity_id, reason, changes, request_id) \
             SELECT $2, 'user'::actor_kind, $16, $15, $17, $18, ins.id, $11, $19, $20 FROM ins",
            &[
                (&link_id, Type::UUID),
                (&actor.school_id, Type::UUID),
                (&change.guardian_id, Type::UUID),
                (&change.student_id, Type::UUID),
                (&relationship, Type::TEXT),
                (&priority, Type::INT2),
                (&attendance, Type::BOOL),
                (&charges, Type::BOOL),
                (&payer, Type::BOOL),
                (&starts_on, Type::DATE),
                (&reason, Type::TEXT),
                (&verified_at, Type::TIMESTAMPTZ),
                (&verified_by, Type::UUID),
                (&document, Type::TEXT),
                (&actor.membership_id, Type::UUID),
                (&actor.account_id, Type::UUID),
                (&events[0].action.as_str(), Type::TEXT),
                (&events[0].entity_type.as_str(), Type::TEXT),
                (&events[0].changes, Type::JSONB),
                (&request_id, Type::UUID),
            ],
        )
        .await?;
    } else {
        close_periods(tx, actor, &replacement.close, reason).await?;
        tx.execute_typed(
            "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                    can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by) \
             VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::verification_document, $15)",
            &[
                (&link_id, Type::UUID),
                (&actor.school_id, Type::UUID),
                (&change.guardian_id, Type::UUID),
                (&change.student_id, Type::UUID),
                (&relationship, Type::TEXT),
                (&priority, Type::INT2),
                (&attendance, Type::BOOL),
                (&charges, Type::BOOL),
                (&payer, Type::BOOL),
                (&starts_on, Type::DATE),
                (&reason, Type::TEXT),
                (&verified_at, Type::TIMESTAMPTZ),
                (&verified_by, Type::UUID),
                (&document, Type::TEXT),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await?;
        for (link, number) in &moved_others {
            let replacement_id = new_id();
            replace_for_priority(tx, actor, change.student_id, link, *number, change.today, replacement_id).await?;
            events.push(
                AuditEvent::new(actions::GUARDIAN_LINK_REORDERED, "guardian_link", replacement_id)
                    .reason(REASON_REORDER)
                    .change("priority", json!(link.priority), json!(number))
                    .change("previous_id", Value::Null, json!(link.id.to_string())),
            );
        }
        audit_many(tx, actor, request_id, &events).await?;
    }
    let closed_empty = replacement.close.iter().any(|(id, ends_on)| periods.iter().any(|p| p.id == *id && p.starts_on == *ends_on));
    Ok(Changed { link_id, starts_on, priority, closed_empty })
}

/// Ends a link from a date: the period in force ends there and a pending one is cancelled. Ending the
/// last current guardian of an enrolled minor asks for `leave_without_guardian`; the student then
/// appears under the attention filter `no_guardian`. Ending the only payer while another guardian stays
/// needs [`EndLink::payer`] (FR-028). The audit event `guardian_link.ended` carries the reason and the date.
pub async fn end_at(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    end: &EndLink<'_>,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Ended, LinkOpError> {
    let reason = reason_of(end.reason)?;
    let (status, adult, periods, others, other_payers) = lock_student_and_periods(tx, end.student_id, end.guardian_id, Some(end.ends_on)).await?;
    if periods.is_empty() {
        return Err(LinkOpError::LinkNotFound);
    }
    let replacement = students::replace_from(&stored_periods(&periods), end.ends_on, end.today, false).map_err(|e| match e {
        LinkError::NotOpen => LinkOpError::NotOpen,
        other => LinkOpError::Date(other),
    })?;
    let current_status = StudentStatus::parse(&status).ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?;
    let leaves = students::ending_leaves_without_guardian(current_status, adult, others + 1);
    if leaves && !end.leave_without_guardian {
        return Err(LinkOpError::LastGuardian);
    }
    let in_force = periods.iter().find(|p| p.id == replacement.base).ok_or_else(|| Error::Data("the base period vanished".into()))?;
    // With nobody left the question is the guardian's, asked just above.
    if in_force.is_payer && others > 0 && other_payers == 0 && end.payer == PayerChoice::Ask && !current_status.is_archived() {
        return Err(LinkOpError::NoPayerLeft);
    }
    let event = AuditEvent::new(actions::GUARDIAN_LINK_ENDED, "guardian_link", in_force.id)
        .reason(reason)
        .change("student_id", Value::Null, json!(end.student_id.to_string()))
        .change("guardian_id", Value::Null, json!(end.guardian_id.to_string()))
        .change("ends_on", Value::Null, json!(end.ends_on.to_string()))
        .change("left_without_guardian", Value::Null, json!(leaves));
    validate_many(std::slice::from_ref(&event))?;
    let ids: Vec<Uuid> = replacement.close.iter().map(|(id, _)| *id).collect();
    let ends: Vec<NaiveDate> = replacement.close.iter().map(|(_, d)| *d).collect();
    tx.execute_typed(
        "WITH closed AS ( \
            UPDATE public.guardian_links l SET ends_on = c.ends_on, ended_reason = $3, ended_by = $4 \
              FROM unnest($1::uuid[], $2::date[]) AS c(id, ends_on) WHERE l.id = c.id \
            RETURNING l.id) \
         INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                                          action, entity_type, entity_id, reason, changes, request_id) \
         SELECT $5, 'user'::actor_kind, $6, $4, $7, $8, $9, $3, $10, $11 \
           WHERE EXISTS (SELECT 1 FROM closed)",
        &[
            (&ids, Type::UUID_ARRAY),
            (&ends, Type::DATE_ARRAY),
            (&reason, Type::TEXT),
            (&actor.membership_id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&actor.account_id, Type::UUID),
            (&event.action.as_str(), Type::TEXT),
            (&event.entity_type.as_str(), Type::TEXT),
            (&event.entity_id, Type::UUID),
            (&event.changes, Type::JSONB),
            (&request_id, Type::UUID),
        ],
    )
    .await?;
    hand_payer_to(tx, actor, request_id, (end.student_id, end.guardian_id), end.payer, end.ends_on, end.reason, end.today, new_id).await?;
    Ok(Ended { link_id: in_force.id, ends_on: end.ends_on, left_without_guardian: leaves })
}

// ---------------------------------------------------------------------------------------------
// Merge a duplicate guardian (FR-026)

/// A duplicate guardian to merge into another, today.
#[derive(Clone, Debug)]
pub struct Merge<'a> {
    pub duplicate_id: Uuid,
    pub keep_id: Uuid,
    pub reason: &'a str,
    /// Whether the duplicate's flags pass to the kept guardian for a pupil both are linked to. `None`
    /// is refused with [`MergeError::FlagsDiffer`] when it matters.
    pub unite_flags: Option<bool>,
    /// A document checked now: the new links and the kept guardian's identity are stamped. Without it
    /// the new links are unverified: notices and messages wait for the desk.
    pub verification: Option<DeskVerification>,
    pub today: NaiveDate,
}

/// Why nothing was merged.
#[derive(Debug)]
pub enum MergeError {
    /// No such duplicate in this school (404).
    NotFound,
    /// The guardian to keep is not one of this school, or was merged itself.
    KeepInvalid,
    /// The duplicate was merged already.
    AlreadyMerged,
    ReasonRequired,
    /// The duplicate, or the kept guardian, is the adult learner of one of the links.
    SelfLink,
    /// A pupil is linked to both with flags the kept guardian lacks: say `unite_flags` (409).
    FlagsDiffer,
    Db(Error),
}

impl From<Error> for MergeError {
    fn from(e: Error) -> Self {
        MergeError::Db(e)
    }
}

impl From<tokio_postgres::Error> for MergeError {
    fn from(e: tokio_postgres::Error) -> Self {
        MergeError::Db(Error::Postgres(e))
    }
}

/// A pupil the duplicate is linked to, as the review shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MergeChild {
    pub student_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub relationship: Relationship,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    /// The kept guardian is linked to the pupil too: only the duplicate's link ends.
    pub shared: bool,
    /// `shared`, and the duplicate has a flag the kept guardian lacks.
    pub flags_differ: bool,
}

/// The pupils whose link moves, in force or pending on `on`, one row per pupil.
pub async fn merge_children(tx: &impl GenericClient, duplicate_id: Uuid, keep_id: Uuid, on: NaiveDate) -> Result<Vec<MergeChild>> {
    let rows = tx
        .query_typed(
            "SELECT d.student_id, p.name_ar, p.name_latin, d.relationship::text, d.receives_attendance, d.can_see_charges, d.is_payer, \
                    k.id IS NOT NULL, \
                    k.id IS NOT NULL AND ((d.receives_attendance AND NOT k.receives_attendance) \
                        OR (d.can_see_charges AND NOT k.can_see_charges) OR (d.is_payer AND NOT k.is_payer)) \
               FROM (SELECT DISTINCT ON (l.student_id) l.* FROM public.guardian_links l \
                      WHERE l.school_id = (SELECT app.current_school_id()) AND l.guardian_id = $1 \
                        AND l.ends_on IS DISTINCT FROM l.starts_on AND (l.ends_on IS NULL OR $3 < l.ends_on) \
                      ORDER BY l.student_id, l.starts_on) d \
               JOIN public.students s ON s.school_id = d.school_id AND s.id = d.student_id \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
               LEFT JOIN LATERAL (SELECT l.* FROM public.guardian_links l \
                      WHERE l.school_id = d.school_id AND l.guardian_id = $2 AND l.student_id = d.student_id \
                        AND l.ends_on IS DISTINCT FROM l.starts_on AND (l.ends_on IS NULL OR $3 < l.ends_on) \
                      ORDER BY l.starts_on LIMIT 1) k ON true \
              ORDER BY p.name_search, d.student_id",
            &[(&duplicate_id, Type::UUID), (&keep_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let relationship: String = r.try_get(3)?;
            Ok(MergeChild {
                student_id: r.try_get(0)?,
                name_ar: r.try_get(1)?,
                name_latin: r.try_get(2)?,
                relationship: Relationship::parse(&relationship).ok_or_else(|| Error::Data(format!("unknown relationship `{relationship}`")))?,
                receives_attendance: r.try_get(4)?,
                can_see_charges: r.try_get(5)?,
                is_payer: r.try_get(6)?,
                shared: r.try_get(7)?,
                flags_differ: r.try_get(8)?,
            })
        })
        .collect()
}

/// Merges a duplicate guardian into another, today, in the request's transaction. Nothing is rewritten
/// or deleted: the duplicate's links in force and pending end, equal ones to the kept guardian start,
/// and charges, payments, numbers and earlier links stay where they are. The statements are set-based:
/// their number does not grow with the number of children. Returns how many links started.
pub async fn merge(req: &crate::context::Request<'_>, merge: &Merge<'_>) -> std::result::Result<usize, MergeError> {
    let tx = &req.tx;
    let actor = &req.actor;
    let reason = merge.reason.trim();
    if reason.chars().count() < 3 {
        return Err(MergeError::ReasonRequired);
    }
    let both = vec![merge.duplicate_id, merge.keep_id];
    let rows = tx
        .query_typed(
            "SELECT id, person_id, merged_into IS NOT NULL FROM public.guardians \
              WHERE school_id = (SELECT app.current_school_id()) AND id = ANY ($1) ORDER BY id FOR UPDATE",
            &[(&both, Type::UUID_ARRAY)],
        )
        .await?;
    let find = |id: Uuid| rows.iter().find(|r| r.get::<_, Uuid>(0) == id).map(|r| (r.get::<_, Uuid>(1), r.get::<_, bool>(2)));
    let (duplicate_person, merged) = find(merge.duplicate_id).ok_or(MergeError::NotFound)?;
    if merged {
        return Err(MergeError::AlreadyMerged);
    }
    let (keep_person, _) = find(merge.keep_id).filter(|(_, merged)| !merged && merge.keep_id != merge.duplicate_id).ok_or(MergeError::KeepInvalid)?;
    // The pupils are locked as every link operation locks them.
    let learners = tx
        .query_typed(
            "SELECT s.person_id FROM public.students s \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id IN ( \
                    SELECT l.student_id FROM public.guardian_links l WHERE l.guardian_id = $1 AND (l.ends_on IS NULL OR $2 < l.ends_on)) \
              ORDER BY s.id FOR UPDATE",
            &[(&merge.duplicate_id, Type::UUID), (&merge.today, Type::DATE)],
        )
        .await?;
    if learners.iter().any(|r| [duplicate_person, keep_person].contains(&r.get::<_, Uuid>(0))) {
        return Err(MergeError::SelfLink);
    }
    let children = merge_children(tx, merge.duplicate_id, merge.keep_id, merge.today).await?;
    let differing: Vec<Uuid> = children.iter().filter(|c| c.flags_differ).map(|c| c.student_id).collect();
    if !differing.is_empty() && merge.unite_flags.is_none() {
        return Err(MergeError::FlagsDiffer);
    }
    let document = merge.verification.map(|v| v.document.as_str());
    let mut events = Vec::new();

    if merge.unite_flags == Some(true) && !differing.is_empty() {
        // The kept guardian's periods are replaced by equal ones with the duplicate's flags added. The
        // exclusion constraint needs the old ones closed before the new ones exist: two statements.
        let closed = tx
            .query_typed(
                "WITH old AS (SELECT l.* FROM public.guardian_links l \
                      WHERE l.school_id = (SELECT app.current_school_id()) AND l.guardian_id = $1 AND l.student_id = ANY ($2) \
                        AND l.ends_on IS DISTINCT FROM l.starts_on AND (l.ends_on IS NULL OR $3 < l.ends_on)), \
                 upd AS (UPDATE public.guardian_links l SET ends_on = greatest(l.starts_on, $3), ended_reason = $4, ended_by = $5 \
                           FROM old WHERE l.id = old.id RETURNING l.id) \
                 SELECT coalesce(jsonb_agg(to_jsonb(old)), '[]'::jsonb), (SELECT count(*) FROM upd) FROM old",
                &[
                    (&merge.keep_id, Type::UUID),
                    (&differing, Type::UUID_ARRAY),
                    (&merge.today, Type::DATE),
                    (&reason, Type::TEXT),
                    (&actor.membership_id, Type::UUID),
                ],
            )
            .await?;
        let old: Value = closed[0].try_get(0)?;
        let new = tx
            .query_typed(
                "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                        can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by, \
                        ends_on, ended_reason, ended_by) \
                 SELECT gen_random_uuid(), o.school_id, o.guardian_id, o.student_id, o.relationship, o.priority, \
                        o.receives_attendance OR d.receives_attendance, o.can_see_charges OR d.can_see_charges, o.is_payer OR d.is_payer, \
                        greatest(o.starts_on, $3), $4, o.verified_at, o.verified_by, o.verification_document, $5, \
                        o.ends_on, o.ended_reason, o.ended_by \
                   FROM jsonb_populate_recordset(NULL::public.guardian_links, $1) o \
                   JOIN LATERAL (SELECT l.* FROM public.guardian_links l \
                          WHERE l.school_id = o.school_id AND l.guardian_id = $2 AND l.student_id = o.student_id \
                            AND l.ends_on IS DISTINCT FROM l.starts_on AND (l.ends_on IS NULL OR $3 < l.ends_on) \
                          ORDER BY l.starts_on LIMIT 1) d ON true \
                 RETURNING id, student_id",
                &[
                    (&old, Type::JSONB),
                    (&merge.duplicate_id, Type::UUID),
                    (&merge.today, Type::DATE),
                    (&reason, Type::TEXT),
                    (&actor.membership_id, Type::UUID),
                ],
            )
            .await?;
        for r in &new {
            events.push(
                AuditEvent::new(actions::GUARDIAN_LINK_CHANGED, "guardian_link", r.try_get(0)?)
                    .reason(reason)
                    .change("student_id", Value::Null, json!(r.try_get::<_, Uuid>(1)?.to_string()))
                    .change("merged_from", Value::Null, json!(merge.duplicate_id.to_string())),
            );
        }
    }

    let moved = tx
        .query_typed(
            "WITH moved AS (SELECT l.* FROM public.guardian_links l \
                  WHERE l.school_id = (SELECT app.current_school_id()) AND l.guardian_id = $1 \
                    AND l.ends_on IS DISTINCT FROM l.starts_on AND (l.ends_on IS NULL OR $3 < l.ends_on)), \
             closed AS (UPDATE public.guardian_links l SET ends_on = greatest(l.starts_on, $3), ended_reason = $4, ended_by = $5 \
                          FROM moved WHERE l.id = moved.id RETURNING l.id, l.student_id), \
             opened AS (INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                               can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by, \
                               ends_on, ended_reason, ended_by) \
                        SELECT gen_random_uuid(), m.school_id, $2, m.student_id, m.relationship, m.priority, m.receives_attendance, \
                               m.can_see_charges, m.is_payer, greatest(m.starts_on, $3), $4, \
                               CASE WHEN $6::text IS NOT NULL THEN now() END, CASE WHEN $6::text IS NOT NULL THEN $5::uuid END, \
                               $6::text::verification_document, $5, m.ends_on, m.ended_reason, m.ended_by \
                          FROM moved m WHERE NOT (m.student_id = ANY ($7)) \
                        RETURNING id, student_id) \
             SELECT false, id, student_id FROM closed UNION ALL SELECT true, id, student_id FROM opened",
            &[
                (&merge.duplicate_id, Type::UUID),
                (&merge.keep_id, Type::UUID),
                (&merge.today, Type::DATE),
                (&reason, Type::TEXT),
                (&actor.membership_id, Type::UUID),
                (&document, Type::TEXT),
                (&children.iter().filter(|c| c.shared).map(|c| c.student_id).collect::<Vec<_>>(), Type::UUID_ARRAY),
            ],
        )
        .await?;
    let mut started = 0;
    for r in &moved {
        let opened: bool = r.try_get(0)?;
        started += usize::from(opened);
        let action = if opened { actions::GUARDIAN_LINK_CREATED } else { actions::GUARDIAN_LINK_ENDED };
        let guardian = if opened { merge.keep_id } else { merge.duplicate_id };
        events.push(
            AuditEvent::new(action, "guardian_link", r.try_get(1)?)
                .reason(reason)
                .change("student_id", Value::Null, json!(r.try_get::<_, Uuid>(2)?.to_string()))
                .change("guardian_id", Value::Null, json!(guardian.to_string()))
                .change("on", Value::Null, json!(merge.today.to_string())),
        );
    }

    tx.execute_typed(
        "UPDATE public.guardians SET merged_into = $2 WHERE id = $1",
        &[(&merge.duplicate_id, Type::UUID), (&merge.keep_id, Type::UUID)],
    )
    .await?;
    // An import still open may have proposed the duplicate for one of its rows.
    tx.execute_typed(
        "UPDATE public.import_rows r SET proposal = replace(r.proposal::text, $1::uuid::text, $2::uuid::text)::jsonb \
           FROM public.import_batches b \
          WHERE b.school_id = (SELECT app.current_school_id()) AND b.status IN ('analysed', 'applying') \
            AND r.school_id = b.school_id AND r.batch_id = b.id AND r.proposal::text LIKE '%' || $1::uuid::text || '%'",
        &[(&merge.duplicate_id, Type::UUID), (&merge.keep_id, Type::UUID)],
    )
    .await?;
    if let Some((invitation, _, true)) = crate::invitations::open_invitation(tx, duplicate_person, domain::Role::Guardian).await? {
        match crate::invitations::revoke(req, invitation, reason).await {
            Ok(_) | Err(crate::invitations::InviteError::NotOpen) => {}
            Err(crate::invitations::InviteError::Db(e)) => return Err(e.into()),
            Err(e) => return Err(Error::Data(format!("the invitation was not revoked: {e:?}")).into()),
        }
    }
    if let Some(document) = document {
        let stamped = tx
            .execute_typed(
                "UPDATE public.guardians SET identity_verified_at = now(), identity_verified_by = $2, \
                        identity_verification_document = $3::text::verification_document \
                  WHERE id = $1 AND identity_verified_at IS NULL",
                &[(&merge.keep_id, Type::UUID), (&actor.membership_id, Type::UUID), (&document, Type::TEXT)],
            )
            .await?;
        if stamped == 1 {
            events.push(AuditEvent::new(actions::GUARDIAN_VERIFIED, "guardian", merge.keep_id).change("document", Value::Null, json!(document)));
        }
    }
    events.push(
        AuditEvent::new(actions::GUARDIAN_MERGED, "guardian", merge.duplicate_id)
            .reason(reason)
            .change("merged_into", Value::Null, json!(merge.keep_id.to_string()))
            .change("links", Value::Null, json!(started))
            .change("flags_united", Value::Null, json!(merge.unite_flags == Some(true) && !differing.is_empty())),
    );
    audit_many(tx, actor, req.request_id, &events).await?;
    Ok(started)
}

/// Sets the contact-priority order: `guardian_ids` lists every current guardian of the student, the
/// first to be called first. The links whose number changes are replaced from today by a copy with
/// the new number (a flag never changes in place), each audited as `guardian_link.reordered`.
pub async fn reorder(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    student_id: Uuid,
    guardian_ids: &[Uuid],
    today: NaiveDate,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Reordered, LinkOpError> {
    reorder_guarded(
        tx,
        actor,
        request_id,
        student_id,
        guardian_ids,
        None,
        REASON_REORDER,
        today,
        new_id,
    )
    .await
}

/// Reorders after comparing the ordered link snapshot while holding the student lock.
pub async fn reorder_guarded(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    student_id: Uuid,
    guardian_ids: &[Uuid],
    expected_link_ids: Option<&[Uuid]>,
    audit_reason: &str,
    today: NaiveDate,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Reordered, LinkOpError> {
    lock_student(tx, student_id).await?;
    let current = current_links(tx, student_id, today).await?;
    if expected_link_ids.is_some_and(|expected| {
        !matches_ordered_snapshot(
            &current.iter().map(|link| link.id).collect::<Vec<_>>(),
            expected,
        )
    }) {
        return Err(LinkOpError::OrderMismatch);
    }
    let mut wanted_guardians = guardian_ids.to_vec();
    wanted_guardians.sort();
    wanted_guardians.dedup();
    let mut have: Vec<Uuid> = current.iter().map(|l| l.guardian_id).collect();
    have.sort();
    if wanted_guardians.len() != guardian_ids.len() || wanted_guardians != have {
        return Err(LinkOpError::OrderMismatch);
    }
    let wanted: Vec<Uuid> = guardian_ids
        .iter()
        .filter_map(|g| current.iter().find(|l| l.guardian_id == *g).map(|l| l.id))
        .collect();
    let ranked: Vec<Ranked> = current
        .iter()
        .map(|l| Ranked {
            id: l.id,
            priority: l.priority,
            starts_on: l.starts_on,
        })
        .collect();
    let moves = students::renumber(&ranked, &wanted);
    // Keep an already-scheduled continuation in the new order without changing its flags or dates.
    let future = if moves.is_empty() {
        Vec::new()
    } else {
        tx.query_typed(
            "SELECT l.id, l.guardian_id, l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer, \
                    l.starts_on, l.verified_at, l.verified_by, l.verification_document::text, l.ends_on, l.ended_reason, l.ended_by \
               FROM public.guardian_links l \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 AND l.starts_on > $2 \
                AND (l.ends_on IS NULL OR l.ends_on > l.starts_on) \
              ORDER BY l.starts_on, l.id FOR UPDATE",
            &[(&student_id, Type::UUID), (&today, Type::DATE)],
        ).await?.iter().map(current_link_from_row).collect::<Result<Vec<_>>>()?
    };
    let mut events = Vec::new();
    for (id, number) in &moves {
        let Some(link) = current.iter().find(|l| l.id == *id) else {
            continue;
        };
        let replacement = new_id();
        replace_for_priority(tx, actor, student_id, link, *number, today, replacement).await?;
        events.push(
            AuditEvent::new(
                actions::GUARDIAN_LINK_REORDERED,
                "guardian_link",
                replacement,
            )
            .reason(audit_reason)
            .change("priority", json!(link.priority), json!(number))
            .change("student_id", Value::Null, json!(student_id.to_string()))
            .change("previous_id", Value::Null, json!(link.id.to_string())),
        );
        let mut boundary = link.ends_on;
        for scheduled in future.iter().filter(|f| f.guardian_id == link.guardian_id) {
            if boundary != Some(scheduled.starts_on) {
                break;
            }
            boundary = scheduled.ends_on;
            if scheduled.priority == *number {
                continue;
            }
            let next_id = new_id();
            replace_for_priority(tx, actor, student_id, scheduled, *number, scheduled.starts_on, next_id).await?;
            events.push(
                AuditEvent::new(actions::GUARDIAN_LINK_REORDERED, "guardian_link", next_id)
                    .reason(audit_reason)
                    .change("priority", json!(scheduled.priority), json!(number))
                    .change("student_id", Value::Null, json!(student_id.to_string()))
                    .change("previous_id", Value::Null, json!(scheduled.id.to_string()))
                    .change("effective_on", Value::Null, json!(scheduled.starts_on.to_string())),
            );
        }
    }
    audit_many(tx, actor, request_id, &events).await?;
    Ok(Reordered { moved: moves.len() })
}

fn matches_ordered_snapshot(current: &[Uuid], expected: &[Uuid]) -> bool {
    current == expected
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_snapshot_detects_a_concurrent_reorder() {
        let first = uuid::Uuid::from_u128(1);
        let second = uuid::Uuid::from_u128(2);
        assert!(super::matches_ordered_snapshot(&[first, second], &[first, second]));
        assert!(!super::matches_ordered_snapshot(&[second, first], &[first, second]));
        assert!(!super::matches_ordered_snapshot(&[first], &[first, second]));
    }

    #[test]
    fn the_reasons_are_long_enough_for_the_database_check() {
        assert!(REASON_ADDED.chars().count() >= 3 && REASON_REORDER.chars().count() >= 3);
    }

}
