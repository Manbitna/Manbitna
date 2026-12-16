//! The signed-in person's own account (feature 001 T067, T072; feature 009 T072).
//!
//! `accounts` and `auth_sessions` are global tables, so the application reaches them only through
//! the functions of migration 0013, which need no school context: the session token is the proof.
//! They serve `GET /me`, `PATCH /me` and the account page (language, appearance, active sessions).

use chrono::{DateTime, Utc};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::{Error, Result};

/// The account of a live session (`app.my_account`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub account_id: Uuid,
    pub email: String,
    /// `ar`, `fr`, `en`, or `None` for the school's default language.
    pub preferred_language: Option<String>,
    /// `system`, `light` or `dark` (009 FR-019).
    pub appearance: String,
    /// The languages the person may choose: those their schools enable (every supported one when
    /// they have no active membership).
    pub available_languages: Vec<String>,
}

impl Account {
    fn from_row(row: &tokio_postgres::Row) -> Result<Account> {
        Ok(Account {
            account_id: row.try_get("account_id")?,
            email: row.try_get("email")?,
            preferred_language: row.try_get("preferred_language")?,
            appearance: row.try_get("appearance")?,
            available_languages: row.try_get("available_languages")?,
        })
    }
}

/// `app.my_account`: `None` when the session is unknown, revoked, expired or idle, or the account is
/// disabled.
pub async fn my_account(client: &impl GenericClient, token_hash: &[u8]) -> Result<Option<Account>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.my_account($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    rows.first().map(Account::from_row).transpose()
}

/// One live session of the account.
#[derive(Clone, Debug)]
pub struct SessionInfo {
    pub session_id: Uuid,
    /// `web` or `android`.
    pub client: String,
    pub device_label: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    /// The session this request came with.
    pub is_current: bool,
}

/// `app.my_sessions`: the live sessions of the caller's account, this one first, then by last use.
pub async fn my_sessions(
    client: &impl GenericClient,
    token_hash: &[u8],
) -> Result<Vec<SessionInfo>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.my_sessions($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(SessionInfo {
                session_id: r.try_get("session_id")?,
                client: r.try_get("client")?,
                device_label: r.try_get("device_label")?,
                created_at: r.try_get("created_at")?,
                last_seen_at: r.try_get("last_seen_at")?,
                is_current: r.try_get("is_current")?,
            })
        })
        .collect()
}

/// What to change: only what is `Some`.
#[derive(Clone, Debug, Default)]
pub struct PreferencesUpdate {
    /// `Some(None)` returns to the school default.
    pub preferred_language: Option<Option<String>>,
    pub appearance: Option<String>,
}

/// Why a preferences change was refused.
#[derive(Debug)]
pub enum PreferencesError {
    /// A language no school of the person's active memberships enables, or an unsupported one.
    Language,
    /// An appearance other than `system`, `light` or `dark`.
    Appearance,
    Db(Error),
}

impl From<Error> for PreferencesError {
    fn from(e: Error) -> Self {
        PreferencesError::Db(e)
    }
}

impl std::fmt::Display for PreferencesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PreferencesError::Language => f.write_str("language not enabled"),
            PreferencesError::Appearance => f.write_str("unsupported appearance"),
            PreferencesError::Db(e) => write!(f, "{e}"),
        }
    }
}

/// `app.update_account_preferences`: `Ok(None)` when the session is not live. The function checks
/// the language against the schools of the person's active memberships and the appearance against
/// its three values; a refused value changes nothing.
pub async fn update_preferences(
    client: &impl GenericClient,
    token_hash: &[u8],
    update: &PreferencesUpdate,
) -> std::result::Result<Option<Account>, PreferencesError> {
    let set_language = update.preferred_language.is_some();
    let language: Option<&str> = update
        .preferred_language
        .as_ref()
        .and_then(|l| l.as_deref());
    let set_appearance = update.appearance.is_some();
    let appearance: Option<&str> = update.appearance.as_deref();
    let rows = client
        .query_typed(
            "SELECT * FROM app.update_account_preferences($1, $2, $3, $4, $5)",
            &[
                (&token_hash, Type::BYTEA),
                (&set_language, Type::BOOL),
                (&language, Type::TEXT),
                (&set_appearance, Type::BOOL),
                (&appearance, Type::TEXT),
            ],
        )
        .await
        .map_err(|e| match e.as_db_error() {
            Some(db) if db.code().code() == "22023" => {
                if db.message().contains("appearance") {
                    PreferencesError::Appearance
                } else {
                    PreferencesError::Language
                }
            }
            _ => PreferencesError::Db(Error::from(e)),
        })?;
    Ok(rows.first().map(Account::from_row).transpose()?)
}
