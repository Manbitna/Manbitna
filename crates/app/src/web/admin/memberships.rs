//! Ending a role and ending a person's sessions, web (feature 001 T071, T072; FR-010, FR-018,
//! FR-019, FR-020; web-routes.md "School administration"; component #35 dialog).
//!
//! - `POST …/admin/memberships/{id}/end`: the dialog on a person's role. A reason is required (the
//!   dialog keeps its confirm button disabled until one is typed, and the server checks again). The
//!   role ends today, or on a date given as `ends_on`. The next request of that person on that role
//!   is refused (`app.begin_request` reads the membership each time), their other roles keep
//!   working, and the `membership.ended` audit event is written in the same transaction. When it
//!   would leave the school with nobody able to manage roles, nothing changes and the page answers
//!   409 with the Arabic explanation (FR-019).
//! - `POST …/admin/memberships/{id}/end-sessions`: ends every session of that person
//!   (`app.revoke_sessions`, audited).
//!
//! Director, or administrator with `manage_roles`. The same rules run for the Android app through
//! `crate::api::admin::memberships`.

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::post;
use axum::{Extension, Router};
use db::context::Actor;
use db::memberships::{end, end_sessions, is_last_manager};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::memberships::{EndRefusal, end_refusal, end_sessions_refusal, parse_day};
use crate::page::{may, translator_for_actor};
use crate::web::admin::people::{back_with_notice, page_with_problem};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/memberships/{membership_id}";
    Router::new()
        .route(&format!("{base}/end"), post(end_role))
        .route(&format!("{base}/end-sessions"), post(end_all_sessions))
}

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

fn target(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("membership_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

/// The status and the sentence a refusal is shown with on the people page.
fn refusal_text(refusal: EndRefusal, tr: Translator) -> Option<(StatusCode, String)> {
    match refusal {
        EndRefusal::Field(_, key) => Some((StatusCode::UNPROCESSABLE_ENTITY, tr.t(key))),
        EndRefusal::State(key) => Some((StatusCode::UNPROCESSABLE_ENTITY, tr.t(key))),
        EndRefusal::LastManager => Some((StatusCode::CONFLICT, tr.t("problem-last-manager"))),
        EndRefusal::NotFound => None,
    }
}

async fn end_role(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageMemberships)?;
    let tr = translator_for_actor(&req.actor);
    let membership_id = target(&auth, &params)?;
    let form = Form::parse(&body);
    let ends_on = match parse_day(form.get("ends_on").unwrap_or_default()) {
        Ok(day) => day,
        Err(_) => {
            let text = tr.t("validation-end-date-invalid");
            return page_with_problem(&req, &auth, text, StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    };

    match end(&req, membership_id, ends_on, &form.text("reason")).await {
        Ok(_) => {
            let actor = req.actor.clone();
            let committed = req.commit().await;
            match committed {
                Ok(()) => Ok(back_with_notice(&actor, "membership-ended")),
                // Two requests raced past the pre-check; the database guard refused this one.
                Err(e) if is_last_manager(&e) => {
                    let again = auth.begin(&mut conn).await?;
                    page_with_problem(
                        &again,
                        &auth,
                        tr.t("problem-last-manager"),
                        StatusCode::CONFLICT,
                    )
                    .await
                }
                Err(e) => Err(auth.internal(e)),
            }
        }
        Err(error) => match end_refusal(&error) {
            Some(EndRefusal::NotFound) => Err(auth.problem(ProblemCode::NotFound)),
            Some(refusal) => match refusal_text(refusal, tr) {
                Some((status, text)) => page_with_problem(&req, &auth, text, status).await,
                None => Err(auth.problem(ProblemCode::NotFound)),
            },
            None => Err(auth.internal(error)),
        },
    }
}

async fn end_all_sessions(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::EndSessions)?;
    let tr = translator_for_actor(&req.actor);
    let membership_id = target(&auth, &params)?;
    let reason = Form::parse(&body).text("reason");
    match end_sessions(&req, membership_id, &reason).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back_with_notice(&actor, "sessions-ended"))
        }
        Err(error) => match end_sessions_refusal(&error) {
            Some(EndRefusal::NotFound) => Err(auth.problem(ProblemCode::NotFound)),
            Some(refusal) => match refusal_text(refusal, tr) {
                Some((status, text)) => page_with_problem(&req, &auth, text, status).await,
                None => Err(auth.problem(ProblemCode::NotFound)),
            },
            None => Err(auth.internal(error)),
        },
    }
}
