//! The student directory, web (feature 002 T057; US2, FR-009, FR-010), as the reference list of the
//! one data view (046; specs/046-data-views/quickstart.md).
//!
//! `GET /s/{slug}/{role}/students?view=&q=&group=&guardian=&sort=&cursor=` is a plain GET form that
//! works without JavaScript; with `HX-Request` only the data view comes back. Counts, rows, selected
//! ids and printed lines all come from the same statement, so each passes the caller's scope: a
//! teacher sees only the students in reach, and a guardian or a student gets the 403 page. A row
//! never carries a phone number.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::search::{Attention, Cursor, GuardianFilter, MatchedVia, Narrow, StudentHit};
use domain::Role;
use domain::students::{Sex, StudentStatus};
use domain::Permission;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::common::{base_path, chrome, record_path};
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action, Bulk, DataView, DvColumn, Empty, Filter, Fragment, ListDef, ListState, Row as DvRow, RowActions, ViewTab};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, may};
use crate::students::{DirectoryPage, DirectoryQuery, directory_views, status_word, view_count, view_statuses};
use crate::ui::{Cell, Column, HeaderAction};
use crate::web::{directory_print, listing, no_store, render, see_other};
use crate::render::SchoolFormat;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/students", get(index))
        .route("/s/{slug}/{role}/students/print", post(print))
        .route("/s/{slug}/{role}/students/print-cards", post(print_cards))
        .route("/s/{slug}/{role}/students/insurance", post(insurance))
        .route("/s/{slug}/{role}/students/groups", get(group_form).post(group_save))
        .route("/s/{slug}/{role}/students/invite-many", post(invite_guardians))
}

/// One row of the directory (009 #22).
pub struct Row {
    pub name: String,
    pub secondary: String,
    pub href: String,
    pub status: String,
    pub number: String,
    pub details: String,
    pub chip_kind: &'static str,
}

/// U+2066 and U+2069 isolate a school ID or a name in Latin letters inside Arabic text.
fn isolate(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

fn gender(sex: Sex) -> i18n::Gender {
    if sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male }
}

fn guardian_text(tr: Translator, key: &str, g: &db::search::GuardianBrief, sex: Sex) -> String {
    let relationship = g.relationship.map(|r| tr.t_args(r.message_key(), &Args::new().gender(gender(sex)))).unwrap_or_default();
    let name = display_name(g.name_ar.as_deref(), g.name_latin.as_deref());
    tr.t_args(key, &Args::new().str("relationship", relationship).str("name", name)).trim().to_string()
}

/// The row of a hit: the name as entered, the school ID, the guardian (the one it matched
/// through, else the first to call) and, for the office, what needs doing. No phone number.
pub fn row_of(hit: &StudentHit, tr: Translator, actor: &db::context::Actor, guardians: bool) -> Row {
    let number = arabic::digits::localise_digits(&hit.school_number, tr.digits);
    let mut parts = Vec::new();
    if guardians {
        let via = match (hit.matched_via, &hit.via) {
            (Some(MatchedVia::GuardianName), Some(g)) => Some(guardian_text(tr, "students-via-name", g, hit.sex)),
            (Some(MatchedVia::GuardianPhone), Some(g)) => Some(guardian_text(tr, "students-via-phone", g, hit.sex)),
            _ => None,
        };
        match (via, &hit.primary) {
            (Some(text), _) => parts.push(text),
            (None, Some(g)) => parts.push(guardian_text(tr, "students-row-guardian", g, hit.sex)),
            (None, None) => {}
        }
    }
    for a in &hit.attention {
        parts.push(tr.t(a.message_key()));
    }
    let details = parts.join(" · ");
    let mut secondary = isolate(&number);
    if !details.is_empty() {
        secondary.push_str(" · ");
        secondary.push_str(&details);
    }
    Row {
        name: display_name(hit.name_ar.as_deref(), hit.name_latin.as_deref()),
        secondary,
        href: record_path(actor, hit.student_id),
        status: status_word(tr, hit.status, hit.sex),
        number,
        details,
        chip_kind: "neutral",
    }
}

const ALIASES: [(&str, &str, &str, &str); 3] =
    [("status", "archived", "view", "archived"), ("status", "applicant", "view", "applicant"), ("attention", "*", "view", "attention")];

/// The value of the `group` filter for the pupils of no group (FR-024).
pub(crate) const NO_GROUP: &str = "none";

/// What the address of the list may say, for this role.
fn def(role: Role) -> ListDef<'static> {
    let office = role.is_office();
    ListDef {
        views: directory_views(role),
        filters: match role {
            _ if office => &["group", "guardian", "attention", "insurance", "import"],
            Role::Teacher => &["group"],
            _ => &[],
        },
        aliases: &ALIASES,
    }
}

/// The list's state from its address or its print form. A value the list does not know is dropped.
fn state_of<'p>(role: Role, pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(def(role), pairs);
    if Uuid::parse_str(state.filter("group")).is_err() && !(state.filter("group") == NO_GROUP && role.is_office()) {
        state.drop_filter("group");
    }
    if Uuid::parse_str(state.filter("import")).is_err() {
        state.drop_filter("import");
    }
    if GuardianFilter::parse(state.filter("guardian")).is_none() {
        state.drop_filter("guardian");
    }
    if Attention::parse(state.filter("attention")).is_none() {
        state.drop_filter("attention");
    }
    if listing::insured_value(state.filter("insurance")).is_none() {
        state.drop_filter("insurance");
    }
    state
}

