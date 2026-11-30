//! The transaction of a request or a job (research R2, R16).
//!
//! A request is `BEGIN`, `SELECT * FROM app.begin_request($1, $2)`, one or two queries, `COMMIT`.
//! The function writes the context into an owner-only table keyed by the transaction (migration
//! 0008), so `manbitna_app` cannot forge it with `set_config`.
//! When the function returns no row (unknown, revoked or expired session, ended membership, idle
//! past the timeout) no school context is set, the transaction is rolled back and the caller
//! answers 401 or 403.

use domain::{Permission, Role};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Row, Transaction};
use uuid::Uuid;

use crate::{Error, Result};

/// A school's settings and identity, as the request context returns them.
#[derive(Clone, Debug)]
pub struct SchoolContext {
    pub slug: String,
    pub status: String,
    pub name_ar: String,
    pub name_latin: Option<String>,
    pub timezone: String,
    pub currency: String,
    pub currency_minor_units: i16,
    /// ISO weekdays 1-7.
    pub weekend_days: Vec<i16>,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub default_language: String,
    pub enabled_languages: Vec<String>,
    pub attendance_mode: String,
    pub phone_region: String,
    pub palette_id: String,
    pub typeface: String,
    pub logo_object_key: Option<String>,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_address: Option<String>,
}

/// Who is calling: account, membership, role, permissions and school settings.
#[derive(Clone, Debug)]
pub struct Actor {
    pub session_id: Uuid,
    pub account_id: Uuid,
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub school_id: Uuid,
    pub role: Role,
    /// Unrevoked, unexpired grants of the membership.
    pub permissions: Vec<Permission>,
    pub person_name_ar: Option<String>,
    pub person_name_latin: Option<String>,
    pub account_email: String,
    pub preferred_language: Option<String>,
    pub appearance: String,
    pub school: SchoolContext,
}

impl Actor {
    pub fn has_permission(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }

    fn from_row(row: &Row) -> Result<Actor> {
        let role_text: String = row.try_get("role")?;
        let role = Role::parse(&role_text)
            .ok_or_else(|| Error::Data(format!("unknown role `{role_text}`")))?;
        let permission_texts: Vec<String> = row.try_get("permissions")?;
        let permissions = permission_texts
            .iter()
            .map(|p| {
                Permission::parse(p).ok_or_else(|| Error::Data(format!("unknown permission `{p}`")))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Actor {
            session_id: row.try_get("session_id")?,
            account_id: row.try_get("account_id")?,
            membership_id: row.try_get("membership_id")?,
            person_id: row.try_get("person_id")?,
            school_id: row.try_get("school_id")?,
            role,
            permissions,
            person_name_ar: row.try_get("person_name_ar")?,
            person_name_latin: row.try_get("person_name_latin")?,
            account_email: row.try_get("account_email")?,
            preferred_language: row.try_get("preferred_language")?,
            appearance: row.try_get("appearance")?,
            school: SchoolContext {
                slug: row.try_get("school_slug")?,
                status: row.try_get("school_status")?,
                name_ar: row.try_get("school_name_ar")?,
                name_latin: row.try_get("school_name_latin")?,
                timezone: row.try_get("timezone")?,
                currency: row.try_get("currency")?,
                currency_minor_units: row.try_get("currency_minor_units")?,
                weekend_days: row.try_get("weekend_days")?,
                digit_system: row.try_get("digit_system")?,
                month_names: row.try_get("month_names")?,
                calendar_display: row.try_get("calendar_display")?,
                default_language: row.try_get("default_language")?,
                enabled_languages: row.try_get("enabled_languages")?,
                attendance_mode: row.try_get("attendance_mode")?,
                phone_region: row.try_get("phone_region")?,
                palette_id: row.try_get("palette_id")?,
                typeface: row.try_get("typeface")?,
                logo_object_key: row.try_get("logo_object_key")?,
                contact_phone: row.try_get("contact_phone")?,
                contact_email: row.try_get("contact_email")?,
                contact_address: row.try_get("contact_address")?,
            },
        })
    }
}

/// An authenticated request: the open transaction (school context already set) and the actor.
/// Dropping it without [`Request::commit`] rolls the transaction back.
pub struct Request<'a> {
    pub tx: Transaction<'a>,
    pub actor: Actor,
    /// Correlates the audit events of this request. Generated by the caller (UUIDv7).
    pub request_id: Uuid,
}

impl Request<'_> {
    pub async fn commit(self) -> Result<()> {
        self.tx.commit().await?;
        Ok(())
    }
}

/// Starts the transaction of an authenticated request. `Ok(None)` means the session or
/// membership is not valid; nothing is left open and no school context exists.
pub async fn begin_request<'a>(
    client: &'a mut Client,
    token_hash: &[u8],
    membership_id: Uuid,
    request_id: Uuid,
) -> Result<Option<Request<'a>>> {
    let tx = client.transaction().await?;
    let rows = tx
        .query_typed(
            "SELECT * FROM app.begin_request($1, $2)",
            &[(&token_hash, Type::BYTEA), (&membership_id, Type::UUID)],
        )
        .await?;
    match rows.first() {
        None => {
            tx.rollback().await?;
            Ok(None)
        }
        Some(row) => {
            let actor = Actor::from_row(row)?;
            Ok(Some(Request {
                tx,
                actor,
                request_id,
            }))
        }
    }
}

/// System work for one school (cron ticks, queue consumers): the transaction with the school
/// context set and `actor_kind = system`.
pub struct Job<'a> {
    pub tx: Transaction<'a>,
    pub school_id: Uuid,
    /// Correlates the audit events of this job run. Generated by the caller (UUIDv7).
    pub request_id: Uuid,
}

impl Job<'_> {
    pub async fn commit(self) -> Result<()> {
        self.tx.commit().await?;
        Ok(())
    }
}

/// Starts a system job transaction. Fails when the school is not `active` or `suspended`.
pub async fn begin_job<'a>(
    client: &'a mut Client,
    school_id: Uuid,
    request_id: Uuid,
) -> Result<Job<'a>> {
    let tx = client.transaction().await?;
    tx.query_typed("SELECT app.begin_job($1)", &[(&school_id, Type::UUID)])
        .await?;
    Ok(Job {
        tx,
        school_id,
        request_id,
    })
}

/// The schools system jobs iterate over (`active` and `suspended`), with no school data.
pub async fn active_school_ids(client: &impl tokio_postgres::GenericClient) -> Result<Vec<Uuid>> {
    let rows = client
        .query_typed("SELECT app.active_school_ids()", &[])
        .await?;
    rows.iter()
        .map(|r| r.try_get::<_, Uuid>(0).map_err(Error::from))
        .collect()
}
