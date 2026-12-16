//! Registered phone numbers (feature 002 T019; research R3; data-model.md Contact number).
//!
//! `contact_numbers` is keyed by person, so a guardian's number, an adult learner's own number and
//! feature 003's staff numbers go through the same two functions:
//!
//! - [`reveal_number`] reads a number through `app.reveal_contact_number`, **the only way a
//!   callable number leaves the database**. It returns a row only to a holder of an active
//!   `contact_visibility` grant (from the request context) or to the person themselves.
//! - [`change_number`] ends the person's current row and inserts a new, unverified one in the
//!   caller's transaction, and audits it with the number reduced to its last four digits.
//!
//! Numbers are E.164 here: normalise what the office typed with `domain::phone::normalise` first.
//! Whether the caller may change a number (`contact_visibility`) is decided by `domain::policy`
//! before this module is reached.

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit, redact_number};
use crate::context::Actor;
use crate::{Error, Result};

/// A number as `app.reveal_contact_number` returns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevealedNumber {
    pub contact_number_id: Uuid,
    pub number_e164: String,
    pub verified_at: Option<DateTime<Utc>>,
}

/// The person's number current on `on`, when the caller may see it: a holder of an active
/// `contact_visibility` grant, or the person themselves. `None` otherwise, and when the person
/// has no number. Reach to the student or guardian is checked by the calling query.
pub async fn reveal_number(
    tx: &impl GenericClient,
    person_id: Uuid,
    on: NaiveDate,
) -> Result<Option<RevealedNumber>> {
    let rows = tx
        .query_typed(
            "SELECT contact_number_id, number_e164, verified_at FROM app.reveal_contact_number($1, $2)",
            &[(&person_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(RevealedNumber {
                contact_number_id: r.try_get(0)?,
                number_e164: r.try_get(1)?,
                verified_at: r.try_get(2)?,
            })
        })
        .transpose()
}

/// A number to register for a person.
#[derive(Clone, Debug)]
pub struct NumberChange<'a> {
    /// The id of the new row (UUIDv7, from the caller).
    pub id: Uuid,
    pub person_id: Uuid,
    /// E.164: `+` and 8 to 15 digits.
    pub number_e164: &'a str,
    /// The school-local date: the new row starts today and the old one ends today.
    pub today: NaiveDate,
    /// Why the number changed (for example "رقم جديد"). Required when the person already has a
    /// number; ignored for the first one.
    pub reason: Option<&'a str>,
}

/// What [`change_number`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberOutcome {
    /// The person had no current number: the first one was added.
    Added { id: Uuid },
    /// The current number was ended today and replaced by a new, unverified one. If the old one
    /// began today too, it is kept as an empty period (`ends_on = starts_on`).
    Changed { id: Uuid, previous_id: Uuid },
    /// The person already has exactly this number: nothing was written.
    Unchanged { id: Uuid },
}

/// Registers `change.number_e164` as the person's current number, in the caller's transaction.
///
/// The old row keeps its history: it is closed with `ends_on = today` and the reason, never edited
/// in place or deleted, and the new row starts `today`, unverified (verification is a desk
/// action). The audit event, `contact_number.added` or `contact_number.changed`, carries actor,
/// time and reason, and the numbers only as their last four digits.
pub async fn change_number(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    change: &NumberChange<'_>,
) -> Result<NumberOutcome> {
    if !domain::phone::is_e164(change.number_e164) {
        return Err(Error::Data(
            "the number must be E.164: `+` and 8 to 15 digits".into(),
        ));
    }
    let reason = change.reason.map(str::trim).filter(|r| !r.is_empty());

    // The row lock keeps two concurrent changes of one person apart.
    let current = tx
        .query_typed(
            "SELECT id, number_e164 FROM public.contact_numbers \
              WHERE school_id = $1 AND person_id = $2 AND ends_on IS NULL FOR UPDATE",
            &[
                (&actor.school_id, Type::UUID),
                (&change.person_id, Type::UUID),
            ],
        )
        .await?;
    let previous: Option<(Uuid, String)> = match current.first() {
        Some(row) => Some((row.try_get(0)?, row.try_get(1)?)),
        None => None,
    };

    if let Some((id, number)) = &previous {
        if number == change.number_e164 {
            return Ok(NumberOutcome::Unchanged { id: *id });
        }
        let Some(reason) = reason else {
            return Err(Error::Data("changing a number needs a reason".into()));
        };
        tx.execute_typed(
            "UPDATE public.contact_numbers SET ends_on = $2, ended_reason = $3 WHERE id = $1",
            &[
                (id, Type::UUID),
                (&change.today, Type::DATE),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    }

    tx.execute_typed(
        "INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6)",
        &[
            (&change.id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&change.person_id, Type::UUID),
            (&change.number_e164, Type::TEXT),
            (&change.today, Type::DATE),
            (&actor.membership_id, Type::UUID),
        ],
    )
    .await?;

    let new_masked = Value::String(redact_number(change.number_e164));
    let (event, outcome) = match &previous {
        None => (
            AuditEvent::new(actions::CONTACT_NUMBER_ADDED, "contact_number", change.id).change(
                "number",
                Value::Null,
                new_masked,
            ),
            NumberOutcome::Added { id: change.id },
        ),
        Some((previous_id, old)) => (
            AuditEvent::new(actions::CONTACT_NUMBER_CHANGED, "contact_number", change.id)
                .reason(reason.unwrap_or_default())
                .change("number", json!(redact_number(old)), new_masked)
                .change("previous_id", Value::Null, json!(previous_id.to_string())),
            NumberOutcome::Changed {
                id: change.id,
                previous_id: *previous_id,
            },
        ),
    };
    audit(tx, actor, request_id, &event).await?;
    Ok(outcome)
}

/// Stamps a number as verified at the desk: who, when and the kind of document seen, never the
/// document number (research R4). Only a holder of `contact_visibility` may stamp a number; the
/// caller checks with `domain::policy` (`ChangeContactNumber`) before it gets here. Returns false
/// when no such current number exists in the school.
pub async fn stamp_verified(
    tx: &impl GenericClient,
    contact_number_id: Uuid,
    membership_id: Uuid,
    document: domain::students::VerificationDocument,
) -> Result<bool> {
    let doc = document.as_str();
    let done = tx
        .execute_typed(
            "UPDATE public.contact_numbers SET verified_at = now(), verified_by = $2, \
                    verification_document = $3::text::verification_document \
              WHERE id = $1 AND ends_on IS NULL",
            &[
                (&contact_number_id, Type::UUID),
                (&membership_id, Type::UUID),
                (&doc, Type::TEXT),
            ],
        )
        .await?;
    Ok(done == 1)
}
