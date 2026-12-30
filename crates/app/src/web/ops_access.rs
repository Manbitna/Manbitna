//! Operator access to a school, from the console (feature 053; contracts/http.md): open it with a
//! fresh sign-in code, choose who to be, end it. The school's own address takes over at
//! `POST /support/enter` ([`crate::web::support_entry`]).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::operator::begin_console;
use db::operator_access::{self, Level, OpenAccess};
use domain::auth::{CODE_RESEND_AFTER_SECONDS, CODE_VALIDITY_MINUTES};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::account::Session;
use crate::auth::Token;
use crate::code::{code_hmac, generate_code, normalise_code, normalise_email};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::mail::render_sign_in_code;
use crate::page::display_name;
use crate::services::Services;
use crate::ui_forms::Choice;
use crate::web::ops::{ConsoleNav, refused, shell};
use crate::web::{no_store, render, see_other};

type Answer = Result<Response, Box<Problem>>;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/ops/schools/{school_id}/access", post(open))
        .route("/ops/schools/{school_id}/access/code", post(send_code))
        .route("/ops/access/{access_id}", get(picker))
        .route("/ops/access/{access_id}/enter", post(enter))
        .route("/ops/access/{access_id}/end", post(end))
}

/// What the school page shows about access, and the state of its "open" form.
#[derive(Clone, Default)]
pub struct AccessPanel {
    pub open: Option<PanelRow>,
    pub past: Vec<PanelRow>,
    /// The form, kept across "send me a code" and a refusal.
    pub dialog_open: bool,
    pub level_read: bool,
    pub reason: String,
    pub notice: String,
    pub error: String,
}

#[derive(Clone)]
pub struct PanelRow {
    pub access_id: Uuid,
    pub who: String,
    pub level: String,
    pub reason: String,
    pub since: String,
    pub until: String,
}

pub fn level_name(tr: Translator, level: Level) -> String {
    tr.t(match level {
        Level::Read => "support-level-read",
        Level::Act => "support-level-act",
    })
}

fn id_of(session: &Session, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Box<Problem>> {
    params
        .get(name)
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| Box::new(session.problem(ProblemCode::NotFound)))
}

