//! A staff member's phone number (feature 003 T043; FR-005; research R8).
//!
//! 003 has **no contact table**. The number is a row of 002's person-keyed `contact_numbers`
//! (`person_id` = `staff.person_id`), so one permission function guards every kind of number:
//!
//! - it is **read only** through `app.reveal_contact_number(person_id, on)` (`db::numbers::reveal_number`),
//!   which returns it to a holder of `contact_visibility` and to the person themselves, and to no one
//!   else. No list query and no export joins it.
//! - it is **written** through 002's `db::numbers::change_number`, which ends the current row with a
//!   reason and starts a new, unverified one (the old number stays in the history) and audits the
//!   change with the digits reduced to the last four.
//!
//! Whether the caller may change a number (`contact_visibility`) is the policy's decision
//! (`Action::ChangeContactNumber`) before this module is reached.

use chrono::NaiveDate;
use uuid::Uuid;

use super::{Outcome, Refusal};
use crate::Result;
use crate::context::Request;
use crate::numbers::{self, NumberChange, NumberOutcome};

/// The registered number of a staff member, as the person asking may see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contact {
    pub number_e164: String,
    pub verified: bool,
}

/// The person's current number, when the caller may see it: a holder of `contact_visibility`, or the
/// person themselves. `None` when the caller may not, and when the person has no number.
pub async fn read(tx: &impl tokio_postgres::GenericClient, person_id: Uuid, on: NaiveDate) -> Result<Option<Contact>> {
    Ok(numbers::reveal_number(tx, person_id, on).await?.map(|n| Contact { number_e164: n.number_e164, verified: n.verified_at.is_some() }))
}

/// The person's email address, for a caller already allowed to see the contact details of the record.
pub async fn email(tx: &impl tokio_postgres::GenericClient, person_id: Uuid) -> Result<Option<String>> {
    let rows = tx
        .query_typed("SELECT email::text FROM persons WHERE school_id = (SELECT app.current_school_id()) AND id = $1", &[(&person_id, tokio_postgres::types::Type::UUID)])
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.flatten())
}

/// Registers `number_e164` (E.164, from `domain::phone::normalise`) as the staff member's number. A
/// first number needs no reason; replacing one does (`Refusal::ReasonRequired`). The same number
/// again writes nothing. The caller must hold `contact_visibility`.
pub async fn set(
    req: &Request<'_>,
    new_id: Uuid,
    person_id: Uuid,
    number_e164: &str,
    reason: Option<&str>,
    today: NaiveDate,
) -> Outcome<NumberOutcome> {
    let current = read(&req.tx, person_id, today).await?;
    if current.as_ref().is_some_and(|c| c.number_e164 != number_e164) && reason.is_none_or(|r| r.trim().is_empty()) {
        return Err(Refusal::ReasonRequired);
    }
    Ok(numbers::change_number(
        &req.tx,
        &req.actor,
        req.request_id,
        &NumberChange { id: new_id, person_id, number_e164, today, reason },
    )
    .await?)
}
