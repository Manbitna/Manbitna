//! The one list helper of the data view (046): columns, views, paging, page, fragment, selection and
//! print. A list fills a [`DataView`] itself, or says what it holds in a [`Listing`]; `crate::queue`
//! adds the views, filters and order of a list decided in memory. The rows of the page and of the
//! document are the same ones, so a forged or unreachable id shows and prints nothing.

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::context::Request;
use i18n::Translator;
use uuid::Uuid;

use crate::auth::Auth;
use crate::data_view::{Action as RowAction, Bulk, DataView, DvColumn, FieldKind, Empty, Filter, Fragment, ListState, Row, ViewTab};
use crate::forms::Form;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, Column, HeaderAction};
use crate::web::{directory_print, no_store, render};

// 049 insurance status: the column, filter and actions the four person lists share.

/// The `insurance` filter's value.
pub(crate) fn insured_value(value: &str) -> Option<bool> {
    match value {
        "insured" => Some(true),
        "not-insured" => Some(false),
        _ => None,
    }
}

pub(crate) fn insurance_filter(tr: Translator) -> Filter {
    let choices = [("insured", "insurance-yes"), ("not-insured", "insurance-no")];
    filter("insurance", tr.t("insurance-col"), choices.map(|(v, k)| (v.to_string(), tr.t(k))).to_vec())
}

pub(crate) fn insurance_column(tr: Translator) -> DvColumn {
    DvColumn { kind: FieldKind::Additional, ..column(tr, "insurance", "insurance-col", 16) }
}

/// A column a person may take off the list (056).
pub(crate) fn recommended(column: DvColumn) -> DvColumn {
    DvColumn { kind: FieldKind::Recommended, ..column }
}

/// `None` is a person who cannot be insured (a guardian only, say).
pub(crate) fn insurance_cell(tr: Translator, insured: Option<bool>) -> Cell {
    match insured {
        Some(true) => Cell::chip("present", tr.t("insurance-yes")),
        Some(false) => Cell::chip("neutral", tr.t("insurance-no")),
        None => Cell::plain("–"),
    }
}

fn insurance_target(base: &str, insured: bool) -> String {
    format!("{base}/insurance?insured={insured}")
}

pub(crate) fn insurance_bulk(tr: Translator, base: &str) -> Vec<Bulk> {
    [(true, "circle-check", "insurance-mark"), (false, "x", "insurance-unmark")]
        .map(|(insured, icon, key)| Bulk { icon: icon.into(), label: tr.t(key), action: insurance_target(base, insured), same_tab: true })
        .to_vec()
}

/// A record page's status and the button that flips it.
pub struct InsuranceToggle {
    pub id: Uuid,
    pub insured: bool,
    pub status: String,
    pub button: String,
    pub action: String,
}

pub(crate) fn insurance_toggle(tr: Translator, base: &str, id: Uuid, insured: bool) -> InsuranceToggle {
    InsuranceToggle {
        id,
        insured,
        status: tr.t(if insured { "insurance-yes" } else { "insurance-no" }),
        button: tr.t(if insured { "insurance-unmark" } else { "insurance-mark" }),
        action: insurance_target(base, !insured),
    }
}

/// The one row a ⋯ entry or a record page marks, whatever the list it came from shows.
pub(crate) fn one_of(form: &Form) -> Option<Uuid> {
    Uuid::parse_str(&form.text("one")).ok()
}

/// The row's ⋯ entry that flips its status; `state` brings the person back to the same list.
pub(crate) fn insurance_action(tr: Translator, base: &str, row_id: Uuid, insured: bool, state: &ListState) -> RowAction {
    let (icon, key) = if insured { ("x", "insurance-unmark") } else { ("circle-check", "insurance-mark") };
    RowAction {
        icon: icon.into(),
        label: tr.t(key),
        post: insurance_target(base, !insured),
        // Never `q`: it may hold a guardian's number, which no row carries (002 FR-009).
        fields: state.pairs().into_iter().filter(|(name, _)| name != "q").chain([("one".to_string(), row_id.to_string())]).collect(),
        ..RowAction::default()
    }
}

/// Marks the persons behind `ids` and answers how many changed. An id that is no student or staff
/// member of the school changes nothing.
pub(crate) async fn mark_insured(req: &Request<'_>, rows: db::insurance::Rows, ids: &[Uuid], insured: bool) -> db::Result<usize> {
    let persons: Vec<Uuid> = db::insurance::statuses(&req.tx, rows, ids).await?.values().map(|s| s.person_id).collect();
    db::insurance::set(req, &persons, insured).await
}

/// The list's address after a mark, saying how many changed.
pub(crate) fn marked_href(state: &ListState, base: &str, changed: usize) -> String {
    let href = state.href(base);
    let join = if href.contains('?') { '&' } else { '?' };
    format!("{href}{join}marked={changed}")
}

/// The message of the `marked` parameter of a list's address.
pub(crate) fn marked_notice(tr: Translator, marked: Option<&str>) -> Option<String> {
    let count: i64 = marked?.parse().ok()?;
    Some(tr.t_args("insurance-changed", &i18n::Args::new().num("count", count)))
}

