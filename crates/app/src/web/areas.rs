//! The sensitive areas (feature 001 T077; US6; FR-017; quickstart V12): tuition and teacher pay.
//!
//! `GET /s/{slug}/{role}/finance/tuition` opens only with the `tuition` permission and
//! `GET /s/{slug}/{role}/finance/pay` only with `salary_visibility`, for a role that can ever reach
//! finance (`domain::Action::ViewTuition`, `ViewSalary`). The grants are read from the database on
//! every request, so a revoked grant closes the area at once. A grant of one never opens the other:
//! an administrator with tuition only is refused at teacher pay. Features 006 and 007 fill the pages;
//! until then each shows its empty state, which is enough to see who may open what.

use askama::Template;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::Action;
use i18n::Translator;

use crate::Config;
use crate::auth::Auth;
use crate::homes::{AreaDef, PAY_AREA, TUITION_AREA};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, home_path, layout_for_actor, may, translator_for_actor};
use crate::ui::HeaderAction;
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/finance/tuition", get(tuition))
        .route("/s/{slug}/{role}/finance/pay", get(pay))
}

#[derive(Template)]
#[template(path = "homes/area.html")]
#[allow(dead_code)]
struct AreaPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    area: &'static str,
    empty: String,
    back_href: String,
    back_label: String,
}

async fn show(auth: Auth, db: Db, area: AreaDef, action: Action) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, action) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let actor = req.actor.clone();
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let tr = translator_for_actor(&actor);
    let page = AreaPage {
        layout: layout_for_actor(&actor, tr, tr.t(area.title_key)),
        shell: Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t(area.title_key),
        actions: Vec::new(),
        area: area.id,
        empty: tr.t(area.empty_key),
        back_href: home_path(&actor.school.slug, actor.role),
        back_label: tr.t("area-back"),
        tr,
    };
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn tuition(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    show(auth, db, TUITION_AREA, Action::ViewTuition).await
}

async fn pay(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    show(auth, db, PAY_AREA, Action::ViewSalary).await
}
