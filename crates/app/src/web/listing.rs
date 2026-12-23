//! What the short lists of 046 `directories-rest` share: the list built whole from the page's own
//! read, then cut to a page, or to a selection for its document. A forged or unreachable id matches
//! no row, so it shows and prints nothing.

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::context::Request;
use i18n::Translator;
use uuid::Uuid;

use crate::auth::Auth;
use crate::data_view::{DataView, DvColumn, Empty, Fragment, ListState, ViewTab};
use crate::forms::Form;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Column, HeaderAction};
use crate::web::{directory_print, no_store, render};

/// Rows of one page of a list.
pub(crate) const PAGE: usize = 25;

/// The ids of a selection; `None` for "every result". An id that cannot be read still means
/// "a selection": it prints nothing, never everything.
pub(crate) fn selection(form: &Form) -> Option<Vec<Uuid>> {
    let posted = form.all("id");
    (form.text("all") != "1" && !posted.is_empty()).then(|| posted.iter().take(directory_print::MAX_ROWS).filter_map(|id| Uuid::parse_str(id).ok()).collect())
}

/// Whether a row with `id` is part of the document or the page.
pub(crate) fn chosen(ids: Option<&[Uuid]>, id: Uuid) -> bool {
    ids.is_none_or(|ids| ids.contains(&id))
}

/// A column headed `key`, `width` percent wide.
pub(crate) fn column(tr: Translator, key: &str, label: &str, width: u8) -> DvColumn {
    DvColumn { key: key.into(), column: Column { label: tr.t(label), ..Column::default() }, width, ..DvColumn::default() }
}

/// A column that sorts by its key.
pub(crate) fn sortable(mut column: DvColumn, state: &ListState, base: &str) -> DvColumn {
    column.column.href = state.with_sort(base, &column.key);
    if state.sort == column.key {
        column.column.sort = if state.desc { "descending" } else { "ascending" }.into();
    }
    column
}

/// A column of amounts or numbers: lined up on the right.
pub(crate) fn numeric(mut column: DvColumn) -> DvColumn {
    column.column.numeric = true;
    column
}

/// The views with their counts, in the school's digits.
pub(crate) fn views(state: &ListState, base: &str, fmt: &SchoolFormat, views: &[(&str, String, usize)]) -> Vec<ViewTab> {
    views
        .iter()
        .map(|(key, label, count)| ViewTab { label: label.clone(), count: fmt.digits(&count.to_string()), href: state.with_view(base, key), selected: *key == state.view })
        .collect()
}

/// A list with nothing filled in: its address, state, print address and empty state.
pub(crate) fn empty_list(tr: Translator, id: &str, label: String, base: String, state: &ListState, empty: String) -> DataView {
    let pairs = state.pairs();
    let value = |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or_default();
    let empty = if state.narrowed() {
        Empty { title: tr.t("dv-empty-filter"), detail: tr.t("dv-empty-filter-hint"), action_label: tr.t("dv-clear"), action_href: state.cleared(&base) }
    } else {
        Empty { title: empty, ..Empty::default() }
    };
    DataView {
        tr,
        id: id.into(),
        label,
        href: state.href(&base),
        search: None,
        sort: value("sort"),
        view: value("view"),
        clear_href: state.cleared(&base),
        state: pairs,
        views: Vec::new(),
        filters: Vec::new(),
        heading: String::new(),
        columns: Vec::new(),
        rows: Vec::new(),
        more: Vec::new(),
        totals: Vec::new(),
        total: 0,
        total_text: String::new(),
        count_text: String::new(),
        next_href: None,
        bulk: Vec::new(),
        print: format!("{base}/print"),
        empty,
        failed: false,
        action: base,
    }
}

/// Cuts a list holding every result to the page the state asks for, and counts it.
pub(crate) fn paged(mut list: DataView, state: &ListState, fmt: &SchoolFormat) -> DataView {
    let offset = state.offset() as usize;
    list.total = (list.rows.len() + list.more.iter().map(|p| p.rows.len()).sum::<usize>()) as i64;
    if list.more.is_empty() {
        let end = offset.saturating_add(PAGE);
        if end < list.rows.len() {
            list.next_href = Some(state.with_cursor(&list.action, &format!("o:{end}")));
            list.rows.truncate(end);
        }
        list.rows.drain(..offset.min(list.rows.len()));
    }
    list.counted(fmt);
    list
}

/// The document of a list holding the rows to print: the columns on screen, their cells as shown.
pub(crate) fn printed(list: &DataView, state: &ListState, fmt: &SchoolFormat, kind: &'static str, title_key: &'static str, total: Vec<String>, selected: bool) -> directory_print::Table {
    let cells = |rows: &[crate::data_view::Row]| -> Vec<Vec<String>> {
        rows.iter()
            .take(directory_print::MAX_ROWS)
            .map(|r| r.cells.iter().map(|c| if c.chip_kind.is_empty() { c.text.clone() } else { c.chip_label.clone() }).collect())
            .collect()
    };
    let labels = |columns: &[DvColumn]| columns.iter().map(|c| c.column.label.clone()).collect();
    let numbers = |columns: &[DvColumn]| columns.iter().enumerate().filter(|(_, c)| c.column.numeric).map(|(i, _)| i).collect();
    let count = list.rows.len() + list.more.iter().map(|p| p.rows.len()).sum::<usize>();
    let view = list.views.iter().find(|v| v.selected).map_or("", |v| v.label.as_str());
    let mut chips = state.chips(list.tr, view, &list.filters, &list.columns, &fmt.digits(&count.to_string()));
    if selected {
        chips.insert(0, list.tr.t("dv-chip-selected"));
    }
    directory_print::Table {
        kind,
        title_key,
        chips,
        columns: labels(&list.columns),
        numeric: numbers(&list.columns),
        days: list.rows.iter().enumerate().filter_map(|(i, r)| r.day.as_ref().map(|d| (i, d.0.clone()))).collect(),
        rows: cells(&list.rows),
        total,
        heading: list.heading.clone(),
        more: list
            .more
            .iter()
            .map(|p| directory_print::Part { heading: p.heading.clone(), columns: labels(&p.columns), numeric: numbers(&p.columns), rows: cells(&p.rows), total: Vec::new() })
            .collect(),
        filters: state.filters_in_use().iter().map(|f| f.to_string()).collect(),
        selected,
        truncated: count > directory_print::MAX_ROWS,
    }
}