/// The open access of the signed-in operator; a school page, not a refusal, when it has ended.
async fn access(session: &Session, client: &db::tokio_postgres::Client, id: Uuid) -> Result<Option<OpenAccess>, Box<Problem>> {
    let mine = operator_access::mine(client, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    Ok(mine.into_iter().find(|a| a.access_id == id))
}

async fn require_operator(session: &Session, client: &mut db::tokio_postgres::Client) -> Result<(), Box<Problem>> {
    let Some(console) =
        begin_console(client, &session.token.hash(), session.request_id).await.map_err(|e| session.internal(e))?
    else {
        return Err(refused(session, client).await.into());
    };
    console.commit().await.map_err(|e| session.internal(e))?;
    Ok(())
}

async fn operator_email(session: &Session, client: &db::tokio_postgres::Client) -> Result<String, Box<Problem>> {
    let account = db::account::my_account(client, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    account
        .and_then(|a| normalise_email(&a.email))
        .ok_or_else(|| Box::new(session.problem(ProblemCode::Unauthenticated)))
}

async fn send_code(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Answer {
    let school = id_of(&session, &params, "school_id")?;
    let form = Form::parse(&body);
    let tr = session.translator;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    require_operator(&session, &mut conn).await?;
    let email = operator_email(&session, &conn).await?;
    let mut panel = AccessPanel {
        dialog_open: true,
        level_read: form.get("level") == Some("read"),
        reason: form.text("reason"),
        ..AccessPanel::default()
    };
    if services.code_limiter.allow(&format!("code:{email}")).await {
        let code = generate_code();
        let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
        if !db::auth::request_sign_in_code(&*conn, &email, &hmac).await.map_err(|e| session.internal(e))? {
            // Three codes per address per quarter hour: say so instead of "sent".
            panel.error = tr.t("ops-access-code-limit");
        } else {
            let message = render_sign_in_code(&email, &code, CODE_VALIDITY_MINUTES, tr, None, services.settings.app_origin.base())
                .map_err(|e| session.internal(e))?;
            services.mailer.send(&message).await.map_err(|e| session.internal(e))?;
            panel.notice = tr.t_args("ops-access-code-sent", &Args::new().str("email", &email));
        }
    } else {
        panel.error = tr.t_args("sign-in-code-resend-wait", &Args::new().num("count", i64::from(CODE_RESEND_AFTER_SECONDS)));
    }
    drop(conn);
    crate::web::ops::school_with_access(&session, &db, school, panel, StatusCode::OK).await
}

async fn open(
    State(config): State<Config>,
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Answer {
    let school = id_of(&session, &params, "school_id")?;
    let form = Form::parse(&body);
    let tr = session.translator;
    let level = form.get("level").and_then(Level::parse).unwrap_or(Level::Read);
    let reason = form.text("reason").trim().to_string();
    let mut panel = AccessPanel { dialog_open: true, level_read: level == Level::Read, reason: reason.clone(), ..AccessPanel::default() };
    let code = normalise_code(&form.text("code"));
    if !(3..=500).contains(&reason.chars().count()) {
        panel.error = tr.t("ops-access-reason-invalid");
    } else if code.is_none() {
        panel.error = tr.t("validation-code-format");
    }
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    require_operator(&session, &mut conn).await?;
    if let (true, Some(code)) = (panel.error.is_empty(), code) {
        let email = operator_email(&session, &conn).await?;
        let hmac = code_hmac(&services.settings.otp_pepper, &email, &code);
        let opened = operator_access::open(&*conn, &session.token.hash(), school, level, &reason, &hmac)
            .await
            .map_err(|e| session.internal(e))?;
        match opened {
            Some(id) => {
                drop(conn);
                let mode = if level == Level::Act { crate::obs::BizMode::Act } else { crate::obs::BizMode::Read };
                crate::obs::biz(crate::obs::BizEvent::OperatorAccessOpened, Some(mode), 1);
                crate::operator_notices::send_soon(db, &services, school, (config.now_ms)()).await;
                return Ok(no_store(see_other(&format!("/ops/access/{id}"))));
            }
            None => panel.error = tr.t("ops-access-code-wrong"),
        }
    }
    drop(conn);
    crate::web::ops::school_with_access(&session, &db, school, panel, StatusCode::UNPROCESSABLE_ENTITY).await
}

struct MemberRow {
    membership_id: Uuid,
    name: String,
    role: String,
    note: String,
}

#[derive(Template)]
#[template(path = "ops/access.html")]
struct PickerPage {
    layout: Layout,
    tr: Translator,
    title: String,
    back_href: String,
    back_label: String,
    nav: ConsoleNav,
    access_id: Uuid,
    summary: String,
    reason: String,
    q: String,
    roles: Vec<Choice>,
    role: &'static str,
    members: Vec<MemberRow>,
}

async fn picker(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Answer {
    let id = id_of(&session, &params, "access_id")?;
    let tr = session.translator;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    require_operator(&session, &mut conn).await?;
    let Some(open) = access(&session, &conn, id).await? else {
        return Ok(no_store(see_other("/ops/")));
    };
    let q = query.get("q").map(|q| q.trim().to_string()).unwrap_or_default();
    let role = query.get("role").and_then(|r| domain::Role::parse(r));
    let search = (!q.is_empty()).then(|| arabic::normalise(&q));
    let members = operator_access::members(&*conn, &session.token.hash(), id, search.as_deref(), role.map(domain::Role::as_str))
        .await
        .map_err(|e| session.internal(e))?;
    let school = display_name(Some(&open.school_name_ar), open.school_name_latin.as_deref());
    let mut chrome = shell(&session, "schools", school);
    chrome.back_href = format!("/ops/schools/{}", open.school_id);
    let page = PickerPage {
        layout: chrome.layout,
        tr: chrome.tr,
        title: chrome.title,
        back_href: chrome.back_href,
        back_label: chrome.back_label,
        nav: chrome.nav,
        access_id: id,
        summary: tr.t_args("ops-access-summary", &Args::new().str("level", &level_name(tr, open.level))),
        reason: open.reason,
        role: role.map_or("", domain::Role::as_str),
        roles: std::iter::once(Choice::new("", tr.t("ops-access-all-roles"))).chain([
            domain::Role::Director,
            domain::Role::Administrator,
            domain::Role::Teacher,
            domain::Role::FinanceOfficer,
            domain::Role::Guardian,
            domain::Role::Student,
        ]
        .into_iter()
        .map(|r| Choice::new(r.as_str(), tr.t(r.message_key()))))
        .collect(),
        q,
        members: members
            .into_iter()
            .map(|m| MemberRow {
                membership_id: m.membership_id,
                name: display_name(m.name_ar.as_deref(), m.name_latin.as_deref()),
                role: domain::Role::parse(&m.role).map_or_else(String::new, |r| tr.t(r.message_key())),
                note: match (m.status.as_str(), m.has_account) {
                    ("invited", _) => tr.t("ops-access-member-invited"),
                    (_, false) => tr.t("ops-access-member-no-account"),
                    _ => String::new(),
                },
            })
            .collect(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

#[derive(Template)]
#[template(path = "ops/enter.html")]
struct EnterPage {
    layout: Layout,
    action: String,
    ticket: String,
    message: String,
    go: String,
}

async fn enter(
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Answer {
    let id = id_of(&session, &params, "access_id")?;
    let membership = Form::parse(&body).get("membership").and_then(|m| Uuid::parse_str(m).ok());
    let tr = session.translator;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    require_operator(&session, &mut conn).await?;
    let Some(open) = access(&session, &conn, id).await? else {
        return Ok(no_store(see_other("/ops/")));
    };
    let ticket = Token::generate();
    operator_access::create_ticket(&*conn, &session.token.hash(), id, membership, &ticket.hash())
        .await
        .map_err(|e| session.internal(e))?;
    // The school's own address when it has one; a relative action where every school shares the host.
    let origin = services.settings.app_origin.for_school(&open.school_slug);
    let origin = if origin == services.settings.app_origin.base() { String::new() } else { origin };
    let page = EnterPage {
        layout: shell(&session, "schools", tr.t("ops-access-entering")).layout,
        action: format!("{origin}/support/enter"),
        ticket: ticket.encode(),
        message: tr.t("ops-access-entering"),
        go: tr.t("ops-access-enter-go"),
    };
    let nonce = page.layout.nonce.clone();
    let mut response = no_store(render(StatusCode::OK, &page, &headers)?);
    if !origin.is_empty() {
        // This one page posts to another origin of the product.
        let policy = crate::http::content_security_policy(&nonce)
            .replace("form-action 'self'", &format!("form-action 'self' {origin}"));
        if let Ok(value) = HeaderValue::from_str(&policy) {
            response.headers_mut().insert(header::CONTENT_SECURITY_POLICY, value);
        }
    }
    Ok(response)
}

async fn end(
    State(config): State<Config>,
    session: Session,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Answer {
    let id = id_of(&session, &params, "access_id")?;
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    require_operator(&session, &mut conn).await?;
    let school = access(&session, &conn, id).await?.map(|a| a.school_id);
    let Some(school) = school else {
        return Ok(no_store(see_other("/ops/")));
    };
    operator_access::end(&*conn, id, Some(&session.token.hash())).await.map_err(|e| session.internal(e))?;
    drop(conn);
    crate::obs::biz(crate::obs::BizEvent::OperatorAccessEnded, None, 1);
    crate::operator_notices::send_soon(db, &services, school, (config.now_ms)()).await;
    Ok(no_store(see_other(&format!("/ops/schools/{school}"))))
}

/// The panel of one school, read in the console's transaction.
pub async fn panel(
    session: &Session,
    client: &db::tokio_postgres::Client,
    rows: Vec<operator_access::SchoolAccessRow>,
    school_id: Uuid,
    mut panel: AccessPanel,
) -> Result<AccessPanel, Box<Problem>> {
    let tr = session.translator;
    let mine = operator_access::mine(client, &session.token.hash()).await.map_err(|e| session.internal(e))?;
    let open = mine.iter().find(|a| a.school_id == school_id).map(|a| a.access_id);
    for row in rows {
        let line = PanelRow {
            access_id: row.access_id,
            who: row.operator_email,
            level: level_name(tr, row.level),
            reason: row.reason,
            since: crate::web::ops::utc(row.opened_at, tr),
            until: row.ended_at.map(|at| crate::web::ops::utc(at, tr)).unwrap_or_default(),
        };
        if Some(row.access_id) == open {
            panel.open = Some(line);
        } else {
            panel.past.push(line);
        }
    }
    Ok(panel)
}
