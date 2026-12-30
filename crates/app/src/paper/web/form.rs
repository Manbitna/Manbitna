//! «إدخال ورقة» for the unnumbered forms (061 US6): a behaviour slip opens the note form in the
//! teacher's name, a request opens the screen the office already has for it.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Extension, Query};
use axum::http::HeaderMap;
use axum::response::Response;
use db::paper;
use i18n::Translator;
use uuid::Uuid;

use super::{base, open};
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::school_host::school_path;
use crate::web::students::common::chrome;
use crate::web::{no_store, render};

struct Choice {
    value: Uuid,
    label: String,
    selected: bool,
}

struct Link {
    href: String,
    label: String,
}

#[derive(Template)]
#[template(path = "paper/form.html")]
struct FormView {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<crate::ui::HeaderAction>,
    back_href: String,
    action: String,
    compose: String,
    staff: String,
    teachers: Vec<Choice>,
    pupils: Vec<Choice>,
    /// The slip is the director's alone (FR-035).
    director: bool,
    requests: Vec<Link>,
}

pub(super) async fn page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&req.actor).t("paper-enter-form")).await?;
    let today = req.actor.school.today;
    let director = req.actor.role == domain::Role::Director;
    let asked = query.get("staff").and_then(|s| Uuid::parse_str(s).ok());
    let request_form = query.get("form").is_some_and(|f| f == "2");
    let teachers = paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?;
    let picked = asked.and_then(|id| teachers.iter().find(|t| t.staff_id == id));

    let mut pupils = Vec::new();
    let mut requests = Vec::new();
    if let Some(teacher) = picked {
        if director && !request_form {
            let classes = paper::classes(&req.tx, &[teacher.staff_id], today).await.map_err(|e| auth.internal(e))?;
            let groups: Vec<Uuid> = classes.into_iter().map(|c| c.0).collect();
            let mut enrolled = paper::enrolments(&req.tx, &groups, today, today).await.map_err(|e| auth.internal(e))?;
            enrolled.sort_by(|a, b| a.name.cmp(&b.name));
            enrolled.dedup_by_key(|e| e.student_id);
            pupils = enrolled.into_iter().map(|e| Choice { value: e.student_id, label: e.name, selected: false }).collect();
        }
        let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
        requests = [
            ("paper-form-away", format!("{root}/absences/new?staff={}", teacher.staff_id)),
            ("paper-form-extra", format!("{root}/extra-sessions")),
            ("paper-form-cancel", format!("{root}/schedule")),
            ("paper-form-message", format!("{root}/inbox")),
        ]
        .into_iter()
        .map(|(key, href)| Link { href, label: tr.t(key) })
        .collect();
    }
    let compose = crate::web::behaviour::compose_href(&req.actor, &[], None, None, "");
    let view = FormView {
        title: tr.t("paper-enter-form"),
        actions: Vec::new(),
        back_href: base(&req),
        action: format!("{}/form", base(&req)),
        compose: compose.split('?').next().unwrap_or_default().to_string(),
        staff: picked.map_or_else(String::new, |t| t.person_id.to_string()),
        teachers: teachers
            .iter()
            .filter(|t| t.on_paper || Some(t.staff_id) == asked)
            .map(|t| Choice { value: t.staff_id, label: t.name.clone(), selected: Some(t.staff_id) == asked })
            .collect(),
        pupils,
        director,
        requests,
        layout,
        tr,
        shell,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &view, &HeaderMap::new())?))
}
