//! The transaction of a request or a job (research R2, R16).
//!
//! A request is `BEGIN`, `SELECT * FROM app.begin_request($1, $2)`, one or two queries, `COMMIT`.
//! The function writes the context into an owner-only table keyed by the transaction (migration
//! 0008), so `manbitna_app` cannot forge it with `set_config`.
//! When the function returns no row (unknown, revoked or expired session, ended membership, idle
//! past the timeout) no school context is set, the transaction is rolled back and the caller
//! answers 401 or 403.

use chrono::NaiveDate;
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
    /// The school-local date computed in the `begin_request` statement, so handlers never need a
    /// separate `SELECT (now() AT TIME ZONE ...)::date` round trip.
    pub today: NaiveDate,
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
    /// The retired 009 typeface choice: an opaque stored string, returned to installed apps and
    /// otherwise ignored (012 research R13).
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
    /// The person's grammatical form of address, `f` or `m` (012 FR-019); `None` until set, which
    /// renders masculine wording.
    pub form_of_address: Option<String>,
    pub school: SchoolContext,
    /// Whether the suggestion box exists for this person (030 FR-001), filled when a request begins.
    pub suggestion_box: bool,
    /// Whether the school opted in to group chat or discussion (031 FR-011), filled when a request begins.
    pub group_chat: bool,
    // 040 behaviour notes
    /// Notes this director has not opened (the «ملاحظات السلوك» badge, 040 FR-019); 0 for other roles.
    pub behaviour_unread: i64,
    /// The school has a teacher on paper: the menu then shows «المتابعة الورقية» (061 FR-004).
    pub paper_teachers: bool,
    /// Set when an operator is behind the request (053): `membership_id` is then the member they act
    /// as, or the school's "Manbitna support".
    pub operator: Option<OperatorBehind>,
}

