//! The demo mailbox pages (feature 010 T040; contracts/web-routes.md; FR-012, SC-005).
//!
//! - `GET /demo/mailbox`: what the copy's school would have sent, newest first, one list row (#22)
//!   per message: subject, recipient, kind and time. The empty state (#37) says where messages
//!   appear. A row opens its message in a sheet (#36) through htmx; without JavaScript it is a link to
//!   the message's own page.
//! - `GET /demo/mailbox/{id}`: one message as a page, or as the sheet's fragment for a request with
//!   `HX-Request`.
//! - `GET /api/v1/demo/mailbox` (the Android app): the same messages as JSON.
//!
//! Every persona of a copy may read the mailbox: it is a demo tool, not a product record. The
//! messages are read through the persona's own request context, so row-level security keeps the list
//! to the copy.

use arabic::digits::localise_digits;
use askama::Template;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::Extension;
use chrono::Utc;
use chrono_tz::Tz;
use db::context::{Entry, Request, begin_request_diagnosed, my_memberships};
use db::demo::MailboxMessage;
use db::tokio_postgres::Client;
use i18n::Translator;
use serde_json::json;
use uuid::Uuid;

use crate::account::Session;
use crate::api::reply;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::ui::HeaderAction;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::web::{no_store, render};

/// The persona's own request: the one usable membership of its account in the copy.
async fn begin<'a>(session: &Session, client: &'a mut Client) -> Result<(Request<'a>, Vec<db::context::MembershipChoice>), Problem> {
    let hash = session.token.hash();
    let known = my_memberships(&*client, &hash).await.map_err(|e| session.internal(e))?;
    let Some(membership_id) = known.iter().filter_map(|m| m.membership_id).min() else {
        return Err(session.problem(if known.is_empty() { ProblemCode::Unauthenticated } else { ProblemCode::Forbidden }));
    };
    match begin_request_diagnosed(client, &hash, membership_id, session.request_id, None).await.map_err(|e| session.internal(e))? {
        Entry::Ready(req) => Ok((req, known)),
        Entry::NoSession => Err(session.problem(ProblemCode::Unauthenticated)),
        Entry::NoMembership => Err(session.problem(ProblemCode::Forbidden)),
    }
}

struct RowView {
    href: String,
    subject: String,
    detail: String,
}

struct LineView {
    text: String,
    /// Set for an invitation or inbox link on its own line.
    href: Option<String>,
}

struct MessageView {
    subject: String,
    to_label: String,
    to: String,
    kind_label: String,
    kind: String,
    time_label: String,
    time: String,
    lines: Vec<LineView>,
}

#[derive(Template)]
#[template(path = "demo/mailbox.html")]
#[allow(dead_code)]
struct MailboxPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    intro: String,
    rows: Vec<RowView>,
    empty_text: String,
    empty_detail: String,
    sheet_title: String,
    close_label: String,
}

#[derive(Template)]
#[template(path = "demo/message.html")]
#[allow(dead_code)]
struct MessagePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    back_label: String,
    message: MessageView,
}

#[derive(Template)]
#[template(path = "demo/_message.html")]
struct MessageFragment {
    message: MessageView,
}

fn kind_label(tr: Translator, kind: &str) -> String {
    let key = format!("demo-mailbox-kind-{}", kind.replace('_', "-"));
    let text = tr.t(&key);
    if text == key { kind.to_string() } else { text }
}

/// The time as the school reads it: its zone, its digits.
fn time_text(tr: Translator, zone: &str, at: chrono::DateTime<Utc>) -> String {
    let local = zone.parse::<Tz>().map_or_else(|_| at.format("%Y-%m-%d %H:%M").to_string(), |z| at.with_timezone(&z).format("%Y-%m-%d %H:%M").to_string());
    localise_digits(&local, tr.digits)
}

fn voice_invitation_link(line: &str, school_slug: &str) -> bool {
    let Some((path, child)) = line.split_once("?child=") else {
        return false;
    };
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(""), Some("s"), Some(slug), Some("student" | "guardian"), Some("voice-lessons"), Some(lesson), None) => {
            slug == school_slug && Uuid::parse_str(lesson).is_ok() && Uuid::parse_str(child).is_ok()
        }
        _ => false,
    }
}

