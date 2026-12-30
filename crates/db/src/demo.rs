//! The demo school's database calls (feature 010 T011; research R2, R5, R8). Compiled only with the
//! `demo` feature, and the functions they call exist only in databases migrated with
//! `migrate up --demo` (`migrations/demo/D001_demo.sql`).
//!
//! Each call is one statement. The refusals the database answers (the demo is full, one address made
//! too many copies, the copy is gone, the persona is unknown) come back as a typed [`DemoError`], so a
//! handler can answer each in its own words. None of these functions needs a request context: the
//! visit cookie, hashed, is the proof, as the token is for a sign-in (`db::auth`).

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::auth::ClientKind;

/// Why a demo call did not do its work.
#[derive(Debug)]
pub enum DemoError {
    /// The demo is full and no copy has been idle for a day (`demo_busy`).
    Busy,
    /// One address made 10 copies in an hour (`demo_rate_limited`).
    RateLimited,
    /// The visit's copy no longer exists (`demo_copy_ended`).
    CopyEnded,
    /// The persona key is not one of the copy's personas (`demo_unknown_persona`).
    UnknownPersona,
    /// The database failed.
    Db(crate::Error),
}

impl DemoError {
    /// The stable machine code of the API (`contracts/openapi.yaml` of 010).
    pub fn code(&self) -> &'static str {
        match self {
            DemoError::Busy => "demo_busy",
            DemoError::RateLimited => "demo_rate_limited",
            DemoError::CopyEnded => "demo_copy_ended",
            DemoError::UnknownPersona => "demo_unknown_persona",
            DemoError::Db(_) => "internal_error",
        }
    }
}

impl std::fmt::Display for DemoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DemoError::Db(e) => write!(f, "{e}"),
            other => f.write_str(other.code()),
        }
    }
}

impl std::error::Error for DemoError {}

impl From<crate::Error> for DemoError {
    fn from(e: crate::Error) -> Self {
        DemoError::Db(e)
    }
}

impl From<tokio_postgres::Error> for DemoError {
    fn from(e: tokio_postgres::Error) -> Self {
        DemoError::Db(e.into())
    }
}

pub type Result<T> = std::result::Result<T, DemoError>;

/// The defaults of the capacity and the per-address limit (research R8).
pub const DEFAULT_MAX_COPIES: i32 = 150;
pub const DEFAULT_COPIES_PER_HOUR: i32 = 10;

/// A persona of the entrance page (`app.demo_personas`).
#[derive(Clone, Debug)]
pub struct Persona {
    pub key: String,
    pub sort: i16,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// Database value of the role.
    pub role: String,
    /// Whether the visit asked about still has its copy.
    pub has_copy: bool,
}

/// `app.demo_personas`: the template's personas in entrance order. With a visit hash, `has_copy` says
/// whether that visit's copy is still there.
pub async fn personas(client: &impl GenericClient, visit_hash: Option<&[u8]>) -> crate::Result<Vec<Persona>> {
    let rows = client
        .query_typed(
            "SELECT key, sort, name_ar, name_latin, role, has_copy FROM app.demo_personas($1)",
            &[(&visit_hash, Type::BYTEA)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Persona {
                key: r.try_get(0)?,
                sort: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                role: r.try_get(4)?,
                has_copy: r.try_get(5)?,
            })
        })
        .collect()
}

/// `app.demo_new_copy`: a first visit. Applies the per-address limit (`copies_per_hour`) and the
/// capacity (`max_copies`), then copies the template, with `today` the school's date. Returns the
/// copy's school id.
pub async fn new_copy(
    client: &impl GenericClient,
    visit_hash: &[u8],
    address: &[u8],
    today: NaiveDate,
    max_copies: i32,
    copies_per_hour: i32,
) -> Result<Uuid> {
    let rows = client
        .query_typed(
            "SELECT status, school_id FROM app.demo_new_copy($1, $2, $3, $4, $5)",
            &[
                (&visit_hash, Type::BYTEA),
                (&address, Type::BYTEA),
                (&today, Type::DATE),
                (&max_copies, Type::INT4),
                (&copies_per_hour, Type::INT4),
            ],
        )
        .await?;
    created(&rows[0])
}

