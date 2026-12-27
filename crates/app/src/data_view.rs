//! The one data view of every list (feature 046; specs/046-data-views/contracts/README.md).
//!
//! [`ListState`] is the only place that reads or writes the address of a list (`view`, `q`, one
//! name per filter, `sort`, `cursor`). [`DataView`] is what the macro `data_view(v)` of
//! `components/data-view.html` draws. A list builds both from its own query, so what is counted,
//! selected and printed is what the person may open.

use askama::Template;
use i18n::{Args, Translator};

use crate::forms::url_encode;
use crate::ui::{Cell, Column};

/// What a list accepts in its address.
#[derive(Clone, Copy, Debug)]
pub struct ListDef<'a> {
    /// The view keys the caller has; the first is the default.
    pub views: &'a [&'a str],
    /// The filter names, in the order of the bar.
    pub filters: &'a [&'a str],
    /// The sortable column keys; the first is the default order, ascending.
    pub sorts: &'a [&'a str],
    /// Older names that keep working: `(name, value, name, value)` adds the second pair when the
    /// first is present (`"*"`: any value) and the second name is not.
    pub aliases: &'a [(&'a str, &'a str, &'a str, &'a str)],
}

/// The view, search, filters and order of one list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListState {
    pub view: String,
    default_view: String,
    pub q: String,
    filters: Vec<(String, String)>,
    /// The column of the order, and its direction.
    pub sort: String,
    pub desc: bool,
    default_sort: String,
    pub cursor: Option<String>,
}

impl ListState {
    /// Reads an address. An unknown name or value never fails: it reads as if absent.
    pub fn parse<'p>(def: ListDef<'_>, pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> Self {
        let mut given: Vec<(&str, &str)> = pairs.into_iter().map(|(k, v)| (k, v.trim())).filter(|(_, v)| !v.is_empty()).collect();
        for (from, value, name, to) in def.aliases {
            if given.iter().any(|(k, v)| k == from && (*value == "*" || v == value)) && !given.iter().any(|(k, _)| k == name) {
                given.push((name, to));
            }
        }
        let first = |name: &str| given.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
        let default_view = def.views.first().copied().unwrap_or_default().to_string();
        let view = first("view").filter(|v| def.views.contains(v)).map_or_else(|| default_view.clone(), str::to_string);
        let default_sort = def.sorts.first().copied().unwrap_or_default().to_string();
        let order = first("sort").unwrap_or_default();
        let (key, desc) = order.strip_prefix('-').map_or((order, false), |key| (key, true));
        let (sort, desc) = if def.sorts.contains(&key) { (key.to_string(), desc) } else { (default_sort.clone(), false) };
        Self {
            view,
            default_view,
            q: first("q").unwrap_or_default().to_string(),
            filters: def.filters.iter().filter_map(|name| first(name).map(|v| (name.to_string(), v.to_string()))).collect(),
            sort,
            desc,
            default_sort,
            cursor: first("cursor").map(str::to_string),
        }
    }

