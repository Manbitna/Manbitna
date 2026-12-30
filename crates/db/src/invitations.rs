//! Delivery bookkeeping of invitations (feature 001 T029, research R5).
//!
//! Creating, revoking and accepting invitations belong to the invitation functions of the
//! feature's later tasks. These helpers only cover sending: whether an invitation may still be
//! emailed, the `queued_until` hold when the daily email quota is used, `sent_at`, and the daily
//! release of stale holds. All run inside a school transaction (a member's request or a system
//! job); row-level security limits them to that school. `manbitna_app` may update exactly the
//! columns they touch (migration 0004).

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// Whether the invitation is still to be emailed: pending, not yet sent, not expired.
pub async fn is_deliverable(client: &impl GenericClient, invitation_id: Uuid) -> Result<bool> {
    let rows = client
        .query_typed(
            "SELECT 1 FROM invitations \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL AND expires_at > now()",
            &[(&invitation_id, Type::UUID)],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// Records that the daily quota holds the invitation back until `until_unix_ms` (shown to the
/// office as "queued, sends tomorrow"). Returns whether a pending, unsent invitation was marked.
pub async fn set_queued_until(
    client: &impl GenericClient,
    invitation_id: Uuid,
    until_unix_ms: u64,
) -> Result<bool> {
    let seconds = until_unix_ms as f64 / 1000.0;
    let changed = client
        .execute_typed(
            "UPDATE invitations SET queued_until = to_timestamp($2) \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL",
            &[(&invitation_id, Type::UUID), (&seconds, Type::FLOAT8)],
        )
        .await?;
    Ok(changed == 1)
}

/// [`set_queued_until`] for many invitations at once (057 FR-011).
pub async fn set_many_queued_until(client: &impl GenericClient, invitations: &[Uuid], until_unix_ms: u64) -> Result<()> {
    let seconds = until_unix_ms as f64 / 1000.0;
    client
        .execute_typed(
            "UPDATE invitations SET queued_until = to_timestamp($2) \
              WHERE id = ANY($1) AND status = 'pending' AND sent_at IS NULL",
            &[(&invitations, Type::UUID_ARRAY), (&seconds, Type::FLOAT8)],
        )
        .await?;
    Ok(())
}

/// How many of the school's invitations made since `since_unix_ms` are on their way but not yet counted as
/// sent, leaving out `except`: a second batch must not count on the allowance the first one will use.
pub async fn count_on_the_way(client: &impl GenericClient, since_unix_ms: u64, except: &[Uuid]) -> Result<u32> {
    let seconds = since_unix_ms as f64 / 1000.0;
    let rows = client
        .query_typed(
            "SELECT count(*) FROM invitations \
              WHERE status = 'pending' AND sent_at IS NULL AND queued_until IS NULL \
                AND created_at >= to_timestamp($1) AND id <> ALL($2)",
            &[(&seconds, Type::FLOAT8), (&except, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(u32::try_from(rows[0].try_get::<_, i64>(0)?).unwrap_or(u32::MAX))
}

/// Records that the email went out: `sent_at = now()` and the hold cleared. Returns whether a
/// pending, unsent invitation was marked.
pub async fn mark_sent(client: &impl GenericClient, invitation_id: Uuid) -> Result<bool> {
    let changed = client
        .execute_typed(
            "UPDATE invitations SET sent_at = now(), queued_until = NULL \
              WHERE id = $1 AND status = 'pending' AND sent_at IS NULL",
            &[(&invitation_id, Type::UUID)],
        )
        .await?;
    Ok(changed == 1)
}

/// The daily "quota release" reconciliation: clears `queued_until` on invitations that no longer
/// wait for an email (sent, revoked, accepted or expired), so the office never sees a stale
/// "queued" label. Returns how many were cleared.
pub async fn release_stale_holds(client: &impl GenericClient) -> Result<u64> {
    let changed = client
        .execute_typed(
            "UPDATE invitations SET queued_until = NULL \
              WHERE queued_until IS NOT NULL \
                AND (sent_at IS NOT NULL OR status <> 'pending' OR expires_at <= now())",
            &[],
        )
        .await?;
    Ok(changed)
}

// ---------------------------------------------------------------------------------------------
// Creating, revoking and resending (feature 001 T044, T047; FR-006, FR-007, FR-020)
// ---------------------------------------------------------------------------------------------
//
// These run inside the request of a signed-in office user (`Request`), so row-level security holds
// them to the actor's school, and they write the audit trail in the same transaction (one
// `invitation.*` event each; initial grants add one `grant.created` each). The token never reaches
// this module except as its SHA-256; the caller keeps the raw token to put in the link.

use chrono::{DateTime, NaiveDate, Utc};
use domain::auth::{InvitationStatus, effective_invitation_status};
use domain::{Permission, Role, default_permissions};
use serde_json::{Value, json};
use tokio_postgres::error::SqlState;

use crate::audit::{AuditEvent, audit_many};
use crate::context::Request;
use crate::Error;

/// Why an invitation could not be made, revoked or resent. The first four are answers a person can
/// act on; `Db` is a failure.
#[derive(Debug)]
pub enum InviteError {
    /// The person has no email address: add one, then invite (FR-008).
    NoEmail,
    /// The person already holds, or has been invited to, this role.
    MembershipExists,
    /// `ends_on` is not after `starts_on`.
    InvalidWindow,
    /// No such invitation or person in this school.
    NotFound,
    /// The invitation is not open any more (accepted, revoked, expired where pending is needed).
    NotOpen,
    /// A permission that means nothing for the role (057 FR-016).
    PermissionNotApplicable,
    Db(Error),
}

impl std::fmt::Display for InviteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InviteError::NoEmail => f.write_str("the person has no email address"),
            InviteError::MembershipExists => f.write_str("the person already holds this role"),
            InviteError::InvalidWindow => f.write_str("the membership window ends before it starts"),
            InviteError::NotFound => f.write_str("no such invitation or person"),
            InviteError::NotOpen => f.write_str("the invitation is not open"),
            InviteError::PermissionNotApplicable => f.write_str("a permission does not apply to the role"),
            InviteError::Db(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for InviteError {}

impl From<Error> for InviteError {
    fn from(e: Error) -> Self {
        InviteError::Db(e)
    }
}

impl From<tokio_postgres::Error> for InviteError {
    fn from(e: tokio_postgres::Error) -> Self {
        if e.code() == Some(&SqlState::UNIQUE_VIOLATION) {
            InviteError::MembershipExists
        } else {
            InviteError::Db(Error::Postgres(e))
        }
    }
}

/// What the office sees of an invitation. `queued` is the state of a pending invitation that the
/// daily email quota holds back (data-model.md `Invitation.queued_until`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvitationState {
    Queued,
    Pending,
    Accepted,
    Expired,
    Revoked,
}

impl InvitationState {
    pub fn as_str(self) -> &'static str {
        match self {
            InvitationState::Queued => "queued",
            InvitationState::Pending => "pending",
            InvitationState::Accepted => "accepted",
            InvitationState::Expired => "expired",
            InvitationState::Revoked => "revoked",
        }
    }

    /// The office-facing state from the stored columns and the clock.
    pub fn of(
        status: InvitationStatus,
        expires_at: DateTime<Utc>,
        queued_until: Option<DateTime<Utc>>,
        sent_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> InvitationState {
        match effective_invitation_status(status, expires_at, now) {
            InvitationStatus::Pending if sent_at.is_none() && queued_until.is_some_and(|q| q > now) => {
                InvitationState::Queued
            }
            InvitationStatus::Pending => InvitationState::Pending,
            InvitationStatus::Accepted => InvitationState::Accepted,
            InvitationStatus::Expired => InvitationState::Expired,
            InvitationStatus::Revoked => InvitationState::Revoked,
        }
    }
}

/// One invitation with the membership it offers.
#[derive(Clone, Debug)]
pub struct InvitationRecord {
    pub invitation_id: Uuid,
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub email: String,
    pub role: Role,
    pub state: InvitationState,
    pub expires_at: DateTime<Utc>,
    pub queued_until: Option<DateTime<Utc>>,
}

/// What an inviter may know about a person's account (057 data-model `AccountState`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AccountRow {
    pub has_email: bool,
    pub has_account: bool,
    pub guardian: bool,
    pub student: bool,
    pub staff: bool,
    /// A pending, unexpired invitation, sent or held by the daily quota.
    pub pending: Option<Uuid>,
}

/// The columns of an [`AccountRow`] of a person `p`: the one definition of the states (057 research R1).
const ACCOUNT_COLUMNS: &str = "p.email IS NOT NULL, \
    EXISTS (SELECT 1 FROM memberships m WHERE m.school_id = p.school_id AND m.person_id = p.id \
             AND m.account_id IS NOT NULL AND m.status <> 'ended'), \
    EXISTS (SELECT 1 FROM guardians g WHERE g.school_id = p.school_id AND g.person_id = p.id), \
    (SELECT i.id FROM memberships m JOIN invitations i ON i.school_id = m.school_id AND i.membership_id = m.id \
      WHERE m.school_id = p.school_id AND m.person_id = p.id AND m.status = 'invited' \
        AND i.status = 'pending' AND i.expires_at > now() ORDER BY i.created_at DESC LIMIT 1), \
    EXISTS (SELECT 1 FROM students s WHERE s.school_id = p.school_id AND s.person_id = p.id), \
    EXISTS (SELECT 1 FROM staff s WHERE s.school_id = p.school_id AND s.person_id = p.id)";

/// The [`ACCOUNT_COLUMNS`] of a row, from column `at`.
fn account_row(r: &tokio_postgres::Row, at: usize) -> Result<AccountRow> {
    Ok(AccountRow {
        has_email: r.try_get(at)?,
        has_account: r.try_get(at + 1)?,
        guardian: r.try_get(at + 2)?,
        pending: r.try_get(at + 3)?,
        student: r.try_get(at + 4)?,
        staff: r.try_get(at + 5)?,
    })
}

/// The account state of each of `people`, in one round trip. Request context only.
pub async fn account_states(
    tx: &impl GenericClient,
    people: &[Uuid],
) -> Result<std::collections::HashMap<Uuid, AccountRow>> {
    let sql = format!("SELECT p.id, {ACCOUNT_COLUMNS} FROM persons p WHERE p.id = ANY($1) AND p.archived_at IS NULL");
    let rows = tx.query_typed(&sql, &[(&people, Type::UUID_ARRAY)]).await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, account_row(r, 1)?))).collect()
}

/// A guardian of a pupil, for the pupil's row in a list (057 FR-023): a name and a state, never a contact.
#[derive(Clone, Debug)]
pub struct FamilyMember {
    pub person_id: Uuid,
    pub name: String,
    pub account: AccountRow,
}

/// The guardians of each of `students` on `on`, in priority order, with their account states, in one round
/// trip.
pub async fn family_states(
    tx: &impl GenericClient,
    students: &[Uuid],
    on: NaiveDate,
) -> Result<std::collections::HashMap<Uuid, Vec<FamilyMember>>> {
    let sql = format!(
        "SELECT l.student_id, p.id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, ''), {ACCOUNT_COLUMNS} \
           FROM guardian_links l \
           JOIN guardians gu ON gu.school_id = l.school_id AND gu.id = l.guardian_id \
           JOIN persons p ON p.school_id = gu.school_id AND p.id = gu.person_id AND p.archived_at IS NULL \
          WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = ANY($1) \
            AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
          ORDER BY l.priority, l.starts_on, l.id"
    );
    let mut out: std::collections::HashMap<Uuid, Vec<FamilyMember>> = std::collections::HashMap::new();
    for r in tx.query_typed(&sql, &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)]).await? {
        let member = FamilyMember { person_id: r.try_get(1)?, name: r.try_get(2)?, account: account_row(&r, 3)? };
        out.entry(r.try_get(0)?).or_default().push(member);
    }
    Ok(out)
}