fn created(row: &tokio_postgres::Row) -> Result<Uuid> {
    let status: String = row.try_get(0)?;
    match status.as_str() {
        "ok" => Ok(row.try_get::<_, Uuid>(1)?),
        "busy" => Err(DemoError::Busy),
        "rate_limited" => Err(DemoError::RateLimited),
        "copy_ended" => Err(DemoError::CopyEnded),
        other => Err(DemoError::Db(crate::Error::Data(format!("unknown demo status `{other}`")))),
    }
}

/// What a visitor needs to be sent home after entering as a persona.
#[derive(Clone, Debug)]
pub struct Entered {
    pub membership_id: Uuid,
    pub school_id: Uuid,
    pub school_slug: String,
    /// Database value of the role.
    pub role: String,
}

/// `app.demo_enter`: an ordinary session for the persona's account in the visit's copy, and the
/// copy's earlier sessions revoked. `session_token_hash` is the SHA-256 of the new session token.
pub async fn enter(
    client: &impl GenericClient,
    visit_hash: &[u8],
    persona: &str,
    session_token_hash: &[u8],
    kind: ClientKind,
    device_label: Option<&str>,
) -> Result<Entered> {
    let kind = kind.as_str();
    let rows = client
        .query_typed(
            "SELECT status, membership_id, school_id, school_slug, role \
               FROM app.demo_enter($1, $2, $3, $4::text::client_kind, $5)",
            &[
                (&visit_hash, Type::BYTEA),
                (&persona, Type::TEXT),
                (&session_token_hash, Type::BYTEA),
                (&kind, Type::TEXT),
                (&device_label, Type::TEXT),
            ],
        )
        .await?;
    let row = &rows[0];
    let status: String = row.try_get(0)?;
    match status.as_str() {
        "ok" => Ok(Entered {
            membership_id: row.try_get(1)?,
            school_id: row.try_get(2)?,
            school_slug: row.try_get(3)?,
            role: row.try_get(4)?,
        }),
        "copy_ended" => Err(DemoError::CopyEnded),
        "unknown_persona" => Err(DemoError::UnknownPersona),
        other => Err(DemoError::Db(crate::Error::Data(format!("unknown demo status `{other}`")))),
    }
}

/// `app.demo_start_over`: erases the visit's copy and makes a fresh one for the same visit. The
/// address limit applies. Returns the new copy's school id.
pub async fn start_over(
    client: &impl GenericClient,
    visit_hash: &[u8],
    address: &[u8],
    today: NaiveDate,
    copies_per_hour: i32,
) -> Result<Uuid> {
    let rows = client
        .query_typed(
            "SELECT status, school_id FROM app.demo_start_over($1, $2, $3, $4)",
            &[
                (&visit_hash, Type::BYTEA),
                (&address, Type::BYTEA),
                (&today, Type::DATE),
                (&copies_per_hour, Type::INT4),
            ],
        )
        .await?;
    created(&rows[0])
}

