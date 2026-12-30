//! An operator's access to a school (feature 053; migrations 0110 to 0112). Each call is one
//! function that checks the operator or the manager itself and records what it did.

use chrono::{DateTime, Utc};
use tokio_postgres::types::Type;
use tokio_postgres::{GenericClient, Row};
use uuid::Uuid;

use crate::Result;

/// `read` refuses every change; `act` allows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Read,
    Act,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Read => "read",
            Level::Act => "act",
        }
    }

    pub fn parse(s: &str) -> Option<Level> {
        match s {
            "read" => Some(Level::Read),
            "act" => Some(Level::Act),
            _ => None,
        }
    }
}

/// One open access of the signed-in operator.
#[derive(Clone, Debug)]
pub struct OpenAccess {
    pub access_id: Uuid,
    pub school_id: Uuid,
    pub school_slug: String,
    pub school_name_ar: String,
    pub school_name_latin: Option<String>,
    pub level: Level,
    pub reason: String,
    pub opened_at: DateTime<Utc>,
}

/// A member the operator may become.
#[derive(Clone, Debug)]
pub struct Member {
    pub membership_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub role: String,
    pub status: String,
    pub has_account: bool,
}

/// What a redeemed ticket opened.
#[derive(Clone, Debug)]
pub struct Entered {
    pub membership_id: Uuid,
    pub school_slug: String,
    /// The role of the address: `director` for "Manbitna support".
    pub role: String,
}

/// `None` for a wrong or expired code; the attempt is counted.
pub async fn open(
    client: &impl GenericClient,
    token_hash: &[u8],
    school_id: Uuid,
    level: Level,
    reason: &str,
    code_hmac: &[u8],
) -> Result<Option<Uuid>> {
    let rows = client
        .query_typed(
            "SELECT app.open_operator_access($1, $2, $3, $4, $5)",
            &[
                (&token_hash, Type::BYTEA),
                (&school_id, Type::UUID),
                (&level.as_str(), Type::TEXT),
                (&reason, Type::TEXT),
                (&code_hmac, Type::BYTEA),
            ],
        )
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.flatten())
}

/// The operator ends their own access from the console: pass the session. A school manager ends one
/// from their own request: pass `None`, on the request's transaction. `false` when already ended.
pub async fn end(client: &impl GenericClient, access_id: Uuid, token_hash: Option<&[u8]>) -> Result<bool> {
    let rows = client
        .query_typed("SELECT app.end_operator_access($1, $2)", &[(&access_id, Type::UUID), (&token_hash, Type::BYTEA)])
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?.unwrap_or(false))
}

pub async fn mine(client: &impl GenericClient, token_hash: &[u8]) -> Result<Vec<OpenAccess>> {
    let rows = client.query_typed("SELECT * FROM app.my_operator_accesses($1)", &[(&token_hash, Type::BYTEA)]).await?;
    rows.iter()
        .map(|r: &Row| {
            let level: String = r.try_get("level")?;
            Ok(OpenAccess {
                access_id: r.try_get("access_id")?,
                school_id: r.try_get("school_id")?,
                school_slug: r.try_get("school_slug")?,
                school_name_ar: r.try_get("school_name_ar")?,
                school_name_latin: r.try_get("school_name_latin")?,
                level: Level::parse(&level).ok_or_else(|| crate::Error::Data(format!("unknown level `{level}`")))?,
                reason: r.try_get("reason")?,
                opened_at: r.try_get("opened_at")?,
            })
        })
        .collect()
}

/// `search` is normalised like `persons.name_search` ([`crate::persons::name_search`]).
pub async fn members(
    client: &impl GenericClient,
    token_hash: &[u8],
    access_id: Uuid,
    search: Option<&str>,
    role: Option<&str>,
) -> Result<Vec<Member>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.operator_access_members($1, $2, $3, $4)",
            &[(&token_hash, Type::BYTEA), (&access_id, Type::UUID), (&search, Type::TEXT), (&role, Type::TEXT)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Member {
                membership_id: r.try_get("membership_id")?,
                name_ar: r.try_get("name_ar")?,
                name_latin: r.try_get("name_latin")?,
                role: r.try_get("role")?,
                status: r.try_get("status")?,
                has_account: r.try_get("has_account")?,
            })
        })
        .collect()
}

/// `membership_id: None` enters as "Manbitna support".
pub async fn create_ticket(
    client: &impl GenericClient,
    token_hash: &[u8],
    access_id: Uuid,
    membership_id: Option<Uuid>,
    ticket_hash: &[u8],
) -> Result<()> {
    client
        .query_typed(
            "SELECT app.create_entry_ticket($1, $2, $3, $4)",
            &[(&token_hash, Type::BYTEA), (&access_id, Type::UUID), (&membership_id, Type::UUID), (&ticket_hash, Type::BYTEA)],
        )
        .await?;
    Ok(())
}

/// `client_kind` is `web`, `ios` or `android`. `None` for a ticket that is used, expired or ended.
pub async fn redeem_ticket(
    client: &impl GenericClient,
    ticket_hash: &[u8],
    session_token_hash: &[u8],
    client_kind: &str,
) -> Result<Option<Entered>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.redeem_entry_ticket($1, $2, $3::text::public.client_kind)",
            &[(&ticket_hash, Type::BYTEA), (&session_token_hash, Type::BYTEA), (&client_kind, Type::TEXT)],
        )
        .await?;
    rows.first()
        .map(|r| {
            Ok(Entered {
                membership_id: r.try_get("membership_id")?,
                school_slug: r.try_get("school_slug")?,
                role: r.try_get("role")?,
            })
        })
        .transpose()
}