/// The access a bound session works under.
#[derive(Clone, Copy, Debug)]
pub struct OperatorBehind {
    pub access_id: Uuid,
    pub level: crate::operator_access::Level,
    /// When the access opened, on the school's clock.
    pub since: chrono::NaiveDateTime,
    /// Acting as a member, not as "Manbitna support".
    pub impersonating: bool,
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
            form_of_address: row.try_get("form_of_address")?,
            suggestion_box: false,
            group_chat: false,
            behaviour_unread: 0,
            paper_teachers: false,
            operator: operator_behind(row)?,
            school: SchoolContext {
                slug: row.try_get("school_slug")?,
                status: row.try_get("school_status")?,
                name_ar: row.try_get("school_name_ar")?,
                name_latin: row.try_get("school_name_latin")?,
                timezone: row.try_get("timezone")?,
                today: row.try_get("school_today")?,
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

fn operator_behind(row: &Row) -> Result<Option<OperatorBehind>> {
    let Some(access_id) = row.try_get::<_, Option<Uuid>>("operator_access_id")? else {
        return Ok(None);
    };
    let level: String = row.try_get("operator_access_level")?;
    let level = crate::operator_access::Level::parse(&level)
        .ok_or_else(|| Error::Data(format!("unknown level `{level}`")))?;
    let since = row.try_get("operator_since")?;
    let impersonating = row.try_get("operator_impersonating")?;
    Ok(Some(OperatorBehind { access_id, level, since, impersonating }))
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

    pub async fn rollback(self) -> Result<()> {
        self.tx.rollback().await?;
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
    enter(tx, token_hash, membership_id, request_id, None).await
}

/// `app.begin_request` inside an open transaction: the actor, or `None` when the session or
/// membership is not valid. Every entry point reads the context here.
///
/// `request` is the method and path (`"GET /s/sidr/director/"`), which only a session bound to an
/// operator access uses: it is logged, and it makes a `GET` read only. `None` reads only there.
async fn read_actor(
    tx: &Transaction<'_>,
    token_hash: &[u8],
    membership_id: Uuid,
    request: Option<&str>,
) -> Result<Option<Actor>> {
    // Each LATERAL fact reads the context begin_request sets, so it refers to `b`: an uncorrelated
    // function in FROM may otherwise be planned before begin_request and see no context (040 T045).
    let sql = format!(
        "SELECT b.*, (now() AT TIME ZONE b.timezone)::date AS school_today, {}, {}, c AS chat_enabled, pt.paper_teachers \
           FROM app.begin_request($1, $2, $3, $4) b, \
                LATERAL (SELECT * FROM app.suggestion_facts() WHERE b.membership_id IS NOT NULL OFFSET 0) f, \
                LATERAL app.behaviour_unread(b.membership_id) u, \
                LATERAL app.chat_enabled(b.membership_id) c, \
                LATERAL (SELECT EXISTS (SELECT FROM staff s \
                          WHERE s.school_id = b.school_id AND (s.ends_on IS NULL OR s.ends_on > (now() AT TIME ZONE b.timezone)::date) \
                            AND (SELECT w.on_paper FROM staff_work_marks w WHERE w.school_id = s.school_id AND w.person_id = s.person_id \
                                  ORDER BY w.set_at DESC, w.id DESC LIMIT 1)) AS paper_teachers OFFSET 0) pt",
        crate::suggestions::FACTS,
        crate::behaviour::read::UNREAD_FACT
    );
    let [t0, t1, t2, t3] = [Type::BYTEA, Type::UUID, Type::TEXT, Type::BOOL];
    let mut rows = tx
        .query_typed(&sql, &[(&token_hash, t0.clone()), (&membership_id, t1.clone()), (&request, t2.clone()), (&true, t3.clone())])
        .await?;
    // 053 FR-017: a page view is never committed by its handler, so the line of a bound session
    // commits here, on its own, and the request starts again without writing a second one.
    let bound = match rows.first() {
        Some(row) => row.try_get::<_, Option<Uuid>>("operator_access_id")?.is_some(),
        None => false,
    };
    if bound {
        tx.batch_execute("COMMIT; BEGIN").await?;
        rows = tx
            .query_typed(&sql, &[(&token_hash, t0), (&membership_id, t1), (&request, t2), (&false, t3)])
            .await?;
    }
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let mut actor = Actor::from_row(row)?;
    // The navigation on every page needs it, so its facts come with the context (030 FR-001).
    actor.suggestion_box = domain::suggestions::access(actor.role, crate::suggestions::facts(row)?).visible;
    // 040 behaviour notes: the director's navigation badge (FR-019), counted in the context query.
    actor.behaviour_unread = row.try_get("behaviour_unread")?;
    // 033 FR-025: the school's chat opt-in, for the phone bar's segments.
    actor.group_chat = row.try_get("chat_enabled")?;
    actor.paper_teachers = row.try_get("paper_teachers")?;
    Ok(Some(actor))
}

/// [`read_actor`] as a request; rolls the transaction back when there is none.
async fn enter<'a>(
    tx: Transaction<'a>,
    token_hash: &[u8],
    membership_id: Uuid,
    request_id: Uuid,
    request: Option<&str>,
) -> Result<Option<Request<'a>>> {
    match read_actor(&tx, token_hash, membership_id, request).await? {
        None => {
            tx.rollback().await?;
            Ok(None)
        }
        Some(actor) => Ok(Some(Request { tx, actor, request_id })),
    }
}

/// One usable membership of the caller, as `app.my_memberships` lists it (the context switcher, and
/// the lookup of a membership from a school slug and a role).
#[derive(Clone, Debug)]
pub struct MembershipChoice {
    pub session_id: Uuid,
    pub account_id: Uuid,
    pub membership_id: Option<Uuid>,
    pub school_id: Option<Uuid>,
    pub school_slug: Option<String>,
    pub school_name_ar: Option<String>,
    pub school_name_latin: Option<String>,
    pub school_status: Option<String>,
    pub role: Option<String>,
    pub person_id: Option<Uuid>,
    pub person_name_ar: Option<String>,
    pub person_name_latin: Option<String>,
    pub palette_id: Option<String>,
    /// The retired 009 typeface choice: an opaque stored string, returned to installed apps and
    /// otherwise ignored (012 research R13).
    pub typeface: Option<String>,
    /// 012 FR-019: `f` or `m`, so a role reads right before it is entered.
    pub person_form_of_address: Option<String>,
}

impl MembershipChoice {
    pub(crate) fn from_row(row: &Row) -> Result<MembershipChoice> {
        Ok(MembershipChoice {
            session_id: row.try_get("session_id")?,
            account_id: row.try_get("account_id")?,
            membership_id: row.try_get("membership_id")?,
            school_id: row.try_get("school_id")?,
            school_slug: row.try_get("school_slug")?,
            school_name_ar: row.try_get("school_name_ar")?,
            school_name_latin: row.try_get("school_name_latin")?,
            school_status: row.try_get("school_status")?,
            role: row.try_get("role")?,
            person_id: row.try_get("person_id")?,
            person_name_ar: row.try_get("person_name_ar")?,
            person_name_latin: row.try_get("person_name_latin")?,
            palette_id: row.try_get("palette_id")?,
            typeface: row.try_get("typeface")?,
            person_form_of_address: row.try_get("person_form_of_address")?,
        })
    }
}

/// `app.my_memberships`: the caller's usable memberships across schools. No rows when the session
/// is unknown, revoked or expired; one row with no `membership_id` when the session is valid but
/// the account has no usable membership. Needs no request context.
pub async fn my_memberships(
    client: &impl tokio_postgres::GenericClient,
    token_hash: &[u8],
) -> Result<Vec<MembershipChoice>> {
    let rows = client
        .query_typed(
            "SELECT * FROM app.my_memberships($1)",
            &[(&token_hash, Type::BYTEA)],
        )
        .await?;
    rows.iter().map(MembershipChoice::from_row).collect()
}

/// Resolves one exact nonclosed school address (014 FR-001, FR-006). Returns no school profile
/// and does not establish access or a request context.
pub async fn school_host_id(
    client: &impl tokio_postgres::GenericClient,
    slug: &str,
) -> Result<Option<Uuid>> {
    let rows = client
        .query_typed("SELECT app.school_host_id($1)", &[(&slug, Type::TEXT)])
        .await?;
    let row = rows
        .first()
        .ok_or_else(|| Error::Data("app.school_host_id returned no scalar row".into()))?;
    Ok(row.try_get(0)?)
}

#[derive(Clone, Debug)]
pub struct SchoolEmailIdentity {
    pub id: Uuid,
    pub name_ar: String,
    pub name_latin: Option<String>,
    pub palette_id: String,
    pub logo_object_key: Option<String>,
}

pub async fn school_email_identity(
    client: &impl tokio_postgres::GenericClient,
    slug: &str,
) -> Result<Option<SchoolEmailIdentity>> {
    let rows = client.query_typed("SELECT * FROM app.school_email_identity($1)", &[(&slug, Type::TEXT)]).await?;
    rows.first().map(|row| Ok(SchoolEmailIdentity {
        id: row.try_get("id")?,
        name_ar: row.try_get("name_ar")?,
        name_latin: row.try_get("name_latin")?,
        palette_id: row.try_get("palette_id")?,
        logo_object_key: row.try_get("logo_object_key")?,
    })).transpose()
}

/// How [`begin_request_diagnosed`] and [`begin_request_for_role`] ended.
// One value per request, returned once and matched at once: boxing the open request would only add
// an allocation.
#[allow(clippy::large_enum_variant)]
pub enum Entry<'a> {
    /// The context is set; the transaction is open.
    Ready(Request<'a>),
    /// The session is unknown, revoked, expired or idle past its timeout (answer 401).
    NoSession,
    /// The session is valid but the account has no usable membership as asked: another school or
    /// role, an ended membership, or one outside its window (answer 403).
    NoMembership,
}

/// [`begin_request`] that also says why it was refused, from the same transaction, so the caller
/// can answer 401 or 403 without leaving the connection in an unknown state.
pub async fn begin_request_diagnosed<'a>(
    client: &'a mut Client,
    token_hash: &[u8],
    membership_id: Uuid,
    request_id: Uuid,
    request: Option<&str>,
) -> Result<Entry<'a>> {
    let tx = client.transaction().await?;
    if let Some(actor) = read_actor(&tx, token_hash, membership_id, request).await? {
        return Ok(Entry::Ready(Request { tx, actor, request_id }));
    }
    let known = my_memberships(&tx, token_hash).await?;
    tx.rollback().await?;
    Ok(if known.is_empty() {
        Entry::NoSession
    } else {
        Entry::NoMembership
    })
}