/// The query and the narrowing of a state: what the counts, the rows and the print all run.
fn query_of(state: &ListState, limit: Option<i64>) -> (DirectoryQuery, Narrow<'static>) {
    let query = DirectoryQuery {
        q: state.q.clone(),
        statuses: view_statuses(&state.view),
        attention: Attention::parse(state.filter("attention")),
        cursor: state.cursor.as_deref().and_then(Cursor::decode),
        limit,
    };
    let narrow = Narrow {
        group: Uuid::parse_str(state.filter("group")).ok(),
        ungrouped: state.filter("group") == NO_GROUP,
        import: Uuid::parse_str(state.filter("import")).ok(),
        guardian: GuardianFilter::parse(state.filter("guardian")),
        // With an `attention` filter the view is the enrolled students with that one thing missing.
        flagged: state.view == "attention" && state.filter("attention").is_empty(),
        ids: None,
        descending: state.desc,
        offset: state.offset(),
        // Only the office's `def` keeps the filter.
        insured: listing::insured_value(state.filter("insurance")),
    };
    (query, narrow)
}

/// The `group`, `guardian` and `attention` filters with their choices.
async fn filters_of(req: &db::context::Request<'_>, tr: Translator, state: &ListState, base: &str) -> db::Result<Vec<Filter>> {
    let role = req.actor.role;
    let filter = |name: &str, label: String, choices: Vec<(String, String)>| Filter {
        name: name.to_string(),
        label,
        choices,
        value: state.filter(name).to_string(),
        any: String::new(),
        date: false,
        written: String::new(),
        remove_href: state.without(base, name),
    };
    let mut out = Vec::new();
    if def(role).filters.contains(&"group") {
        let on = req.actor.school.today;
        let groups = db::search::student_group_choices(&req.tx, crate::students::directory_scope(&req.actor), on).await?;
        let mut choices: Vec<(String, String)> = groups.into_iter().map(|(id, label)| (id.to_string(), label)).collect();
        if role.is_office() {
            choices.insert(0, (NO_GROUP.to_string(), tr.t("students-filter-no-group")));
        }
        out.push(filter("group", tr.t("students-col-group"), choices));
    }
    if role.is_office() {
        let choices = GuardianFilter::ALL.map(|g| (g.as_str().to_string(), tr.t(&format!("students-filter-guardian-{}", g.as_str()))));
        out.push(filter("guardian", tr.t("students-col-guardian"), choices.to_vec()));
        let insurance = listing::insurance_filter(tr);
        out.push(filter("insurance", insurance.label, insurance.choices));
        // From the page of a finished import: the pupils it created (FR-031).
        if !state.filter("import").is_empty() {
            let id = Uuid::parse_str(state.filter("import")).unwrap_or_default();
            if let Some(batch) = db::imports::get(&req.tx, id).await? {
                out.push(filter("import", tr.t("students-filter-import"), vec![(id.to_string(), batch.file_name)]));
            }
        }
        // An older link («بلا رقم هاتف») still filters, and shows what it filters by.
        if !state.filter("attention").is_empty() {
            let choices = Attention::ALL.map(|a| (a.as_str().to_string(), tr.t(a.message_key())));
            out.push(filter("attention", tr.t("students-filter-attention-label"), choices.to_vec()));
        }
    }
    Ok(out)
}

fn view_label(tr: Translator, view: &str) -> String {
    tr.t(match view {
        "attention" => "students-stat-attention",
        "applicant" => "students-stat-applicants",
        "archived" => "students-view-archived",
        _ => "students-stat-enrolled",
    })
}

/// The ⋯ items of a row: what this caller may do about the student. Each page checks again.
fn row_actions(tr: Translator, actor: &db::context::Actor, record: &str, root: &str, student: Uuid) -> RowActions {
    let mut items = Vec::new();
    if (actor.role.is_office() || actor.role == Role::Teacher) && actor.has_permission(Permission::ContactVisibility) {
        items.push(Action::link("phone", tr.t("students-action-call"), format!("{record}/contact")));
    }
    if domain::presence::is_request_handler(actor.role) {
        items.push(Action::link("bell", tr.t("students-action-presence"), format!("{record}/presence/new?urgency=urgent")));
    }
    if actor.role.is_office() || actor.role == Role::Teacher {
        items.push(Action::link("message-circle", tr.t("students-action-message"), format!("{root}/inbox/compose?student={student}")));
    }
    if may(actor, domain::Action::WriteStudents) {
        items.push(Action::link("pencil", tr.t("action-edit"), format!("{record}/edit")));
    }
    RowActions { button: None, items }
}

/// A row's answer to an application (FR-029): the status change as a sheet over the list.
fn status_link(icon: &str, label: String, record: &str, to: &str, here: &str) -> Action {
    Action { sheet: true, ..Action::link(icon, label, crate::page::with_return(&format!("{record}/status?to={to}"), here)) }
}

/// Whether this role's list has a group column.
fn grouped(role: Role) -> bool {
    def(role).filters.contains(&"group")
}

