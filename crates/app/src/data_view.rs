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
    pub cursor: Option<String>,
    /// The columns this device keeps (056); set by the lists that have a picker.
    pub choice: crate::columns::Choice,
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
        // Any column key: a list that has no such column shows its own order.
        let order = first("sort").unwrap_or_default();
        let (key, desc) = order.strip_prefix('-').map_or((order, false), |key| (key, true));
        let (sort, desc) = if !key.is_empty() && key.len() <= 32 && key.chars().all(|c| c.is_ascii_lowercase() || c == '_') { (key.to_string(), desc) } else { (String::new(), false) };
        Self {
            view,
            default_view,
            q: first("q").unwrap_or_default().to_string(),
            filters: def.filters.iter().filter_map(|name| first(name).map(|v| (name.to_string(), v.to_string()))).collect(),
            sort,
            desc,
            cursor: first("cursor").map(str::to_string),
            choice: Default::default(),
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
        self.sort.is_empty()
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

    /// Ascending by `key`, then descending, then the list's own order (056 FR-010).
    pub fn with_sort(&self, base: &str, key: &str) -> String {
        self.changed(base, |s| {
            let (sort, desc) = match (s.sort == key, s.desc) {
                (false, _) => (key.to_string(), false),
                (true, false) => (key.to_string(), true),
                (true, true) => (String::new(), false),
            };
            (s.sort, s.desc) = (sort, desc);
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

/// The order of two cells' sort keys (056 FR-012): empty ones last in both directions, text by folded
/// letters with runs of digits as numbers.
pub(crate) fn compare(a: &str, b: &str, desc: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_empty(), b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ if desc => natural(a, b).reverse(),
        _ => natural(a, b),
    }
}

fn natural(mut a: &str, mut b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    loop {
        let (x, y) = (digits(a), digits(b));
        let step = if x > 0 && y > 0 {
            let (m, n) = (a[..x].trim_start_matches('0'), b[..y].trim_start_matches('0'));
            let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
            (a, b) = (&a[x..], &b[y..]);
            order
        } else {
            let (p, q) = (a.chars().next(), b.chars().next());
            match (p, q) {
                (Some(p), Some(q)) => {
                    (a, b) = (&a[p.len_utf8()..], &b[q.len_utf8()..]);
                    p.cmp(&q)
                }
                _ => return p.is_some().cmp(&q.is_some()),
            }
        };
        if step != Ordering::Equal {
            return step;
        }
    }
}

/// What a shown cell sorts by: a date the school wrote goes back to year, month and day, a number of
/// a numeric column to its digits, anything else to its folded text. A dash is empty. A date without a
/// year is in the current one.
pub(crate) fn sort_key(text: &str, numeric: bool, dates: &Dates) -> String {
    let folded = arabic::normalise::normalise(&arabic::digits::fold_digits(text.trim())).to_lowercase();
    if matches!(folded.as_str(), "" | "-" | "–" | "—") {
        return String::new();
    }
    if numeric {
        // shortcut: assumes one list's amounts carry the same number of decimals.
        let number: String = folded.chars().filter(char::is_ascii_digit).collect();
        if !number.is_empty() {
            // A negative amount sorts before zero: its digits are complemented under a lower prefix.
            return if folded.contains(['-', '−']) {
                format!("!{:020}", u64::MAX - number.parse::<u64>().unwrap_or(0))
            } else {
                format!("#{number}")
            };
        }
    }
    let words: Vec<&str> = folded.split_whitespace().collect();
    for names in &dates.months {
        for (at, name) in names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
            let name: Vec<&str> = name.split(' ').collect();
            let Some(start) = words.windows(name.len()).position(|w| w == name) else { continue };
            let day = start.checked_sub(1).and_then(|i| words[i].parse::<u32>().ok());
            let after = start + name.len();
            let (year, rest) = match words.get(after).and_then(|y| y.parse::<i32>().ok()) {
                Some(year) => (Some(year), after + 1),
                None => (dates.year, after),
            };
            if let (Some(day), Some(year)) = (day, year) {
                return format!("{year:04}-{:02}-{day:02} {}", at + 1, words[rest..].join(" "));
            }
        }
    }
    folded
}

/// Sorts `rows` by their keys inside each run of one day, leaving the days where they are.
pub(crate) fn arrange<T>(rows: &mut Vec<T>, desc: bool, day: impl Fn(&T) -> String, key: impl Fn(&T) -> String) {
    let mut days: Vec<String> = Vec::new();
    let mut keyed: Vec<(usize, String, T)> = std::mem::take(rows)
        .into_iter()
        .map(|row| {
            let own = day(&row);
            let at = days.iter().position(|d| *d == own).unwrap_or_else(|| {
                days.push(own);
                days.len() - 1
            });
            (at, key(&row), row)
        })
        .collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| compare(&a.1, &b.1, desc)));
    rows.extend(keyed.into_iter().map(|(_, _, row)| row));
}