pub(crate) async fn print(req: Request<'_>, auth: &Auth, services: &Services, table: directory_print::Table) -> Result<Response, Problem> {
    directory_print::table(req, auth, services, table).await
}

/// Prints a list holding every result, or the posted selection of its rows.
pub(crate) async fn print_rows(req: Request<'_>, auth: &Auth, services: &Services, list: DataView, state: &ListState, kind: &'static str, title_key: &'static str, form: &Form) -> Result<Response, Problem> {
    print_about(req, auth, services, "", list, state, (kind, title_key), form).await
}

/// [`print_rows`] of a list about one person, named under the title.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn print_about(req: Request<'_>, auth: &Auth, services: &Services, who: &str, mut list: DataView, state: &ListState, (kind, title_key): (&'static str, &'static str), form: &Form) -> Result<Response, Problem> {
    let ids = selection(form);
    if let Some(ids) = &ids {
        list.rows.retain(|r| Uuid::parse_str(&r.id).is_ok_and(|id| ids.contains(&id)));
    }
    let fmt = SchoolFormat::new(&req.actor.school, list.tr);
    let mut table = printed(&list, state, &fmt, kind, title_key, Vec::new(), ids.is_some());
    if !who.is_empty() {
        table.chips.insert(0, who.to_string());
    }
    print(req, auth, services, table).await
}

/// The state of a list with nothing to choose but its page.
pub(crate) const PLAIN: crate::data_view::ListDef<'static> = crate::data_view::ListDef { views: &[], filters: &[], sorts: &[], aliases: &[] };

/// The id of a row its table does not name: its day, its start and its place among the rows sharing
/// both, so a selection posted later finds the same row.
pub(crate) fn dated_id(day: chrono::NaiveDate, start: Option<chrono::NaiveTime>, nth: usize) -> Uuid {
    use chrono::{Datelike, Timelike};
    let start = start.map_or(0, |t| t.num_seconds_from_midnight() + 1);
    Uuid::from_u128((day.num_days_from_ce() as u128) << 64 | u128::from(start) << 16 | nth as u128)
}

/// `text`, or a dash for an empty cell.
pub(crate) fn dash(text: String) -> String {
    if text.trim().is_empty() { "–".into() } else { text }
}

/// A page that is its header and its list.
#[derive(Template)]
#[template(path = "components/list-page.html")]
pub(crate) struct ListPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    pub actions: Vec<HeaderAction>,
    pub back_href: String,
    pub list: DataView,
}

/// Whether htmx asks for the list alone.
pub(crate) fn wants_list(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request")
}

/// Set by the API's list routes (`api::lists`) on their own requests: the list is answered as rows.
pub(crate) const ROWS: &str = "x-list-rows";

/// The list as openapi `ListRows`: what a phone row shows, with the views and filters in words.
fn rows_json(list: &DataView) -> serde_json::Value {
    let query = |href: &str, name: &str| Form::parse(href.split_once('?').map_or("", |(_, q)| q).as_bytes()).text(name).to_string();
    let rows = list.rows.iter().map(|r| {
        let chip = r.cells.iter().find(|c| !c.chip_kind.is_empty());
        serde_json::json!({
            "id": r.id, "title": r.name, "second": r.second, "day": r.day.as_ref().map(|d| &d.0), "state": r.data_state,
            "chip_kind": chip.map(|c| &c.chip_kind), "chip_label": chip.map(|c| &c.chip_label),
        })
    });
    let count = |text: &str| arabic::digits::fold_digits(text).chars().filter(char::is_ascii_digit).collect::<String>().parse::<i64>().ok();
    serde_json::json!({
        "items": rows.collect::<Vec<_>>(),
        // The default view is not in its address, so its key is empty. Some views have no count.
        "views": list.views.iter().map(|v| serde_json::json!({ "key": query(&v.href, "view"), "label": v.label, "count": count(&v.count) })).collect::<Vec<_>>(),
        "filters": list.filters.iter().map(|f| serde_json::json!({
            "name": f.name, "label": f.label, "date": f.date,
            "choices": f.choices.iter().map(|(value, label)| serde_json::json!({ "value": value, "label": label })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "search": list.search.as_ref().map(|s| &s.0),
        "total": list.total,
        "truncated": list.total_text.ends_with('+'),
        "next_cursor": list.next_href.as_deref().map(|href| query(href, "cursor")),
    })
}

pub(crate) fn fragment(list: DataView, headers: &HeaderMap) -> Result<Response, Problem> {
    if headers.contains_key(ROWS) {
        return Ok(crate::api::reply(StatusCode::OK, &rows_json(&list)));
    }
    Ok(no_store(render(StatusCode::OK, &Fragment { v: list }, headers)?))
}

pub(crate) fn page(page: &ListPage, headers: &HeaderMap) -> Result<Response, Problem> {
    Ok(no_store(render(StatusCode::OK, page, headers)?))
}
