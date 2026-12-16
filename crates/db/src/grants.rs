//! Sensitive permission grants (feature 001 T075, T076; US6; FR-017, FR-020; data-model.md
//! `Permission grant`).
//!
//! Creating and revoking run inside the request's transaction and write their audit event in it
//! (`grant.created`, `grant.revoked`, with actor, time and reason), so a grant and its record stand
//! or fall together. *Who* may grant is the policy's call (`domain::grant_route`, with the cover-desk
//! exception); this module checks what is true of the data: the reason, the holder, the permission
//! for the holder's role, the end, a duplicate, and the last manager.
//!
//! A grant takes effect on the holder's next request: `app.begin_request` reads the active grants
//! each time (FR-018), unscoped ones only (migration 0014).

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use domain::{GrantRoute, Permission, Role};
use serde_json::{Value, json};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::memberships::MIN_REASON_CHARS;
use crate::{Error, Result};

pub const GRANT_CREATED: &str = "grant.created";
pub const GRANT_REVOKED: &str = "grant.revoked";

/// Why a grant could not be created or revoked.
#[derive(Debug)]
pub enum GrantError {
    /// The reason is missing or shorter than [`MIN_REASON_CHARS`].
    ReasonRequired,
    /// No such membership, or grant, in this school (another school's is invisible).
    NotFound,
    /// The holder's role has ended: nothing to grant.
    MembershipEnded,
    /// The permission means nothing for the holder's role (`Permission::applies_to`).
    NotApplicable,
    /// The end is not in the future.
    EndsInPast,
    /// The holder already has this permission, with the same scope, in force.
    AlreadyGranted,
    /// The grant is already revoked or past its end: nothing to revoke.
    NotActive,
    /// Revoking it would leave the school with nobody able to manage roles (FR-019).
    LastManager,
    Db(Error),
}

impl From<Error> for GrantError {
    fn from(e: Error) -> Self {
        GrantError::Db(e)
    }
}

impl From<tokio_postgres::Error> for GrantError {
    fn from(e: tokio_postgres::Error) -> Self {
        GrantError::Db(Error::from(e))
    }
}

impl std::fmt::Display for GrantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GrantError::ReasonRequired => f.write_str("a reason is required"),
            GrantError::NotFound => f.write_str("no such membership or grant"),
            GrantError::MembershipEnded => f.write_str("the holder's role has ended"),
            GrantError::NotApplicable => {
                f.write_str("the permission does not apply to the holder's role")
            }
            GrantError::EndsInPast => f.write_str("the end is not in the future"),
            GrantError::AlreadyGranted => f.write_str("the holder already has this permission"),
            GrantError::NotActive => f.write_str("the grant is not in force"),
            GrantError::LastManager => f.write_str("the school would be left without a manager"),
            GrantError::Db(e) => write!(f, "{e}"),
        }
    }
}

/// A grant to create. The caller (the policy) has already decided that the actor may.
#[derive(Clone, Debug)]
pub struct NewGrant<'a> {
    pub grant_id: Uuid,
    pub membership_id: Uuid,
    pub permission: Permission,
    /// `scope.group_id`: only for `cover_announcements` (the table's check constraint says so too).
    pub group_id: Option<Uuid>,
    pub ends_at: Option<DateTime<Utc>>,
    pub reason: &'a str,
    /// Which authority created it; audited as `route`.
    pub route: GrantRoute,
}

/// Whether a grant is in force.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantState {
    Active,
    /// Past its `ends_at`.
    Expired,
    Revoked,
}

impl GrantState {
    pub fn as_str(self) -> &'static str {
        match self {
            GrantState::Active => "active",
            GrantState::Expired => "expired",
            GrantState::Revoked => "revoked",
        }
    }
}

/// A grant as the grants page and the API show it, with the names a reader needs.
#[derive(Clone, Debug)]
pub struct GrantRow {
    pub grant_id: Uuid,
    pub membership_id: Uuid,
    pub holder_name_ar: Option<String>,
    pub holder_name_latin: Option<String>,
    pub holder_role: Role,
    pub permission: Permission,
    pub group_id: Option<Uuid>,
    pub reason: String,
    pub granted_at: DateTime<Utc>,
    /// `granted_at` on the school's clock.
    pub granted_local: NaiveDateTime,
    pub granted_by_name_ar: Option<String>,
    pub granted_by_name_latin: Option<String>,
    pub ends_at: Option<DateTime<Utc>>,
    /// `ends_at` on the school's clock.
    pub ends_local: Option<NaiveDateTime>,
    pub revoked_at: Option<DateTime<Utc>>,
    /// `revoked_at` on the school's clock.
    pub revoked_local: Option<NaiveDateTime>,
    pub revoked_reason: Option<String>,
    pub revoked_by_name_ar: Option<String>,
    pub revoked_by_name_latin: Option<String>,
    pub state: GrantState,
}

