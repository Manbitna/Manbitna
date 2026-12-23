//! What the office directories share on top of the data view (046): a list says its views, filters,
//! columns and rows once, and this draws the page, pages it and prints it. The rows of the page and
//! of the printed document are the same ones, so a selected id the list does not hold prints nothing.

use std::collections::HashSet;

use askama::Template;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use db::context::Request;
use i18n::{Args, Translator};

use crate::auth::Auth;
use crate::data_view::{Bulk, DataView, DvColumn, Empty, Filter, Fragment, ListState, Row, ViewTab};
use crate::forms::Form;
use crate::http::Problem;
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Column, HeaderAction};
use crate::web::{directory_print, no_store, render};

/// Rows of one page.
pub(crate) const PAGE: usize = 25;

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

/// A column; a key among the list's sorts gets its sort link.
pub(crate) fn column(tr: Translator, key: &str, label: &str, width: u8) -> DvColumn {
    DvColumn { key: key.into(), column: Column { label: tr.t(label), ..Column::default() }, width, ..DvColumn::default() }
}

/// A filter of choices `(value, label)`.
pub(crate) fn filter(name: &str, label: String, choices: Vec<(String, String)>) -> Filter {
    Filter { name: name.into(), label, choices, ..Filter::default() }
}

/// The state's filters on the list's own, with the address that removes each.
fn settle(filters: &mut [Filter], state: &ListState, base: &str) {
    for f in filters {
        f.value = state.filter(&f.name).to_string();
        f.remove_href = state.without(base, &f.name);
    }
}

pub(crate) fn data_view(list: Listing, tr: Translator, fmt: &SchoolFormat, mut state: ListState, sortable: &[&str]) -> DataView {
    let Listing { id, title_key, base, search, views, mut filters, mut columns, mut rows, paged, empty, bulk } = list;
    settle(&mut filters, &state, &base);
    for c in &mut columns {
        if sortable.contains(&c.key.as_str()) {
            c.column.href = state.with_sort(&base, &c.key);
            if state.sort == c.key {
                c.column.sort = if state.desc { "descending" } else { "ascending" }.into();
            }
        }
    }
    let offset = usize::try_from(state.offset()).unwrap_or_default();
    let total = match paged {
        Some(total) => total,
        None => {
            let total = rows.len();
            rows = rows.into_iter().skip(offset).take(PAGE).collect();
            total as i64
        }
    };
    let next_href = ((offset + rows.len()) < total as usize && !rows.is_empty())
        .then(|| state.with_cursor(&base, &format!("o:{}", offset + rows.len())));
    state.cursor = None;
    let empty = if !state.q.is_empty() {
        Empty { title: tr.t_args("students-empty-query", &Args::new().str("q", state.q.clone())), detail: tr.t("students-empty-hint"), action_label: tr.t("dv-clear"), action_href: state.cleared(&base) }
    } else if state.narrowed() {
        Empty { title: tr.t("dv-empty-filter"), detail: tr.t("dv-empty-filter-hint"), action_label: tr.t("dv-clear"), action_href: state.cleared(&base) }
    } else {
        Empty { title: empty, ..Empty::default() }
    };
    let pairs = state.pairs();
    let value = |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or_default();
    let views = views
        .into_iter()
        .map(|(key, label, count)| ViewTab { label, count: fmt.digits(&count.to_string()), href: state.with_view(&base, key), selected: key == state.view })
        .collect();
    let mut data = DataView {
        tr,
        id: id.into(),
        label: tr.t(title_key),
        href: state.href(&base),
        search: search.map(|label| (label, state.q.clone())),
        sort: value("sort"),
        view: value("view"),
        clear_href: state.cleared(&base),
        state: pairs,
        views,
        filters,
        columns,
        rows,
        heading: String::new(),
        more: Vec::new(),
        totals: Vec::new(),
        total,
        total_text: String::new(),
        count_text: String::new(),
        next_href,
        print: format!("{base}/print"),
        bulk,
        empty,
        failed: false,
        action: base,
    };
    data.counted(fmt);
    data
}

#[derive(Template)]
#[template(path = "list/index.html")]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    list: DataView,
}

/// The page around a data view, or the view alone for an htmx request of its search and filters.
#[allow(clippy::too_many_arguments)]
pub(crate) fn respond(headers: &HeaderMap, tr: Translator, layout: Layout, shell: Shell, actions: Vec<HeaderAction>, back_href: String, notice: Option<String>, list: DataView) -> Result<Response, Problem> {
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(StatusCode::OK, &Fragment { v: list }, headers)?));
    }
    let title = list.label.clone();
    let page = ListPage { layout, tr, shell, title, actions, back_href, notice, list };
    Ok(no_store(render(StatusCode::OK, &page, headers)?))
}

/// The state a print form posted.
pub(crate) fn posted(form: &Form) -> impl Iterator<Item = (&str, &str)> {
    form.pairs().filter(|(k, _)| *k != "cursor")
}

/// The ids of a selection; `None` to print every result. An id the list cannot read still means "a
/// selection": it prints nothing, never everything.
pub(crate) fn selection(form: &Form) -> Option<HashSet<&str>> {
    let posted = form.all("id");
    (form.text("all") != "1" && !posted.is_empty()).then(|| posted.into_iter().take(directory_print::MAX_ROWS).collect())
}

/// The PDF of a list's selected rows, or of every row of its state, with the screen's columns.
pub(crate) async fn print(list: Listing, req: Request<'_>, auth: &Auth, services: &Services, tr: Translator, state: &ListState, form: &Form) -> Result<Response, Problem> {
    let Listing { id, title_key, base, views, mut filters, columns, mut rows, .. } = list;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    settle(&mut filters, state, &base);
    let chosen = selection(form);
    if let Some(ids) = &chosen {
        rows.retain(|row| ids.contains(row.id.as_str()));
    }
    let truncated = rows.len() > directory_print::MAX_ROWS;
    rows.truncate(directory_print::MAX_ROWS);
    let view_label = views.iter().find(|(key, ..)| *key == state.view).map_or("", |(_, label, _)| label.as_str());
    let mut chips = state.chips(tr, view_label, &filters, &columns, &fmt.digits(&rows.len().to_string()));
    if chosen.is_some() {
        chips.insert(0, tr.t("dv-chip-selected"));
    }
    let table = directory_print::Table {
        kind: id,
        title_key,
        chips,
        numeric: columns.iter().enumerate().filter(|(_, c)| c.column.numeric).map(|(i, _)| i).collect(),
        columns: columns.into_iter().map(|c| c.column.label).collect(),
        rows: rows.into_iter().map(|row| row.cells.into_iter().map(|c| if c.text.is_empty() { c.chip_label } else { c.text }).collect()).collect(),
        filters: state.filters_in_use().iter().map(|f| f.to_string()).collect(),
        selected: chosen.is_some(),
        truncated,
        ..directory_print::Table::default()
    };
    directory_print::table(req, auth, services, table).await
}

/// The JSON body of an API print (openapi `ListPrint`): the state of the list and the selection.
#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct ApiPrint {
    pub view: Option<String>,
    pub q: Option<String>,
    pub sort: Option<String>,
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
        for (name, value) in [("view", &self.view), ("q", &self.q), ("sort", &self.sort)] {
            if let Some(value) = value {
                out.append_pair(name, value);
            }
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