/// Which of `people` are guardians of the school (a merged duplicate is not), and whether a current link of
/// theirs is still unverified.
pub async fn guardians_among(
    tx: &impl GenericClient,
    people: &[Uuid],
    on: NaiveDate,
) -> Result<std::collections::HashMap<Uuid, bool>> {
    let rows = tx
        .query_typed(
            "SELECT g.person_id, EXISTS (SELECT 1 FROM guardian_links l \
                      WHERE l.school_id = g.school_id AND l.guardian_id = g.id AND l.verified_at IS NULL \
                        AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)) \
               FROM guardians g WHERE g.person_id = ANY($1) AND g.merged_into IS NULL",
            &[(&people, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}

/// The invitation of a still-invited membership of this role: its id and whether it has expired.
pub async fn open_invitation(tx: &impl GenericClient, person: Uuid, role: Role) -> Result<Option<(Uuid, bool, bool)>> {
    let rows = tx
        .query_typed(
            "SELECT i.id, i.expires_at <= now() OR i.status = 'expired', i.status = 'pending' \
               FROM memberships m JOIN invitations i ON i.school_id = m.school_id AND i.membership_id = m.id \
              WHERE m.person_id = $1 AND m.role = $2::text::role AND m.status = 'invited' \
                AND i.status IN ('pending', 'expired') ORDER BY i.created_at DESC LIMIT 1",
            &[(&person, Type::UUID), (&role.as_str(), Type::TEXT)],
        )
        .await?;
    rows.first().map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?))).transpose()
}

