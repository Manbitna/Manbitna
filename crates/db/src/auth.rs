//! Wrappers of the authentication functions that need no request context (feature 001 T090, T042,
//! T043).
//!
//! All are `SECURITY DEFINER` functions (migrations 0007 to 0009). None needs a school: a session
//! is proven by its token, a sign-in code by its HMAC, an invitation by its link, and the purge
//! touches only transient credentials. They run outside an explicit transaction, so the attempt a
//! wrong code counts is committed with the statement.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;

use crate::Result;
use crate::context::MembershipChoice;

/// The kind of client a session is for (`client_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientKind {
    Web,
    Android,
    Ios,
}

impl ClientKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ClientKind::Web => "web",
            ClientKind::Android => "android",
            ClientKind::Ios => "ios",
        }
    }
}

/// `app.request_sign_in_code`: stores a code (by its HMAC) for a known, enabled address within the
/// rate limit. Returns whether the caller should email the code; false for an unknown address and
/// for a rate-limited one, and the caller answers identically in every case.
pub async fn request_sign_in_code(client: &impl GenericClient, email: &str, code_hmac: &[u8]) -> Result<bool> {
    let rows = client
        .query_typed(
            "SELECT app.request_sign_in_code($1::text::citext, $2, NULL)",
            &[(&email, Type::TEXT), (&code_hmac, Type::BYTEA)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// `app.verify_sign_in_code`: consumes the code and starts a session whose token hash the caller
/// supplies. The memberships come back (one row without a `membership_id` when the account has
/// none). No rows when the code is wrong, expired, locked or used; a wrong code counts an attempt.
pub async fn verify_sign_in_code(
    client: &impl GenericClient,
    email: &str,
    code_hmac: &[u8],
    session_token_hash: &[u8],
    kind: ClientKind,
    device_label: Option<&str>,
) -> Result<Vec<MembershipChoice>> {
    let kind = kind.as_str();
    let rows = client
        .query_typed(
            "SELECT * FROM app.verify_sign_in_code($1::text::citext, $2, $3, $4::text::client_kind, $5)",
            &[
                (&email, Type::TEXT),
                (&code_hmac, Type::BYTEA),
                (&session_token_hash, Type::BYTEA),
                (&kind, Type::TEXT),
                (&device_label, Type::TEXT),
            ],
        )
        .await?;
    rows.iter().map(MembershipChoice::from_row).collect()
}

/// The state of an address's latest sign-in code (`app.sign_in_code_status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeStatus {
    pub attempts: i16,
    pub expired: bool,
    pub consumed: bool,
}

/// `app.sign_in_code_status`: `None` when the address has no code at all.
pub async fn sign_in_code_status(client: &impl GenericClient, email: &str) -> Result<Option<CodeStatus>> {
    let rows = client
        .query_typed(
            "SELECT attempts, expired, consumed FROM app.sign_in_code_status($1::text::citext)",
            &[(&email, Type::TEXT)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(CodeStatus {
                attempts: r.try_get(0)?,
                expired: r.try_get(1)?,
                consumed: r.try_get(2)?,
            })
        })
        .transpose()
}

/// `app.accept_invitation`: accepts the invitation (single use, 7 days), links or creates the
/// account, activates the membership, starts a session and audits it. No rows when the link is
/// unknown, used, expired or revoked.
pub async fn accept_invitation(
    client: &impl GenericClient,
    invitation_token_hash: &[u8],
    session_token_hash: &[u8],
    kind: ClientKind,
    device_label: Option<&str>,
) -> Result<Vec<MembershipChoice>> {
    let kind = kind.as_str();
    let rows = client
        .query_typed(
            "SELECT * FROM app.accept_invitation($1, $2, $3::text::client_kind, $4)",
            &[
                (&invitation_token_hash, Type::BYTEA),
                (&session_token_hash, Type::BYTEA),
                (&kind, Type::TEXT),
                (&device_label, Type::TEXT),
            ],
        )
        .await?;
    rows.iter().map(MembershipChoice::from_row).collect()
}

/// What the invitation landing page shows (`app.invitation_preview`).
#[derive(Clone, Debug)]
pub struct InvitationPreview {
    pub school_slug: String,
    pub school_name_ar: String,
    pub school_name_latin: Option<String>,
    pub palette_id: String,
    /// The retired 009 typeface choice: an opaque stored string, returned to installed apps and
    /// otherwise ignored (012 research R13).
    pub typeface: String,
    pub default_language: String,
    pub digit_system: String,
    /// Database value of the role.
    pub role: String,
    pub person_name_ar: Option<String>,
    pub person_name_latin: Option<String>,
    /// The school's logo (`/logos/{key}`), if it has one.
    pub logo_object_key: Option<String>,
}

/// `None` when the link is unknown, used, expired, revoked or belongs to a different requested school.
pub async fn invitation_preview(
    client: &impl GenericClient,
    invitation_token_hash: &[u8],
    school: Option<&str>,
) -> Result<Option<InvitationPreview>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.invitation_preview($1) WHERE $2::text IS NULL OR school_slug = $2",
            &[(&invitation_token_hash, Type::BYTEA), (&school, Type::TEXT)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(InvitationPreview {
                school_slug: r.try_get("school_slug")?,
                school_name_ar: r.try_get("school_name_ar")?,
                school_name_latin: r.try_get("school_name_latin")?,
                palette_id: r.try_get("palette_id")?,
                typeface: r.try_get("typeface")?,
                default_language: r.try_get("default_language")?,
                digit_system: r.try_get("digit_system")?,
                role: r.try_get("role")?,
                person_name_ar: r.try_get("person_name_ar")?,
                person_name_latin: r.try_get("person_name_latin")?,
                logo_object_key: r.try_get("logo_object_key")?,
            })
        })
        .transpose()
}

