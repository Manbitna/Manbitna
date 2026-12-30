//! The queue lists of the data view (046 T014 to T020). A queue is short and already scoped to the
//! caller by its own query, so views, filters, search, order, counts, selection and print are all
//! decided here over those rows: nothing a person selects or posts can reach past them.

use std::collections::BTreeMap;

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use uuid::Uuid;
use crate::web::attendance_ui::private_no_store;

use crate::auth::Auth;
use crate::data_view::{DataView, DvColumn, Filter, Fragment, ListState, Row};
use crate::forms::Form;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{Column, HeaderAction};
use crate::data_view::{arrange, dates, sort_key};
use crate::web::directory_print::{self, MAX_ROWS, Table};
use crate::web::{listing, render};

/// The rows of one web page of a list.
pub(crate) const PAGE: usize = 50;

/// One record of a queue, as the caller may see it.
#[derive(Clone, Debug, Default)]
pub struct Item {
    pub id: Uuid,
    /// The views that list it; a list without views leaves this empty.
    pub views: Vec<&'static str>,
    /// `(filter name, value, label)`.
    pub filters: Vec<(&'static str, String, String)>,
    /// What the search field reads.
    pub search: String,
    /// `(column key, ordering text)` for the sortable columns.
    pub sort: Vec<(&'static str, String)>,
    /// An amount in minor units, for a list with a total.
    pub amount: i64,
    pub row: Row,
    /// The query behind the list stopped at its row limit: no number counted from these rows is the whole.
    pub cut: bool,
}

/// Marks the rows of a query that stopped at its limit.
pub fn mark_cut(items: &mut [Item], cut: bool) {
    items.iter_mut().for_each(|item| item.cut = cut);
}

fn is_cut(items: &[Item]) -> bool {
    items.iter().any(|item| item.cut)
}

/// What a list looks like, whatever its rows.
pub struct Spec {
    pub id: &'static str,
    /// The list's address.
    pub base: String,
    /// The title's message key: the caption and the printed title.
    pub title_key: &'static str,
    /// `(view key, label)`, in the order of the list's definition; empty for a list without views.
    pub views: Vec<(&'static str, String)>,
    /// `(filter name, label)`, in the order of the bar.
    pub filters: Vec<(&'static str, String)>,
    /// `(key, label, width)`.
    pub columns: Vec<(&'static str, String, u8)>,
    pub search_label: Option<String>,
    pub empty: String,
}

fn matches_search(state: &ListState, item: &Item) -> bool {
    state.q.is_empty() || arabic::normalise::normalise(&item.search).contains(&arabic::normalise::normalise(&state.q))
}

/// The items that pass the search and the filters, whatever their view.
fn narrowed<'a>(state: &'a ListState, items: &'a [Item]) -> impl Iterator<Item = &'a Item> {
    items.iter().filter(move |item| {
        matches_search(state, item)
            && item
                .filters
                .iter()
                .map(|f| f.0)
                .all(|name| state.filter(name).is_empty() || item.filters.iter().any(|f| f.0 == name && f.1 == state.filter(name)))
    })
}

fn in_view(state: &ListState, item: &Item) -> bool {
    item.views.is_empty() || item.views.iter().any(|v| *v == state.view)
}

/// The rows of this state, in its order. The default order is the order the query gave.
pub fn kept<'a>(state: &'a ListState, items: &'a [Item]) -> Vec<&'a Item> {
    let mut out: Vec<&Item> = narrowed(state, items).filter(|item| in_view(state, item)).collect();
    // A key of the item's own (the order a phone asks for); a heading of the web is sorted by [`sorted`].
    if out.iter().any(|item| item.sort.iter().any(|(k, _)| *k == state.sort)) {
        arrange(&mut out, state.desc, |i| day_of(i), |i| own_key(state, i).unwrap_or_default());
    }
    out
}

fn day_of(item: &Item) -> String {
    item.row.day.as_ref().map(|d| d.0.clone()).unwrap_or_default()
}

fn own_key(state: &ListState, item: &Item) -> Option<String> {
    item.sort.iter().find(|(k, _)| *k == state.sort).map(|(_, v)| arabic::normalise::normalise(v))
}

/// The rows in the order of the chosen heading: by the item's own key, else by the cell shown.
pub(crate) fn sorted(fmt: &SchoolFormat, state: &ListState, spec: &Spec, rows: &mut Vec<&Item>) {
    let Some(at) = spec.columns.iter().position(|c| c.0 == state.sort) else { return };
    let dates = dates(fmt);
    arrange(rows, state.desc, |i| day_of(i), |i| {
        own_key(state, i).unwrap_or_else(|| {
            i.row.cells.get(at).map(|c| sort_key(if c.chip_kind.is_empty() { &c.text } else { &c.chip_label }, false, &dates)).unwrap_or_default()
        })
    });
}

/// `(view key, count)` of every view, under the search and the filters.
pub fn counts(state: &ListState, items: &[Item], views: &[(&'static str, String)]) -> Vec<(&'static str, i64)> {
    views.iter().map(|(key, _)| (*key, narrowed(state, items).filter(|item| item.views.contains(key)).count() as i64)).collect()
}

pub(crate) use crate::web::listing::selection;

/// What a bulk action was asked to work on: `Some(None)` for `all=1`, the readable ids otherwise, and
/// `None` when nothing was chosen. Unlike a print, an action never reads "nothing" as "everything".
pub fn action_selection(form: &Form) -> Option<Option<Vec<Uuid>>> {
    if form.text("all") == "1" {
        return Some(None);
    }
    selection(form).filter(|ids| !ids.is_empty()).map(Some)
}

/// The rows a print or a bulk action works on: those of the state, cut to the selection.
pub fn chosen<'a>(state: &'a ListState, items: &'a [Item], ids: Option<&[Uuid]>) -> Vec<&'a Item> {
    let mut out = kept(state, items);
    if let Some(ids) = ids {
        out.retain(|item| ids.contains(&item.id));
    }
    out
}

fn filters_of(fmt: &SchoolFormat, state: &ListState, spec: &Spec, items: &[Item]) -> Vec<Filter> {
    spec.filters
        .iter()
        .map(|(name, label)| {
            // Choices are what the caller's own rows hold, ordered by value (a date is ISO).
            let choices: BTreeMap<&str, &str> = items.iter().flat_map(|i| i.filters.iter()).filter(|f| f.0 == *name && !f.1.is_empty()).map(|f| (f.1.as_str(), f.2.as_str())).collect();
            let mut filter = Filter {
                // A filter with no choices in its rows is a date field.
                date: matches!(*name, "date" | "from" | "to" | "from_to"),
                name: name.to_string(),
                label: label.clone(),
                choices: choices.into_iter().map(|(v, l)| (v.to_string(), l.to_string())).collect(),
                value: state.filter(name).to_string(),
                remove_href: state.without(&spec.base, name),
                ..Default::default()
            };
            filter.write_day(fmt);
            filter
        })
        .collect()
}

fn columns_of(spec: &Spec) -> Vec<DvColumn> {
    spec.columns
        .iter()
        .map(|(key, label, width)| {
            let column = Column { label: label.clone(), ..Column::default() };
            DvColumn { key: key.to_string(), column, width: *width, trail: *key == "status", ..DvColumn::default() }
        })
        .collect()
}

/// A day list gives every row its day; only the first row of a run keeps the heading, and another
/// order than the list's own has none.
fn head_days(rows: &mut [Row]) {
    let mut last = None;
    for row in rows {
        let day = row.day.clone();
        if day == last {
            row.day = None;
        }
        last = day;
    }
}

/// The data view of one page of a queue. The caller sets `bulk` and `totals`.
pub fn data_view(tr: i18n::Translator, fmt: &SchoolFormat, state: &ListState, spec: &Spec, items: &[Item]) -> DataView {
    let mut all = kept(state, items);
    sorted(fmt, state, spec, &mut all);
    let offset = usize::try_from(state.offset()).unwrap_or(0).min(all.len());
    let page = all.iter().skip(offset).take(PAGE).copied().collect();
    let paged = Paged { offset, total: all.len(), counts: counts(state, items, &spec.views) };
    let mut data = view_of(tr, fmt, state, spec, page, paged, items);
    if is_cut(items) {
        data.total_text.push('+');
        data.count_text = tr.t_args("dv-count", &i18n::Args::new().str("loaded", fmt.digits(&data.rows.len().to_string())).str("total", data.total_text.clone()));
        data.views.iter_mut().for_each(|view| view.count.push('+'));
    }
    data
}

/// What a list paged in SQL knows about the rows it does not hand over.
pub struct Paged {
    /// Where the page starts.
    pub offset: usize,
    /// The rows of the state, on every page.
    pub total: usize,
    /// `(view key, count)` of every view, under the search and the filters.
    pub counts: Vec<(&'static str, i64)>,
}

/// The data view of a page already cut; `choices` are the rows whose filter values the bar offers.
pub fn view_of(
    tr: i18n::Translator,
    fmt: &SchoolFormat,
    state: &ListState,
    spec: &Spec,
    page: Vec<&Item>,
    paged: Paged,
    choices: &[Item],
) -> DataView {
    let Paged {
        offset,
        total,
        counts,
    } = paged;
    let mut rows: Vec<Row> = page
        .iter()
        .map(|i| Row {
            id: i.id.to_string(),
            ..i.row.clone()
        })
        .collect();
    head_days(&mut rows);
    let next_href = (offset + rows.len() < total)
        .then(|| state.with_cursor(&spec.base, &format!("o:{}", offset + rows.len())));
    let mut state = state.clone();
    state.cursor = None;
    let views: Vec<_> = counts.into_iter().zip(&spec.views).map(|((key, count), (_, label))| (key, label.clone(), count as usize)).collect();
    let mut data = listing::empty_list(tr, spec.id, tr.t(spec.title_key), spec.base.clone(), &state, spec.empty.clone());
    data.search = spec.search_label.clone().map(|label| (label, state.q.clone()));
    data.views = listing::views(&state, &spec.base, fmt, &views);
    data.filters = filters_of(fmt, &state, spec, choices);
    data.columns = columns_of(spec);
    data.rows = rows;
    data.total = total as i64;
    data.next_href = next_href;
    data.link_headings(&state);
    data.counted(fmt);
    data
}

/// The printed document of a queue: the columns on screen, without actions.
pub(crate) fn table(tr: i18n::Translator, fmt: &SchoolFormat, state: &ListState, spec: &Spec, items: &[Item], ids: Option<&[Uuid]>) -> Table {
    let mut rows = chosen(state, items, ids);
    sorted(fmt, state, spec, &mut rows);
    let truncated = rows.len() > MAX_ROWS;
    rows.truncate(MAX_ROWS);
    table_of(tr, fmt, state, spec, rows, truncated || is_cut(items), ids.is_some(), items)
}

/// The printed document of rows already chosen; `truncated` says the list is cut.
pub(crate) fn table_of(tr: i18n::Translator, fmt: &SchoolFormat, state: &ListState, spec: &Spec, rows: Vec<&Item>, truncated: bool, selected: bool, choices: &[Item]) -> Table {
    let view = spec.views.iter().find(|(key, _)| *key == state.view).map(|(_, l)| l.as_str()).unwrap_or_default();
    let columns = columns_of(spec);
    let mut chips = state.chips(tr, view, &filters_of(fmt, state, spec, choices), &columns, &fmt.digits(&rows.len().to_string()));
    if selected {
        chips.insert(0, tr.t("dv-chip-selected"));
    }
    Table {
        kind: spec.id,
        title_key: spec.title_key,
        chips,
        columns: spec.columns.iter().map(|c| c.1.clone()).collect(),
        days: {
            let mut shown: Vec<Row> = rows.iter().map(|i| i.row.clone()).collect();
            head_days(&mut shown);
            shown
                .iter()
                .enumerate()
                .filter_map(|(at, r)| r.day.as_ref().map(|d| (at, d.0.clone())))
                .collect()
        },
        rows: rows
            .iter()
            .map(|i| i.row.cells.iter().map(|c| if c.chip_kind.is_empty() { c.text.clone() } else { c.chip_label.clone() }).collect())
            .collect(),
        filters: state.filters_in_use().iter().map(|f| f.to_string()).collect(),
        selected,
        truncated,
        ..Table::default()
    }
}

/// What surrounds the list on its web page.
#[derive(Default)]
pub(crate) struct Frame {
    pub actions: Vec<HeaderAction>,
    pub sub: String,
    pub notice: Option<String>,
    pub problem: Option<String>,
}

#[derive(Template)]
#[template(path = "components/queue_page.html")]
struct Page {
    layout: Layout,
    tr: i18n::Translator,
    shell: Shell,
    title: String,
    frame: Frame,
    list: DataView,
}

/// The page of a queue, or the list alone for the htmx request of its search and filters.
pub(crate) async fn respond(req: &db::context::Request<'_>, auth: &Auth, headers: &HeaderMap, list: DataView, title_key: &str, frame: Frame) -> Result<Response, Problem> {
    if listing::wants_list(headers) {
        return Ok(private_no_store(render(StatusCode::OK, &Fragment { v: list }, headers)?));
    }
    let title = crate::page::translator_for_actor(&req.actor).t(title_key);
    let (tr, layout, shell) = crate::web::students::common::chrome(req, auth, &title).await?;
    Ok(private_no_store(render(StatusCode::OK, &Page { layout, tr, shell, title, frame, list }, headers)?))
}

/// Prints the list of a posted state and selection.
pub(crate) async fn print(
    req: db::context::Request<'_>,
    auth: &Auth,
    services: &crate::services::Services,
    form: &Form,
    state: &ListState,
    spec: &Spec,
    items: &[Item],
) -> Result<Response, Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut table = table(tr, &fmt, state, spec, items, selection(form).as_deref());
    table.title = directory_print::typed_title(form);
    directory_print::table(req, auth, services, table).await
}

/// The data view as the API answers it: `raw` gives the list's own item for a row's id.
pub fn answer(
    state: &ListState,
    spec: &Spec,
    items: &[Item],
    query: &std::collections::HashMap<String, String>,
    raw: impl Fn(Uuid) -> Option<serde_json::Value>,
) -> serde_json::Value {
    let kept = kept(state, items);
    let limit = query.get("limit").and_then(|s| s.parse::<usize>().ok()).unwrap_or(100).clamp(1, 200);
    let offset = query.get("cursor").and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
    let page: Vec<_> = kept.iter().skip(offset).take(limit).filter_map(|i| raw(i.id)).collect();
    let next = (offset.saturating_add(page.len()) < kept.len()).then(|| (offset + page.len()).to_string());
    answer_of(spec, page, next, kept.len(), &counts(state, items, &spec.views), items)
}

/// The API answer of a page already cut.
pub fn answer_of(spec: &Spec, page: Vec<serde_json::Value>, next: Option<String>, total: usize, counts: &[(&'static str, i64)], choices: &[Item]) -> serde_json::Value {
    let names: Vec<&str> = spec.filters.iter().map(|f| f.0).collect();
    serde_json::json!({
        "items": page,
        "views": views_json(counts),
        "filters": filters_json(choices, &names),
        "total": total,
        "truncated": is_cut(choices),
        "next_cursor": next,
    })
}

/// The `views` of an API answer.
pub fn views_json(counts: &[(&'static str, i64)]) -> serde_json::Value {
    counts.iter().map(|(key, count)| serde_json::json!({ "key": key, "count": count })).collect()
}

/// The filter choices of an API answer: what the phones' filter sheet offers.
pub fn filters_json(items: &[Item], names: &[&str]) -> serde_json::Value {
    names
        .iter()
        .map(|name| {
            let choices: BTreeMap<&str, &str> = items.iter().flat_map(|i| i.filters.iter()).filter(|f| f.0 == *name && !f.1.is_empty()).map(|f| (f.1.as_str(), f.2.as_str())).collect();
            let choices: Vec<_> = choices.into_iter().map(|(value, label)| serde_json::json!({ "value": value, "label": label })).collect();
            serde_json::json!({ "name": name, "choices": choices })
        })
        .collect()
}

/// The fields of an API print body `{view, q, sort, filters, ids, all}` as the web's print form.
pub fn print_form(body: &[u8]) -> Form {
    let body: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
    let mut out = form_urlencoded::Serializer::new(String::new());
    for name in ["view", "q", "sort", "title"] {
        if let Some(value) = body[name].as_str() {
            out.append_pair(name, value);
        }
    }
    for (name, value) in body["filters"].as_object().into_iter().flatten() {
        // A filter name never shadows the selection.
        if let Some(value) = value.as_str().filter(|_| !["id", "all"].contains(&name.as_str())) {
            out.append_pair(name, value);
        }
    }
    for id in body["ids"].as_array().into_iter().flatten() {
        out.append_pair("id", id.as_str().unwrap_or("x"));
    }
    if body["all"].as_bool() == Some(true) {
        out.append_pair("all", "1");
    }
    Form::parse(out.finish().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_view::ListDef;

    const DEF: ListDef<'static> = ListDef { views: &["today", "week"], filters: &["teacher"], aliases: &[] };

    fn item(n: u128, name: &str, views: &[&'static str], teacher: &str) -> Item {
        Item { id: Uuid::from_u128(n), views: views.to_vec(), filters: vec![("teacher", teacher.into(), teacher.into())], search: name.into(), sort: vec![("name", name.into())], ..Item::default() }
    }

    fn names(state: &ListState, items: &[Item], ids: Option<&[Uuid]>) -> Vec<String> {
        chosen(state, items, ids).iter().map(|i| i.search.clone()).collect()
    }

    #[test]
    fn views_filters_search_order_and_selection_narrow_the_callers_rows_only() {
        let items = [item(1, "أمل", &["today", "week"], "a"), item(2, "باسم", &["week"], "a"), item(3, "جمال", &["week"], "b")];
        let parse = |q: &[(&str, &str)]| ListState::parse(DEF, q.iter().copied());
        assert_eq!(names(&parse(&[]), &items, None), ["أمل"]);
        assert_eq!(names(&parse(&[("view", "week"), ("teacher", "a"), ("sort", "-name")]), &items, None), ["باسم", "أمل"]);
        assert_eq!(names(&parse(&[("view", "week"), ("q", "امل")]), &items, None), ["أمل"], "Arabic matching");
        assert_eq!(counts(&parse(&[("teacher", "b")]), &items, &[("today", String::new()), ("week", String::new())]), [("today", 0), ("week", 1)]);
        assert!(names(&parse(&[]), &items, Some(&[Uuid::from_u128(2), Uuid::from_u128(99)])).is_empty(), "an id outside the view or forged selects nothing");
        assert_eq!(selection(&Form::parse(b"id=x")), Some(Vec::new()));
        assert_eq!(selection(&Form::parse(b"all=1&id=x")), None);
        assert_eq!(selection(&print_form(br#"{"ids":["junk"],"filters":{"all":"1"}}"#)), Some(Vec::new()));
        for body in [&b""[..], b"{", b"{}", br#"{"ids":[]}"#, br#"{"ids":["junk"]}"#, br#"{"all":"yes"}"#] {
            assert_eq!(action_selection(&print_form(body)), None, "{body:?}");
        }
        assert_eq!(action_selection(&Form::parse(b"view=week&all=")), None, "no row ticked");
        assert_eq!(action_selection(&print_form(br#"{"all":true}"#)), Some(None));
    }
}