/// `app.demo_store_message`: what the copy would have sent, kept in the mailbox of the request's school
/// (needs the request context of a copy). Returns the message id.
pub async fn store_message(
    client: &impl GenericClient,
    kind: &str,
    recipient: &str,
    subject: &str,
    body: &str,
) -> crate::Result<Uuid> {
    let rows = client
        .query_typed(
            "SELECT app.demo_store_message($1, $2, $3, $4)",
            &[(&kind, Type::TEXT), (&recipient, Type::TEXT), (&subject, Type::TEXT), (&body, Type::TEXT)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// [`store_message`] for many messages of one kind, in one statement.
pub async fn store_messages(client: &impl GenericClient, kind: &str, messages: &[(String, String, String)]) -> crate::Result<()> {
    let column = |pick: fn(&(String, String, String)) -> &String| messages.iter().map(pick).collect::<Vec<_>>();
    client
        .query_typed(
            "SELECT app.demo_store_message($1, m.recipient, m.subject, m.body) \
               FROM unnest($2::text[], $3::text[], $4::text[]) AS m(recipient, subject, body)",
            &[
                (&kind, Type::TEXT),
                (&column(|m| &m.0), Type::TEXT_ARRAY),
                (&column(|m| &m.1), Type::TEXT_ARRAY),
                (&column(|m| &m.2), Type::TEXT_ARRAY),
            ],
        )
        .await?;
    Ok(())
}

/// Stores a school-scoped demo dispatch exactly once.
pub async fn store_inbox_message(
    client: &impl GenericClient, dispatch: Uuid, kind: &str, recipient: &str, subject: &str, body: &str,
) -> crate::Result<Uuid> {
    let rows = client.query_typed(
        "SELECT app.demo_store_inbox_message($1, $2, $3, $4, $5)",
        &[(&dispatch, Type::UUID), (&kind, Type::TEXT), (&recipient, Type::TEXT),
          (&subject, Type::TEXT), (&body, Type::TEXT)],
    ).await?;
    Ok(rows[0].try_get(0)?)
}

/// `app.demo_erase_expired`: erases up to `max` copies idle for 7 days and prunes the day-old counts.
/// Returns the number erased.
pub async fn erase_expired(client: &impl GenericClient, max: i32) -> crate::Result<i32> {
    let rows = client.query_typed("SELECT app.demo_erase_expired($1)", &[(&max, Type::INT4)]).await?;
    Ok(rows[0].try_get(0)?)
}

/// One day of the anonymous counts.
#[derive(Clone, Debug)]
pub struct DailyCount {
    pub day: NaiveDate,
    pub created: i32,
    pub erased: i32,
    pub busy: i32,
    pub limited: i32,
    pub live_copies: i64,
}

/// `app.demo_counts`: the counts of `[from, to)`, for the operator console (the operator's own
/// context, with no school).
pub async fn counts(client: &impl GenericClient, from: NaiveDate, to: NaiveDate) -> crate::Result<Vec<DailyCount>> {
    let rows = client
        .query_typed(
            "SELECT day, created, erased, busy, limited, live_copies FROM app.demo_counts($1, $2)",
            &[(&from, Type::DATE), (&to, Type::DATE)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(DailyCount {
                day: r.try_get(0)?,
                created: r.try_get(1)?,
                erased: r.try_get(2)?,
                busy: r.try_get(3)?,
                limited: r.try_get(4)?,
                live_copies: r.try_get(5)?,
            })
        })
        .collect()
}

/// `app.demo_check_database`: true only when every school of the database is the demo template or a
/// copy. A demo build refuses to start otherwise (research R1).
pub async fn check_database(client: &impl GenericClient) -> crate::Result<bool> {
    let rows = client.query_typed("SELECT app.demo_check_database()", &[]).await?;
    Ok(rows[0].try_get(0)?)
}

/// Active visitor copies available to inbox jobs. The template is excluded.
pub async fn inbox_copies(client: &impl GenericClient, school: Option<Uuid>) -> crate::Result<Vec<Uuid>> {
    let rows = client.query_typed("SELECT app.demo_inbox_copies($1)", &[(&school, Type::UUID)]).await?;
    rows.iter().map(|row| row.try_get(0).map_err(crate::Error::from)).collect()
}

/// One message of a copy's demo mailbox (`demo_mailbox`): what the school would have sent.
#[derive(Clone, Debug)]
pub struct MailboxMessage {
    pub id: Uuid,
    pub kind: String,
    pub recipient: String,
    pub subject: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

impl MailboxMessage {
    fn from_row(r: &tokio_postgres::Row) -> crate::Result<MailboxMessage> {
        Ok(MailboxMessage {
            id: r.try_get(0)?,
            kind: r.try_get(1)?,
            recipient: r.try_get(2)?,
            subject: r.try_get(3)?,
            body: r.try_get(4)?,
            created_at: r.try_get(5)?,
        })
    }
}

/// The most messages the mailbox page lists.
pub const MAILBOX_LIMIT: i64 = 50;

/// The mailbox of the request's school (row-level security keeps it to that school), newest first.
pub async fn mailbox(client: &impl GenericClient) -> crate::Result<Vec<MailboxMessage>> {
    let rows = client
        .query_typed(
            "SELECT id, kind, recipient, subject, body, created_at FROM demo_mailbox \
              ORDER BY created_at DESC, id DESC LIMIT $1",
            &[(&MAILBOX_LIMIT, Type::INT8)],
        )
        .await?;
    rows.iter().map(MailboxMessage::from_row).collect()
}

/// One message of the request's school's mailbox; `None` for an id of another school or none at all.
pub async fn mailbox_message(client: &impl GenericClient, id: Uuid) -> crate::Result<Option<MailboxMessage>> {
    let rows = client
        .query_typed(
            "SELECT id, kind, recipient, subject, body, created_at FROM demo_mailbox WHERE id = $1",
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first().map(MailboxMessage::from_row).transpose()
}