fn message_view(tr: Translator, zone: &str, school_slug: &str, m: &MailboxMessage) -> MessageView {
    let lines = m
        .body
        .lines()
        .map(|line| {
            let text = line.trim_end().to_string();
            let inbox = text.strip_prefix("/inbox/open/").is_some_and(|locator| crate::inbox::delivery::decode_locator(locator).is_some());
            let absolute = (text.starts_with("https://") || text.starts_with("http://")) && !text.contains(char::is_whitespace);
            let is_link = inbox || absolute || voice_invitation_link(&text, school_slug);
            LineView { href: is_link.then(|| text.clone()), text }
        })
        .collect();
    MessageView {
        subject: m.subject.clone(),
        to_label: tr.t("demo-mailbox-to"),
        to: m.recipient.clone(),
        kind_label: tr.t("demo-mailbox-kind"),
        kind: kind_label(tr, &m.kind),
        time_label: tr.t("demo-mailbox-time"),
        time: time_text(tr, zone, m.created_at),
        lines,
    }
}

/// `GET /demo/mailbox`.
pub async fn page(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let (req, memberships) = begin(&session, &mut conn).await?;
    let messages = db::demo::mailbox(&req.tx).await.map_err(|e| session.internal(e))?;
    let actor = req.actor.clone();
    req.commit().await.map_err(|e| session.internal(e))?;
    let tr = translator_for_actor(&actor);
    let zone = actor.school.timezone.clone();
    let rows = messages
        .iter()
        .map(|m| RowView {
            href: format!("/demo/mailbox/{}", m.id),
            subject: m.subject.clone(),
            detail: format!("{} · {} · {}", m.recipient, kind_label(tr, &m.kind), time_text(tr, &zone, m.created_at)),
        })
        .collect();
    let page = MailboxPage {
        layout: layout_for_actor(&actor, tr, tr.t("demo-mailbox-title")),
        shell: Shell::new(&actor, tr, &memberships, None).at("/demo/mailbox"),
        title: tr.t("demo-mailbox-title"),
        no_actions: Vec::new(),
        intro: tr.t("demo-mailbox-intro"),
        rows,
        empty_text: tr.t("demo-mailbox-empty"),
        empty_detail: tr.t("demo-mailbox-empty-detail"),
        sheet_title: tr.t("demo-mailbox-message"),
        close_label: tr.t("action-close"),
        tr,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// `GET /demo/mailbox/{id}`: a page, or the sheet's fragment for htmx.
pub async fn message(session: Session, headers: HeaderMap, Path(id): Path<Uuid>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let (req, memberships) = begin(&session, &mut conn).await?;
    let found = db::demo::mailbox_message(&req.tx, id).await.map_err(|e| session.internal(e))?;
    let actor = req.actor.clone();
    req.commit().await.map_err(|e| session.internal(e))?;
    let Some(found) = found else { return Err(session.problem(ProblemCode::NotFound)) };
    let tr = translator_for_actor(&actor);
    let view = message_view(tr, &actor.school.timezone, &actor.school.slug, &found);
    if headers.contains_key("hx-request") {
        return Ok(no_store(render(StatusCode::OK, &MessageFragment { message: view }, &HeaderMap::new())?));
    }
    let page = MessagePage {
        layout: layout_for_actor(&actor, tr, found.subject.clone()),
        shell: Shell::new(&actor, tr, &memberships, None).at("/demo/mailbox"),
        title: tr.t("demo-mailbox-message"),
        no_actions: Vec::new(),
        back_href: "/demo/mailbox".to_string(),
        back_label: tr.t("action-back"),
        message: view,
        tr,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// `GET /api/v1/demo/mailbox`.
pub async fn api(session: Session, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| session.internal(e))?;
    let (req, _) = begin(&session, &mut conn).await?;
    let messages = db::demo::mailbox(&req.tx).await.map_err(|e| session.internal(e))?;
    req.commit().await.map_err(|e| session.internal(e))?;
    let list: Vec<_> = messages
        .iter()
        .map(|m| json!({ "id": m.id, "kind": m.kind, "recipient": m.recipient, "subject": m.subject, "body": m.body, "created_at": m.created_at.format("%Y-%m-%dT%H:%M:%SZ").to_string() }))
        .collect();
    Ok(reply(StatusCode::OK, &json!({ "messages": list })))
}