/// One access to a school, open or past.
#[derive(Clone, Debug)]
pub struct SchoolAccessRow {
    pub access_id: Uuid,
    pub operator_email: String,
    pub level: Level,
    pub reason: String,
    pub opened_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

/// Inside a console transaction ([`crate::operator::begin_console`]).
pub async fn school_accesses(client: &impl GenericClient, school_id: Uuid) -> Result<Vec<SchoolAccessRow>> {
    let rows = client.query_typed("SELECT * FROM app.operator_school_accesses($1)", &[(&school_id, Type::UUID)]).await?;
    rows.iter()
        .map(|r| {
            let level: String = r.try_get("level")?;
            Ok(SchoolAccessRow {
                access_id: r.try_get("access_id")?,
                operator_email: r.try_get("operator_email")?,
                level: Level::parse(&level).ok_or_else(|| crate::Error::Data(format!("unknown level `{level}`")))?,
                reason: r.try_get("reason")?,
                opened_at: r.try_get("opened_at")?,
                ended_at: r.try_get("ended_at")?,
            })
        })
        .collect()
}

/// One email still to send about an access.
#[derive(Clone, Debug)]
pub struct Notice {
    pub id: Uuid,
    pub email: Option<String>,
    pub language: String,
    /// `opened`, `ended`, `address_changed` or `permissions_changed`.
    pub kind: String,
    pub school_slug: String,
    pub school_name_ar: String,
    pub operator_email: String,
    pub level: Level,
    pub reason: String,
    /// On the school's clock.
    pub happened_at: chrono::NaiveDateTime,
    pub month_names: String,
    pub calendar_display: String,
    /// The recipient's role in the school.
    pub role: String,
    /// Whose address or permissions changed.
    pub subject_name: Option<String>,
    /// Written to the address the person had before the change.
    pub to_old: bool,
}

/// The unsent notices of the job's school.
pub async fn pending_notices(job: &crate::context::Job<'_>) -> Result<Vec<Notice>> {
    let rows = job.tx.query_typed("SELECT n.*, s.month_names::text AS month_names, s.calendar_display::text AS calendar_display \
                         FROM app.pending_operator_notices() n JOIN schools s ON s.id = (SELECT app.current_school_id())", &[]).await?;
    rows.iter()
        .map(|r| {
            let level: String = r.try_get("level")?;
            Ok(Notice {
                id: r.try_get("notice_id")?,
                email: r.try_get("email")?,
                language: r.try_get("language")?,
                kind: r.try_get("kind")?,
                school_slug: r.try_get("school_slug")?,
                school_name_ar: r.try_get("school_name_ar")?,
                operator_email: r.try_get("operator_email")?,
                level: Level::parse(&level).ok_or_else(|| crate::Error::Data(format!("unknown level `{level}`")))?,
                reason: r.try_get("reason")?,
                happened_at: r.try_get("happened_at")?,
                month_names: r.try_get("month_names")?,
                calendar_display: r.try_get("calendar_display")?,
                role: r.try_get("role")?,
                subject_name: r.try_get("subject_name")?,
                to_old: r.try_get("to_old")?,
            })
        })
        .collect()
}

/// Counts an attempt; `done` closes the notice.
pub async fn notice_attempted(job: &crate::context::Job<'_>, id: Uuid, done: bool) -> Result<()> {
    job.tx
        .execute_typed(
            "UPDATE operator_access_notices SET attempts = attempts + 1, processed_at = CASE WHEN $2 THEN now() END \
             WHERE id = $1",
            &[(&id, Type::UUID), (&done, Type::BOOL)],
        )
        .await?;
    Ok(())
}

/// Schools with notices to send, for the every-tick sweep.
pub async fn schools_with_notices(client: &impl GenericClient) -> Result<Vec<Uuid>> {
    let rows = client.query_typed("SELECT * FROM app.schools_with_operator_notices()", &[]).await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// An access as the school reads it, times on the school's clock.
#[derive(Clone, Debug)]
pub struct SchoolSideAccess {
    pub id: Uuid,
    pub operator_email: String,
    pub level: Level,
    pub reason: String,
    pub opened_at: chrono::NaiveDateTime,
    pub ended_at: Option<chrono::NaiveDateTime>,
    /// The members acted as, by name; `None` when the operator only worked as themself.
    pub impersonated: Option<String>,
}

/// The accesses to the request's school, open ones first. Direction only.
pub async fn of_school(client: &impl GenericClient) -> Result<Vec<SchoolSideAccess>> {
    let rows = client.query_typed("SELECT * FROM app.school_operator_accesses()", &[]).await?;
    rows.iter()
        .map(|r| {
            let level: String = r.try_get("level")?;
            Ok(SchoolSideAccess {
                id: r.try_get("access_id")?,
                operator_email: r.try_get("operator_email")?,
                level: Level::parse(&level).ok_or_else(|| crate::Error::Data(format!("unknown level `{level}`")))?,
                reason: r.try_get("reason")?,
                opened_at: r.try_get("opened_at")?,
                ended_at: r.try_get("ended_at")?,
                impersonated: r.try_get("impersonated")?,
            })
        })
        .collect()
}