/// Like [`begin_request_diagnosed`], for the web's `/s/{slug}/{role}` URLs: the membership is the
/// one the session's account holds in the school with this slug under this role. The lookup
/// (`app.my_memberships`) and `app.begin_request` run in the same transaction, so a request keeps
/// its budget: `BEGIN`, two statements and `COMMIT` before its own queries.
pub async fn begin_request_for_role<'a>(
    client: &'a mut Client,
    token_hash: &[u8],
    school_slug: &str,
    role: Role,
    request_id: Uuid,
    request: Option<&str>,
) -> Result<Entry<'a>> {
    let tx = client.transaction().await?;
    let known = my_memberships(&tx, token_hash).await?;
    if known.is_empty() {
        tx.rollback().await?;
        return Ok(Entry::NoSession);
    }
    let membership_id = known
        .iter()
        .filter(|m| {
            m.school_slug.as_deref() == Some(school_slug) && m.role.as_deref() == Some(role.as_str())
        })
        .filter_map(|m| m.membership_id)
        .min();
    let Some(membership_id) = membership_id else {
        tx.rollback().await?;
        return Ok(Entry::NoMembership);
    };
    Ok(match enter(tx, token_hash, membership_id, request_id, request).await? {
        Some(entered) => Entry::Ready(entered),
        None => Entry::NoMembership,
    })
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

/// An invitation job also admits a provisioning school's first platform director invitation.
pub async fn begin_invitation_job<'a>(
    client: &'a mut Client,
    school_id: Uuid,
    invitation_id: Uuid,
    request_id: Uuid,
) -> Result<Job<'a>> {
    let tx = client.transaction().await?;
    tx.query_typed(
        "SELECT app.begin_invitation_job($1, $2)",
        &[(&school_id, Type::UUID), (&invitation_id, Type::UUID)],
    ).await?;
    Ok(Job { tx, school_id, request_id })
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