const SELECT_GRANTS: &str = "\
    SELECT g.id, g.membership_id, hp.name_ar, hp.name_latin, hm.role::text, g.permission::text, \
           g.scope ->> 'group_id', g.reason, g.granted_at, gp.name_ar, gp.name_latin, g.ends_at, \
           g.revoked_at, g.revoked_reason, rp.name_ar, rp.name_latin, \
           CASE WHEN g.revoked_at IS NOT NULL THEN 'revoked' \
                WHEN g.ends_at IS NOT NULL AND g.ends_at <= now() THEN 'expired' \
                ELSE 'active' END, \
           (g.granted_at AT TIME ZONE $1), (g.ends_at AT TIME ZONE $1), (g.revoked_at AT TIME ZONE $1) \
      FROM permission_grants g \
      JOIN memberships hm ON hm.school_id = g.school_id AND hm.id = g.membership_id \
      JOIN persons hp ON hp.school_id = hm.school_id AND hp.id = hm.person_id \
      LEFT JOIN memberships gm ON gm.school_id = g.school_id AND gm.id = g.granted_by \
      LEFT JOIN persons gp ON gp.school_id = gm.school_id AND gp.id = gm.person_id \
      LEFT JOIN memberships rm ON rm.school_id = g.school_id AND rm.id = g.revoked_by \
      LEFT JOIN persons rp ON rp.school_id = rm.school_id AND rp.id = rm.person_id";

fn grant_row(r: &tokio_postgres::Row) -> Result<GrantRow> {
    let role_text: String = r.try_get(4)?;
    let permission_text: String = r.try_get(5)?;
    let state_text: String = r.try_get(16)?;
    let group: Option<String> = r.try_get(6)?;
    Ok(GrantRow {
        grant_id: r.try_get(0)?,
        membership_id: r.try_get(1)?,
        holder_name_ar: r.try_get(2)?,
        holder_name_latin: r.try_get(3)?,
        holder_role: Role::parse(&role_text)
            .ok_or_else(|| Error::Data(format!("unknown role `{role_text}`")))?,
        permission: Permission::parse(&permission_text)
            .ok_or_else(|| Error::Data(format!("unknown permission `{permission_text}`")))?,
        group_id: group.and_then(|g| Uuid::parse_str(&g).ok()),
        reason: r.try_get(7)?,
        granted_at: r.try_get(8)?,
        granted_by_name_ar: r.try_get(9)?,
        granted_by_name_latin: r.try_get(10)?,
        ends_at: r.try_get(11)?,
        revoked_at: r.try_get(12)?,
        revoked_reason: r.try_get(13)?,
        revoked_by_name_ar: r.try_get(14)?,
        revoked_by_name_latin: r.try_get(15)?,
        state: match state_text.as_str() {
            "revoked" => GrantState::Revoked,
            "expired" => GrantState::Expired,
            _ => GrantState::Active,
        },
        granted_local: r.try_get(17)?,
        ends_local: r.try_get(18)?,
        revoked_local: r.try_get(19)?,
    })
}

/// The grants of the school, newest first. `timezone` is the school's, for the local times.
pub async fn list(
    tx: &impl tokio_postgres::GenericClient,
    timezone: &str,
    limit: i64,
) -> Result<Vec<GrantRow>> {
    let sql = format!("{SELECT_GRANTS} ORDER BY g.granted_at DESC, g.id DESC LIMIT $2");
    let rows = tx
        .query_typed(&sql, &[(&timezone, Type::TEXT), (&limit, Type::INT8)])
        .await?;
    rows.iter().map(grant_row).collect()
}

/// One grant of the school.
pub async fn get(
    tx: &impl tokio_postgres::GenericClient,
    timezone: &str,
    grant_id: Uuid,
) -> Result<Option<GrantRow>> {
    let sql = format!("{SELECT_GRANTS} WHERE g.id = $2");
    let rows = tx
        .query_typed(&sql, &[(&timezone, Type::TEXT), (&grant_id, Type::UUID)])
        .await?;
    rows.first().map(grant_row).transpose()
}