/// `app.sign_out_all`: ends every live session of the token's account. Returns how many ended.
pub async fn sign_out_all(client: &impl GenericClient, session_token_hash: &[u8]) -> Result<u32> {
    let rows = client
        .query_typed("SELECT app.sign_out_all($1)", &[(&session_token_hash, Type::BYTEA)])
        .await?;
    let n: i32 = rows[0].try_get(0)?;
    Ok(u32::try_from(n).unwrap_or(0))
}

/// `app.revoke_sessions`: ends every session of `account_id`, as the request's actor (the caller
/// ends its own sessions, or an administrator those of a person in the school). Needs the request
/// context; audited by the function. Returns how many ended.
pub async fn revoke_sessions(client: &impl GenericClient, account_id: uuid::Uuid, reason: &str) -> Result<u32> {
    let rows = client
        .query_typed(
            "SELECT app.revoke_sessions($1, $2)",
            &[(&account_id, Type::UUID), (&reason, Type::TEXT)],
        )
        .await?;
    let n: i32 = rows[0].try_get(0)?;
    Ok(u32::try_from(n).unwrap_or(0))
}

/// `app.sign_out`: ends the one session with this token hash (FR-010 single sign-out; the API
/// `/auth/sign-out`), with `revoked_reason` "sign out". Returns whether a live session was ended;
/// an unknown or already revoked token returns false and changes nothing.
pub async fn sign_out(client: &impl GenericClient, session_token_hash: &[u8]) -> Result<bool> {
    let rows = client
        .query_typed(
            "SELECT app.sign_out($1)",
            &[(&session_token_hash, Type::BYTEA)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// `app.purge_sign_in_codes`: removes sign-in codes older than 24 hours (the daily job). Returns
/// how many were removed.
pub async fn purge_sign_in_codes(client: &impl GenericClient) -> Result<u64> {
    let rows = client
        .query_typed("SELECT app.purge_sign_in_codes()", &[])
        .await?;
    let removed: i64 = rows[0].try_get(0)?;
    Ok(u64::try_from(removed).unwrap_or(0))
}

/// School metadata returned by the 065 connect handoff functions.
#[derive(Clone, Debug)]
pub struct ConnectSchool {
    pub school_id: uuid::Uuid,
    pub school_slug: String,
    pub school_name_ar: String,
    pub school_name_latin: Option<String>,
    pub palette_id: String,
}

/// One active non-support membership row returned by `app.verify_connect_code`.
#[derive(Clone, Debug)]
pub struct ConnectMembership {
    pub school: ConnectSchool,
    pub role: String,
    pub person_name_ar: Option<String>,
    pub person_name_latin: Option<String>,
    pub person_form_of_address: Option<String>,
}

/// Outcome of `app.verify_connect_code`.
#[derive(Clone, Debug)]
pub enum ConnectVerification {
    /// Code was wrong, expired, locked, consumed, or the account is disabled.
    Rejected,
    /// Valid code, but the account holds zero active non-support school memberships.
    Empty,
    /// Valid code for a single school; `token_hash` was persisted as a 60-second entry ticket.
    Ticket {
        school: ConnectSchool,
        memberships: Vec<ConnectMembership>,
    },
    /// Valid code across two or more schools; `token_hash` was persisted as a 5-minute choice grant.
    Grant {
        memberships: Vec<ConnectMembership>,
    },
}

/// `app.verify_connect_code` (feature 065): verifies the six-digit code without starting a session
/// on `manbitna.com`. Mints either a 60-second ticket (1 school) or a 5-minute choice grant (2+
/// schools) under `token_hash`.
pub async fn verify_connect_code(
    client: &impl GenericClient,
    email: &str,
    code_hmac: &[u8],
    token_hash: &[u8],
) -> Result<ConnectVerification> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.verify_connect_code($1::text::citext, $2, $3)",
            &[(&email, Type::TEXT), (&code_hmac, Type::BYTEA), (&token_hash, Type::BYTEA)],
        )
        .await?;
    let Some(first) = rows.first() else {
        return Ok(ConnectVerification::Rejected);
    };
    let outcome: String = first.try_get("outcome")?;
    if outcome == "empty" {
        return Ok(ConnectVerification::Empty);
    }
    let memberships: Vec<ConnectMembership> = rows
        .iter()
        .map(|r| {
            Ok(ConnectMembership {
                school: ConnectSchool {
                    school_id: r.try_get("school_id")?,
                    school_slug: r.try_get("school_slug")?,
                    school_name_ar: r.try_get("school_name_ar")?,
                    school_name_latin: r.try_get("school_name_latin")?,
                    palette_id: r.try_get("palette_id")?,
                },
                role: r.try_get("role")?,
                person_name_ar: r.try_get("person_name_ar")?,
                person_name_latin: r.try_get("person_name_latin")?,
                person_form_of_address: r.try_get("person_form_of_address")?,
            })
        })
        .collect::<Result<_>>()?;
    match outcome.as_str() {
        "ticket" => Ok(ConnectVerification::Ticket {
            school: memberships[0].school.clone(),
            memberships,
        }),
        "grant" => Ok(ConnectVerification::Grant { memberships }),
        other => Err(crate::Error::Data(format!("unknown connect outcome `{other}`"))),
    }
}

/// `app.exchange_connect_grant` (feature 065): atomically consumes a 5-minute school-choice grant
/// and mints a 60-second ticket bound to `school_slug`. Returns `None` if invalid, expired, used,
/// or unauthorized.
pub async fn exchange_connect_grant(
    client: &impl GenericClient,
    grant_hash: &[u8],
    school_slug: &str,
    ticket_hash: &[u8],
) -> Result<Option<ConnectSchool>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.exchange_connect_grant($1, $2, $3)",
            &[(&grant_hash, Type::BYTEA), (&school_slug, Type::TEXT), (&ticket_hash, Type::BYTEA)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(ConnectSchool {
                school_id: r.try_get("school_id")?,
                school_slug: r.try_get("school_slug")?,
                school_name_ar: r.try_get("school_name_ar")?,
                school_name_latin: r.try_get("school_name_latin")?,
                palette_id: r.try_get("palette_id")?,
            })
        })
        .transpose()
}

/// `app.redeem_connect_ticket` (feature 065): atomically consumes a 60-second school-entry ticket
/// bound to `school_slug`, starts a session, and returns only that school's active non-support
/// memberships.
pub async fn redeem_connect_ticket(
    client: &impl GenericClient,
    ticket_hash: &[u8],
    school_slug: &str,
    session_token_hash: &[u8],
    kind: ClientKind,
    device_label: Option<&str>,
) -> Result<Vec<MembershipChoice>> {
    let kind = kind.as_str();
    let rows = client
        .query_typed(
            "SELECT * FROM app.redeem_connect_ticket($1, $2, $3, $4::text::public.client_kind, $5)",
            &[
                (&ticket_hash, Type::BYTEA),
                (&school_slug, Type::TEXT),
                (&session_token_hash, Type::BYTEA),
                (&kind, Type::TEXT),
                (&device_label, Type::TEXT),
            ],
        )
        .await?;
    rows.iter().map(MembershipChoice::from_row).collect()
}