/// The guardian cell of a row: the one the search matched, else the primary one, and whose record it
/// opens. A dash when there is none.
pub(crate) fn guardian_cell(tr: Translator, hit: &StudentHit) -> (String, Option<Uuid>) {
    let via = match (hit.matched_via, &hit.via) {
        (Some(MatchedVia::GuardianName), Some(g)) => Some((guardian_text(tr, "students-via-name", g, hit.sex), g.guardian_id)),
        (Some(MatchedVia::GuardianPhone), Some(g)) => Some((guardian_text(tr, "students-via-phone", g, hit.sex), g.guardian_id)),
        _ => hit.primary.as_ref().map(|g| (guardian_text(tr, "students-row-guardian", g, hit.sex), g.guardian_id)),
    };
    via.map_or_else(|| ("–".to_string(), None), |(text, id)| (text, Some(id)))
}

/// The list's hits of these students, whatever their status: an office group roster shows what the
/// list shows (046 FR-032). The caller checks that the actor is office.
pub(crate) async fn hits_of(req: &db::context::Request<'_>, ids: &[Uuid]) -> db::Result<HashMap<Uuid, StudentHit>> {
    let search = db::search::StudentSearch {
        q: "",
        statuses: &StudentStatus::ALL,
        attention: None,
        cursor: None,
        limit: db::search::MAX_PAGE_SIZE,
        today: req.actor.school.today,
        scope: db::search::Scope::School,
        through_guardians: false,
    };
    let mut out = HashMap::new();
    for chunk in ids.chunks(db::search::MAX_PAGE_SIZE as usize) {
        let page = db::search::students_narrowed(&req.tx, &search, &Narrow { ids: Some(chunk), ..Narrow::default() }).await?;
        out.extend(page.items.into_iter().map(|hit| (hit.student_id, hit)));
    }
    Ok(out)
}

/// The column keys and the rows of the printed list. The office keeps the columns of 045; a teacher and
/// a finance officer get what their screen shows, so no birth date and no guardian they do not see.
async fn printed_rows(req: &db::context::Request<'_>, auth: &Auth, tr: Translator, hits: &[StudentHit]) -> Result<(Vec<&'static str>, Vec<Vec<String>>), Problem> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let role = req.actor.role;
    let ids: Vec<Uuid> = hits.iter().map(|hit| hit.student_id).collect();
    let on = req.actor.school.today;
    if role.is_office() {
        let guardians = db::relationships::family::guardian_names(&req.tx, &ids, on).await.map_err(|e| auth.internal(e))?;
        let rows = hits.iter().map(|hit| {
            let row = row_of(hit, tr, &req.actor, false);
            let names = guardians.get(&hit.student_id).map(|n| n.join("، ")).unwrap_or_default();
            let insurance = listing::insurance_cell(tr, Some(hit.insured));
            let insurance = if insurance.chip_kind.is_empty() { insurance.text } else { insurance.chip_label };
            vec![row.name, fmt.date(hit.date_of_birth), names, row.number, insurance, row.status]
        }).collect();
        return Ok((vec!["ui-col-name", "students-detail-dob", "inbox-guardians", "ui-col-id", "insurance-col", "ui-col-status"], rows));
    }
    let guardians = role != Role::FinanceOfficer;
    let groups = if grouped(role) { db::search::student_groups(&req.tx, &ids, on).await.map_err(|e| auth.internal(e))? } else { HashMap::new() };
    let mut keys = vec!["ui-col-name"];
    if grouped(role) {
        keys.push("students-col-group");
    }
    if guardians {
        keys.push("students-col-guardian");
    }
    keys.extend(["ui-col-id", "ui-col-status"]);
    let rows = hits.iter().map(|hit| {
        let row = row_of(hit, tr, &req.actor, false);
        let mut cells = vec![row.name];
        if grouped(role) {
            cells.push(group_label(&groups, hit.student_id));
        }
        if guardians {
            cells.push(guardian_cell(tr, hit).0);
        }
        cells.extend([row.number, row.status]);
        cells
    }).collect();
    Ok((keys, rows))
}

fn group_label(groups: &HashMap<Uuid, Vec<(Uuid, String)>>, student: Uuid) -> String {
    groups.get(&student).map(Vec::as_slice).unwrap_or_default().iter().map(|(_, label)| label.as_str()).collect::<Vec<_>>().join("، ")
}