    /// The value of a filter; empty means all.
    pub fn filter(&self, name: &str) -> &str {
        self.filters.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v.as_str())
    }

    /// Forgets a filter whose value the list does not know.
    pub fn drop_filter(&mut self, name: &str) {
        self.filters.retain(|(k, _)| k != name);
    }

    /// The names of the filters in use (what the audit records: never their values).
    pub fn filters_in_use(&self) -> Vec<&str> {
        self.filters.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// Whether a search or a filter narrows the view.
    pub fn narrowed(&self) -> bool {
        !self.q.is_empty() || !self.filters.is_empty()
    }

    pub fn default_order(&self) -> bool {
        !self.desc && self.sort == self.default_sort
    }

    /// The rows to skip, from the cursor of an order other than the default one.
    pub fn offset(&self) -> i64 {
        self.cursor.as_deref().and_then(|c| c.strip_prefix("o:")).and_then(|n| n.parse().ok()).filter(|n| *n > 0).unwrap_or(0)
    }

    /// The state as fields, without the cursor and without what equals the default: the query
    /// string of its address and the hidden fields of the print form.
    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if self.view != self.default_view {
            out.push(("view".to_string(), self.view.clone()));
        }
        if !self.q.is_empty() {
            out.push(("q".to_string(), self.q.clone()));
        }
        out.extend(self.filters.iter().cloned());
        if !self.default_order() {
            out.push(("sort".to_string(), format!("{}{}", if self.desc { "-" } else { "" }, self.sort)));
        }
        out
    }

    pub fn href(&self, base: &str) -> String {
        let query: Vec<String> = self.pairs().iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect();
        // A list under a page tab already has a query (`…/calendar?tab=rooms`).
        let join = if base.contains('?') { '&' } else { '?' };
        if query.is_empty() { base.to_string() } else { format!("{base}{join}{}", query.join("&")) }
    }

    fn changed(&self, base: &str, change: impl FnOnce(&mut Self)) -> String {
        let mut next = self.clone();
        next.cursor = None;
        change(&mut next);
        next.href(base)
    }

    pub fn with_view(&self, base: &str, view: &str) -> String {
        self.changed(base, |s| s.view = view.to_string())
    }

    /// Ascending by `key`, or descending when it is already ascending by it.
    pub fn with_sort(&self, base: &str, key: &str) -> String {
        self.changed(base, |s| {
            s.desc = s.sort == key && !s.desc;
            s.sort = key.to_string();
        })
    }

    pub fn without(&self, base: &str, filter: &str) -> String {
        self.changed(base, |s| s.drop_filter(filter))
    }

    /// Without the search and the filters; the view and the order stay.
    pub fn cleared(&self, base: &str) -> String {
        self.changed(base, |s| {
            s.q.clear();
            s.filters.clear();
        })
    }

    pub fn with_cursor(&self, base: &str, cursor: &str) -> String {
        let href = self.href(base);
        let join = if href.contains('?') { '&' } else { '?' };
        format!("{href}{join}cursor={}", url_encode(cursor))
    }

    /// The chips under a printed document's title: view, filters, search, order, count.
    pub fn chips(&self, tr: Translator, view_label: &str, filters: &[Filter], columns: &[DvColumn], count: &str) -> Vec<String> {
        let mut out = Vec::new();
        if !view_label.is_empty() {
            out.push(view_label.to_string());
        }
        for f in filters.iter().filter(|f| !f.value.is_empty()) {
            out.push(format!("{}: {}", f.label, f.chosen()));
        }
        if !self.q.is_empty() {
            // A search can be a phone number, and a document never carries one.
            let q = if self.q.chars().filter(|c| c.is_numeric()).count() >= 6 { "•••".to_string() } else { self.q.clone() };
            out.push(tr.t_args("dv-chip-search", &Args::new().str("q", q)));
        }
        if !self.default_order()
            && let Some(c) = columns.iter().find(|c| c.key == self.sort)
        {
            let key = if self.desc { "dv-chip-order-desc" } else { "dv-chip-order" };
            out.push(tr.t_args(key, &Args::new().str("column", c.column.label.clone())));
        }
        out.push(tr.t_args("dv-chip-count", &Args::new().str("count", count)));
        out
    }
}

/// One view: a named filter with its count.
#[derive(Clone, Debug, Default)]
pub struct ViewTab {
    pub label: String,
    pub count: String,
    pub href: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub name: String,
    pub label: String,
    /// `(value, label)`; "all" is added by the macro.
    pub choices: Vec<(String, String)>,
    pub value: String,
    /// What the empty choice says when it does not mean everything.
    pub any: String,
    /// An ISO day picked in a date field instead of a choice.
    pub date: bool,
    /// The address without this filter (the chip).
    pub remove_href: String,
}

impl Filter {
    /// The label of the chosen value.
    pub fn chosen(&self) -> &str {
        if self.date {
            return &self.value;
        }
        self.choices.iter().find(|(v, _)| *v == self.value).map_or("", |(_, l)| l.as_str())
    }
}

