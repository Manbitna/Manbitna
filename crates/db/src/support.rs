//! Support grants, the school's side (feature 001 T079, T081; US7; FR-020, FR-022; data-model.md
//! `Support grant`; research R12).
//!
//! A school's director, or administrator holding `manage_roles`, lets one platform operator read the
//! school's records for a stated purpose and a limited time (at most 7 days). Creating and revoking run
//! in the request's transaction and write `support_grant.created` / `support_grant.revoked` in it, with
//! the actor, the time and the reason. What the operator does under the grant is audited by
//! `app.begin_operator_request` (`support.access`, once per request, see [`crate::operator`]); the grant
//! ends by itself at `ends_at`.
//!
//! The operators come from `app.support_operators()`: `platform_operators` and `accounts` are global
//! tables that `manbitna_app` cannot read.

use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit, redact_email};
use crate::context::Request;
use crate::memberships::MIN_REASON_CHARS;
use crate::{Error, Result};

pub const SUPPORT_GRANT_CREATED: &str = "support_grant.created";
pub const SUPPORT_GRANT_REVOKED: &str = "support_grant.revoked";
pub const SUPPORT_ACCESS: &str = "support.access";

/// The longest a support grant can last (the table's check constraint says the same).
pub const MAX_DAYS: i64 = 7;

/// A platform operator a school can name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportOperator {
    pub account_id: Uuid,
    pub email: String,
    /// False for an operator who was removed, or whose account is disabled.
    pub active: bool,
}

/// `app.support_operators`: the platform operators, for a member who manages the school (SQLSTATE
/// 42501 for anyone else).
pub async fn operators(tx: &impl GenericClient) -> Result<Vec<SupportOperator>> {
    let rows = tx
        .query_typed(
            "SELECT account_id, email, active FROM app.support_operators()",
            &[],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(SupportOperator {
                account_id: r.try_get(0)?,
                email: r.try_get(1)?,
                active: r.try_get(2)?,
            })
        })
        .collect()
}

/// Why a support grant could not be created or revoked.
#[derive(Debug)]
pub enum SupportError {
    /// The purpose (or, for a revocation, the reason) is missing or shorter than [`MIN_REASON_CHARS`].
    PurposeRequired,
    /// Nobody is an active platform operator at that address.
    OperatorUnknown,
    /// The end is not after the start.
    WindowInvalid,
    /// The grant would last more than [`MAX_DAYS`] days.
    TooLong,
    /// The end is not in the future.
    EndsInPast,
    /// No such support grant in this school.
    NotFound,
    /// Already revoked or past its end.
    NotOpen,
    Db(Error),
}

impl From<Error> for SupportError {
    fn from(e: Error) -> Self {
        SupportError::Db(e)
    }
}

impl From<tokio_postgres::Error> for SupportError {
    fn from(e: tokio_postgres::Error) -> Self {
        SupportError::Db(Error::from(e))
    }
}

impl std::fmt::Display for SupportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SupportError::PurposeRequired => f.write_str("a purpose is required"),
            SupportError::OperatorUnknown => f.write_str("no such platform operator"),
            SupportError::WindowInvalid => f.write_str("the end must be after the start"),
            SupportError::TooLong => write!(f, "a support grant lasts at most {MAX_DAYS} days"),
            SupportError::EndsInPast => f.write_str("the end is not in the future"),
            SupportError::NotFound => f.write_str("no such support grant"),
            SupportError::NotOpen => f.write_str("the support grant has ended"),
            SupportError::Db(e) => write!(f, "{e}"),
        }
    }
}

/// A support grant to create.
#[derive(Clone, Debug)]
pub struct NewSupportGrant<'a> {
    pub id: Uuid,
    pub operator_account_id: Uuid,
    pub purpose: &'a str,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
}

/// Where a support grant stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportState {
    /// Starts later.
    Scheduled,
    Active,
    Expired,
    Revoked,
}