/// The data view of one page of the list.
async fn view_of(req: &db::context::Request<'_>, auth: &Auth, tr: Translator, mut state: ListState) -> Result<DataView, Problem> {
    let actor = &req.actor;
    let base = base_path(actor);
    let root = base.strip_suffix("/students").unwrap_or(&base).to_string();
    let asked = state.clone();
    let (query, narrow) = query_of(&state, None);
    let forbidden = || auth.problem(ProblemCode::Forbidden);
    let counts = crate::students::directory_counts(req, &query, narrow).await.map_err(|e| auth.internal(e))?.ok_or_else(forbidden)?;
    let DirectoryPage { mut hits, next, view } = crate::students::directory_narrowed(req, &query, narrow).await.map_err(|e| auth.internal(e))?.ok_or_else(forbidden)?;
    // A chosen heading sorts the whole list, not the page the query cut.
    let sorting = !asked.sort.is_empty();
    let mut cut = false;
    if sorting {
        let mut first = asked.clone();
        first.cursor = None;
        (hits, cut) = every_hit(req, auth, &first, &Form::parse(b""), None).await?;
    }
    let ids: Vec<Uuid> = hits.iter().map(|h| h.student_id).collect();
    let grouped = grouped(actor.role);
    let groups = if grouped { db::search::student_groups(&req.tx, &ids, actor.school.today).await.map_err(|e| auth.internal(e))? } else { HashMap::new() };
    // 057 FR-023: a pupil's row speaks of the guardians' accounts. A failure only hides that.
    let may_invite = may(actor, domain::Action::ManageInvitations);
    let families = crate::web::invite::Families::load(req, &ids).await.unwrap_or_default();
    let filters = filters_of(req, tr, &state, &base).await.map_err(|e| auth.internal(e))?;
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);

    let missing = state.view == "attention";
    let column = |key: &str, label: &str, width: u8| DvColumn { key: key.into(), column: Column { label: tr.t(label), ..Column::default() }, width, ..DvColumn::default() };
    let name = column("name", "ui-col-name", 26);
    let mut columns = vec![name];
    if grouped {
        columns.push(listing::recommended(column("group", "students-col-group", 18)));
    }
    if view.guardians {
        columns.push(listing::recommended(column("guardian", "students-col-guardian", 26)));
    }
    columns.push(DvColumn { kind: crate::data_view::FieldKind::Additional, optional: true, ..column("number", "ui-col-id", 14) });
    let office = may(actor, domain::Action::ManageInsurance);
    if office {
        columns.push(listing::insurance_column(tr));
    }
    if may_invite {
        columns.push(DvColumn { kind: crate::data_view::FieldKind::Additional, optional: true, ..column("account", "invite-account-column", 16) });
    }
    columns.push(if missing { column("missing", "students-col-missing", 20) } else { DvColumn { trail: true, ..column("status", "ui-col-status", 16) } });

    let may_open_guardian = may(actor, domain::Action::SearchGuardians);
    let may_open_group = actor.role.is_office();
    // A record opened from a narrowed list leads back to it. A typed number never travels in an address.
    let here = {
        let mut here = asked.clone();
        here.cursor = None;
        if db::search::terms(&here.q).phone.is_some() {
            here.q.clear();
        }
        here.href(&base)
    };
    let narrowed_list = here != base;
    let answers = state.view == "applicant" && may(actor, domain::Action::WriteStudents);
    let rows = hits
        .iter()
        .map(|hit| {
            let mut row = row_of(hit, tr, actor, false);
            let record = row.href.clone();
            if narrowed_list {
                row.href = crate::page::with_return(&record, &here);
            }
            let mut cells = vec![Cell::plain(row.name.clone())];
            let mut second = Vec::new();
            if grouped {
                let mine = groups.get(&hit.student_id).map(Vec::as_slice).unwrap_or_default();
                let label = group_label(&groups, hit.student_id);
                // A linked cell opens one record: the first group when there are several.
                let href = mine.first().filter(|_| may_open_group).map(|(id, _)| format!("{root}/office/groups/{id}")).unwrap_or_default();
                if !label.is_empty() {
                    second.push(label.clone());
                }
                cells.push(Cell::link(if label.is_empty() { "–".into() } else { label }, href));
            }
            if view.guardians {
                let (text, id) = guardian_cell(tr, hit);
                if id.is_some() {
                    second.push(text.clone());
                }
                let href = id.filter(|_| may_open_guardian).map(|id| format!("{root}/guardians/{id}")).unwrap_or_default();
                cells.push(Cell::link(text, href));
            }
            cells.push(Cell::ltr_text(row.number.clone()));
            if office {
                cells.push(listing::insurance_cell(tr, Some(hit.insured)));
            }
            let invite = families.offer(actor, tr, hit.student_id, &here);
            if may_invite {
                cells.push(invite.cell());
            }
            if missing {
                let text = hit.attention.iter().map(|a| tr.t(a.message_key())).collect::<Vec<_>>().join(" · ");
                second.insert(0, text.clone());
                cells.push(Cell::plain(text));
            } else {
                // The mockup's green for a pupil who is enrolled; anything else stays neutral.
                let kind = if hit.status == StudentStatus::Enrolled { "present" } else { row.chip_kind };
                cells.push(Cell::chip(kind, row.status.clone()));
            }
            if second.is_empty() {
                second.push(row.number.clone());
            }
            DvRow {
                id: hit.student_id.to_string(),
                anchor: String::new(),
                name: row.name,
                actions: {
                    let mut actions = row_actions(tr, actor, &record, &root, hit.student_id);
                    if !answers {
                        actions.button = invite.button;
                    } else if let Some(button) = invite.button {
                        actions.items.push(Action { label: tr.t("invite-guardians-action"), ..button });
                    }
                    if answers {
                        actions.button = Some(status_link("check", tr.t("students-accept"), &record, "enrolled", &here));
                    }
                    if office {
                        actions.items.push(listing::insurance_action(tr, &base, hit.student_id, hit.insured, &state));
                    }
                    actions
                },
                href: row.href,
                cells,
                second: second.join(" · "),
                day: None,
                selected: false,
                other: answers.then(|| Action { danger: true, ..status_link("x", tr.t("students-decline"), &record, "withdrawn", &here) }),
                ..DvRow::default()
            }
        })
        .collect::<Vec<_>>();

    let next_href = next.map(|cursor| {
        let cursor = if state.default_order() { cursor.encode() } else { format!("o:{}", state.offset() + rows.len() as i64) };
        state.with_cursor(&base, &cursor)
    });
    state.cursor = None;
    let count_of = |key: &str| view_count(&counts, key);
    let views = directory_views(actor.role)
        .iter()
        // A teacher and a finance officer are not told of an empty view.
        .filter(|key| view.office || count_of(key) > 0 || **key == state.view)
        .map(|key| ViewTab {
            label: view_label(tr, key),
            count: fmt.digits(&count_of(key).to_string()),
            href: state.with_view(&base, key),
            selected: *key == state.view,
        })
        .collect();
    let empty = if !state.q.is_empty() {
        Empty { title: tr.t_args("students-empty-query", &Args::new().str("q", state.q.clone())), detail: tr.t("students-empty-hint"), action_label: tr.t("dv-clear"), action_href: state.cleared(&base) }
    } else if state.narrowed() {
        Empty { title: tr.t("dv-empty-filter"), detail: tr.t("dv-empty-filter-hint"), action_label: tr.t("dv-clear"), action_href: state.cleared(&base) }
    } else if view.office && state.view == "enrolled" {
        Empty { title: tr.t("students-empty-office"), action_label: tr.t("students-new-title"), action_href: format!("{base}/new"), ..Empty::default() }
    } else if actor.role == Role::Teacher && state.view == "enrolled" {
        Empty { title: tr.t("students-empty-teacher"), ..Empty::default() }
    } else {
        Empty { title: tr.t("students-empty-filter"), ..Empty::default() }
    };
    let pairs = state.pairs();
    let value = |name: &str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or_default();
    let print = format!("{base}/print");
    let mut bulk = if view.office { vec![Bulk { icon: "graduation-cap".into(), label: tr.t("attendance-cards-print"), action: format!("{base}/print-cards"), same_tab: false }] } else { Vec::new() };
    if may(actor, domain::Action::ManageEnrolments) && state.view != "archived" {
        bulk.insert(0, Bulk { icon: "users".into(), label: tr.t("students-add-to-group"), action: format!("{base}/groups"), same_tab: true });
    }
    if may_invite {
        bulk.push(Bulk { icon: "mail".into(), label: tr.t("invite-guardians-action"), action: format!("{base}/invite-many"), same_tab: true });
    }
    if office {
        bulk.extend(listing::insurance_bulk(tr, &base));
    }
    let mut data = DataView {
        select_only: false,
        tr,
        id: "students".into(),
        label: tr.t("students-list-label"),
        href: state.href(&base),
        search: Some((tr.t(if view.contact { "students-directory-search-label-contact" } else { "students-directory-search-label" }), state.q.clone())),
        sort: value("sort"),
        view: value("view"),
        clear_href: state.cleared(&base),
        state: pairs,
        views,
        filters,
        heading: String::new(),
        columns,
        fields: Vec::new(),
        rows,
        more: Vec::new(),
        totals: Vec::new(),
        total: counts.total,
        total_text: String::new(),
        count_text: String::new(),
        next_href,
        // Cards are the office's alone.
        bulk,
        print,
        empty,
        failed: false,
        action: base,
    };
    data.counted(&fmt);
    if sorting {
        data.next_href = None;
        let mut data = listing::paged(data, &asked, &fmt);
        if cut {
            let held = data.total as usize;
            data.cut_at(held, &fmt);
        }
        return Ok(data);
    }
    data.link_headings(&asked);
    Ok(data)
}