const RECORD_SELECT: &str = "SELECT i.id, i.membership_id, m.person_id, i.email::text, m.role::text, \
        i.status::text, i.expires_at, i.queued_until, i.sent_at, now() \
     FROM invitations i JOIN memberships m ON m.school_id = i.school_id AND m.id = i.membership_id";

fn record_of(row: &tokio_postgres::Row) -> std::result::Result<InvitationRecord, Error> {
    let role_text: String = row.try_get(4)?;
    let status_text: String = row.try_get(5)?;
    let expires_at: DateTime<Utc> = row.try_get(6)?;
    let queued_until: Option<DateTime<Utc>> = row.try_get(7)?;
    let sent_at: Option<DateTime<Utc>> = row.try_get(8)?;
    let now: DateTime<Utc> = row.try_get(9)?;
    let status = InvitationStatus::parse(&status_text)
        .ok_or_else(|| Error::Data(format!("unknown invitation status `{status_text}`")))?;
    Ok(InvitationRecord {
        invitation_id: row.try_get(0)?,
        membership_id: row.try_get(1)?,
        person_id: row.try_get(2)?,
        email: row.try_get(3)?,
        role: Role::parse(&role_text).ok_or_else(|| Error::Data(format!("unknown role `{role_text}`")))?,
        state: InvitationState::of(status, expires_at, queued_until, sent_at, now),
        expires_at,
        queued_until,
    })
}