/// How this school writes a date: its month names, folded as [`sort_key`] reads them, and the year it leaves out.
pub(crate) struct Dates {
    months: Vec<Vec<String>>,
    year: Option<i32>,
}

pub(crate) fn dates(fmt: &crate::render::SchoolFormat) -> Dates {
    Dates {
        months: fmt.month_names().into_iter().map(|names| names.iter().map(|n| arabic::normalise::normalise(n).to_lowercase()).collect()).collect(),
        year: fmt.current_year(),
    }
}

/// Sorts the plain rows of a document by the cells of one column, as the screen sorts them.
pub(crate) fn sort_printed(rows: &mut Vec<Vec<String>>, at: usize, desc: bool, fmt: &crate::render::SchoolFormat) {
    let dates = dates(fmt);
    arrange(rows, desc, |_| String::new(), |r| r.get(at).map(|c| sort_key(c, false, &dates)).unwrap_or_default());
}

impl DataView {
    /// The links and marks of the headings alone, for rows that are already in order.
    pub fn link_headings(&mut self, state: &ListState) {
        self.choose(state);
        let base = self.action.clone();
        link(&base, state, &mut self.columns);
        for part in &mut self.more {
            link(&base, state, &mut part.columns);
        }
    }

    /// Gives every data heading its sort link and, when the address names a column of a table, sorts
    /// that table's rows. Call it on every row of the state, before cutting a page.
    pub fn order(&mut self, state: &ListState, fmt: &crate::render::SchoolFormat) {
        self.choose(state);
        let dates = dates(fmt);
        let base = self.action.clone();
        order_table(&base, state, &dates, &mut self.columns, &mut self.rows);
        for part in &mut self.more {
            order_table(&base, state, &dates, &mut part.columns, &mut part.rows);
        }
    }
}

fn link(base: &str, state: &ListState, columns: &mut [DvColumn]) {
    for column in columns.iter_mut().filter(|c| !c.key.is_empty()) {
        column.column.href = state.with_sort(base, &column.key);
        column.column.sort = match (state.sort == column.key, state.desc) {
            (false, _) => "none",
            (true, false) => "ascending",
            (true, true) => "descending",
        }
        .into();
    }
}

fn order_table(base: &str, state: &ListState, dates: &Dates, columns: &mut [DvColumn], rows: &mut Vec<Row>) {
    link(base, state, columns);
    let Some(at) = columns.iter().position(|c| !state.sort.is_empty() && c.key == state.sort) else { return };
    let numeric = columns[at].column.numeric;
    // A day heading sits on the first row of its run: give it to the whole run, then back to the first.
    let mut day = None;
    for row in rows.iter_mut() {
        day = row.day.clone().or(day);
        row.day.clone_from(&day);
    }
    arrange(rows, state.desc, |r| r.day.as_ref().map(|d| d.0.clone()).unwrap_or_default(), |r| {
        r.cells.get(at).map(|c| sort_key(if c.chip_kind.is_empty() { &c.text } else { &c.chip_label }, numeric, dates)).unwrap_or_default()
    });
    let mut last = None;
    for row in rows {
        let day = row.day.clone();
        if day == last {
            row.day = None;
        }
        last = day;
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
    /// That day as the school writes it (009 FR-036), set by [`Self::write_day`].
    pub written: String,
    /// The address without this filter (the chip).
    pub remove_href: String,
}

impl Filter {
    /// Writes the chosen day for the chips, when the filter is one.
    pub fn write_day(&mut self, fmt: &crate::render::SchoolFormat) {
        self.written = if self.date { self.value.parse().map(|d| fmt.date(d)).unwrap_or_default() } else { String::new() };
    }

    /// The label of the chosen value.
    pub fn chosen(&self) -> &str {
        if self.date {
            return if self.written.is_empty() { &self.value } else { &self.written };
        }
        self.choices.iter().find(|(v, _)| *v == self.value).map_or("", |(_, l)| l.as_str())
    }
}

/// Whether a column can be taken off a list (056 FR-002).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldKind {
    #[default]
    Fixed,
    Recommended,
    Additional,
}