impl SupportState {
    pub fn as_str(self) -> &'static str {
        match self {
            SupportState::Scheduled => "scheduled",
            SupportState::Active => "active",
            SupportState::Expired => "expired",
            SupportState::Revoked => "revoked",
        }
    }

    /// Whether it can still be revoked.
    pub fn is_open(self) -> bool {
        matches!(self, SupportState::Scheduled | SupportState::Active)
    }
}

/// A support grant as the school sees it, with the accesses made under it (FR-022: visible to the
/// school).
#[derive(Clone, Debug)]
pub struct SupportGrantRow {
    pub id: Uuid,
    pub operator_account_id: Uuid,
    pub purpose: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    /// `starts_at` and `ends_at` on the school's clock.
    pub starts_local: NaiveDateTime,
    pub ends_local: NaiveDateTime,
    pub granted_by_name_ar: Option<String>,
    pub granted_by_name_latin: Option<String>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub state: SupportState,
    /// How many requests the operator made under it (`support.access` events).
    pub accesses: i64,
    pub last_access: Option<DateTime<Utc>>,
    /// `last_access` on the school's clock.
    pub last_access_local: Option<NaiveDateTime>,
}

const SELECT_SUPPORT: &str = "\
    SELECT g.id, g.operator_account_id, g.purpose, g.starts_at, g.ends_at, gp.name_ar, gp.name_latin, \
           g.revoked_at, \
           CASE WHEN g.revoked_at IS NOT NULL THEN 'revoked' \
                WHEN g.ends_at <= now() THEN 'expired' \
                WHEN g.starts_at > now() THEN 'scheduled' \
                ELSE 'active' END, \
           a.accesses, a.last_access, (g.starts_at AT TIME ZONE $1), (g.ends_at AT TIME ZONE $1), \
           (a.last_access AT TIME ZONE $1) \
      FROM support_grants g \
      LEFT JOIN memberships gm ON gm.school_id = g.school_id AND gm.id = g.granted_by \
      LEFT JOIN persons gp ON gp.school_id = gm.school_id AND gp.id = gm.person_id \
      LEFT JOIN LATERAL (SELECT count(*) AS accesses, max(e.occurred_at) AS last_access \
                           FROM audit_events e \
                          WHERE e.school_id = g.school_id AND e.action = 'support.access' \
                            AND e.entity_type = 'support_grant' AND e.entity_id = g.id) a ON true";

fn support_row(r: &tokio_postgres::Row) -> Result<SupportGrantRow> {
    let state: String = r.try_get(8)?;
    Ok(SupportGrantRow {
        id: r.try_get(0)?,
        operator_account_id: r.try_get(1)?,
        purpose: r.try_get(2)?,
        starts_at: r.try_get(3)?,
        ends_at: r.try_get(4)?,
        granted_by_name_ar: r.try_get(5)?,
        granted_by_name_latin: r.try_get(6)?,
        revoked_at: r.try_get(7)?,
        state: match state.as_str() {
            "revoked" => SupportState::Revoked,
            "expired" => SupportState::Expired,
            "scheduled" => SupportState::Scheduled,
            _ => SupportState::Active,
        },
        accesses: r.try_get(9)?,
        last_access: r.try_get(10)?,
        starts_local: r.try_get(11)?,
        ends_local: r.try_get(12)?,
        last_access_local: r.try_get(13)?,
    })
}

/// The school's support grants, newest first. `timezone` is the school's, for the local times.
pub async fn list(
    tx: &impl GenericClient,
    timezone: &str,
    limit: i64,
) -> Result<Vec<SupportGrantRow>> {
    let sql = format!("{SELECT_SUPPORT} ORDER BY g.created_at DESC, g.id DESC LIMIT $2");
    let rows = tx
        .query_typed(&sql, &[(&timezone, Type::TEXT), (&limit, Type::INT8)])
        .await?;
    rows.iter().map(support_row).collect()
}