/// The first moment of `day` on the school's clock: what a date typed as "ends on" means (the first
/// day not covered, like every end date of the project).
pub async fn day_start(
    tx: &impl tokio_postgres::GenericClient,
    day: NaiveDate,
    timezone: &str,
) -> Result<DateTime<Utc>> {
    let rows = tx
        .query_typed(
            "SELECT ($1::date::timestamp AT TIME ZONE $2)",
            &[(&day, Type::DATE), (&timezone, Type::TEXT)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Creates the grant for a membership of the actor's school and audits it as `grant.created` with
/// the actor, the time and the reason. The holder's next request carries the permission.
pub async fn create(
    req: &Request<'_>,
    new: &NewGrant<'_>,
) -> std::result::Result<GrantRow, GrantError> {
    let reason = new.reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(GrantError::ReasonRequired);
    }
    // The holder, locked so that two grants of the same permission cannot both pass the duplicate check.
    let rows = req
        .tx
        .query_typed(
            "SELECT m.role::text, m.status::text FROM memberships m WHERE m.id = $1 FOR UPDATE",
            &[(&new.membership_id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(GrantError::NotFound)?;
    let role_text: String = row.try_get(0).map_err(Error::from)?;
    let status: String = row.try_get(1).map_err(Error::from)?;
    if status == "ended" {
        return Err(GrantError::MembershipEnded);
    }
    let role = Role::parse(&role_text)
        .ok_or_else(|| Error::Data(format!("unknown role `{role_text}`")))?;
    if !new.permission.applies_to(role) {
        return Err(GrantError::NotApplicable);
    }
    if let Some(ends_at) = new.ends_at {
        let future: bool = req
            .tx
            .query_typed(
                "SELECT $1::timestamptz > now()",
                &[(&ends_at, Type::TIMESTAMPTZ)],
            )
            .await?[0]
            .try_get(0)
            .map_err(Error::from)?;
        if !future {
            return Err(GrantError::EndsInPast);
        }
    }
    let scope: Option<Value> = new.group_id.map(|g| json!({ "group_id": g.to_string() }));
    let permission = new.permission.as_str();
    let duplicate: bool = req
        .tx
        .query_typed(
            "SELECT EXISTS (SELECT 1 FROM permission_grants g \
                             WHERE g.membership_id = $1 AND g.permission = $2::text::permission \
                               AND g.scope IS NOT DISTINCT FROM $3::jsonb \
                               AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now()))",
            &[(&new.membership_id, Type::UUID), (&permission, Type::TEXT), (&scope, Type::JSONB)],
        )
        .await?[0]
        .try_get(0)
        .map_err(Error::from)?;
    if duplicate {
        return Err(GrantError::AlreadyGranted);
    }

    req.tx
        .query_typed(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, scope, granted_by, ends_at, reason) \
             VALUES ($1, $2, $3, $4::text::permission, $5, $6, $7, $8)",
            &[
                (&new.grant_id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&new.membership_id, Type::UUID),
                (&permission, Type::TEXT),
                (&scope, Type::JSONB),
                (&req.actor.membership_id, Type::UUID),
                (&new.ends_at, Type::TIMESTAMPTZ),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    let mut event = AuditEvent::new(GRANT_CREATED, "permission_grant", new.grant_id)
        .reason(reason)
        .change("permission", Value::Null, json!(permission))
        .change(
            "membership_id",
            Value::Null,
            json!(new.membership_id.to_string()),
        )
        .change("route", Value::Null, json!(new.route.as_str()));
    if let Some(group) = new.group_id {
        event = event.change("group_id", Value::Null, json!(group.to_string()));
    }
    if let Some(ends_at) = new.ends_at {
        event = event.change("ends_at", Value::Null, json!(ends_at.to_rfc3339()));
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, &req.actor.school.timezone, new.grant_id)
        .await?
        .ok_or(GrantError::NotFound)
}

/// Revokes a grant that is in force, with a reason kept apart from the reason it was granted for
/// (`revoked_reason`), and audits it as `grant.revoked`. The holder's next request no longer carries
/// the permission. Refused with [`GrantError::LastManager`] when it is the school's last
/// `manage_roles` grant (FR-019; the deferred constraint of migration 0003 stays the net for a race,
/// see [`crate::memberships::is_last_manager`]).
pub async fn revoke(
    req: &Request<'_>,
    grant_id: Uuid,
    reason: &str,
) -> std::result::Result<GrantRow, GrantError> {
    let reason = reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(GrantError::ReasonRequired);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT g.membership_id, g.permission::text, \
                    (g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now())) \
               FROM permission_grants g WHERE g.id = $1 FOR UPDATE",
            &[(&grant_id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(GrantError::NotFound)?;
    let membership_id: Uuid = row.try_get(0).map_err(Error::from)?;
    let permission: String = row.try_get(1).map_err(Error::from)?;
    let in_force: bool = row.try_get(2).map_err(Error::from)?;
    if !in_force {
        return Err(GrantError::NotActive);
    }

    if permission == Permission::ManageRoles.as_str() && req.actor.school.status == "active" {
        let another: bool = req
            .tx
            .query_typed(
                "SELECT EXISTS (SELECT 1 FROM permission_grants g \
                                  JOIN memberships m ON m.school_id = g.school_id AND m.id = g.membership_id \
                                 WHERE m.status = 'active' AND g.id <> $1 AND g.permission = 'manage_roles' \
                                   AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now()))",
                &[(&grant_id, Type::UUID)],
            )
            .await?[0]
            .try_get(0)
            .map_err(Error::from)?;
        if !another {
            return Err(GrantError::LastManager);
        }
    }

    req.tx
        .query_typed(
            "UPDATE permission_grants SET revoked_at = now(), revoked_by = $2, revoked_reason = $3 WHERE id = $1",
            &[(&grant_id, Type::UUID), (&req.actor.membership_id, Type::UUID), (&reason, Type::TEXT)],
        )
        .await?;
    let event = AuditEvent::new(GRANT_REVOKED, "permission_grant", grant_id)
        .reason(reason)
        .change("permission", json!(permission), Value::Null)
        .change(
            "membership_id",
            json!(membership_id.to_string()),
            Value::Null,
        )
        .change("status", json!("active"), json!("revoked"));
    audit(&req.tx, req, req.request_id, &event).await?;
    get(&req.tx, &req.actor.school.timezone, grant_id)
        .await?
        .ok_or(GrantError::NotFound)
}