#[derive(Clone, Debug, Default)]
pub struct DvColumn {
    pub kind: FieldKind,
    pub key: String,
    /// Label, sort link and `aria-sort`; `numeric` lines up on the right.
    pub column: Column,
    /// Hidden when the list is under 800 px wide.
    pub optional: bool,
    /// Stays at the end of the phone row (a status chip or an amount).
    pub trail: bool,
    /// Set when a person chose [`Self::trail`] for one layout only: the class that hides it on the other.
    pub only: &'static str,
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
    /// Posted in place: the answer is a toast and a refresh (057).
    pub hx: bool,
    /// The link opens its page as a sheet over this one (057).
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
    /// A second labelled button, for the opposite answer of [`RowActions::button`] (accept, decline).
    pub other: Option<Action>,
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
    /// Every column of a list with a picker, chosen or not; empty without one.
    pub fields: Vec<crate::columns::Field>,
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
    /// `print` only takes the selected rows to the bulk actions: nothing is printed from the list.
    pub select_only: bool,
    pub bulk: Vec<Bulk>,
    pub empty: Empty,
    /// The rows could not be loaded: the list keeps its bar and offers to try again.
    pub failed: bool,
}

impl DataView {
    pub fn filters_on(&self) -> usize {
        self.filters.iter().filter(|f| !f.value.is_empty()).count()
    }

    /// Whether a row invites (057): the list then loads the sheet and toast scripts.
    pub fn invites(&self) -> bool {
        self.rows.iter().flat_map(|r| r.actions.button.iter().chain(&r.other).chain(&r.actions.items)).any(|a| a.hx || a.sheet)
    }

    /// The columns with the percentages the table is drawn with: the declared ones, taken down until what the columns need
    /// fits beside the checkbox and the row's button, so no heading runs over another (009 FR-040).
    pub fn fitted(&self, columns: &[DvColumn], rows: &[Row]) -> Vec<DvColumn> {
        /// The steps data-view.css knows.
        const STEPS: [u8; 12] = [10, 12, 14, 16, 18, 20, 22, 24, 26, 30, 34, 40];
        /// What a column without a declared width is left with.
        const REST: u32 = 16;
        // The checkbox and actions columns are fixed: 224 px with a row button, 132 px without, of the
        // 968 px a list has in a 1280 px window.
        let room = if rows.iter().any(|r| r.actions.button.is_some()) { 76 } else { 86 };
        let shown = |c: &&DvColumn| c.only != "dv-no-wide";
        let declared: u32 = columns.iter().filter(shown).map(|c| u32::from(c.width)).sum();
        let rest = REST * columns.iter().filter(shown).filter(|c| c.width == 0).count() as u32;
        if declared + rest <= room {
            return columns.to_vec();
        }
        let left = room.saturating_sub(rest);
        columns
            .iter()
            .map(|c| {
                let w = u32::from(c.width) * left / declared.max(1);
                let step = STEPS.iter().rev().copied().find(|s| u32::from(*s) <= w).unwrap_or(STEPS[0]);
                DvColumn { width: if c.width == 0 { 0 } else { step }, ..c.clone() }
            })
            .collect()
    }

