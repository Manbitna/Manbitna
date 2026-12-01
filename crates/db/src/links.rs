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
use domain::students::{self, LinkError, Period, Ranked, VerificationDocument};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit_many};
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
}

/// The links of a student current on `on`, locked, in priority order.
pub async fn current_links(tx: &impl GenericClient, student_id: Uuid, on: NaiveDate) -> Result<Vec<CurrentLink>> {
    let rows = tx
        .query_typed(
            "SELECT l.id, l.guardian_id, l.relationship::text, l.priority, l.receives_attendance, l.can_see_charges, l.is_payer, \
                    l.starts_on, l.verified_at, l.verified_by, l.verification_document::text \
               FROM public.guardian_links l \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
              ORDER BY l.priority, l.starts_on, l.id \
                FOR UPDATE",
            &[(&student_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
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
            })
        })
        .collect()
}

/// Replaces a current link by a copy with another priority, from today: the old period is closed
/// at today (empty when it began today) and the next one inserted with the same flags and the same
/// verification stamp (the relationship and the payer did not change, research R4). Both rows keep
/// the actor and the reason.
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
                can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, verification_document, created_by) \
         VALUES ($1, $2, $3, $4, $5::text::guardian_relationship, $6, $7, $8, $9, $10, $11, $12, $13, $14::text::verification_document, $15)",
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
                let matches = phone_matches(tx, number, Some(r.person_id)).await?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reasons_are_long_enough_for_the_database_check() {
        assert!(REASON_ADDED.chars().count() >= 3 && REASON_REORDER.chars().count() >= 3);
    }

}