/// One invitation of the actor's school, or `None`.
pub async fn get(tx: &impl GenericClient, invitation_id: Uuid) -> Result<Option<InvitationRecord>> {
    let rows = tx
        .query_typed(&format!("{RECORD_SELECT} WHERE i.id = $1"), &[(&invitation_id, Type::UUID)])
        .await?;
    rows.first().map(record_of).transpose()
}

/// Everything `create` needs. The caller generates the ids (UUIDv7), the token and its hash, and
/// `expires_at` from `domain::auth::invitation_expires_at`.
#[derive(Clone, Debug)]
pub struct NewInvitation<'a> {
    pub invitation_id: Uuid,
    /// The id of the pending membership this invitation offers.
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub role: Role,
    pub token_hash: [u8; 32],
    pub expires_at: DateTime<Utc>,
    /// First day of the membership; the school's today when absent.
    pub starts_on: Option<NaiveDate>,
    /// Exclusive end of the membership window; open-ended when absent.
    pub ends_on: Option<NaiveDate>,
    /// Grants beyond the role's defaults (`domain::default_permissions`).
    pub grants: &'a [Permission],
}

/// The school's today, as its timezone sees it.
async fn school_today(req: &Request<'_>) -> Result<NaiveDate> {
    let timezone = req.actor.school.timezone.as_str();
    let rows = req
        .tx
        .query_typed(
            "SELECT (now() AT TIME ZONE $1)::date",
            &[(&timezone, Type::TEXT)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// Creates the pending membership, the invitation, the grants (the role's defaults and the extra
/// ones, each with the reason it was given) and the audit events.
pub async fn create(
    req: &Request<'_>,
    new: &NewInvitation<'_>,
) -> std::result::Result<InvitationRecord, InviteError> {
    let actor = &req.actor;
    let rows = req
        .tx
        .query_typed(
            "SELECT p.email::text FROM persons p WHERE p.id = $1 AND p.archived_at IS NULL",
            &[(&new.person_id, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(InviteError::NotFound);
    };
    let email: Option<String> = row.try_get(0).map_err(Error::from)?;
    let Some(email) = email else {
        return Err(InviteError::NoEmail);
    };

    let starts_on = match new.starts_on {
        Some(d) => d,
        None => school_today(req).await?,
    };
    if new.ends_on.is_some_and(|end| end <= starts_on) {
        return Err(InviteError::InvalidWindow);
    }

    // Checked first, so the usual refusal leaves the transaction usable (a failed statement would
    // abort it); the partial unique index remains the safety net for a race.
    let open = req
        .tx
        .query_typed(
            "SELECT 1 FROM memberships WHERE person_id = $1 AND role = $2::text::role AND status <> 'ended'",
            &[(&new.person_id, Type::UUID), (&new.role.as_str(), Type::TEXT)],
        )
        .await?;
    if !open.is_empty() {
        return Err(InviteError::MembershipExists);
    }
    req.tx
        .query_typed(
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on, ends_on, created_by) \
             VALUES ($1, $2, $3, $4::text::role, 'invited', $5, $6, $7)",
            &[
                (&new.membership_id, Type::UUID),
                (&actor.school_id, Type::UUID),
                (&new.person_id, Type::UUID),
                (&new.role.as_str(), Type::TEXT),
                (&starts_on, Type::DATE),
                (&new.ends_on, Type::DATE),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    insert_invitation(req, new.invitation_id, new.membership_id, &email, &new.token_hash, new.expires_at).await?;

    // Grants: the role's defaults first, then the extra ones, each permission once.
    let mut permissions: Vec<(Permission, &str)> = default_permissions(new.role)
        .iter()
        .map(|p| (*p, "role default"))
        .collect();
    for p in new.grants {
        if !permissions.iter().any(|(q, _)| q == p) {
            permissions.push((*p, "initial grant at invitation"));
        }
    }
    let mut events = vec![
        AuditEvent::new("invitation.created", "invitation", new.invitation_id)
            .change("invitation.status", Value::Null, json!("pending"))
            .change("membership.role", Value::Null, json!(new.role.as_str()))
            .change("membership.starts_on", Value::Null, json!(starts_on.to_string()))
            .change("membership.ends_on", Value::Null, json!(new.ends_on.map(|d| d.to_string()))),
    ];
    for (permission, reason) in &permissions {
        let grant_id = new_grant(req, new.membership_id, *permission, reason).await?;
        events.push(
            AuditEvent::new("grant.created", "permission_grant", grant_id)
                .reason(reason)
                .change("permission", Value::Null, json!(permission.as_str()))
                .change("membership_id", Value::Null, json!(new.membership_id.to_string())),
        );
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;

    get(&req.tx, new.invitation_id).await?.ok_or(InviteError::NotFound)
}

/// One person of [`create_many`]. The caller generates the ids and the token, as for [`create`].
#[derive(Clone, Debug)]
pub struct ManyInvitation {
    pub person_id: Uuid,
    pub invitation_id: Uuid,
    pub membership_id: Uuid,
    pub token_hash: [u8; 32],
}

/// An invitation [`create_many`] made: what its email needs.
#[derive(Clone, Debug)]
pub struct Created {
    pub invitation_id: Uuid,
    pub email: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
}

/// Invites many people to one role with its default permissions and no dates (057 FR-008, FR-010), in a
/// fixed number of statements. An expired invitation gets a new link, as [`resend`] does. Someone without
/// an address, already waiting or already holding the role is left out of the answer, also when a second
/// request invites the same people at the same moment: the open-membership index and the row locks decide.
pub async fn create_many(
    req: &Request<'_>,
    role: Role,
    people: &[ManyInvitation],
    expires_at: DateTime<Utc>,
) -> Result<Vec<Created>> {
    let actor = &req.actor;
    let persons: Vec<Uuid> = people.iter().map(|p| p.person_id).collect();
    let invitation_ids: Vec<Uuid> = people.iter().map(|p| p.invitation_id).collect();
    let membership_ids: Vec<Uuid> = people.iter().map(|p| p.membership_id).collect();
    let hashes: Vec<&[u8]> = people.iter().map(|p| p.token_hash.as_slice()).collect();
    let starts_on = actor.school.today;
    let new: Vec<Uuid> = req
        .tx
        .query_typed(
            "INSERT INTO memberships (id, school_id, person_id, role, status, starts_on, created_by) \
             SELECT n.membership, $1, p.id, $4::text::role, 'invited', $5, $6 \
               FROM unnest($2::uuid[], $3::uuid[]) AS n(person, membership) \
               JOIN persons p ON p.school_id = $1 AND p.id = n.person \
              WHERE p.email IS NOT NULL AND p.archived_at IS NULL \
              ORDER BY p.id \
             ON CONFLICT DO NOTHING RETURNING id",
            &[
                (&actor.school_id, Type::UUID),
                (&persons, Type::UUID_ARRAY),
                (&membership_ids, Type::UUID_ARRAY),
                (&role.as_str(), Type::TEXT),
                (&starts_on, Type::DATE),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await?
        .iter()
        .map(|r| r.try_get(0))
        .collect::<std::result::Result<_, _>>()?;
    // Locked first, read after: a request that waited here sees the invitation the other one made.
    let open: Vec<Uuid> = req
        .tx
        .query_typed(
            "SELECT id FROM memberships WHERE school_id = $1 AND person_id = ANY($2) AND role = $3::text::role \
                AND status = 'invited' ORDER BY id FOR UPDATE",
            &[(&actor.school_id, Type::UUID), (&persons, Type::UUID_ARRAY), (&role.as_str(), Type::TEXT)],
        )
        .await?
        .iter()
        .map(|r| r.try_get(0))
        .collect::<std::result::Result<_, _>>()?;
    req.tx
        .query_typed(
            "UPDATE invitations SET status = 'revoked', revoked_at = now(), revoked_by = $3, queued_until = NULL \
              WHERE school_id = $1 AND membership_id = ANY($2) AND status = 'pending' AND expires_at <= now()",
            &[(&actor.school_id, Type::UUID), (&open, Type::UUID_ARRAY), (&actor.membership_id, Type::UUID)],
        )
        .await?;
    let rows = req
        .tx
        .query_typed(
            "WITH made AS (INSERT INTO invitations (id, school_id, membership_id, email, token_hash, expires_at, created_by) \
                SELECT n.invitation, $1, m.id, p.email, n.hash, $6, $7 \
                  FROM unnest($2::uuid[], $3::uuid[], $4::bytea[]) AS n(person, invitation, hash) \
                  JOIN memberships m ON m.school_id = $1 AND m.person_id = n.person AND m.id = ANY($5) \
                  JOIN persons p ON p.school_id = $1 AND p.id = n.person \
                 WHERE p.email IS NOT NULL AND p.archived_at IS NULL \
                   AND NOT EXISTS (SELECT 1 FROM invitations i WHERE i.school_id = $1 AND i.membership_id = m.id AND i.status = 'pending') \
                RETURNING id, membership_id, email::text) \
             SELECT made.id, made.membership_id, made.email, p.name_ar, p.name_latin FROM made \
               JOIN memberships m ON m.school_id = $1 AND m.id = made.membership_id \
               JOIN persons p ON p.school_id = $1 AND p.id = m.person_id",
            &[
                (&actor.school_id, Type::UUID),
                (&persons, Type::UUID_ARRAY),
                (&invitation_ids, Type::UUID_ARRAY),
                (&hashes, Type::BYTEA_ARRAY),
                (&open, Type::UUID_ARRAY),
                (&expires_at, Type::TIMESTAMPTZ),
                (&actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    let mut events = Vec::with_capacity(rows.len());
    let mut created = Vec::with_capacity(rows.len());
    for r in &rows {
        let (invitation_id, membership_id): (Uuid, Uuid) = (r.try_get(0)?, r.try_get(1)?);
        events.push(if new.contains(&membership_id) {
            AuditEvent::new("invitation.created", "invitation", invitation_id)
                .change("invitation.status", Value::Null, json!("pending"))
                .change("membership.role", Value::Null, json!(role.as_str()))
                .change("membership.starts_on", Value::Null, json!(starts_on.to_string()))
        } else {
            AuditEvent::new("invitation.resent", "invitation", invitation_id)
                .change("invitation.previous_status", json!("expired"), json!("revoked"))
        });
        created.push(Created { invitation_id, email: r.try_get(2)?, name_ar: r.try_get(3)?, name_latin: r.try_get(4)? });
    }
    let defaults: Vec<&str> = default_permissions(role).iter().map(|p| p.as_str()).collect();
    if !defaults.is_empty() && !new.is_empty() {
        let grants = req
            .tx
            .query_typed(
                "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
                 SELECT app.uuid_v7(), $1, m, d::permission, $4, 'role default' \
                   FROM unnest($2::uuid[]) m CROSS JOIN unnest($3::text[]) d \
                 RETURNING id, membership_id, permission::text",
                &[
                    (&actor.school_id, Type::UUID),
                    (&new, Type::UUID_ARRAY),
                    (&defaults, Type::TEXT_ARRAY),
                    (&actor.membership_id, Type::UUID),
                ],
            )
            .await?;
        for r in &grants {
            events.push(
                AuditEvent::new("grant.created", "permission_grant", r.try_get(0)?)
                    .reason("role default")
                    .change("permission", Value::Null, json!(r.try_get::<_, String>(2)?))
                    .change("membership_id", Value::Null, json!(r.try_get::<_, Uuid>(1)?.to_string())),
            );
        }
    }
    audit_many(&req.tx, req, req.request_id, &events).await?;
    Ok(created)
}

async fn insert_invitation(
    req: &Request<'_>,
    invitation_id: Uuid,
    membership_id: Uuid,
    email: &str,
    token_hash: &[u8; 32],
    expires_at: DateTime<Utc>,
) -> Result<()> {
    let token_hash: &[u8] = token_hash;
    req.tx
        .query_typed(
            "INSERT INTO invitations (id, school_id, membership_id, email, token_hash, expires_at, created_by) \
             VALUES ($1, $2, $3, $4::text::citext, $5, $6, $7)",
            &[
                (&invitation_id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&membership_id, Type::UUID),
                (&email, Type::TEXT),
                (&token_hash, Type::BYTEA),
                (&expires_at, Type::TIMESTAMPTZ),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

async fn new_grant(req: &Request<'_>, membership_id: Uuid, permission: Permission, reason: &str) -> Result<Uuid> {
    let rows = req
        .tx
        .query_typed(
            "INSERT INTO permission_grants (id, school_id, membership_id, permission, granted_by, reason) \
             VALUES (app.uuid_v7(), $1, $2, $3::text::permission, $4, $5) RETURNING id",
            &[
                (&req.actor.school_id, Type::UUID),
                (&membership_id, Type::UUID),
                (&permission.as_str(), Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// The invitation row locked for update, with the status of its membership.
struct Locked {
    membership_id: Uuid,
    status: InvitationStatus,
    membership_status: String,
}

async fn lock(req: &Request<'_>, invitation_id: Uuid) -> std::result::Result<Locked, InviteError> {
    let rows = req
        .tx
        .query_typed(
            "SELECT i.membership_id, i.status::text, m.status::text \
               FROM invitations i JOIN memberships m ON m.school_id = i.school_id AND m.id = i.membership_id \
              WHERE i.id = $1 FOR UPDATE OF i, m",
            &[(&invitation_id, Type::UUID)],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Err(InviteError::NotFound);
    };
    let status_text: String = row.try_get(1).map_err(Error::from)?;
    Ok(Locked {
        membership_id: row.try_get(0).map_err(Error::from)?,
        status: InvitationStatus::parse(&status_text)
            .ok_or_else(|| Error::Data(format!("unknown invitation status `{status_text}`")))?,
        membership_status: row.try_get(2).map_err(Error::from)?,
    })
}

async fn mark_revoked(req: &Request<'_>, invitation_id: Uuid) -> Result<()> {
    req.tx
        .query_typed(
            "UPDATE invitations SET status = 'revoked', revoked_at = now(), revoked_by = $2, queued_until = NULL \
              WHERE id = $1",
            &[(&invitation_id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// Revokes a pending invitation: the link stops working. When no other pending invitation offers
/// the membership, the membership ends too (`invited` to `ended`, the reason "invitation revoked"),
/// which frees the role for a new invitation. Audited as `invitation.revoked` with the reason.
pub async fn revoke(
    req: &Request<'_>,
    invitation_id: Uuid,
    reason: &str,
) -> std::result::Result<InvitationRecord, InviteError> {
    let locked = lock(req, invitation_id).await?;
    if locked.status != InvitationStatus::Pending {
        return Err(InviteError::NotOpen);
    }
    mark_revoked(req, invitation_id).await?;
    if locked.membership_status == "invited" {
        req.tx
            .query_typed(
                "UPDATE memberships m SET status = 'ended', ended_reason = 'invitation revoked', \
                        ends_on = GREATEST(m.starts_on, (now() AT TIME ZONE $3)::date) \
                  WHERE m.id = $1 AND m.status = 'invited' \
                    AND NOT EXISTS (SELECT 1 FROM invitations i WHERE i.school_id = m.school_id \
                                     AND i.membership_id = m.id AND i.id <> $2 AND i.status = 'pending')",
                &[
                    (&locked.membership_id, Type::UUID),
                    (&invitation_id, Type::UUID),
                    (&req.actor.school.timezone.as_str(), Type::TEXT),
                ],
            )
            .await?;
    }
    let event = AuditEvent::new("invitation.revoked", "invitation", invitation_id)
        .reason(reason)
        .change("invitation.status", json!("pending"), json!("revoked"));
    audit_many(&req.tx, req, req.request_id, std::slice::from_ref(&event)).await?;
    get(&req.tx, invitation_id).await?.ok_or(InviteError::NotFound)
}

/// A new link for the same pending membership (`invitation_id`'s), with a new token: the old
/// invitation, if still pending, is revoked, so only the new link works. An expired invitation can
/// be resent. Audited as one `invitation.resent` event on the new invitation. The address is the
/// person's current one, so a corrected address takes effect here.
pub async fn resend(
    req: &Request<'_>,
    invitation_id: Uuid,
    new_invitation_id: Uuid,
    token_hash: [u8; 32],
    expires_at: DateTime<Utc>,
) -> std::result::Result<InvitationRecord, InviteError> {
    let locked = lock(req, invitation_id).await?;
    if !matches!(locked.status, InvitationStatus::Pending | InvitationStatus::Expired)
        || locked.membership_status != "invited"
    {
        return Err(InviteError::NotOpen);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT p.email::text FROM memberships m JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
              WHERE m.id = $1",
            &[(&locked.membership_id, Type::UUID)],
        )
        .await?;
    let email: Option<String> = rows
        .first()
        .ok_or(InviteError::NotFound)?
        .try_get(0)
        .map_err(Error::from)?;
    let Some(email) = email else {
        return Err(InviteError::NoEmail);
    };
    if locked.status == InvitationStatus::Pending {
        mark_revoked(req, invitation_id).await?;
    }
    insert_invitation(req, new_invitation_id, locked.membership_id, &email, &token_hash, expires_at).await?;
    let event = AuditEvent::new("invitation.resent", "invitation", new_invitation_id)
        .change("invitation.replaces", Value::Null, json!(invitation_id.to_string()))
        .change("invitation.previous_status", json!(locked.status.as_str()), json!("revoked"));
    audit_many(&req.tx, req, req.request_id, std::slice::from_ref(&event)).await?;
    get(&req.tx, new_invitation_id).await?.ok_or(InviteError::NotFound)
}
