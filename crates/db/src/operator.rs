//! The platform operator's two ways in (feature 001 T080, T081, T084; US7; FR-021, FR-022; research
//! R2, R12; migration 0014).
//!
//! - [`begin_console`] (`app.begin_operator_console`): the console. A context with **no school**: the
//!   transaction sees no row of any tenant table (row-level security compares `school_id` with the
//!   context's school, and there is none). It reads school metadata ([`schools`]) and usage
//!   (`crate::usage`), which are functions of the database, and nothing else.
//! - [`begin_school_access`] (`app.begin_operator_request`): one school's records, only under an
//!   active support grant, and every call writes one `support.access` audit event in that school.
//!   A request calls it once: a second call in the same transaction raises.
//!
//! Both transactions are `READ ONLY`. Feature 008's setup calls below separately create a school
//! and its first invitation without entering a school's request context.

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
pub async fn create_school(
    client: &impl GenericClient,
    token_hash: &[u8],
    school: &NewSchool<'_>,
) -> Result<()> {
    let director_name = school
        .director
        .name_ar
        .ok_or_else(|| crate::Error::Data("director Arabic name required".into()))?;
    let director_email = school
        .director
        .email
        .ok_or_else(|| crate::Error::Data("director email required".into()))?;
    let search = crate::persons::name_search(school.director.name_ar, school.director.name_latin);
    let permissions: Vec<&str> = domain::default_permissions(domain::Role::Director)
        .iter()
        .map(|p| p.as_str())
        .collect();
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
        .query_typed(
            "SELECT account_id, email FROM app.begin_operator_console($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    let Some(row) = rows.first() else {
        tx.rollback().await?;
        return Ok(None);
    };
    let account_id: Uuid = row.try_get(0)?;
    let email: String = row.try_get(1)?;
    tx.query_typed("SET TRANSACTION READ ONLY", &[]).await?;
    Ok(Some(Console {
        tx,
        account_id,
        email,
        request_id,
    }))
}

/// Whether the session is an active platform operator's. Opens and rolls back a console transaction;
/// used where a signed-in person with no school should be sent to the console.
pub async fn is_operator(client: &mut Client, token_hash: &[u8]) -> Result<bool> {
    let tx = client.transaction().await?;
    let rows = tx
        .query_typed(
            "SELECT account_id FROM app.begin_operator_console($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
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
    /// When the calling operator's support grant for this school ends; `None` without one in force.
    pub support_grant_ends_at: Option<DateTime<Utc>>,
}

/// `app.operator_schools`: every school, or the one named. Console context only (SQLSTATE 42501
/// otherwise: a member's request, a support-grant request and a request with no context are refused).
pub async fn schools(tx: &impl GenericClient, only: Option<Uuid>) -> Result<Vec<OperatorSchool>> {
    let rows = tx
        .query_typed(
            "SELECT school_id, slug, name_ar, name_latin, status, created_at, support_grant_ends_at \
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
                support_grant_ends_at: r.try_get(6)?,
            })
        })
        .collect()
}

/// An operator's access to one school under a support grant: the transaction with that school's
/// context (`actor_kind = operator`), read-only, and the grant that allows it.
pub struct SchoolAccess<'a> {
    pub tx: Transaction<'a>,
    pub account_id: Uuid,
    pub school_id: Uuid,
    pub support_grant_id: Uuid,
    pub purpose: String,
    pub ends_at: DateTime<Utc>,
    pub request_id: Uuid,
}

impl SchoolAccess<'_> {
    pub async fn commit(self) -> Result<()> {
        self.tx.commit().await?;
        Ok(())
    }
}

/// `app.begin_operator_request`: opens the school under the operator's active support grant and
/// writes the `support.access` audit event (once, for this request). `Ok(None)` without a grant in
/// force, for an unknown school, a closed one, or a session that is not an operator's: nothing is
/// audited and no context exists.
pub async fn begin_school_access<'a>(
    client: &'a mut Client,
    token_hash: &[u8],
    school_id: Uuid,
    request_id: Uuid,
) -> Result<Option<SchoolAccess<'a>>> {
    let tx = client.transaction().await?;
    let rows = tx
        .query_typed(
            "SELECT account_id, school_id, support_grant_id, purpose, ends_at \
               FROM app.begin_operator_request($1, $2)",
            &[(&token_hash, Type::BYTEA), (&school_id, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        tx.rollback().await?;
        return Ok(None);
    };
    let access = (
        row.try_get::<_, Uuid>(0)?,
        row.try_get::<_, Uuid>(1)?,
        row.try_get::<_, Uuid>(2)?,
        row.try_get::<_, String>(3)?,
        row.try_get::<_, DateTime<Utc>>(4)?,
    );
    tx.query_typed("SET TRANSACTION READ ONLY", &[]).await?;
    Ok(Some(SchoolAccess {
        tx,
        account_id: access.0,
        school_id: access.1,
        support_grant_id: access.2,
        purpose: access.3,
        ends_at: access.4,
        request_id,
    }))
}