/// The body of an API mark (openapi `InsuranceMark`): the list's state, the selection, the status.
#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct ApiMark {
    #[serde(flatten)]
    pub list: ApiPrint,
    pub insured: bool,
}

/// Rows of one page of a list.
pub(crate) const PAGE: usize = 25;

/// The ids of a selection; `None` for "every result". An id that cannot be read still means
/// "a selection": it prints nothing, never everything.
pub(crate) fn selection(form: &Form) -> Option<Vec<Uuid>> {
    let posted = form.all("id");
    (form.text("all") != "1" && !posted.is_empty()).then(|| posted.iter().take(directory_print::MAX_ROWS).filter_map(|id| Uuid::parse_str(id).ok()).collect())
}

/// A print with nothing ticked means every result; a change never does (049): it needs ids or `all`.
pub(crate) fn nothing_chosen(form: &Form) -> bool {
    form.all("id").is_empty() && form.text("all") != "1"
}

/// Whether a row with `id` is part of the document or the page.
pub(crate) fn chosen(ids: Option<&[Uuid]>, id: Uuid) -> bool {
    ids.is_none_or(|ids| ids.contains(&id))
}

/// A column headed `key`, `width` percent wide.
pub(crate) fn column(tr: Translator, key: &str, label: &str, width: u8) -> DvColumn {
    DvColumn { key: key.into(), column: Column { label: tr.t(label), ..Column::default() }, width, ..DvColumn::default() }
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
        select_only: false,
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
        fields: Vec::new(),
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

/// The most rows a list built whole reads: one more than a document prints.
pub(crate) const ALL_ROWS: i64 = crate::web::directory_print::MAX_ROWS as i64 + 1;

/// Cuts a list holding every result to the page the state asks for, and counts it.
pub(crate) fn paged(mut list: DataView, state: &ListState, fmt: &SchoolFormat) -> DataView {
    list.order(state, fmt);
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
    // A list paged by its query hands over one row more than the limit when there are more.
    if !state.sort.is_empty() && list.total == ALL_ROWS {
        list.cut_at(crate::web::directory_print::MAX_ROWS, fmt);
    }
    list
}

/// A list that says what it holds, for [`view_of`] and [`print_listing`] to draw.
pub(crate) struct Listing {
    /// The list on the page, in the audit entry and in the file name.
    pub id: &'static str,
    /// The message of the page's and the document's title.
    pub title_key: &'static str,
    /// The list's address.
    pub base: String,
    /// The search field's label; `None` for a list without search.
    pub search: Option<String>,
    /// `(key, label, count)` of each view the caller has.
    pub views: Vec<(&'static str, String, i64)>,
    /// Built with [`filter`]; their values come from the state.
    pub filters: Vec<Filter>,
    pub columns: Vec<DvColumn>,
    pub rows: Vec<Row>,
    /// Set when `rows` is one page the query already cut, with the size of the whole result.
    /// Otherwise `rows` is every row of the state.
    pub paged: Option<i64>,
    /// What an empty view says when nothing narrows it.
    pub empty: String,
    pub bulk: Vec<Bulk>,
}

/// A filter of choices `(value, label)`.
pub(crate) fn filter(name: &str, label: String, choices: Vec<(String, String)>) -> Filter {
    Filter { name: name.into(), label, choices, ..Filter::default() }
}

/// The state's filters on the list's own, with the address that removes each.
fn settle(filters: &mut [Filter], state: &ListState, base: &str, fmt: &SchoolFormat) {
    for f in filters {
        f.value = state.filter(&f.name).to_string();
        f.remove_href = state.without(base, &f.name);
        f.write_day(fmt);
    }
}

/// The data view of a [`Listing`]; `sorts` are the columns with a sort link.
pub(crate) fn view_of(list: Listing, tr: Translator, fmt: &SchoolFormat, state: &ListState) -> DataView {
    let Listing { id, title_key, base, search, views: tabs, mut filters, columns, rows, paged: known, empty, bulk } = list;
    settle(&mut filters, state, &base, fmt);
    let mut data = empty_list(tr, id, tr.t(title_key), base.clone(), state, empty);
    if !state.q.is_empty() {
        data.empty.title = tr.t_args("students-empty-query", &i18n::Args::new().str("q", state.q.clone()));
        data.empty.detail = tr.t("students-empty-hint");
    }
    data.search = search.map(|label| (label, state.q.clone()));
    let tabs: Vec<_> = tabs.into_iter().map(|(key, label, count)| (key, label, count as usize)).collect();
    data.views = views(state, &base, fmt, &tabs);
    data.columns = columns;
    data.filters = filters;
    data.rows = rows;
    data.bulk = bulk;
    let Some(total) = known else { return paged(data, state, fmt) };
    let end = state.offset() as usize + data.rows.len();
    data.next_href = (end < total as usize && !data.rows.is_empty()).then(|| state.with_cursor(&base, &format!("o:{end}")));
    data.total = total;
    // A list paged by its query hands over every row when a heading is chosen (see [`Listing::paged`]).
    data.link_headings(state);
    data.counted(fmt);
    data
}

/// Prints the selected rows of a [`Listing`], or every row of its state.
pub(crate) async fn print_listing(list: Listing, req: Request<'_>, auth: &Auth, services: &Services, tr: Translator, state: &ListState, form: &Form) -> Result<Response, Problem> {
    let (id, title_key) = (list.id, list.title_key);
    let Listing { base, views: tabs, mut filters, columns, rows, .. } = list;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    settle(&mut filters, state, &base, &fmt);
    let tabs: Vec<_> = tabs.into_iter().map(|(key, label, count)| (key, label, count as usize)).collect();
    let mut data = empty_list(tr, id, tr.t(title_key), base.clone(), state, String::new());
    data.views = views(state, &base, &fmt, &tabs);
    (data.filters, data.columns, data.rows) = (filters, columns, rows);
    print_rows(req, auth, services, data, state, id, title_key, form).await
}

/// The document of a list holding the rows to print: the columns on screen, their cells as shown.
pub(crate) fn printed(list: &DataView, state: &ListState, fmt: &SchoolFormat, kind: &'static str, title_key: &'static str, total: Vec<String>, selected: bool) -> directory_print::Table {
    // In the order of the heading chosen on screen.
    let mut list = list.clone();
    list.order(state, fmt);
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
        title: String::new(),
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
        for_family: false,
    }
}

/// The state a print form posted.
pub(crate) fn posted(form: &Form) -> impl Iterator<Item = (&str, &str)> {
    form.pairs().filter(|(k, _)| *k != "cursor")
}

pub(crate) async fn print(req: Request<'_>, auth: &Auth, services: &Services, form: &Form, mut table: directory_print::Table) -> Result<Response, Problem> {
    table.title = directory_print::typed_title(form);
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
    table.title = directory_print::typed_title(form);
    if !who.is_empty() {
        table.chips.insert(0, who.to_string());
    }
    print(req, auth, services, form, table).await
}

/// The state of a list with nothing to choose but its page.
pub(crate) const PLAIN: crate::data_view::ListDef<'static> = crate::data_view::ListDef { views: &[], filters: &[], aliases: &[] };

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
    /// What the last action did.
    pub notice: Option<String>,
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

/// The page around a data view, or the view alone for an htmx request of its search and filters.
#[allow(clippy::too_many_arguments)]
pub(crate) fn respond(headers: &HeaderMap, tr: Translator, layout: Layout, shell: Shell, actions: Vec<HeaderAction>, back_href: String, notice: Option<String>, list: DataView) -> Result<Response, Problem> {
    if wants_list(headers) {
        return fragment(list, headers);
    }
    let title = list.label.clone();
    page(&ListPage { layout, tr, shell, title, actions, back_href, notice, list }, headers)
}

pub(crate) fn page(page: &ListPage, headers: &HeaderMap) -> Result<Response, Problem> {
    Ok(no_store(render(StatusCode::OK, page, headers)?))
}

/// The JSON body of an API print (openapi `ListPrint`): the state of the list and the selection.
#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct ApiPrint {
    pub view: Option<String>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub title: Option<String>,
    /// The columns the screen shows (056 FR-016).
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub filters: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub ids: Vec<uuid::Uuid>,
    #[serde(default)]
    pub all: bool,
}

