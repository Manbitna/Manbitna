//! «قسيمة أو طلب», a dialog of the sheets page (068 FR-018, 061 US6): a behaviour slip opens the note form in
//! the teacher's name, a request opens the screen the office already has for it.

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
use db::context::Request;
use crate::http::{Db, Problem};
use crate::school_host::school_path;
use crate::web::{no_store, render, see_other};

struct Choice {
    value: Uuid,
    label: String,
    selected: bool,
}

struct Link {
    href: String,
    label: String,
    hint: String,
    icon: &'static str,
}

#[derive(Template)]
#[template(path = "paper/_slip_body.html")]
pub(super) struct SlipBody {
    tr: Translator,
    url: String,
    compose: String,
    director: bool,
    request_form: bool,
    staff: Option<Uuid>,
    /// The chosen teacher as the note's writer.
    writer: Option<Uuid>,
    teachers: Vec<Choice>,
    pupils: Vec<Choice>,
    requests: Vec<Link>,
}

/// The dialog's content for `staff`, or for the first teacher on paper.
pub(super) async fn slip_body(req: &Request<'_>, auth: &Auth, tr: Translator, staff: Option<&str>, request_form: bool) -> Result<SlipBody, Problem> {
    let today = req.actor.school.today;
    let director = req.actor.role == domain::Role::Director;
    let request_form = request_form || !director;
    let asked = staff.and_then(|s| Uuid::parse_str(s).ok());
    let teachers = paper::teachers(&req.tx, today).await.map_err(|e| auth.internal(e))?;
    let picked = asked.and_then(|id| teachers.iter().find(|t| t.staff_id == id)).or_else(|| teachers.iter().find(|t| t.on_paper));

    let mut pupils = Vec::new();
    let mut requests = Vec::new();
    if let Some(teacher) = picked {
        if request_form {
            let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
            requests = [
                ("calendar", "paper-form-away", "paper-slip-opens-away", format!("{root}/absences/new?staff={}", teacher.staff_id)),
                ("plus", "paper-form-extra", "paper-slip-opens-extra", format!("{root}/extra-sessions")),
                ("x", "paper-form-cancel", "paper-slip-opens-cancel", format!("{root}/schedule")),
                ("message-circle", "paper-form-message", "paper-slip-opens-message", format!("{root}/inbox")),
            ]
            .into_iter()
            .map(|(icon, key, hint, href)| Link { icon, href, label: tr.t(key), hint: tr.t(hint) })
            .collect();
        } else {
            let classes = paper::classes(&req.tx, &[teacher.staff_id], today).await.map_err(|e| auth.internal(e))?;
            let groups: Vec<Uuid> = classes.into_iter().map(|c| c.0).collect();
            let mut enrolled = paper::enrolments(&req.tx, &groups, today, today).await.map_err(|e| auth.internal(e))?;
            enrolled.sort_by(|a, b| a.name.cmp(&b.name));
            enrolled.dedup_by_key(|e| e.student_id);
            pupils = enrolled.into_iter().map(|e| Choice { value: e.student_id, label: e.name, selected: false }).collect();
        }
    }
    let compose = crate::web::behaviour::compose_href(&req.actor, &[], None, None, "");
    let chosen = picked.map(|t| t.staff_id);
    Ok(SlipBody {
        url: format!("{}/form", base(req)),
        compose: compose.split('?').next().unwrap_or_default().to_string(),
        director,
        request_form,
        staff: chosen,
        writer: picked.map(|t| t.person_id),
        teachers: teachers
            .iter()
            .filter(|t| t.on_paper || Some(t.staff_id) == chosen)
            .map(|t| Choice { value: t.staff_id, label: t.name.clone(), selected: Some(t.staff_id) == chosen })
            .collect(),
        pupils,
        requests,
        tr,
    })
}

/// The dialog's content; a scanned code's address (not asked by htmx) opens it on the sheets page.
pub(super) async fn page(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = open(&auth, &mut conn).await?;
    let form = if query.get("form").is_some_and(|f| f == "2") { "2" } else { "1" };
    let staff = query.get("staff").and_then(|s| Uuid::parse_str(s).ok()).map_or_else(String::new, |id| id.to_string());
    if !headers.contains_key("hx-request") {
        let to = format!("{}?slip={form}&staff={staff}", base(&req));
        req.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(see_other(&to));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let view = slip_body(&req, &auth, tr, Some(&staff), form == "2").await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(axum::http::StatusCode::OK, &view, &HeaderMap::new())?))
}