#[derive(Clone, Debug, Default)]
pub struct DvColumn {
    pub key: String,
    /// Label, sort link and `aria-sort`; `numeric` lines up on the right.
    pub column: Column,
    /// Hidden when the list is under 800 px wide.
    pub optional: bool,
    /// Stays at the end of the phone row (a status chip or an amount).
    pub trail: bool,
    /// Percent of the width: a step data-view.css knows (the CSP refuses `style`); 0 leaves it to the table.
    pub width: u8,
}

/// The row button or one item of ⋯: a link, or a form post when `post` is set.
#[derive(Clone, Debug, Default)]
pub struct Action {
    pub label: String,
    pub icon: String,
    pub href: String,
    pub post: String,
    pub fields: Vec<(String, String)>,
    pub danger: bool,
    /// Posted in place: the answer is a toast and a refresh (055).
    pub hx: bool,
    /// The link opens its page as a sheet over this one (055).
    pub sheet: bool,
}

impl Action {
    pub fn link(icon: &str, label: String, href: String) -> Self {
        Self { icon: icon.into(), label, href, ..Self::default() }
    }
}

/// At most one button, and the other actions under ⋯.
#[derive(Clone, Debug, Default)]
pub struct RowActions {
    pub button: Option<Action>,
    pub items: Vec<Action>,
}

#[derive(Clone, Debug, Default)]
pub struct Row {
    pub id: String,
    /// The row's element id, when a page links back to it.
    pub anchor: String,
    /// The record's name: names the checkbox and the ⋯ button.
    pub name: String,
    /// The page the row opens; empty for a row that opens nothing.
    pub href: String,
    /// One cell per column. The first is the record; a later cell with an `href` is a linked cell.
    pub cells: Vec<Cell>,
    /// The second line of the phone row.
    pub second: String,
    /// A day heading above this row: the day and, when useful, a note.
    pub day: Option<(String, String)>,
    pub actions: RowActions,
    /// Ticked when the page opens (the component gallery only).
    pub selected: bool,
    /// The row's test id instead of `row`, and its `data-state`, on lists whose tests name rows.
    pub testid: String,
    pub data_state: String,
}

/// An action on the selected rows; it posts the print form to `action`.
#[derive(Clone, Debug, Default)]
pub struct Bulk {
    pub icon: String,
    pub label: String,
    pub action: String,
    /// Stays in this tab. The selection form opens a document in a new one; an action that changes
    /// something (remind, publish, discard) sets this.
    pub same_tab: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Empty {
    pub title: String,
    pub detail: String,
    pub action_label: String,
    pub action_href: String,
}

/// A further table under the same bar, for a page of short tables that share their filters.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub heading: String,
    pub columns: Vec<DvColumn>,
    pub rows: Vec<Row>,
    /// Said instead of the table when it has no row and another table of the page does.
    pub empty: String,
}

#[derive(Clone, Debug)]
pub struct DataView {
    pub tr: Translator,
    /// Unique on the page: `students`.
    pub id: String,
    /// The table's caption.
    pub label: String,
    /// The list's address.
    pub action: String,
    /// The address of this state (the retry link).
    pub href: String,
    /// The state as hidden fields of the print form and of the search form.
    pub state: Vec<(String, String)>,
    pub views: Vec<ViewTab>,
    /// The search field's label and value; `None` for a list without search.
    pub search: Option<(String, String)>,
    /// The order, kept when the search form is submitted.
    pub sort: String,
    /// The selected view's key, kept when the search form is submitted.
    pub view: String,
    pub filters: Vec<Filter>,
    /// The address without search and filters.
    pub clear_href: String,
    /// The first table's heading; empty when the page has one table.
    pub heading: String,
    pub columns: Vec<DvColumn>,
    pub rows: Vec<Row>,
    /// The other tables of the page.
    pub more: Vec<Part>,
    /// Totals above the footer of a money list: `(label, amount)`.
    pub totals: Vec<(String, String)>,
    /// Results of this state, loaded or not.
    pub total: i64,
    /// `total` in the school's digits.
    pub total_text: String,
    /// "9 من 96".
    pub count_text: String,
    pub next_href: Option<String>,
    /// Where the print form posts; empty for a role that may not print.
    pub print: String,
    pub bulk: Vec<Bulk>,
    pub empty: Empty,
    /// The rows could not be loaded: the list keeps its bar and offers to try again.
    pub failed: bool,
}

