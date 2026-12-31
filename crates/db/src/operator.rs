//! The platform operator's console (feature 001 T080, T084; US7; FR-021; research R2, R12;
//! migration 0014). A school is entered only through an access (`crate::operator_access`).
//!
//! - [`begin_console`] (`app.begin_operator_console`): the console. A context with **no school**: the
//!   transaction sees no row of any tenant table (row-level security compares `school_id` with the
//!   context's school, and there is none). It reads school metadata ([`schools`]) and usage
//!   (`crate::usage`), which are functions of the database, and nothing else.
//!
//! The console's transaction is `READ ONLY`. Feature 008's setup calls below separately create a
//! school and its first invitation without entering a school's request context.

use chrono::{DateTime, Utc};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, GenericClient, Transaction};
use uuid::Uuid;

use crate::Result;

#[derive(Clone, Debug)]
pub struct NewFirstInvitation {
    pub id: Uuid,
    pub token_hash: [u8; 32],
    pub expires_at: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct NewSchool<'a> {
    pub id: Uuid,
    pub slug: &'a str,
    pub name_ar: &'a str,
    pub name_latin: Option<&'a str>,
    pub timezone: &'a str,
    pub currency: &'a str,
    pub director: crate::persons::NewPerson<'a>,
    pub membership_id: Uuid,
    pub invitation: NewFirstInvitation,
}