    pub fn has_actions(&self, rows: &[Row]) -> bool {
        rows.iter().any(|r| r.actions.button.is_some() || r.other.is_some() || !r.actions.items.is_empty())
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

impl DataView {
    /// A sorted list read up to the row limit holds only the first `rows`: its total is a lower bound.
    pub(crate) fn cut_at(&mut self, rows: usize, fmt: &crate::render::SchoolFormat) {
        self.total = rows as i64;
        self.counted(fmt);
        self.total_text.push('+');
        let loaded = fmt.digits(&(self.rows.len()).to_string());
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
        ("ops/push.html", "operator console push reachability and funnel aggregates"),
        ("ops/usage.html", "the days of one school"),
        ("paper/extras.html", "a form"),
        ("paper/list.html", "the way each teacher works, a setting a row; the sheets are a data view"),
        ("paper/sheet.html", "a form"),
        ("progress/exercises.html", "a form"),
        ("progress/report.html", "a document"),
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
        let s = parse("view=nope&sort=-No%3Cpe&other=1&group=&cursor=junk");
        assert_eq!(s.href("/l"), "/l");
        assert_eq!((s.view.as_str(), s.sort.as_str(), s.desc, s.offset()), ("enrolled", "", false, 0));
        assert!(!s.narrowed() && s.default_order());
    }

    #[test]
    fn old_names_keep_working_and_new_ones_win() {
        assert_eq!(parse("status=archived").view, "archived");
        assert_eq!(parse("status=archived&view=enrolled").view, "enrolled");
        assert_eq!(parse("status=current").view, "enrolled");
    }

    #[test]
    fn cells_sort_by_what_they_mean_and_empties_go_last() {
        let dates = Dates { months: vec![["جانفي", "فيفري", "مارس", "افريل"].map(String::from).to_vec()], year: Some(2026) };
        let key = |t: &str, numeric| sort_key(t, numeric, &dates);
        assert!(compare(&key("٢ أفريل 2026", false), &key("15 جانفي 2027", false), false).is_lt());
        assert!(compare(&key("الخميس 15 جانفي 08:00", false), &key("الخميس 2 أفريل", false), false).is_lt(), "a day without its year is in the current one (009 FR-036)");
        assert!(compare(&key("الجمعة 26 مارس 2027", false), &key("الخميس 2 أفريل", false), false).is_gt());
        assert!(compare(&key("9 000 دج", true), &key("12 000 دج", true), false).is_lt());
        assert!(compare(&key("-50", true), &key("0", true), false).is_lt());
        assert!(compare(&key("فوج 2", false), &key("فوج 10", false), false).is_lt());
        assert!(compare(&key("–", false), &key("a", false), false).is_gt() && compare(&key("–", false), &key("a", false), true).is_gt());
        let mut rows = vec![("b", "2"), ("a", "9"), ("b", "1"), ("a", "3")];
        arrange(&mut rows, false, |r| r.0.into(), |r| r.1.into());
        assert_eq!(rows, [("b", "1"), ("b", "2"), ("a", "3"), ("a", "9")], "sorted inside each day, days kept");
    }

    #[test]
    fn widths_leave_room_for_every_column() {
        let list = |widths: &[u8], button: bool| {
            let columns: Vec<DvColumn> = widths.iter().map(|w| DvColumn { width: *w, ..DvColumn::default() }).collect();
            let rows = [Row { actions: RowActions { button: button.then(Action::default), items: Vec::new() }, ..Row::default() }];
            let tr = Translator::new(i18n::Lang::Ar, arabic::digits::DigitSystem::Latn);
            let view = crate::web::listing::empty_list(tr, "x", String::new(), "/l".into(), &ListState::default(), String::new());
            view.fitted(&columns, &rows).into_iter().map(|c| u32::from(c.width)).collect::<Vec<_>>()
        };
        assert_eq!(list(&[20, 16, 0], true), [20, 16, 0], "a list that fits is drawn as declared");
        for declared in [&[16, 14, 0, 18, 16, 14][..], &[30, 30, 24, 26], &[22, 18, 14, 20, 10, 12], &[24, 24, 24, 24, 24]] {
            let rest = 16 * declared.iter().filter(|w| **w == 0).count() as u32;
            for (button, room) in [(true, 76), (false, 86)] {
                let drawn = list(declared, button);
                assert!(drawn.iter().sum::<u32>() + rest <= room, "009 FR-040: {declared:?} is drawn {drawn:?}");
                assert!(drawn.iter().zip(declared).all(|(d, w)| (*d == 0) == (*w == 0)));
            }
        }
    }

    #[test]
    fn links_change_one_thing() {
        let s = parse("view=archived&q=x&group=g1&guardian=none&cursor=o%3A25");
        assert_eq!(s.with_view("/l", "enrolled"), "/l?q=x&group=g1&guardian=none");
        assert_eq!(s.without("/l", "group"), "/l?view=archived&q=x&guardian=none");
        assert_eq!(s.cleared("/l"), "/l?view=archived");
        assert_eq!(parse("").with_sort("/l", "name"), "/l?sort=name");
        assert_eq!(parse("sort=name").with_sort("/l", "name"), "/l?sort=-name");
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