impl DataView {
    pub fn filters_on(&self) -> usize {
        self.filters.iter().filter(|f| !f.value.is_empty()).count()
    }

    /// Whether a row invites (055): the list then loads the sheet and toast scripts.
    pub fn invites(&self) -> bool {
        self.rows.iter().flat_map(|r| r.actions.button.iter().chain(&r.actions.items)).any(|a| a.hx || a.sheet)
    }

    pub fn has_actions(&self, rows: &[Row]) -> bool {
        rows.iter().any(|r| r.actions.button.is_some() || !r.actions.items.is_empty())
    }

    pub fn span(&self, columns: &[DvColumn], rows: &[Row]) -> usize {
        columns.len() + usize::from(!self.print.is_empty()) + usize::from(self.has_actions(rows))
    }

    /// The state the bar has no field for (the period of a page): it goes along with a new filter.
    pub fn kept(&self) -> Vec<&(String, String)> {
        self.state.iter().filter(|(k, _)| !matches!(k.as_str(), "view" | "sort" | "q") && !self.filters.iter().any(|f| f.name == *k)).collect()
    }

    pub fn no_rows(&self) -> bool {
        self.rows.is_empty() && self.more.iter().all(|p| p.rows.is_empty())
    }

    /// The count line: how many rows are on the page of how many results, in the school's digits.
    pub fn counted(&mut self, fmt: &crate::render::SchoolFormat) {
        let loaded = fmt.digits(&(self.rows.len() + self.more.iter().map(|p| p.rows.len()).sum::<usize>()).to_string());
        self.total_text = fmt.digits(&self.total.to_string());
        self.count_text = self.tr.t_args("dv-count", &Args::new().str("loaded", loaded).str("total", self.total_text.clone()));
    }
}

/// The data view alone: the answer to an htmx request of its search and filters.
#[derive(Template)]
#[template(path = "components/_data_view_only.html")]
pub struct Fragment {
    pub v: DataView,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Templates that draw a table which is not a list: a form, a document, a week, or a few lines of the
    /// one record a page is about.
    const OTHER_TABLES: &[(&str, &str)] = &[
        ("attendance/office/_affected_sessions.html", "the sessions of the teacher's own absence, on its page"),
        ("attendance/office/call_sheet.html", "the guardians to call about one pupil"),
        ("attendance/office/cover_options.html", "the choice of a substitute"),
        ("attendance/office/pupil_attendance.html", "one pupil's record"),
        ("attendance/office/register_office.html", "a register being filled"),
        ("attendance/teacher/register.html", "a register being filled"),
        ("behaviour/_macros.html", "one pupil's notes, on the pupil's page"),
        ("components/content.html", "the plain table itself"),
        ("components/data-view.html", "the data view"),
        ("components/document.html", "a document"),
        ("components/home.html", "blocks of a home page"),
        ("components/week_grid.html", "a week"),
        ("family/child.html", "the charges on a child's page"),
        ("finance/generate.html", "the preview of a run"),
        ("office/changes.html", "what to publish together"),
        ("office/timetables.html", "a week"),
        ("ops/usage.html", "the days of one school"),
        ("progress/exercises.html", "a form"),
        ("progress/report.html", "a document"),
        ("schedule/subject_week.html", "a week"),
        ("students/_import_rows.html", "the decisions of an import, with their forms"),
    ];