/// One atomic call, outside the console's read-only transaction (008 FR-002).
pub async fn create_school(client: &impl GenericClient, token_hash: &[u8], school: &NewSchool<'_>) -> Result<()> {
    let director_name =
        school.director.name_ar.ok_or_else(|| crate::Error::Data("director Arabic name required".into()))?;
    let director_email = school.director.email.ok_or_else(|| crate::Error::Data("director email required".into()))?;
    let search = crate::persons::name_search(school.director.name_ar, school.director.name_latin);
    let permissions: Vec<&str> =
        domain::default_permissions(domain::Role::Director).iter().map(|p| p.as_str()).collect();
    let minor_units = domain::settings::minor_units(school.currency);
    client
        .query_typed(
            "SELECT app.operator_create_school($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, \
                                          $13, $14, $15, $16, $17, $18)",
            &[
                (&token_hash, Type::BYTEA),
                (&school.id, Type::UUID),
                (&school.slug, Type::TEXT),
                (&school.name_ar, Type::TEXT),
                (&school.name_latin, Type::TEXT),
                (&school.timezone, Type::TEXT),
                (&school.currency, Type::TEXT),
                (&minor_units, Type::INT2),
                (&school.director.id, Type::UUID),
                (&director_name, Type::TEXT),
                (&school.director.name_latin, Type::TEXT),
                (&search, Type::TEXT),
                (&director_email, Type::TEXT),
                (&school.membership_id, Type::UUID),
                (&permissions, Type::TEXT_ARRAY),
                (&school.invitation.id, Type::UUID),
                (&&school.invitation.token_hash[..], Type::BYTEA),
                (&school.invitation.expires_at, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    Ok(())
}

/// Revokes the previous pending link; returns the destination email (008 FR-005).
pub async fn resend_first_invitation(
    client: &impl GenericClient,
    token_hash: &[u8],
    school_id: Uuid,
    email: Option<&str>,
    invitation: &NewFirstInvitation,
) -> Result<String> {
    let rows = client
        .query_typed(
            "SELECT app.operator_resend_first_invitation($1, $2, $3, $4, $5, $6)",
            &[
                (&token_hash, Type::BYTEA),
                (&school_id, Type::UUID),
                (&email, Type::TEXT),
                (&invitation.id, Type::UUID),
                (&&invitation.token_hash[..], Type::BYTEA),
                (&invitation.expires_at, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

#[derive(Clone, Debug)]
pub struct FirstInvitation {
    pub invitation_id: Uuid,
    pub membership_id: Uuid,
    pub email: String,
    /// `queued`, `sent`, `expired`, `accepted` or `revoked`.
    pub state: String,
    pub name_ar: String,
    pub name_latin: Option<String>,
    pub can_resend: bool,
}

pub async fn first_invitation(
    client: &impl GenericClient,
    token_hash: &[u8],
    school_id: Uuid,
) -> Result<Option<FirstInvitation>> {
    let rows = client
        .query_typed(
            "SELECT invitation_id, membership_id, email, state, name_ar, name_latin, can_resend \
         FROM app.operator_first_invitation($1, $2)",
            &[(&token_hash, Type::BYTEA), (&school_id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(|row| {
            Ok(FirstInvitation {
                invitation_id: row.try_get(0)?,
                membership_id: row.try_get(1)?,
                email: row.try_get(2)?,
                state: row.try_get(3)?,
                name_ar: row.try_get(4)?,
                name_latin: row.try_get(5)?,
                can_resend: row.try_get(6)?,
            })
        })
        .transpose()
}

/// An operator's console request: the transaction (no school context) and who is calling.
/// Dropping it without [`Console::commit`] rolls the transaction back.
pub struct Console<'a> {
    pub tx: Transaction<'a>,
    pub account_id: Uuid,
    pub email: String,
    pub request_id: Uuid,
}

impl Console<'_> {
    pub async fn commit(self) -> Result<()> {
        self.tx.commit().await?;
        Ok(())
    }
}

/// Starts the console transaction. `Ok(None)` when the session is not valid or its account is not an
/// active platform operator: nothing is left open and no context exists.
pub async fn begin_console<'a>(
    client: &'a mut Client,
    token_hash: &[u8],
    request_id: Uuid,
) -> Result<Option<Console<'a>>> {
    let tx = client.transaction().await?;
    let rows = tx
        .query_typed("SELECT account_id, email FROM app.begin_operator_console($1)", &[(&token_hash, Type::BYTEA)])
        .await?;
    let Some(row) = rows.first() else {
        tx.rollback().await?;
        return Ok(None);
    };
    let account_id: Uuid = row.try_get(0)?;
    let email: String = row.try_get(1)?;
    tx.query_typed("SET TRANSACTION READ ONLY", &[]).await?;
    Ok(Some(Console { tx, account_id, email, request_id }))
}

/// Whether the session is an active platform operator's. Opens and rolls back a console transaction;
/// used where a signed-in person with no school should be sent to the console.
pub async fn is_operator(client: &mut Client, token_hash: &[u8]) -> Result<bool> {
    let tx = client.transaction().await?;
    let rows =
        tx.query_typed("SELECT account_id FROM app.begin_operator_console($1)", &[(&token_hash, Type::BYTEA)]).await?;
    tx.rollback().await?;
    Ok(!rows.is_empty())
}

/// A school as the console shows it: metadata, never a record.
#[derive(Clone, Debug)]
pub struct OperatorSchool {
    pub school_id: Uuid,
    pub slug: String,
    pub name_ar: String,
    pub name_latin: Option<String>,
    /// `provisioning`, `active`, `suspended` or `closed`.
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// `app.operator_schools`: every school, or the one named. Console context only (SQLSTATE 42501
/// otherwise: a member's request and a request with no context are refused).
pub async fn schools(tx: &impl GenericClient, only: Option<Uuid>) -> Result<Vec<OperatorSchool>> {
    let rows = tx
        .query_typed(
            "SELECT school_id, slug, name_ar, name_latin, status, created_at \
               FROM app.operator_schools($1)",
            &[(&only, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(OperatorSchool {
                school_id: r.try_get(0)?,
                slug: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                status: r.try_get(4)?,
                created_at: r.try_get(5)?,
            })
        })
        .collect()
}

/// What the console says about a school without opening it (053 FR-021): counts only, sent and
/// failed over the last 30 days.
#[derive(Clone, Copy, Debug)]
pub struct SchoolHealth {
    pub email_sent: i64,
    pub email_failed: i64,
    pub push_sent: i64,
    pub push_failed: i64,
    pub queued: i64,
    pub stuck: i64,
}

/// Inside a console transaction ([`begin_console`]).
pub async fn school_health(client: &impl GenericClient, school_id: Uuid) -> Result<SchoolHealth> {
    let row = client
        .query_typed("SELECT * FROM app.operator_school_health($1)", &[(&school_id, Type::UUID)])
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| crate::Error::Data("school health missing".into()))?;
    Ok(SchoolHealth {
        email_sent: row.try_get("email_sent")?,
        email_failed: row.try_get("email_failed")?,
        push_sent: row.try_get("push_sent")?,
        push_failed: row.try_get("push_failed")?,
        queued: row.try_get("queued")?,
        stuck: row.try_get("stuck")?,
    })
}

/// One grouped row of the operator push funnel (`app.operator_push_summary`, 037 FR-034).
#[derive(Clone, Debug)]
pub struct PushSummaryRow {
    pub channel: String,
    pub category: String,
    pub event: String,
    pub accepted: i64,
    pub failed: i64,
    pub expired: i64,
    pub skipped: i64,
    pub opened: i64,
}

/// Live push reachability for one role (`app.operator_push_reachability`, 037 FR-034).
#[derive(Clone, Debug)]
pub struct PushReachabilityRow {
    pub role: String,
    pub active_members: i64,
    pub members_with_push: i64,
    pub fcm_devices: i64,
    pub apns_devices: i64,
    pub web_push_devices: i64,
    pub stuck_dispatches: i64,
}

/// Count-only push funnel for the operator console. Inside a console transaction.
pub async fn push_summary(
    client: &impl GenericClient,
    school_id: Option<Uuid>,
    days: i32,
) -> Result<Vec<PushSummaryRow>> {
    let rows = client
        .query_typed(
            "SELECT channel, category, event, accepted, failed, expired, skipped, opened \
               FROM app.operator_push_summary($1, $2)",
            &[(&school_id, Type::UUID), (&days, Type::INT4)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(PushSummaryRow {
                channel: r.try_get("channel")?,
                category: r.try_get("category")?,
                event: r.try_get("event")?,
                accepted: r.try_get("accepted")?,
                failed: r.try_get("failed")?,
                expired: r.try_get("expired")?,
                skipped: r.try_get("skipped")?,
                opened: r.try_get("opened")?,
            })
        })
        .collect()
}

/// Live push device reachability by role and platform. Inside a console transaction.
pub async fn push_reachability(
    client: &impl GenericClient,
    school_id: Option<Uuid>,
) -> Result<Vec<PushReachabilityRow>> {
    let rows = client
        .query_typed(
            "SELECT role, active_members, members_with_push, fcm_devices, apns_devices, web_push_devices, stuck_dispatches \
               FROM app.operator_push_reachability($1)",
            &[(&school_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(PushReachabilityRow {
                role: r.try_get("role")?,
                active_members: r.try_get("active_members")?,
                members_with_push: r.try_get("members_with_push")?,
                fcm_devices: r.try_get("fcm_devices")?,
                apns_devices: r.try_get("apns_devices")?,
                web_push_devices: r.try_get("web_push_devices")?,
                stuck_dispatches: r.try_get("stuck_dispatches")?,
            })
        })
        .collect()
}

/// Rolls one UTC day into `push_daily_stats`. Inside a system job transaction.
pub async fn rollup_push_daily_stats(client: &impl GenericClient, day: chrono::NaiveDate) -> Result<i64> {
    let rows = client
        .query_typed("SELECT app.rollup_push_daily_stats($1)", &[(&day, Type::DATE)])
        .await?;
    Ok(rows[0].try_get(0)?)
}
