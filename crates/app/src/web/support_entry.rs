//! The school's side of an operator access (feature 053; contracts/http.md): the console's ticket
//! becomes a session bound to one membership, and the support bar leaves it. The cookie is
//! [`crate::auth::SUPPORT_COOKIE`], never the browser's own.

use askama::Template;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Router};
use db::operator_access;
use uuid::Uuid;

use crate::Config;
use crate::auth::{Token, clear_support_cookie, support_cookie};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, Surface};
use crate::layout::Layout;
use crate::services::Services;
use crate::web::{no_store, render, see_other_with_cookie};

pub fn routes() -> Router<Config> {
    Router::new().route("/support/enter", post(enter)).route("/support/leave", post(leave))
}

fn problem(code: ProblemCode, headers: &HeaderMap) -> Problem {
    Problem::new(code, Surface::Web, crate::http::translator_for(headers))
}

async fn enter(headers: HeaderMap, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let internal = |e: db::Error| problem(ProblemCode::Internal, &headers).with_cause(e);
    let ticket = Token::parse(&Form::parse(&body).text("ticket")).ok_or_else(|| problem(ProblemCode::Forbidden, &headers))?;
    let session = Token::generate();
    let conn = db.lease().await.map_err(internal)?;
    let entered = operator_access::redeem_ticket(&*conn, &ticket.hash(), &session.hash(), "web")
        .await
        .map_err(internal)?
        .ok_or_else(|| problem(ProblemCode::Forbidden, &headers))?;
    let home = format!("/s/{}/{}/", entered.school_slug, entered.role);
    Ok(no_store(see_other_with_cookie(&home, &support_cookie(&session))))
}

#[derive(Template)]
#[template(path = "support/left.html")]
struct LeftPage {
    layout: Layout,
    to: String,
    label: String,
}

/// Leaves the school (and with `end`, the access), then goes back to the console.
async fn leave(
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    parts: axum::http::request::Parts,
    body: Bytes,
) -> Result<Response, Problem> {
    let internal = |e: db::Error| problem(ProblemCode::Internal, &headers).with_cause(e);
    let form = Form::parse(&body);
    let access = form.get("access").and_then(|a| Uuid::parse_str(a).ok());
    let end = form.get("end") == Some("1");
    if crate::auth::in_support(&headers)
        && let Some(token) = crate::auth::session_token(&parts, Surface::Web)
    {
        let conn = db.lease().await.map_err(internal)?;
        if let (true, Some(access)) = (end, access) {
            // 42501: already ended elsewhere, so leaving is still what was asked. Anything else
            // means the access is still open, and the operator must not be told otherwise.
            if let Err(e) = operator_access::end(&*conn, access, Some(&token.hash())).await
                && !e.to_string().ends_with("(42501)")
            {
                return Err(internal(e));
            }
            crate::obs::biz(crate::obs::BizEvent::OperatorAccessEnded, None, 1);
        }
        db::auth::sign_out(&*conn, &token.hash()).await.map_err(internal)?;
    }
    // A page that navigates, not a redirect: the school page's policy allows no form to another origin.
    let base = if crate::school_host::on_school_host() { services.settings.app_origin.base().trim_end_matches('/') } else { "" };
    let to = match access {
        Some(access) if !end => format!("{base}/ops/access/{access}"),
        _ => format!("{base}/ops/"),
    };
    let tr = crate::http::translator_for(&headers);
    let page = LeftPage { layout: crate::page::layout_public(tr, tr.t("support-bar-label")), to, label: tr.t("ops-back") };
    let mut response = no_store(render(StatusCode::OK, &page, &headers)?);
    if let Ok(cookie) = clear_support_cookie().parse() {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    Ok(response)
}
