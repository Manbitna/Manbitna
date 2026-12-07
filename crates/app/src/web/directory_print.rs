//! Audited, bounded print batches for school office directories (018 FR-004–FR-006).

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::audit::{AuditEvent, audit};
use db::context::Request;
use i18n::Translator;
use serde_json::{Value, json};

use crate::auth::Auth;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::{layout_for_actor, translator_for_actor};
use crate::web::{no_store, render};

pub(crate) const BATCH_SIZE: i64 = db::search::MAX_PAGE_SIZE;

#[derive(Template)]
#[template(path = "directory_print.html")]
struct Document {
    layout: Layout,
    tr: Translator,
    title: String,
    school: String,
    back_href: String,
    action: String,
    filters: Vec<(&'static str, String)>,
    next: Option<String>,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}

pub(crate) struct Batch {
    pub kind: &'static str,
    pub title_key: &'static str,
    pub directory: String,
    pub filters: Vec<(&'static str, String)>,
    pub next: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

pub(crate) async fn prepare(
    req: Request<'_>,
    auth: &Auth,
    batch: Batch,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let title = tr.t(batch.title_key);
    let filters = batch
        .filters
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{key}={}", crate::forms::url_encode(value)))
        .collect::<Vec<_>>()
        .join("&");
    let back_href = if filters.is_empty() {
        batch.directory.clone()
    } else {
        format!("{}?{filters}", batch.directory)
    };
    let event = AuditEvent::new("directory.printed", "school", actor.school_id)
        .change("directory", Value::Null, json!(batch.kind))
        .change("rows", Value::Null, json!(batch.rows.len()));
    let doc = Document {
        layout: layout_for_actor(actor, tr, title.clone()),
        tr,
        title,
        school: crate::page::display_name(
            Some(&actor.school.name_ar),
            actor.school.name_latin.as_deref(),
        ),
        back_href,
        action: format!("{}/print", batch.directory),
        filters: batch.filters,
        next: batch.next,
        columns: batch.columns,
        rows: batch.rows,
    };
    let response = render(StatusCode::OK, &doc, &HeaderMap::new())?;
    audit(&req.tx, &req, req.request_id, &event)
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(response))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_document_uses_rtl_and_carries_filters_into_the_next_batch() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        let document = Document {
            layout: Layout::arabic("المعلّمون", String::new(), tr.t("skip-to-content")),
            tr,
            title: tr.t("teachers-directory-title"),
            school: "مدرسة السدر".into(),
            back_href: "/s/sidr/director/office/staff".into(),
            action: "/s/sidr/director/office/staff/print".into(),
            filters: vec![("q", "أمينة".into())],
            next: Some("100".into()),
            columns: vec![tr.t("ui-col-name")],
            rows: vec![vec!["أمينة بوزيد".into()]],
        };
        let html = document.render().unwrap();
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("مدرسة السدر"));
        assert!(html.contains("<td><bdi>أمينة بوزيد</bdi></td>"));
        assert!(html.contains("name=\"q\" value=\"أمينة\""));
        assert!(html.contains("name=\"cursor\" value=\"100\""));
        assert!(!html.contains("app-rail"));
    }
}