#[derive(Template)]
#[template(path = "students/index.html")]
struct IndexPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    notice: Option<String>,
    list: DataView,
}

async fn index(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let mut state = state_of(req.actor.role, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    state.choice = crate::columns::Choice::of(&headers, "students", &req.actor);
    if !may(&req.actor, domain::Action::ListStudents) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let (tr, layout, shell) = chrome(&req, &auth, &crate::page::translator_for_actor(&req.actor).t("students-directory-title")).await?;
    let list = view_of(&req, &auth, tr, state).await?;
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(StatusCode::OK, &Fragment { v: list }, &headers)?));
    }
    let base = list.action.clone();
    let mut actions = Vec::new();
    if may(&req.actor, domain::Action::WriteStudents) {
        actions.push(HeaderAction { icon: "user-plus".into(), label: tr.t("students-new-title"), href: format!("{base}/new") });
        actions.push(HeaderAction { icon: "upload".into(), label: tr.t("import-action"), href: format!("{base}/import") });
    }
    if req.actor.role.is_office() {
        actions.push(HeaderAction { icon: "users".into(), label: tr.t("duplicates-title"), href: format!("{base}/duplicates") });
    }
    let said = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    let mut notice = listing::marked_notice(tr, said("marked"));
    if let (Some(Ok(added)), Some(Ok(into))) = (said("grouped").map(str::parse::<i64>), said("into").map(Uuid::parse_str)) {
        let group = db::groups::get(&req.tx, into, req.actor.school.today).await.map_err(|e| auth.internal(e))?;
        let already = said("already").and_then(|n| n.parse().ok()).unwrap_or(0);
        notice = group.map(|g| crate::web::office::groups::placed_text(tr, added, already, Some(&g.label)));
    } else if said("notice") == Some("status-changed") {
        notice = Some(tr.t("status-changed"));
    }
    let page = IndexPage { layout, tr, shell, title: tr.t("students-directory-title"), actions, notice, list };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    print_batch(auth, &db, &services, &headers, &Form::parse(&body), None, false).await
}

async fn print_cards(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    print_batch(auth, &db, &services, &HeaderMap::new(), &Form::parse(&body), Some(&services.settings.check_in_secret), true).await
}

