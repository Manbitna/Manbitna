//! Office release queue web pages (feature 004 US5 T127; web-routes.md "Office").

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::registers;
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::api::registers::map_register_refusal;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::students::common::{chrome, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers/release", get(show))
        .route(
            "/s/{slug}/{role}/sessions/{sessionId}/register/release",
            post(release_one),
        )
}

struct ReleaseRow {
    group_label: String,
    date_label: String,
    time_label: String,
    counts_line: String,
    release_href: String,
}

#[derive(Template)]
#[template(path = "attendance/office/release.html")]
struct ReleasePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    back_href: String,
    notice: Option<String>,
    items: Vec<ReleaseRow>,
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("release-queue-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    let raw = registers::awaiting_release(&req.tx, None, None)
        .await
        .map_err(|e| auth.internal(e))?;
    let items = raw
        .iter()
        .map(|i| ReleaseRow {
            group_label: i.session.group_label.clone(),
            date_label: fmt.date(i.session.session_date),
            time_label: format!(
                "{}-{}",
                i.session.start_time.format("%H:%M"),
                i.session.end_time.format("%H:%M")
            ),
            counts_line: format!(
                "{}: {} · {}: {} · {}: {} · {}: {}",
                tr.t("mark-present"),
                fmt.digits(&i.present.to_string()),
                tr.t("mark-absent"),
                fmt.digits(&i.absent.to_string()),
                tr.t("mark-late"),
                fmt.digits(&i.late.to_string()),
                tr.t("mark-excused"),
                fmt.digits(&i.excused.to_string()),
            ),
            release_href: format!("{root}/sessions/{}/register/release", i.session.id),
        })
        .collect();
    let page = ReleasePage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "release"),
        back_href: home_path(&req.actor),
        notice: query.get("notice").map(|k| tr.t(k)),
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn release_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(
        &req,
        Action::ReleaseRegister,
        &Resource::Session {
            school_id: req.actor.school_id,
            session_id,
        },
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    registers::release(&req, session_id, uuid_v7((config.now_ms)()), now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!(
        "{root}/registers/release?notice=release-done-toast"
    ))))
}
