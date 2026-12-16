//! The invitation landing (feature 001 T042; FR-006, FR-007; quickstart V2, V4).
//!
//! `GET /i/{token}` shows the school, the role and the invited name and asks to confirm. It changes
//! nothing, so a link preview or a prefetch never uses the invitation. `POST /i/{token}` accepts it
//! (`app.accept_invitation`: single use, 7 days, not revoked), sets the session cookie and goes to
//! the role's home. An unknown, used, expired or revoked link, and anything that is not a token,
//! gets the same 410 page ("contact the school office"): nothing says which of the four it was.

use arabic::DigitSystem;
use askama::Template;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::auth::{ClientKind, accept_invitation, invitation_preview};
use domain::Role;
use domain::auth::SESSION_COOKIE_MAX_AGE_SECONDS;
use i18n::{Args, Lang, Translator};

use crate::Config;
use crate::auth::{Token, session_cookie};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{display_name, home_path, layout_for_school};
use crate::school_host::SchoolHost;
use crate::web::{device_label, no_store, problem, render, see_other_with_cookie};

pub fn routes() -> Router<Config> {
    Router::new().route("/i/{token}", get(landing).post(accept))
}

#[derive(Template)]
#[template(path = "auth/invitation.html")]
struct InvitationPage {
    layout: Layout,
    tr: Translator,
    school_name: String,
    school_latin: Option<String>,
    /// The school's logo, when it has one (FR-004).
    logo_url: Option<String>,
    intro: String,
    name_line: String,
    accept_action: String,
    /// Why the invitation cannot be accepted here; empty in the product. A demo build says that
    /// accepting is closed there (feature 010: no account is created from a typed address).
    unavailable: String,
    home_label: String,
}

fn gone(headers: &HeaderMap) -> Problem {
    problem(ProblemCode::InvitationUnavailable, headers)
}

async fn landing(
    headers: HeaderMap,
    host: Option<Extension<SchoolHost>>,
    Path(token): Path<String>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let Some(token) = Token::parse(&token) else {
        return Err(gone(&headers));
    };
    let preview = {
        let conn = db
            .lease()
            .await
            .map_err(|_| problem(ProblemCode::Internal, &headers))?;
        invitation_preview(&*conn, &token.hash(), host.as_ref().map(|h| h.slug()))
            .await
            .map_err(|_| problem(ProblemCode::Internal, &headers))?
    };
    let Some(preview) = preview else {
        return Err(gone(&headers));
    };

    // The invitee has no account yet: the page speaks the school's language and digits.
    let tr = Translator::new(
        Lang::parse(&preview.default_language).unwrap_or(Lang::DEFAULT),
        DigitSystem::from_code(&preview.digit_system).unwrap_or(DigitSystem::Latn),
    );
    let role_name = Role::parse(&preview.role).map_or_else(String::new, |r| tr.t(r.message_key()));
    let person = display_name(
        preview.person_name_ar.as_deref(),
        preview.person_name_latin.as_deref(),
    );
    let page = InvitationPage {
        layout: layout_for_school(&preview.palette_id, tr, tr.t("invitation-title")),
        tr,
        intro: tr.t_args(
            "invitation-intro",
            &Args::new()
                .str("school", preview.school_name_ar.clone())
                .str("role", role_name),
        ),
        name_line: tr.t_args("invitation-name", &Args::new().str("name", person)),
        school_name: preview.school_name_ar,
        school_latin: preview.school_name_latin,
        logo_url: preview
            .logo_object_key
            .as_deref()
            .map(|k| crate::page::logo_path(Some(k))),
        accept_action: format!("/i/{}", token.encode()),
        unavailable: if cfg!(feature = "demo") {
            tr.t("demo-invitation-notice")
        } else {
            String::new()
        },
        home_label: if cfg!(feature = "demo") {
            tr.t("demo-invitation-home")
        } else {
            String::new()
        },
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn accept(
    headers: HeaderMap,
    host: Option<Extension<SchoolHost>>,
    Path(token): Path<String>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let Some(token) = Token::parse(&token) else {
        return Err(gone(&headers));
    };
    let internal = |_| problem(ProblemCode::Internal, &headers);
    let conn = db.lease().await.map_err(internal)?;
    // The home to go to is the invitation's own role in its own school, even if the person already
    // holds other roles.
    let Some(preview) = invitation_preview(&*conn, &token.hash(), host.as_ref().map(|h| h.slug()))
        .await
        .map_err(internal)?
    else {
        return Err(gone(&headers));
    };
    let session = Token::generate();
    let rows = accept_invitation(
        &*conn,
        &token.hash(),
        &session.hash(),
        ClientKind::Web,
        Some(&device_label(&headers)),
    )
    .await
    .map_err(internal)?;
    if rows.is_empty() {
        return Err(gone(&headers));
    }
    let to = Role::parse(&preview.role).map_or_else(
        || "/choose".to_string(),
        |role| home_path(&preview.school_slug, role),
    );
    let cookie = session_cookie(&session, SESSION_COOKIE_MAX_AGE_SECONDS);
    Ok(no_store(see_other_with_cookie(&to, &cookie)))
}