    /// SC-001: a list uses the data view. A new table outside it needs a line above, with its reason.
    #[test]
    fn no_template_draws_a_list_of_its_own() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() { walk(&path, out) } else { out.push(path) }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut found: Vec<String> = files
            .iter()
            .filter(|f| std::fs::read_to_string(f).is_ok_and(|s| s.contains("<table") || s.contains("::table(")))
            .map(|f| f.strip_prefix(&root).unwrap().to_string_lossy().into_owned())
            .filter(|f| !["design/", "email/", "print/"].iter().any(|d| f.starts_with(d)))
            .collect();
        found.sort();
        let known: Vec<&str> = OTHER_TABLES.iter().map(|t| t.0).collect();
        assert_eq!(found, known, "a list uses components/data-view.html");
    }

    const DEF: ListDef<'static> = ListDef {
        views: &["enrolled", "archived"],
        filters: &["group", "guardian"],
        sorts: &["name", "number"],
        aliases: &[("status", "archived", "view", "archived")],
    };

    fn parse(query: &str) -> ListState {
        let pairs: Vec<(String, String)> = form_urlencoded::parse(query.as_bytes()).into_owned().collect();
        ListState::parse(DEF, pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
    }

    #[test]
    fn an_address_is_read_and_written_back() {
        let s = parse("view=archived&q=+a+b+&group=g1&sort=-name&cursor=o%3A25");
        assert_eq!((s.view.as_str(), s.q.as_str(), s.filter("group"), s.sort.as_str(), s.desc), ("archived", "a b", "g1", "name", true));
        assert_eq!(s.offset(), 25);
        assert_eq!(s.href("/l"), "/l?view=archived&q=a+b&group=g1&sort=-name", "a link drops the cursor");
        assert_eq!(s.filters_in_use(), ["group"]);
    }

    #[test]
    fn unknown_names_and_values_never_fail() {
        let s = parse("view=nope&sort=-nope&other=1&group=&cursor=junk");
        assert_eq!(s.href("/l"), "/l");
        assert_eq!((s.view.as_str(), s.sort.as_str(), s.desc, s.offset()), ("enrolled", "name", false, 0));
        assert!(!s.narrowed() && s.default_order());
    }

    #[test]
    fn old_names_keep_working_and_new_ones_win() {
        assert_eq!(parse("status=archived").view, "archived");
        assert_eq!(parse("status=archived&view=enrolled").view, "enrolled");
        assert_eq!(parse("status=current").view, "enrolled");
    }

    #[test]
    fn links_change_one_thing() {
        let s = parse("view=archived&q=x&group=g1&guardian=none&cursor=o%3A25");
        assert_eq!(s.with_view("/l", "enrolled"), "/l?q=x&group=g1&guardian=none");
        assert_eq!(s.without("/l", "group"), "/l?view=archived&q=x&guardian=none");
        assert_eq!(s.cleared("/l"), "/l?view=archived");
        assert_eq!(parse("").with_sort("/l", "name"), "/l?sort=-name");
        assert_eq!(parse("sort=-name").with_sort("/l", "name"), "/l");
        assert_eq!(parse("").with_sort("/l", "number"), "/l?sort=number");
        assert_eq!(parse("q=x").with_cursor("/l", "o:25"), "/l?q=x&cursor=o%3A25");
        assert_eq!(parse("").with_sort("/l?tab=a", "number"), "/l?tab=a&sort=number", "a page tab stays");
    }

    #[test]
    fn a_document_never_carries_a_searched_number() {
        let tr = Translator::new(i18n::Lang::Ar, arabic::digits::DigitSystem::Latn);
        let chips = |q: &str| ListState { q: q.into(), ..ListState::default() }.chips(tr, "", &[], &[], "0").join(" ");
        assert!(!chips("0555 11 22 33").contains("0555") && !chips("٠٥٥٥١١٢٢٣٣").contains("٠٥٥٥"));
        assert!(chips("ليلى 4").contains("ليلى 4"));
    }
}