/// The students print of the API: the web's form fields. The `GET` of 018 keeps its own reading of
/// `status` (`all` is every status, which no view of the web list is) and stays the office's alone.
pub(crate) async fn print_directory(auth: Auth, db: &Db, services: &crate::services::Services, fields: &[u8], office_only: bool) -> Result<Response, Problem> {
    print_batch(auth, db, services, &HeaderMap::new(), &Form::parse(fields), None, office_only).await
}

/// The cards of the API: the web's form fields.
pub(crate) async fn print_student_cards(auth: Auth, db: &Db, services: &crate::services::Services, fields: &[u8]) -> Result<Response, Problem> {
    print_batch(auth, db, services, &HeaderMap::new(), &Form::parse(fields), Some(&services.settings.check_in_secret), true).await
}

/// Every student of a state, or of its selection, up to the print's limit; and whether more exist.
async fn every_hit(req: &db::context::Request<'_>, auth: &Auth, state: &ListState, form: &Form, ids: Option<&[Uuid]>) -> Result<(Vec<StudentHit>, bool), Problem> {
    let (mut query, mut narrow) = query_of(state, Some(db::search::MAX_PAGE_SIZE));
    // 018's `status=all` and `status=current` name more than one view.
    let legacy = form.text("status");
    if form.text("view").is_empty() && matches!(legacy.as_str(), "all" | "current") {
        query.statuses = if legacy == "all" { StudentStatus::ALL.to_vec() } else { Vec::new() };
    }
    narrow.ids = ids;
    let mut hits = Vec::new();
    let truncated = loop {
        let DirectoryPage { hits: page, next, .. } = crate::students::directory_narrowed(req, &query, narrow).await
            .map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::Forbidden))?;
        narrow.offset += page.len() as i64;
        hits.extend(page);
        match next {
            Some(next) if hits.len() < directory_print::MAX_ROWS => query.cursor = Some(next),
            next => break next.is_some(),
        }
        if !narrow.descending {
            narrow.offset = 0;
        }
    };
    Ok((hits, truncated))
}

/// 049: marks the selected students (or every one of the state) insured or not.
async fn insurance(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let insured = query.get("insured").is_some_and(|v| v == "true");
    let (href, _) = mark(req, &auth, &Form::parse(&body), insured).await?;
    Ok(see_other(&href))
}

/// The web's and the API's mark: the list's address afterwards, and how many changed.
pub(crate) async fn mark(req: db::context::Request<'_>, auth: &Auth, form: &Form, insured: bool) -> Result<(String, usize), Problem> {
    if !may(&req.actor, domain::Action::ManageInsurance) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = state_of(req.actor.role, listing::posted(form));
    let ids: Vec<Uuid> = match listing::one_of(form) {
        Some(one) => vec![one],
        None if listing::nothing_chosen(form) => Vec::new(),
        None => {
            let selected = listing::selection(form);
            // shortcut: one mark reaches at most the print's MAX_ROWS (1000) rows; page through them
            // when a school outgrows it. Filtering on the status reaches the rest meanwhile.
            every_hit(&req, auth, &state, form, selected.as_deref()).await?.0.iter().map(|hit| hit.student_id).collect()
        }
    };
    let changed = listing::mark_insured(&req, db::insurance::Rows::Students, &ids, insured).await.map_err(|e| auth.internal(e))?;
    let href = match listing::one_of(form).filter(|_| form.text("record") == "1") {
        Some(one) => record_path(&req.actor, one),
        None => listing::marked_href(&state, &base_path(&req.actor), changed),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok((href, changed))
}

#[derive(Template)]
#[template(path = "students/add_to_group.html")]
struct AddToGroupPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    /// The pupil's name, or how many were selected.
    who: String,
    problem: Option<String>,
    action: String,
    ids: Vec<Uuid>,
    /// `1` when the page was opened from a record.
    record: String,
    gf: super::common::GroupField,
    starts_on: String,
    errors: super::common::FormErrors,
    date_cfg: crate::ui_forms::DateCfg,
}

/// What the add-to-group form holds when it is shown.
struct AddToGroup {
    ids: Vec<Uuid>,
    record: bool,
    back: String,
    pick: crate::groups::GroupPick,
    starts_on: String,
    errors: super::common::FormErrors,
}

async fn add_to_group_page(req: &db::context::Request<'_>, auth: &Auth, a: AddToGroup) -> Result<AddToGroupPage, Problem> {
    use super::common::{GroupField, date_cfg};
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("students-add-to-group")).await?;
    let groups = crate::groups::open_groups(req).await.map_err(|e| auth.internal(e))?;
    let who = match a.ids.as_slice() {
        [] => String::new(),
        [one] => {
            let r = db::students::get(&req.tx, *one).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            display_name(r.name_ar.as_deref(), r.name_latin.as_deref())
        }
        many => tr.t_args("students-selected-count", &Args::new().num("count", many.len() as i64)),
    };
    // A pupil who cannot join (left the school) has no field of their own here.
    let problem = ["student_id", "student_ids"].iter().map(|f| a.errors.get(f)).find(|e| !e.is_empty());
    Ok(AddToGroupPage {
        gf: GroupField::new(tr, &groups, &a.pick, &a.errors).required(tr),
        date_cfg: date_cfg(&req.actor, tr),
        title: tr.t("students-add-to-group"),
        no_actions: Vec::new(),
        who,
        problem,
        action: crate::page::with_return(&format!("{}/groups", base_path(&req.actor)), &a.back),
        back_href: a.back,
        ids: a.ids,
        record: if a.record { "1".into() } else { String::new() },
        starts_on: a.starts_on,
        errors: a.errors,
        layout,
        tr,
        shell,
    })
}