impl ApiPrint {
    /// The same fields as the web's print form, with only the list's own filter names.
    pub fn form(&self, filters: &[&str]) -> Form {
        let mut out = form_urlencoded::Serializer::new(String::new());
        for (name, value) in [("view", &self.view), ("q", &self.q), ("sort", &self.sort), ("title", &self.title)] {
            if let Some(value) = value {
                out.append_pair(name, value);
            }
        }
        if !self.columns.is_empty() {
            out.append_pair("columns", &self.columns.join(","));
        }
        for name in filters {
            if let Some(value) = self.filters.get(*name) {
                out.append_pair(name, value);
            }
        }
        for id in &self.ids {
            out.append_pair("id", &id.to_string());
        }
        if self.all {
            out.append_pair("all", "1");
        }
        Form::parse(out.finish().as_bytes())
    }
}

#[cfg(test)]
mod paging_tests {
    use super::*;

    #[test]
    fn sorted_pages_neither_skip_nor_repeat() {
        let tr = Translator::new(i18n::Lang::En, arabic::digits::DigitSystem::Latn);
        let fmt = SchoolFormat::console(tr);
        let page = |cursor: &str| {
            let state = ListState::parse(PLAIN, [("sort", "name"), ("cursor", cursor)]);
            let mut list = empty_list(tr, "t", String::new(), "/l".into(), &state, String::new());
            list.columns = vec![column(tr, "name", "ui-col-name", 0)];
            list.rows = (0..PAGE + 10).rev().map(|n| crate::data_view::Row { cells: vec![Cell::plain(format!("r{n}"))], ..Default::default() }).collect();
            paged(list, &state, &fmt).rows.into_iter().map(|r| r.cells[0].text.clone()).collect::<Vec<_>>()
        };
        let all = [page(""), page(&format!("o:{PAGE}"))].concat();
        assert_eq!(all, (0..PAGE + 10).map(|n| format!("r{n}")).collect::<Vec<_>>());
    }
}