/// One support grant of the school.
pub async fn get(
    tx: &impl GenericClient,
    timezone: &str,
    id: Uuid,
) -> Result<Option<SupportGrantRow>> {
    let sql = format!("{SELECT_SUPPORT} WHERE g.id = $2");
    let rows = tx
        .query_typed(&sql, &[(&timezone, Type::TEXT), (&id, Type::UUID)])
        .await?;
    rows.first().map(support_row).transpose()
}

/// Checks the window of a support grant against the clock of the database.
async fn check_window(
    tx: &impl GenericClient,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
) -> std::result::Result<(), SupportError> {
    if ends_at <= starts_at {
        return Err(SupportError::WindowInvalid);
    }
    if ends_at - starts_at > Duration::days(MAX_DAYS) {
        return Err(SupportError::TooLong);
    }
    let future: bool = tx
        .query_typed(
            "SELECT $1::timestamptz > now()",
            &[(&ends_at, Type::TIMESTAMPTZ)],
        )
        .await?[0]
        .try_get(0)
        .map_err(Error::from)?;
    if !future {
        return Err(SupportError::EndsInPast);
    }
    Ok(())
}

/// Creates the support grant and audits it as `support_grant.created` (the purpose is the reason;
/// the operator's address is written redacted). The operator must be an active platform operator
/// (the table's trigger says so too; this gives the caller a clear refusal first).
pub async fn create(
    req: &Request<'_>,
    new: &NewSupportGrant<'_>,
) -> std::result::Result<SupportGrantRow, SupportError> {
    let purpose = new.purpose.trim();
    if purpose.chars().count() < MIN_REASON_CHARS {
        return Err(SupportError::PurposeRequired);
    }
    let operator = operators(&req.tx)
        .await?
        .into_iter()
        .find(|o| o.account_id == new.operator_account_id && o.active)
        .ok_or(SupportError::OperatorUnknown)?;
    check_window(&req.tx, new.starts_at, new.ends_at).await?;

    req.tx
        .query_typed(
            "INSERT INTO support_grants (id, school_id, operator_account_id, purpose, granted_by, starts_at, ends_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&new.operator_account_id, Type::UUID),
                (&purpose, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&new.starts_at, Type::TIMESTAMPTZ),
                (&new.ends_at, Type::TIMESTAMPTZ),
            ],
        )
        .await?;
    let event = AuditEvent::new(SUPPORT_GRANT_CREATED, "support_grant", new.id)
        .reason(purpose)
        .change(
            "operator",
            Value::Null,
            json!(redact_email(&operator.email)),
        )
        .change(
            "operator_account_id",
            Value::Null,
            json!(new.operator_account_id.to_string()),
        )
        .change("starts_at", Value::Null, json!(new.starts_at.to_rfc3339()))
        .change("ends_at", Value::Null, json!(new.ends_at.to_rfc3339()));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, &req.actor.school.timezone, new.id)
        .await?
        .ok_or(SupportError::NotFound)
}

/// Revokes a support grant that has not ended, with a reason, and audits it as
/// `support_grant.revoked`. The operator's next request is refused.
pub async fn revoke(
    req: &Request<'_>,
    id: Uuid,
    reason: &str,
) -> std::result::Result<SupportGrantRow, SupportError> {
    let reason = reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(SupportError::PurposeRequired);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT (g.revoked_at IS NULL AND g.ends_at > now()) FROM support_grants g WHERE g.id = $1 FOR UPDATE",
            &[(&id, Type::UUID)],
        )
        .await?;
    let open: bool = rows
        .first()
        .ok_or(SupportError::NotFound)?
        .try_get(0)
        .map_err(Error::from)?;
    if !open {
        return Err(SupportError::NotOpen);
    }
    req.tx
        .query_typed(
            "UPDATE support_grants SET revoked_at = now(), revoked_by = $2 WHERE id = $1",
            &[(&id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let event = AuditEvent::new(SUPPORT_GRANT_REVOKED, "support_grant", id)
        .reason(reason)
        .change("status", json!("open"), json!("revoked"));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, &req.actor.school.timezone, id)
        .await?
        .ok_or(SupportError::NotFound)
}