/// `GET …/students/groups?id=`: the form for the pupils named, from a record.
async fn group_form(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    super::common::allow(&auth, &req.actor, domain::Action::ManageEnrolments)?;
    let ids: Vec<Uuid> = query.iter().filter(|(k, _)| k == "id").filter_map(|(_, v)| Uuid::parse_str(v).ok()).take(MAX_IDS).collect();
    let back = auth.return_to(&req.actor.school.slug).map_or_else(|| base_path(&req.actor), |r| r.href);
    let a = AddToGroup { ids, record: true, back, pick: Default::default(), starts_on: req.actor.school.today.to_string(), errors: Default::default() };
    let page = add_to_group_page(&req, &auth, a).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// `POST …/students/groups`: the selection bar of the list posts its selection and gets the form; the
/// form posts the pupils, the group and the date.
async fn group_save(
    auth: Auth,
    axum::extract::State(config): axum::extract::State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    super::common::allow(&auth, &req.actor, domain::Action::ManageEnrolments)?;
    let form = Form::parse(&body);
    let base = base_path(&req.actor);
    let today = req.actor.school.today.to_string();
    if form.get("group_id").is_none() {
        let state = state_of(req.actor.role, listing::posted(&form));
        let ids: Vec<Uuid> = if listing::nothing_chosen(&form) {
            Vec::new()
        } else {
            every_hit(&req, &auth, &state, &form, listing::selection(&form).as_deref()).await?.0.iter().map(|hit| hit.student_id).collect()
        };
        let a = AddToGroup { ids, record: false, back: state.href(&base), pick: Default::default(), starts_on: today, errors: Default::default() };
        let page = add_to_group_page(&req, &auth, a).await?;
        return Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?));
    }
    let ids: Vec<Uuid> = form.all("student_ids").iter().filter_map(|id| Uuid::parse_str(id).ok()).collect();
    let record = form.text("record") == "1";
    let pick = super::common::read_pick(&form);
    let back = auth.return_to(&req.actor.school.slug).map_or_else(|| base.clone(), |r| r.href);
    let tr = crate::page::translator_for_actor(&req.actor);
    let again = |errors, status: StatusCode| (AddToGroup { ids: ids.clone(), record, back: back.clone(), pick: pick.clone(), starts_on: form.text("starts_on"), errors }, status);
    let errors_of = |list: Vec<(String, &'static str)>| super::common::FormErrors::from_errors(&list, tr);
    let (a, status) = match Uuid::parse_str(&pick.group_id) {
        Err(_) => again(errors_of(vec![("group_id".into(), "validation-required")]), StatusCode::UNPROCESSABLE_ENTITY),
        Ok(group) => match crate::groups::add_students(&req, (config.now_ms)(), group, &ids, &form.text("starts_on"), &pick.capacity_override_reason).await {
            Ok(placed) => {
                req.commit().await.map_err(|e| auth.internal(e))?;
                let join = if back.contains('?') { '&' } else { '?' };
                return Ok(see_other(&if record {
                    format!("{back}{join}notice=students-grouped")
                } else {
                    format!("{back}{join}grouped={}&already={}&into={group}", placed.added.len(), placed.already.len())
                }));
            }
            Err(crate::groups::Failed::CapacityExceeded(_)) => again(super::common::full_error(tr), StatusCode::CONFLICT),
            Err(crate::groups::Failed::Refused(crate::calendar::Refused::Invalid(e))) => {
                again(errors_of(e.into_iter().map(|(f, key)| (f.to_string(), key)).collect()), StatusCode::UNPROCESSABLE_ENTITY)
            }
            Err(crate::groups::Failed::Refused(crate::calendar::Refused::Code { code, field })) => {
                again(errors_of(vec![(field.unwrap_or("group_id").to_string(), code.title_key())]), code.status())
            }
            Err(crate::groups::Failed::Refused(crate::calendar::Refused::NotFound)) => return Err(auth.problem(ProblemCode::NotFound)),
            Err(crate::groups::Failed::Refused(crate::calendar::Refused::Internal(cause))) => return Err(auth.internal(cause)),
        },
    };
    let page = add_to_group_page(&req, &auth, a).await?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// `POST …/students/invite-many`: the summary for the guardians of the selected pupils (057 FR-012, FR-023).
async fn invite_guardians(
    auth: Auth,
    axum::extract::State(config): axum::extract::State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    super::common::allow(&auth, &req.actor, domain::Action::ManageInvitations)?;
    let state = state_of(req.actor.role, listing::posted(&form));
    let students: Vec<Uuid> = if listing::nothing_chosen(&form) {
        Vec::new()
    } else {
        every_hit(&req, &auth, &state, &form, listing::selection(&form).as_deref()).await?.0.iter().map(|hit| hit.student_id).collect()
    };
    let people = crate::people::guardians_of(&req, &students).await.map_err(|e| auth.internal(e))?;
    let review = crate::web::invite::plan_review(&req, &auth, &people, &state.href(&base_path(&req.actor))).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    review.page(&auth, &db, &services, (config.now_ms)()).await
}

/// The most ids of one selection.
const MAX_IDS: usize = directory_print::MAX_ROWS;

/// Prints the students of a state, the selected ones only when `id`s are posted without `all`. With
/// `secret`, their cards instead. Every role with the list prints it (046 FR-021, FR-023), with the
/// columns its own screen shows; `office_only` (cards, the 018 address) refuses the others.
async fn print_batch(auth: Auth, db: &Db, services: &crate::services::Services, headers: &HeaderMap, form: &Form, secret: Option<&str>, office_only: bool) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let office = req.actor.role.is_office();
    if office_only && !office {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if secret == Some("") {
        return Err(auth.problem(ProblemCode::ValidationFailed).with_page_body("attendance-cards-unavailable"));
    }

    let state = state_of(req.actor.role, form.pairs().filter(|(k, _)| *k != "cursor"));
    // An id the list cannot read still means "a selection": it prints nothing, never everything.
    let posted = form.all("id");
    let selected = form.text("all") != "1" && !posted.is_empty();
    let ids: Vec<Uuid> = posted.iter().take(MAX_IDS).filter_map(|id| Uuid::parse_str(id).ok()).collect();
    let (hits, truncated) = every_hit(&req, &auth, &state, form, selected.then_some(ids.as_slice())).await?;
    let mut hits = hits;
    let tr = crate::page::translator_for_actor(&req.actor);
    let base = base_path(&req.actor);

    let Some(secret) = secret else {
        let (mut keys, mut rows) = printed_rows(&req, &auth, tr, &hits).await?;
        // 056 FR-016: insurance is on the document only when this person chose it.
        let choice = crate::columns::Choice::printing(headers, form, "students", &req.actor);
        if !choice.picked("insurance")
            && let Some(at) = keys.iter().position(|key| *key == "insurance-col")
        {
            keys.remove(at);
            for row in &mut rows {
                row.remove(at);
            }
        }
        let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
        // The column whose heading was chosen on screen, by its message.
        let sorted = match state.sort.as_str() {
            "name" => "ui-col-name",
            "group" => "students-col-group",
            "guardian" => "students-col-guardian",
            "number" => "ui-col-id",
            "insurance" => "insurance-col",
            "missing" => "students-col-missing",
            "status" => "ui-col-status",
            _ => "",
        };
        if let Some(at) = keys.iter().position(|key| *key == sorted) {
            crate::data_view::sort_printed(&mut rows, at, state.desc, &fmt);
        }
        let filters = filters_of(&req, tr, &state, &base).await.map_err(|e| auth.internal(e))?;
        let columns = [DvColumn { key: "name".into(), column: Column { label: tr.t("ui-col-name"), ..Column::default() }, ..DvColumn::default() }];
        let mut chips = state.chips(tr, &view_label(tr, &state.view), &filters, &columns, &fmt.digits(&rows.len().to_string()));
        if selected {
            chips.insert(0, tr.t("dv-chip-selected"));
        }
        let table = directory_print::Table {
            kind: "students",
            title_key: "students-directory-title",
            title: directory_print::typed_title(form),
            chips,
            columns: keys.iter().map(|key| tr.t(key)).collect(),
            rows,
            filters: state.filters_in_use().iter().map(|f| f.to_string()).collect(),
            selected,
            truncated,
            ..directory_print::Table::default()
        };
        return directory_print::table(req, &auth, services, table).await;
    };

    // Cards are for enrolled pupils, whatever the view lists.
    hits.retain(|hit| hit.status == StudentStatus::Enrolled);
    let batch: Option<usize> = form.text("batch").parse().ok().filter(|b| *b > 0);
    if batch.is_none() && hits.len() > directory_print::CARD_BATCH {
        let mut fields = state.pairs();
        if selected {
            fields.extend(ids.iter().map(|id| ("id".to_string(), id.to_string())));
        }
        return directory_print::batches(req, &auth, &base, &state.href(&base), fields, hits.len()).await;
    }
    let chosen = hits.iter().skip((batch.unwrap_or(1) - 1).saturating_mul(directory_print::CARD_BATCH)).take(directory_print::CARD_BATCH);
    let mut cards = Vec::new();
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    for hit in chosen {
        let row = row_of(hit, tr, &req.actor, false);
        let code = crate::check_in::card_code(secret, req.actor.school_id, hit.student_id);
        let photo = crate::profile_photos::inline_photo(&req, services, hit.person_id).await
            .map_err(|e| auth.internal(e))?
            .map(|base64| format!("data:image/jpeg;base64,{base64}"));
        cards.push(directory_print::Card::new(row.name, row.number, fmt.date(hit.date_of_birth), &code, photo, hit.sex.is_female()).map_err(|e| auth.internal(e))?);
    }
    directory_print::cards(req, &auth, services, cards, selected).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(role: Role, query: &[(&str, &str)]) -> ListState {
        state_of(role, query.iter().copied())
    }

    #[test]
    fn a_role_reads_only_its_own_views_and_filters() {
        let office = state(Role::Director, &[("attention", "no_guardian")]);
        assert_eq!((office.view.as_str(), office.filter("attention")), ("attention", "no_guardian"));
        assert!(!query_of(&office, None).1.flagged, "one named thing, not any of them");
        assert!(query_of(&state(Role::Director, &[("view", "attention")]), None).1.flagged);
        let teacher = state(Role::Teacher, &[("view", "attention"), ("guardian", "none"), ("group", "junk")]);
        assert_eq!((teacher.view.as_str(), teacher.filters_in_use().len()), ("enrolled", 0));
        assert_eq!(state(Role::Director, &[("status", "archived")]).view, "archived");
    }
}
