//! The staff directory, web (feature 003 US2, T044; contracts/web-routes.md "Staff"; FR-004 to FR-007).
//!
//! `GET …/office/staff` lists the staff with Arabic search (the htmx fragment is the same route with
//! `HX-Request`), a filter for the kind and an "active on" date. `…/staff/new` adds a staff member from
//! an existing person (found with a plain GET search) or a new one. `…/staff/{id}` shows the record:
//! dates, system roles, assignments, the weekly availability grid and, **only for a holder of
//! `contact_visibility`**, the phone number block. Change, end (a dialog that asks for the last day and
//! a reason), availability and contact each post to their own route and answer with a redirect and a
//! notice, or the page again with the message next to the field. Forms work without JavaScript.
//!
//! The office (director, administrator) manages. The same rules run for the Android app through
//! `crate::api::staff`; both call `crate::staff`. The teacher's own record is `crate::web::teacher::me`.
//! No page of this module shows a pay field (FR-007), and the number is never part of a list.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::invitations::InvitationState;
use db::staff::{Directory, StaffRow};
use domain::calendar::{exclusive_end, inclusive_end, week_order};
use domain::staff::{StaffKind, Window};
use domain::{Action, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::Refused;
use crate::forms::Form;
use crate::http::{Db, InternalCause, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::people::{InviteInput, dispatch, invite, invite_error_message};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::staff::{self, Detail, EndForm, LoadError, StaffForm, UpdateForm, WindowInput};
use crate::ui::{Cell, Detail as Fact, HeaderAction};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::data_view::{Action as DvAction, DvColumn, FieldKind, Filter, ListDef, ListState, Row as DvRow, RowActions};
use crate::web::{directory_print, listing, no_store, render, see_other};
use domain::directories::{STAFF_VIEWS, staff_view};

pub fn routes() -> Router<Config> {
    let staff = "/s/{slug}/{role}/office/staff";
    Router::new()
        .route(staff, get(directory).post(create))
        .route(&format!("{staff}/new"), get(new_form))
        .route(&format!("{staff}/print"), post(print))
        .route("/s/{slug}/{role}/admin/employees", get(directory).post(create))
        .route("/s/{slug}/{role}/admin/employees/new", get(new_form))
        .route("/s/{slug}/{role}/admin/employees/print", post(print))
        .route(&format!("{staff}/insurance"), post(insurance))
        .route("/s/{slug}/{role}/admin/employees/insurance", post(insurance))
        .route(&format!("{staff}/{{id}}"), get(detail).post(update))
        .route(&format!("{staff}/{{id}}/end"), post(end))
        .route(&format!("{staff}/{{id}}/groups"), post(assign_group))
        .route(&format!("{staff}/{{id}}/availability"), post(availability))
        .route(&format!("{staff}/{{id}}/contact"), post(contact))
}

// ---------------------------------------------------------------------------------------------
// Shared views

/// One form of a page: where it posts, the values it shows and the messages next to its fields. Its
/// fields are named `{prefix}_{field}`, or `{field}` when the prefix is empty.
#[derive(Clone, Debug, Default)]
pub struct FormView {
    pub prefix: String,
    pub action: String,
    values: BTreeMap<String, String>,
    pub(crate) errors: BTreeMap<String, String>,
}

impl FormView {
    pub(crate) fn new(prefix: &str, action: String, defaults: &[(&str, String)]) -> FormView {
        FormView {
            prefix: prefix.to_string(),
            action,
            values: defaults.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect(),
            errors: BTreeMap::new(),
        }
    }

    /// The name (and id) of the field `field`.
    pub fn name(&self, field: &str) -> String {
        if self.prefix.is_empty() { field.to_string() } else { format!("{}_{field}", self.prefix) }
    }

    pub fn v(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    pub fn e(&self, field: &str) -> String {
        self.errors.get(field).cloned().unwrap_or_default()
    }

    /// What the person typed over the saved values, when this is the form that was refused.
    pub(crate) fn overlay(mut self, typed: Option<&Typed>) -> FormView {
        let Some(typed) = typed.filter(|t| t.key == self.prefix) else { return self };
        let keys: Vec<String> = self.values.keys().cloned().collect();
        for key in keys {
            self.values.insert(key.clone(), typed.form.text(&key));
        }
        self.errors = typed.errors.clone();
        self
    }
}

/// A refused submission: which form, what it held (under plain field names) and the messages.
pub(crate) struct Typed {
    pub(crate) key: String,
    pub(crate) form: Form,
    pub(crate) errors: BTreeMap<String, String>,
}

fn office(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office/staff", actor.role.as_str()))
}

pub(crate) fn profile_path(actor: &Actor, id: Uuid) -> String {
    format!("{}/{id}", office(actor))
}

pub(crate) fn directory_path(actor: &Actor, directory: Directory) -> String {
    match directory {
        Directory::Teachers => office(actor),
        Directory::Employees => school_path(&actor.school.slug, format_args!("/{}/admin/employees", actor.role.as_str())),
    }
}

pub(crate) fn directory_title(directory: Directory) -> &'static str {
    match directory {
        Directory::Teachers => "teachers-directory-title",
        Directory::Employees => "employees-directory-title",
    }
}

fn directory_of(auth: &Auth) -> Directory {
    if ["/admin/employees", "/admin/employees/new", "/admin/employees/print", "/admin/employees/insurance"].iter().any(|suffix| auth.path.ends_with(suffix))
    {
        Directory::Employees
    } else {
        Directory::Teachers
    }
}

fn add_label(directory: Directory) -> &'static str {
    match directory {
        Directory::Teachers => "teachers-directory-add",
        Directory::Employees => "staff-add",
    }
}

fn kind_choices(tr: Translator) -> Vec<Choice> {
    StaffKind::ALL.iter().map(|k| Choice::new(k.as_str(), tr.t(&format!("staff-kind-{}", k.as_str())))).collect()
}

/// `من 3 يناير` or `من … حتى …`: the last covered day is `ends_on − 1`.
fn dates_text(tr: Translator, fmt: &SchoolFormat, row: &StaffRow) -> String {
    match row.ends_on {
        None => tr.t_args("staff-dates-open", &Args::new().str("from", fmt.date(row.starts_on))),
        Some(end) => tr.t_args(
            "staff-dates-range",
            &Args::new().str("from", fmt.date(row.starts_on)).str("to", fmt.date(inclusive_end(end))),
        ),
    }
}

fn roles_text(tr: Translator, roles: &[String]) -> String {
    roles.iter().filter_map(|r| Role::parse(r)).map(|r| tr.t(r.message_key())).collect::<Vec<_>>().join("، ")
}

/// The days of the week from the school's first teaching day, every one of them.
fn week_days(actor: &Actor) -> Vec<i16> {
    week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7])
}

/// The facts of a record: kind, title, dates, roles and the reason it ended. No contact, no pay.
pub fn facts(tr: Translator, fmt: &SchoolFormat, row: &StaffRow) -> Vec<Fact> {
    let none = tr.t("staff-detail-none");
    let mut facts = vec![
        Fact { label: tr.t("staff-detail-kind"), value: tr.t(&format!("staff-kind-{}", row.kind)), ltr: false },
        Fact { label: tr.t("staff-detail-title"), value: row.title.clone().unwrap_or_else(|| none.clone()), ltr: false },
        Fact { label: tr.t("staff-detail-dates"), value: dates_text(tr, fmt, row), ltr: false },
        Fact {
            label: tr.t("staff-detail-roles"),
            value: if row.roles.is_empty() { tr.t("staff-no-account") } else { roles_text(tr, &row.roles) },
            ltr: false,
        },
    ];
    if let Some(reason) = row.ended_reason.as_ref().filter(|_| row.ends_on.is_some()) {
        facts.push(Fact { label: tr.t("staff-detail-ended-reason"), value: reason.clone(), ltr: false });
    }
    facts
}

/// One assignment of a record, for people.
pub struct AssignmentView {
    pub name: String,
    /// The programme and the pupil count; empty when the group is not an open one.
    pub meta: String,
    pub period: String,
    pub current: bool,
    /// The group's page; empty for who may not open it (048 FR-023).
    pub href: String,
}

pub fn assignment_views(tr: Translator, fmt: &SchoolFormat, detail: &Detail, groups: Option<&str>, open: &[db::groups::GroupRow], today: NaiveDate) -> Vec<AssignmentView> {
    let mut views: Vec<AssignmentView> = detail
        .assignments
        .iter()
        .map(|a| {
            let args = Args::new().str("from", fmt.date(a.starts_on));
            let period = match a.ends_on {
                None => tr.t_args("staff-group-since", &args),
                Some(end) => tr.t_args("staff-group-range", &args.str("to", fmt.date(inclusive_end(end)))),
            };
            let meta = open.iter().find(|g| g.id == a.group_id).map_or_else(String::new, |g| {
                format!("{} · {}", g.programme_name, tr.t_args("staff-group-pupils", &Args::new().num("count", g.student_count)))
            });
            AssignmentView {
                name: a.group_label.clone(),
                meta,
                period,
                current: a.ends_on.is_none_or(|end| end > today),
                href: groups.map(|base| format!("{base}/{}", a.group_id)).unwrap_or_default(),
            }
        })
        .collect();
    views.sort_by_key(|v| !v.current);
    views
}

/// A window of the weekly set, for people: `الأحد 08:00–12:00`, in the school's digits.
pub fn window_lines(tr: Translator, fmt: &SchoolFormat, windows: &[Window], order: &[i16]) -> Vec<String> {
    let mut sorted: Vec<&Window> = windows.iter().collect();
    sorted.sort_by_key(|w| (order.iter().position(|d| *d == w.weekday).unwrap_or(usize::MAX), w.start));
    sorted
        .iter()
        .map(|w| format!("{} {}", tr.t(&format!("weekday-{}", w.weekday)), fmt.time_range(w.start, w.end)))
        .collect()
}

/// The phone number block as it is shown: only built for someone who may see numbers on the record.
pub struct ContactView {
    /// The number for people (a left-to-right isolate in the template); empty when none is registered.
    pub display: String,
    pub e164: String,
    pub verified: bool,
    pub has_number: bool,
}

pub fn contact_view(detail: &Detail, actor: &Actor) -> Option<ContactView> {
    if !detail.contact_visible {
        return None;
    }
    Some(match &detail.contact {
        Some(c) => ContactView {
            display: domain::phone::display(&c.number_e164, &actor.school.phone_region),
            e164: c.number_e164.clone(),
            verified: c.verified,
            has_number: true,
        },
        None => ContactView { display: String::new(), e164: String::new(), verified: false, has_number: false },
    })
}

// ---------------------------------------------------------------------------------------------
// The directory (046: the one data view)

pub struct StaffRowView {
    pub name: String,
    pub href: String,
    pub kind: String,
    pub title: String,
    pub dates: String,
    pub roles: String,
    pub groups: String,
    /// `current`, `leaving`, `ended` or `upcoming`.
    pub state: &'static str,
    pub chip_kind: &'static str,
    pub chip_label: String,
}

fn row_view(
    row: &StaffRow,
    groups: &[db::staff::GroupRef],
    base: &str,
    tr: Translator,
    fmt: &SchoolFormat,
    today: NaiveDate,
) -> StaffRowView {
    let (state, chip_kind, chip_label) = match row.ends_on {
        Some(end) if end <= today => ("ended", "neutral", tr.t("staff-ended-chip")),
        Some(_) if row.starts_on <= today => ("leaving", "late", tr.t("staff-leaving-chip")),
        _ if row.starts_on > today => ("upcoming", "", String::new()),
        _ => ("current", "", String::new()),
    };
    StaffRowView {
        name: row.name(),
        href: format!("{base}/{}", row.id),
        kind: tr.t(&format!("staff-kind-{}", row.kind)),
        title: row.title.clone().unwrap_or_default(),
        dates: dates_text(tr, fmt, row),
        roles: if row.roles.is_empty() { tr.t("staff-no-account") } else { roles_text(tr, &row.roles) },
        groups: groups.iter().map(|g| g.label.clone()).collect::<Vec<_>>().join("، "),
        state,
        chip_kind,
        chip_label,
    }
}

/// The directory as the data table (009 #31, 012 FR-031); the phone list comes from the same rows.
fn def() -> ListDef<'static> {
    ListDef {
        views: &STAFF_VIEWS,
        filters: &["kind", "on", "insurance"],
        aliases: &[("contractsEnding", "*", "view", "ending")],
    }
}

/// The list's state from its address or its print form. A value the list does not know is dropped.
pub(crate) fn state_of<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let mut state = ListState::parse(def(), pairs);
    if StaffKind::parse(state.filter("kind")).is_none() {
        state.drop_filter("kind");
    }
    if domain::calendar::parse_date(state.filter("on")).is_err() {
        state.drop_filter("on");
    }
    if listing::insured_value(state.filter("insurance")).is_none() {
        state.drop_filter("insurance");
    }
    state
}

/// Every record of a state, up to the print's limit, with its current groups.
pub(crate) async fn records(req: &db::context::Request<'_>, directory: Directory, state: &ListState) -> db::Result<Vec<(StaffRow, Vec<db::staff::GroupRef>)>> {
    let mut query = db::staff::Query {
        q: Some(state.q.clone()).filter(|q| !q.is_empty()),
        kind: Some(state.filter("kind").to_owned()).filter(|k| !k.is_empty()),
        active_on: domain::calendar::parse_date(state.filter("on")).ok(),
        directory: Some(directory),
        limit: db::search::MAX_PAGE_SIZE,
        offset: 0,
    };
    let mut out = Vec::new();
    loop {
        let listed = staff::list(req, &query).await?;
        let full = listed.len() as i64 == query.limit;
        out.extend(listed);
        if !full || out.len() > directory_print::MAX_ROWS {
            break;
        }
        query.offset += query.limit;
    }
    if let Some(wanted) = listing::insured_value(state.filter("insurance")).filter(|_| may(&req.actor, Action::ManageInsurance)) {
        let ids: Vec<Uuid> = out.iter().map(|(row, _)| row.id).collect();
        let found = db::insurance::statuses(&req.tx, db::insurance::Rows::Staff, &ids).await?;
        out.retain(|(row, _)| found.get(&row.id).is_some_and(|s| s.insured == wanted));
    }
    Ok(out)
}

/// The view of a record: against the day the `on` filter names, else today.
pub(crate) fn view_of(row: &StaffRow, state: &ListState, today: NaiveDate) -> &'static str {
    let on = domain::calendar::parse_date(state.filter("on")).unwrap_or(today);
    staff_view(row.starts_on, row.ends_on, on, i64::from(db::homes::CONTRACTS_WINDOW_DAYS))
}

/// The list of one directory. `every` keeps all views, as the 018 print of released apps does.
async fn listing(req: &db::context::Request<'_>, tr: Translator, directory: Directory, state: &ListState, every: bool) -> db::Result<listing::Listing> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = directory_path(actor, directory);
    let today = actor.school.today;
    let teachers = directory == Directory::Teachers;
    let profile_base = office(actor);
    let all = records(req, directory, state).await?;
    let views = STAFF_VIEWS
        .iter()
        .map(|key| (*key, tr.t(&format!("staff-view-{key}")), all.iter().filter(|(row, _)| view_of(row, state, today) == *key).count() as i64))
        .collect();
    let office = may(actor, Action::ManageInsurance);
    let ids: Vec<Uuid> = all.iter().map(|(row, _)| row.id).collect();
    let insured = if office { db::insurance::statuses(&req.tx, db::insurance::Rows::Staff, &ids).await? } else { Default::default() };
    let writer = crate::web::conversations::Writer::load(req).await?;
    let people: Vec<Uuid> = all.iter().map(|(row, _)| row.person_id).collect();
    let accounts = crate::web::invite::accounts(req, &people).await?;
    let invite_as = teachers.then_some(domain::Role::Teacher);
    let rows = all
        .iter()
        .filter(|(row, _)| every || view_of(row, state, today) == state.view)
        .map(|(row, groups)| {
            let view = row_view(row, groups, &profile_base, tr, &fmt, today);
            let mut cells = vec![Cell::plain(view.name.clone()), Cell::plain(view.kind.clone())];
            if teachers {
                let label = if view.groups.is_empty() { "–".to_string() } else { view.groups.clone() };
                let href = groups.first().map(|g| format!("{}/groups/{}", profile_base.trim_end_matches("/staff"), g.id)).unwrap_or_default();
                cells.push(Cell::link(label, href));
            } else {
                cells.push(Cell::plain(view.roles.clone()));
            }
            cells.push(Cell::plain(view.dates.clone()));
            let mine = insured.get(&row.id).map(|s| s.insured);
            if office {
                cells.push(listing::insurance_cell(tr, mine));
            }
            cells.push(if view.chip_label.is_empty() { Cell::plain("–") } else { Cell::chip(view.chip_kind, view.chip_label.clone()) });
            cells.push(Cell::plain(view.title.clone()));
            // 057: whether they can sign in, and the invitation when they cannot.
            let known = accounts.get(&row.person_id).filter(|_| view.state != "ended");
            let invite = crate::web::invite::offer(actor, tr, known, row.person_id, invite_as, &base);
            if !accounts.is_empty() {
                cells.push(invite.cell());
            }
            let second = [view.kind.as_str(), if teachers { &view.groups } else { &view.roles }]
                .iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ");
            let mut items = Vec::new();
            if teachers {
                items.push(DvAction::link("calendar", tr.t("staff-action-timetable"), format!("{}/timetable", view.href)));
            }
            items.extend(writer.row(row.person_id, db::conversations::direct::Audience::Staff));
            if may(actor, Action::ManageStaff) && view.state != "ended" {
                items.push(DvAction { danger: true, ..DvAction::link("log-out", tr.t("staff-end-title"), view.href.clone()) });
            }
            if office {
                items.push(listing::insurance_action(tr, &base, row.id, mine == Some(true), state));
            }
            items.extend(invite.items);
            DvRow { id: row.id.to_string(), name: view.name, href: view.href, cells, second, actions: RowActions { button: invite.button, items }, day: None, selected: false, ..Default::default() }
        })
        .collect();
    let name = listing::column(tr, "name", "ui-col-name", 20);
    let second = if teachers { "ui-col-group" } else { "ui-col-roles" };
    let mut columns = vec![
        name,
        listing::recommended(listing::column(tr, "kind", "staff-kind-label", 10)),
        listing::recommended(listing::column(tr, "with", second, 16)),
        listing::recommended(DvColumn { optional: true, ..listing::column(tr, "period", "ui-col-period", 20) }),
        DvColumn { trail: true, ..listing::column(tr, "status", "ui-col-status", 10) },
        DvColumn { kind: FieldKind::Additional, optional: true, ..listing::column(tr, "title", "staff-title-label", 10) },
    ];
    if !accounts.is_empty() {
        columns.push(listing::column(tr, "account", "invite-account-column", 16));
    }
    let mut filters = Vec::new();
    let mut bulk = Vec::new();
    if office {
        columns.insert(4, listing::insurance_column(tr));
        filters.push(listing::insurance_filter(tr));
        bulk = listing::insurance_bulk(tr, &base);
    }
    let kind = listing::filter("kind", tr.t("staff-filter-kind"), StaffKind::ALL.iter().map(|k| (k.as_str().to_string(), tr.t(&format!("staff-kind-{}", k.as_str())))).collect());
    let on = Filter { date: true, ..listing::filter("on", tr.t("staff-filter-on"), Vec::new()) };
    Ok(listing::Listing {
        id: directory.as_str(),
        title_key: directory_title(directory),
        base,
        search: Some(tr.t("staff-search-label")),
        views,
        filters: [vec![kind, on], filters].concat(),
        columns,
        rows,
        paged: None,
        empty: tr.t("staff-empty"),
        bulk,
    })
}

async fn directory(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewStaffDirectory)?;
    let directory = directory_of(&auth);
    let tr_title = crate::page::translator_for_actor(&req.actor).t(directory_title(directory));
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let mut state = state_of(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    state.choice = crate::columns::Choice::of(&headers, directory.as_str(), &req.actor);
    let list = listing(&req, tr, directory, &state, false).await.map_err(|e| auth.internal(e))?;
    let base = list.base.clone();
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let data = listing::view_of(list, tr, &fmt, &state);
    let actions = if may(&req.actor, Action::ManageStaff) {
        vec![HeaderAction { icon: "user-plus".into(), label: tr.t(add_label(directory)), href: format!("{base}/new") }]
    } else {
        Vec::new()
    };
    let notice = query.iter().any(|(k, v)| k == "notice" && v == "added").then(|| tr.t("staff-notice-added"))
        .or_else(|| listing::marked_notice(tr, query.iter().find(|(k, _)| k == "marked").map(|(_, v)| v.as_str())));
    listing::respond(&headers, tr, layout, shell, actions, String::new(), notice, data)
}

/// 049: marks the selected staff (or every one of the state) insured or not.
async fn insurance(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>, body: Bytes) -> Result<Response, Problem> {
    let directory = directory_of(&auth);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let insured = query.iter().any(|(k, v)| k == "insured" && v == "true");
    let (href, _) = mark(req, &auth, directory, &Form::parse(&body), insured).await?;
    Ok(see_other(&href))
}

/// The web's and the API's mark: the list's address afterwards, and how many changed.
pub(crate) async fn mark(req: db::context::Request<'_>, auth: &Auth, directory: Directory, form: &Form, insured: bool) -> Result<(String, usize), Problem> {
    allow(auth, &req.actor, Action::ManageInsurance)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = state_of(listing::posted(form));
    let base = directory_path(&req.actor, directory);
    let ids: Vec<Uuid> = match listing::one_of(form) {
        Some(one) => vec![one],
        None if listing::nothing_chosen(form) => Vec::new(),
        None => {
            let list = listing(&req, tr, directory, &state, false).await.map_err(|e| auth.internal(e))?;
            let selected = listing::selection(form);
            // The list's own rows: an id it does not hold marks nothing.
            list.rows.iter().filter_map(|r| Uuid::parse_str(&r.id).ok()).filter(|id| listing::chosen(selected.as_deref(), *id)).collect()
        }
    };
    let changed = listing::mark_insured(&req, db::insurance::Rows::Staff, &ids, insured).await.map_err(|e| auth.internal(e))?;
    let href = match listing::one_of(form).filter(|_| form.text("record") == "1") {
        Some(one) => format!("{}/{one}", office(&req.actor)),
        None => listing::marked_href(&state, &base, changed),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok((href, changed))
}

async fn print(
    auth: Auth,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let directory = directory_of(&auth);
    print_directory(auth, &db, &services, directory, &headers, &Form::parse(&body), false).await
}

/// The PDF of one staff directory. `every` ignores the view: the `GET` of 018 has none.
pub(crate) async fn print_directory(auth: Auth, db: &Db, services: &crate::services::Services, directory: Directory, headers: &HeaderMap, form: &Form, every: bool) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewStaffDirectory)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let mut state = state_of(listing::posted(form));
    state.choice = crate::columns::Choice::printing(headers, form, directory.as_str(), &req.actor);
    let list = listing(&req, tr, directory, &state, every).await.map_err(|e| auth.internal(e))?;
    listing::print_listing(list, req, &auth, services, tr, &state, form).await
}

// ---------------------------------------------------------------------------------------------
// Adding a staff member

#[derive(Template)]
#[template(path = "office/staff_new.html")]
#[allow(dead_code)]
struct NewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    forms_of_address: Vec<Choice>,
    form: FormView,
    picker_action: String,
    pq: String,
    people: Vec<Choice>,
    more_note: String,
    access_roles: Vec<Choice>,
    can_invite: bool,
    teaching: bool,
    send_invitation: bool,
    invite_existing: bool,
}

const STAFF_ACCESS_ROLES: [Role; 4] = [Role::Director, Role::Administrator, Role::Teacher, Role::FinanceOfficer];

async fn build_new(req: &Request<'_>, auth: &Auth, pq: &str, typed: Option<&Typed>, problem: Option<String>) -> Result<NewPage, Problem> {
    let actor = &req.actor;
    let directory = directory_of(auth);
    let title_key = add_label(directory);
    let tr_title = crate::page::translator_for_actor(actor).t(title_key);
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let base = directory_path(actor, directory);
    // The people who match the picker's search: anyone of the school may become staff.
    let found = db::persons::search_names(&req.tx, pq, 31).await.map_err(|e| auth.internal(e))?;
    let more = found.len() > 30;
    let mut people = vec![Choice::new("", tr.t("staff-person-new"))];
    people.extend(
        found
            .iter()
            .take(30)
            .map(|p| Choice::new(p.person_id.to_string(), crate::page::display_name(p.name_ar.as_deref(), p.name_latin.as_deref()))),
    );
    let form = FormView::new(
        "",
        base.clone(),
        &[
            ("submission_id", auth.request_id.to_string()),
            ("access_role", String::new()),
            ("person_id", String::new()),
            ("name_ar", String::new()),
            ("name_latin", String::new()),
            ("email", String::new()),
            ("kind", StaffKind::Regular.as_str().to_string()),
            ("title", String::new()),
            ("starts_on", String::new()),
            ("ends_on", String::new()),
            ("form_of_address", String::new()),
        ],
    )
    .overlay(typed);
    if let Ok(id) = Uuid::parse_str(&form.v("person_id"))
        && !found.iter().take(30).any(|p| p.person_id == id)
        && let Some(person) = db::persons::get_person(&req.tx, id).await.map_err(|e| auth.internal(e))?
    {
        people.insert(1, Choice::new(id.to_string(), crate::page::display_name(person.name_ar.as_deref(), person.name_latin.as_deref())));
    }
    let access_roles = if may(actor, Action::ManageInvitations) {
        std::iter::once(Choice::new("", tr.t("action-choose")))
            .chain(STAFF_ACCESS_ROLES.into_iter().filter(|role| *role != Role::Teacher).map(|role| Choice::new(role.as_str(), tr.t(role.message_key()))))
            .collect()
    } else {
        Vec::new()
    };
    Ok(NewPage {
        layout,
        tr,
        shell,
        title: tr.t(title_key),
        no_actions: Vec::new(),
        back_href: base.clone(),
        problem,
        date_cfg: date_cfg(actor, tr),
        kinds: kind_choices(tr),
        forms_of_address: crate::people::form_of_address_choices(tr),
        form,
        picker_action: format!("{base}/new"),
        pq: pq.to_string(),
        people,
        more_note: if more { tr.t("person-pick-more") } else { String::new() },
        access_roles,
        can_invite: may(actor, Action::ManageInvitations),
        teaching: directory.teaching(),
        send_invitation: typed.is_none_or(|value| value.form.text("email").is_empty() || value.form.get("send_invitation").is_some()),
        invite_existing: typed.is_some_and(|value| value.form.get("invite_existing").is_some()),
    })
}

async fn new_form(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageStaff)?;
    let pq = query.get("pq").or_else(|| query.get("name_ar")).cloned().unwrap_or_default();
    let page = build_new(&req, &auth, &pq, None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The last day typed becomes the exclusive end the rules take; anything else goes through as typed.
fn exclusive_text(last: &str) -> String {
    domain::calendar::parse_date(last).map_or_else(|_| last.trim().to_string(), |d| exclusive_end(d).to_string())
}

fn staff_form_of(form: &Form, teaching: bool) -> StaffForm {
    StaffForm {
        teaching,
        person_id: form.text("person_id"),
        name_ar: form.text("name_ar"),
        name_latin: form.text("name_latin"),
        email: form.text("email"),
        kind: form.text("kind"),
        title: form.text("title"),
        starts_on: form.text("starts_on"),
        ends_on: if form.text("ends_on").is_empty() { String::new() } else { exclusive_text(&form.text("ends_on")) },
        form_of_address: form.text("form_of_address"),
    }
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}

/// Wall-clock phase durations in milliseconds, for the Worker's logs only.
#[derive(Clone, Debug)]
pub struct StaffSaveTiming(pub Vec<(&'static str, u64)>);

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let started = (config.now_ms)();
    let mut previous = started;
    let mut phases = Vec::with_capacity(6);
    let mut mark = |phase| {
        let now = (config.now_ms)();
        phases.push((phase, now.saturating_sub(previous)));
        previous = now;
    };
    let (form, photo) = match crate::profile_photos::form(&headers, &body, &auth) {
        Ok(fields) => fields,
        Err(problem) => return problem.into_response(),
    };
    let result = create_staff(&auth, &config, &db, &services, form, photo, &mut mark).await;
    let mut response = result.unwrap_or_else(IntoResponse::into_response);
    if response.status().is_server_error() || previous.saturating_sub(started) >= 1_000 {
        response.extensions_mut().insert(StaffSaveTiming(phases));
    }
    response
}

async fn create_staff(
    auth: &Auth,
    config: &Config,
    db: &Db,
    services: &Services,
    form: Form,
    photo: Option<Vec<u8>>,
    mark: &mut (impl FnMut(&'static str) + Send),
) -> Result<Response, Problem> {
    let lease = db.lease().await;
    mark("lease");
    let mut conn = lease.map_err(|e| auth.internal(e))?;
    let entered = auth.begin(&mut conn).await;
    mark("begin");
    let req = entered?;
    allow(auth, &req.actor, Action::ManageStaff)?;
    let requested = form.text("access_role");
    let combined_form = form.get("invitation_ui").is_some();
    let teaching = directory_of(auth).teaching();
    let inviting = if combined_form {
        (form.get("send_invitation").is_some() && !form.text("email").is_empty() && form.text("person_id").is_empty())
            || (form.get("invite_existing").is_some() && !form.text("person_id").is_empty())
    } else {
        !requested.is_empty()
    };
    if inviting {
        allow(auth, &req.actor, Action::ManageInvitations)?;
    }
    let submission = Uuid::parse_str(&form.text("submission_id"))
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let id = crate::people::scoped_submission_id(&req.actor, b"staff-submission", submission);
    let known = db::staff::stints::lock_submission(&req, id).await.map_err(|e| auth.internal(e))?;
    if known {
        mark("save");
        let notice = if !inviting { "added" } else { "invite-replayed" };
        return Ok(see_other(&back_to(auth, id, notice)));
    }
    let now_ms = (config.now_ms)();
    let attempt = async {
        let role = if combined_form {
            staff::creation_invitation_role(teaching, inviting, &requested)?
        } else if requested.is_empty() {
            None
        } else {
            Some(Role::parse(&requested).filter(|role| STAFF_ACCESS_ROLES.contains(role))
                .ok_or_else(|| Refused::Invalid(BTreeMap::from([("access_role", "validation-choice-invalid")])))?)
        };
        let staff_form = staff_form_of(&form, directory_of(auth).teaching() || role == Some(Role::Teacher));
        let row = staff::create(&req, now_ms, id, &staff_form).await?;
        if let Some(role) = role {
            let input = InviteInput { person_id: row.person_id, role, grants: Vec::new(), starts_on: None, ends_on: None };
            invite(&req, &input, &services.settings.app_origin, now_ms).await.map(|sent| (row.person_id, Some(sent))).map_err(|error| {
                let Some((field, key)) = invite_error_message(&error) else {
                    return Refused::Internal(error.to_string());
                };
                let field = match field {
                    "role" => "access_role",
                    "person_id" if staff_form.person_id.is_empty() => "email",
                    "person_id" => "invite_existing",
                    _ => "access_role",
                };
                Refused::Invalid(BTreeMap::from([(field, key)]))
            })
        } else {
            Ok((row.person_id, None))
        }
    }.await;
    mark("save");
    let (person_id, sent) = match attempt {
        Ok(sent) => sent,
        Err(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Err(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Err(refused) => {
            let rolled_back = req.rollback().await;
            mark("rollback");
            rolled_back.map_err(|e| auth.internal(e))?;
            let response = refuse(auth, &mut conn, refused, Back::New, Typed { key: String::new(), form, errors: BTreeMap::new() }).await;
            mark("redisplay");
            return response;
        }
    };
    if let Some(photo) = photo {
        crate::profile_photos::set(&req, auth, services, person_id, photo,
            db::profile_photos::Change::StaffCreation, now_ms).await?;
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let committed = req.commit().await;
    mark("commit");
    committed.map_err(|e| Problem::new(ProblemCode::Internal, auth.surface, tr)
        .with_cause(e)
        .with_page_body("staff-save-unconfirmed"))?;
    let Some(sent) = sent else {
        return Ok(see_other(&back_to(auth, id, "added")));
    };
    let dispatched = dispatch(db, conn, &services.invitations, sent, now_ms).await;
    mark("dispatch");
    match dispatched {
        Ok(record) => {
            let notice = if record.state == InvitationState::Queued { "invite-held" } else { "invite-submitted" };
            Ok(see_other(&back_to(auth, id, notice)))
        }
        Err(error) => {
            let mut response = see_other(&back_to(auth, id, "invite-unconfirmed"));
            response.extensions_mut().insert(InternalCause(error.to_string()));
            Ok(response)
        }
    }
}

/// `/s/{slug}/{role}/office/staff` of the request's target.
fn base_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => school_path(slug, format_args!("/{}/office/staff", role.as_str())),
        Target::Membership(_) => String::new(),
    }
}

// ---------------------------------------------------------------------------------------------
// One record

pub struct WindowRowView {
    pub day_name: String,
    pub from_name: String,
    pub to_name: String,
    pub day: String,
    pub from: String,
    pub to: String,
}

pub struct ContactForm {
    pub form: FormView,
    /// Replacing a number needs a reason: the field is shown only when one is registered.
    pub asks_reason: bool,
}

#[derive(Template)]
#[template(path = "office/staff_detail.html")]
#[allow(dead_code)]
struct DetailPage {
    invite: crate::web::invite::Offer,
    /// How a teacher works and their sheets (061 FR-001, FR-009); `None` for anyone else.
    paper: Option<PaperWay>,
    /// Says who can invite, to a viewer who cannot, about a person without an account.
    invite_ask: bool,
    layout: Layout,
    tr: Translator,
    photo: Option<String>,
    photo_action: String,
    shell: Shell,
    title: String,
    job_title: String,
    kind_label: String,
    dates_label: String,
    roles_label: String,
    ended_reason: Option<String>,
    email: String,
    inline_editing: bool,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    invite_recovery: Option<String>,
    invite_recovery_href: String,
    problem: Option<String>,
    facts: Vec<Fact>,
    insurance: Option<listing::InsuranceToggle>,
    manage: bool,
    ended: bool,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    change: FormView,
    end: FormView,
    /// «تسجيل غياب» of a teacher at work (004 FR-041); empty otherwise.
    absence_href: String,
    /// The sessions a departed teacher leaves, and where they are listed (FR-027).
    left: Option<(String, String)>,
    assignments: Vec<AssignmentView>,
    /// `overview`, `groups` or `availability`.
    tab: &'static str,
    tabs: Vec<crate::ui::Tab>,
    /// «تكليف بمجموعة», for a teacher still at work.
    assign: Option<FormView>,
    groups: Vec<Choice>,
    availability_action: String,
    availability_error: String,
    windows: Vec<WindowRowView>,
    window_lines: Vec<String>,
    /// `arab` when the school writes Arabic-Indic digits, for the week drawn by availability.js.
    digits: &'static str,
    /// The start date has not taken effect, so it may still change (048 FR-006).
    upcoming: bool,
    contact_refused: bool,
    day_choices: Vec<Choice>,
    contact: Option<ContactView>,
    contact_form: Option<ContactForm>,
}

/// What a request brings to the record besides the saved rows.
#[derive(Default)]
struct View {
    notice: Option<String>,
    invite_recovery: Option<String>,
    problem: Option<String>,
    typed: Option<Typed>,
    /// `?tab=` of the address, or the one a notice belongs to.
    tab: Option<String>,
}

const SPARE_WINDOW_ROWS: usize = 3;
const MAX_WINDOW_ROWS: usize = 40;

struct PaperWay {
    on_paper: bool,
    person: Uuid,
    staff: Uuid,
    action: String,
    /// The print dialog (061 FR-009, 068 FR-009): the week alone, with the usual choices.
    dialog: crate::paper::web::PrintDialog,
}

async fn build_detail(req: &Request<'_>, auth: &Auth, id: Uuid, view: &View) -> Result<DetailPage, Problem> {
    let actor = &req.actor;
    let detail = staff::load_detail(req, id).await.map_err(|e| match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    })?;
    let tr_title = detail.row.name();
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::staff::today(req).await.map_err(|e| auth.internal(e))?;
    let base = office(actor);
    let row = &detail.row;
    let directory = if row.teaching { Directory::Teachers } else { Directory::Employees };
    let directory_href = directory_path(actor, directory);
    let shell = shell.at(&directory_href);
    let manage = may(actor, Action::ManageStaff);
    let ended = row.ends_on.is_some_and(|e| e <= today);
    let typed = view.typed.as_ref();
    let order = week_days(actor);

    let end = FormView::new(
        "end",
        format!("{base}/{id}/end"),
        &[("ends_on", String::new()), ("reason", String::new())],
    )
    .overlay(typed);

    // The weekly grid: the saved windows, then spare rows; what was typed over it after a refusal.
    let mut windows: Vec<WindowRowView> = Vec::new();
    let typed_rows = typed.filter(|t| t.key == "availability").map(|t| window_rows_of(&t.form));
    let saved: Vec<(String, String, String)> = match &typed_rows {
        Some(rows) => rows.iter().map(|r| (r.weekday.clone(), r.start.clone(), r.end.clone())).collect(),
        None => {
            let mut sorted = detail.availability.clone();
            sorted.sort_by_key(|w| (order.iter().position(|d| *d == w.weekday).unwrap_or(usize::MAX), w.start));
            sorted.iter().map(|w| (w.weekday.to_string(), w.start.format("%H:%M").to_string(), w.end.format("%H:%M").to_string())).collect()
        }
    };
    for (i, (day, from, to)) in saved.into_iter().chain(std::iter::repeat_n((String::new(), String::new(), String::new()), SPARE_WINDOW_ROWS)).enumerate() {
        windows.push(WindowRowView {
            day_name: format!("win-{i}_day"),
            from_name: format!("win-{i}_from"),
            to_name: format!("win-{i}_to"),
            day,
            from,
            to,
        });
    }
    let mut day_choices = vec![Choice::new("", tr.t("staff-detail-none"))];
    day_choices.extend(order.iter().map(|d| Choice::new(d.to_string(), tr.t(&format!("weekday-{d}")))));

    let assign = (row.teaching && !ended && may(actor, Action::ManageGroups))
        .then(|| FormView::new("assign", format!("{base}/{id}/groups"), &[("group_id", String::new()), ("starts_on", today.max(row.starts_on).to_string())]).overlay(typed));
    let mut groups = vec![Choice::new("", tr.t("changes-choose-group"))];
    let open = if detail.assignments.is_empty() && assign.is_none() {
        Vec::new()
    } else {
        db::groups::list(&req.tx, &db::groups::GroupQuery { limit: 300, ..Default::default() }, today).await.map_err(|e| auth.internal(e))?
    };
    if assign.is_some() {
        groups.extend(open.iter().filter(|g| !g.archived).map(|g| Choice::new(g.id.to_string(), format!("{} · {}", g.label, g.period_label()))));
    }
    // 048 FR-014: one section at a time. Who neither teaches nor was ever assigned has no groups tab.
    let has_groups = row.teaching || !detail.assignments.is_empty();
    let wanted = match typed.map(|t| t.key.as_str()) {
        Some("assign") => "groups",
        Some("availability") => "availability",
        Some(_) => "overview",
        None => view.tab.as_deref().unwrap_or_default(),
    };
    let tab = match wanted {
        "groups" if has_groups => "groups",
        "availability" => "availability",
        _ => "overview",
    };
    let tabs = [("overview", "staff-tab-overview"), ("groups", "staff-tab-groups"), ("availability", "staff-tab-availability")]
        .into_iter()
        .filter(|(key, _)| *key != "groups" || has_groups)
        .map(|(key, label)| crate::ui::Tab { label: tr.t(label), href: format!("{base}/{id}?tab={key}"), selected: key == tab, badge: String::new() })
        .collect();
    let left = match row.ends_on.filter(|_| manage) {
        Some(ends_on) => {
            let from = ends_on.max(today);
            let count = db::staff::stints::left_sessions(&req.tx, id, from).await.map_err(|e| auth.internal(e))?;
            // The search shows at most 31 days (027 FR-005).
            let to = from + chrono::Duration::days(30);
            (count > 0).then(|| {
                let args = Args::new().num("count", count).str("from", fmt.date(from)).str("to", fmt.date(to));
                let href = crate::school_host::school_path(&actor.school.slug, format_args!("/{}/office/today?view=noteacher&teacher={id}&from={from}&from_to={to}", actor.role.as_str()));
                (tr.t_args("staff-left-sessions", &args), href)
            })
        }
        None => None,
    };
    let contact = contact_view(&detail, actor);
    let contact_form = contact.as_ref().filter(|_| manage && may(actor, Action::ChangeContactNumber)).map(|c| ContactForm {
        form: FormView::new("contact", format!("{base}/{id}/contact"), &[("phone", String::new()), ("reason", String::new())]).overlay(typed),
        asks_reason: c.has_number,
    });

    let insurance = if may(actor, Action::ManageInsurance) {
        db::insurance::statuses(&req.tx, db::insurance::Rows::Staff, &[id]).await.map_err(|e| auth.internal(e))?
            .get(&id)
            .map(|s| listing::insurance_toggle(tr, &office(actor), id, s.insured))
    } else {
        None
    };
    let change = FormView::new(
        "change",
        format!("{base}/{id}"),
        &[
            ("title", row.title.clone().unwrap_or_default()),
            ("kind", row.kind.clone()),
            ("starts_on", row.starts_on.to_string()),
            ("email", detail.email.clone().unwrap_or_default()),
            ("phone", contact.as_ref().map(|c| c.display.clone()).unwrap_or_default()),
            ("reason", String::new()),
            ("insurance", if insurance.as_ref().is_some_and(|i| i.insured) { "insured" } else { "not-insured" }.to_string()),
        ],
    )
    .overlay(typed);
    let write = crate::web::conversations::Writer::load(req)
        .await
        .map_err(|e| auth.internal(e))?
        .header(row.person_id, db::conversations::direct::Audience::Staff);
    let invite_ask = manage && !ended && !may(actor, Action::ManageInvitations) && {
        let accounts = db::invitations::account_states(&req.tx, &[row.person_id]).await.map_err(|e| auth.internal(e))?;
        accounts.get(&row.person_id).is_some_and(|a| !a.has_account)
    };
    let invite = if ended {
        Default::default()
    } else {
        let role = row.teaching.then_some(domain::Role::Teacher);
        crate::web::invite::offer_for(req, tr, row.person_id, role, &format!("{base}/{id}")).await.map_err(|e| auth.internal(e))?
    };
    let paper = if row.teaching && !ended && may(actor, Action::ManagePaper) {
        let base = school_path(&actor.school.slug, format_args!("/{}/office/sheets", actor.role.as_str()));
        Some(PaperWay {
            on_paper: db::paper::on_paper(&req.tx, row.person_id).await.map_err(|e| auth.internal(e))?,
            person: row.person_id,
            staff: id,
            action: format!("{base}/work"),
            dialog: crate::paper::web::PrintDialog {
                id: "print-dialog".into(),
                testid: "staff-print-form",
                teachers: None,
                teacher: Some(id),
                classes: crate::paper::web::class_picks(tr, &fmt, &db::paper::classes(&req.tx, &[id], today).await.map_err(|e| auth.internal(e))?),
                week: crate::paper::web::print_week(&fmt, today, today),
                base,
            },
        })
    } else {
        None
    };
    Ok(DetailPage {
        invite,
        paper,
        invite_ask,
        insurance,
        layout,
        tr,
        photo: crate::profile_photos::photo_url(req, crate::profile_photos::Subject::Staff(id), row.person_id)
            .await.map_err(|e| auth.internal(e))?,
        photo_action: crate::profile_photos::photo_path(actor, crate::profile_photos::Subject::Staff(id)),
        shell,
        title: row.name(),
        job_title: row.title.clone().unwrap_or_default(),
        kind_label: tr.t(&format!("staff-kind-{}", row.kind)),
        dates_label: dates_text(tr, &fmt, row),
        roles_label: if row.roles.is_empty() { tr.t("staff-no-account") } else { roles_text(tr, &row.roles) },
        ended_reason: row.ended_reason.clone().filter(|_| row.ends_on.is_some()),
        email: detail.email.clone().unwrap_or_default(),
        inline_editing: typed.is_some_and(|t| t.key == "change" || t.key == "contact"),
        // 048 FR-014: the week (teachers only) and direct message stay in the hero; edit moved into the card.
        actions: (row.teaching && may(actor, Action::ViewSchedule))
            .then(|| HeaderAction { href: format!("{base}/{id}/timetable"), icon: "calendar".into(), label: tr.t("subject-timetable-action") })
            .into_iter()
            .chain(write)
            .collect(),
        back_href: directory_href,
        notice: view.notice.clone(),
        invite_recovery: view.invite_recovery.clone(),
        invite_recovery_href: if view.invite_recovery.is_some() && may(actor, Action::ManagePeople) && may(actor, Action::ManageInvitations) {
            format!("{}/{}/edit", crate::web::admin::people::people_path(actor), row.person_id)
        } else {
            String::new()
        },
        problem: view.problem.clone(),
        // The job title is the header's subtitle; the groups are the assignments list under the card.
        facts: {
            let job = tr.t("staff-detail-title");
            facts(tr, &fmt, row)
                .into_iter()
                .filter(|f| f.label != job)
                .chain(detail.email.clone().map(|value| Fact { label: tr.t("field-email"), value, ltr: true }))
                .collect()
        },
        manage,
        ended,
        absence_href: if row.teaching && !ended && actor.role.is_office() {
            crate::page::with_return(
                &school_path(&actor.school.slug, format_args!("/{}/absences/new?staff={id}", actor.role.as_str())),
                &format!("{base}/{id}"),
            )
        } else {
            String::new()
        },
        left,
        assign,
        groups,
        date_cfg: date_cfg(actor, tr),
        kinds: kind_choices(tr),
        change,
        end,
        assignments: assignment_views(tr, &fmt, &detail, may(actor, Action::ViewGroups).then(|| crate::web::office::groups::groups_path(actor)).as_deref(), &open, today),
        tab,
        tabs,
        availability_action: format!("{base}/{id}/availability"),
        availability_error: typed.filter(|t| t.key == "availability").map(|t| t.errors.get("windows").cloned().unwrap_or_default()).unwrap_or_default(),
        windows,
        window_lines: window_lines(tr, &fmt, &detail.availability, &order),
        digits: if fmt.digits("0") == "0" { "" } else { "arab" },
        upcoming: row.starts_on > today,
        contact_refused: typed.is_some_and(|t| t.key == "contact"),
        day_choices,
        contact,
        contact_form,
    })
}

fn notice_text(tr: Translator, query: &HashMap<String, String>) -> Option<String> {
    let count: i64 = query.get("n").and_then(|n| n.parse().ok()).unwrap_or(0);
    match query.get("notice").map(String::as_str)? {
        "added" => Some(tr.t("staff-notice-added")),
        "invite-submitted" => Some(tr.t("staff-invite-submitted")),
        "invite-held" => Some(tr.t("staff-invite-held")),
        "saved" => Some(tr.t("staff-notice-saved")),
        "ended" => Some(tr.t_args("staff-notice-ended", &Args::new().num("count", count))),
        "availability" => Some(tr.t("staff-notice-availability")),
        "assigned" => Some(tr.t("groups-notice-assigned")),
        "contact" => Some(tr.t("staff-notice-contact")),
        _ => None,
    }
}

fn id_of(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params.get("id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn detail(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ViewStaffDirectory);
    let tr = crate::page::translator_for_actor(&req.actor);
    let invite_recovery = match query.get("notice").map(String::as_str) {
        Some("invite-unconfirmed") => Some(tr.t("staff-invite-unconfirmed")),
        Some("invite-replayed") => Some(tr.t("staff-invite-replayed")),
        _ => None,
    };
    let tab = query.get("tab").cloned().or_else(|| match query.get("notice").map(String::as_str) {
        Some("assigned") => Some("groups".into()),
        Some("availability") => Some("availability".into()),
        _ => None,
    });
    let view = View { notice: notice_text(tr, &query), invite_recovery, tab, ..View::default() };
    let page = build_detail(&req, &auth, id, &view).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Writing

/// Where a refused form is shown again.
enum Back {
    New,
    Detail(Uuid),
}

/// Shows the page again with what was refused and the message next to the field.
async fn refuse(auth: &Auth, conn: &mut Lease, refused: Refused, back: Back, mut typed: Typed) -> Result<Response, Problem> {
    let (status, errors, banner): (StatusCode, BTreeMap<&'static str, &'static str>, Option<&'static str>) = match refused {
        Refused::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refused::Internal(cause) => return Err(auth.internal(cause)),
        Refused::Invalid(errors) => (StatusCode::UNPROCESSABLE_ENTITY, errors, None),
        Refused::Code { code, field } => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (code.status(), errors, field.is_none().then(|| code.title_key()))
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    typed.errors = errors.iter().map(|(field, key)| ((*field).to_string(), tr.t(key))).collect();
    let problem = Some(tr.t(banner.unwrap_or("problem-validation-failed")));
    let response = match back {
        Back::New => {
            let pq = typed.form.text("pq");
            let page = build_new(&req, auth, &pq, Some(&typed), problem).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Detail(id) => {
            let view = View { problem, typed: Some(typed), ..View::default() };
            let page = build_detail(&req, auth, id, &view).await?;
            render(status, &page, &HeaderMap::new())?
        }
    };
    Ok(no_store(response))
}

fn back_to(auth: &Auth, id: Uuid, notice: &str) -> String {
    format!("{}/{id}?notice={notice}", base_of(auth))
}

async fn update(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let all = Form::parse(&body);
    let inline = all.get("inline") == Some("1");
    let form = all.scoped("change_");
    let merged_form = || {
        if !inline {
            return form.clone();
        }
        let mut pairs: Vec<String> = form
            .pairs()
            .map(|(k, v)| format!("{}={}", crate::forms::url_encode(k), crate::forms::url_encode(v)))
            .collect();
        if all.get("contact_phone").is_some() {
            pairs.push(format!("phone={}", crate::forms::url_encode(&all.text("contact_phone"))));
        }
        if all.get("contact_reason").is_some() {
            pairs.push(format!("reason={}", crate::forms::url_encode(&all.text("contact_reason"))));
        }
        Form::parse(pairs.join("&").as_bytes())
    };
    let starts_on = Some(form.text("starts_on")).filter(|date| !date.is_empty());
    let input = UpdateForm { title: Some(form.text("title")), kind: Some(form.text("kind")), starts_on, ..UpdateForm::default() };
    let updated = match staff::update(&req, id, &input).await {
        Ok(row) => row,
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            return refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "change".into(), form: merged_form(), errors: BTreeMap::new() }).await;
        }
    };
    if inline && may(&req.actor, Action::ChangeContactNumber) {
        let today = db::staff::today(&req).await.map_err(|e| auth.internal(e))?;
        if all.get("contact_phone").is_some() {
            let raw_phone = all.text("contact_phone");
            let phone_reason = all.text("contact_reason");
            let existing = db::staff::contact::read(&req.tx, updated.person_id, today).await.map_err(|e| auth.internal(e))?;
            let existing_display = existing.as_ref().map(|c| domain::phone::display(&c.number_e164, &req.actor.school.phone_region));
            let trimmed = raw_phone.trim();
            if !trimmed.is_empty() && existing_display.as_deref() != Some(trimmed) {
                match staff::phone_e164(&req.actor, trimmed) {
                    Some(e164) => {
                        if existing.as_ref().map(|c| c.number_e164.as_str()) != Some(e164.as_str())
                            && let Err(refused) = staff::set_contact(&req, id, &e164, &phone_reason, uuid_v7((config.now_ms)())).await
                        {
                            req.rollback().await.map_err(|e| auth.internal(e))?;
                            return refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "change".into(), form: merged_form(), errors: BTreeMap::new() }).await;
                        }
                    }
                    None => {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        return refuse(&auth, &mut conn, Refused::Invalid(BTreeMap::from([("phone", "problem-phone-invalid")])), Back::Detail(id), Typed { key: "change".into(), form: merged_form(), errors: BTreeMap::new() }).await;
                    }
                }
            }
        }
        if form.get("email").is_some() {
            let raw_email = form.text("email");
            let trimmed = raw_email.trim();
            let next_email = if trimmed.is_empty() {
                None
            } else {
                match crate::code::normalise_email(trimmed) {
                    Some(email) => Some(email),
                    None => {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        return refuse(&auth, &mut conn, Refused::Invalid(BTreeMap::from([("email", "validation-email-invalid")])), Back::Detail(id), Typed { key: "change".into(), form: merged_form(), errors: BTreeMap::new() }).await;
                    }
                }
            };
            let existing_email = db::staff::contact::email(&req.tx, updated.person_id).await.map_err(|e| auth.internal(e))?
                .map(|e| crate::code::normalise_email(e.trim()).unwrap_or_else(|| e.trim().to_ascii_lowercase()));
            if next_email != existing_email {
                match db::persons::set_person_email(&req.tx, updated.person_id, next_email.as_deref()).await.map_err(|e| auth.internal(e))? {
                    db::persons::EmailChange::NoSuchPerson => return Err(auth.problem(ProblemCode::NotFound)),
                    db::persons::EmailChange::Taken => {
                        req.rollback().await.map_err(|e| auth.internal(e))?;
                        return refuse(&auth, &mut conn, Refused::Invalid(BTreeMap::from([("email", "validation-email-taken")])), Back::Detail(id), Typed { key: "change".into(), form: merged_form(), errors: BTreeMap::new() }).await;
                    }
                    db::persons::EmailChange::Changed { old } => {
                        let event = db::audit::AuditEvent::new("person.updated", "person", updated.person_id).change(
                            "person.has_email",
                            serde_json::json!(old.is_some()),
                            serde_json::json!(next_email.is_some()),
                        );
                        db::audit::audit(&req.tx, &req, req.request_id, &event).await.map_err(|e| auth.internal(e))?;
                    }
                }
            }
        }
    }
    if inline && let Some(value) = form.get("insurance") && may(&req.actor, Action::ManageInsurance) {
        let insured = listing::insured_value(value).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
        listing::mark_insured(&req, db::insurance::Rows::Staff, &[id], insured).await.map_err(|e| auth.internal(e))?;
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&back_to(&auth, id, "saved")))
}

async fn end(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let form = Form::parse(&body).scoped("end_");
    let input = EndForm { ends_on: exclusive_text(&form.text("ends_on")), reason: form.text("reason") };
    match staff::end(&req, id, &input).await {
        Ok(ended) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}&n={}", back_to(&auth, id, "ended"), ended.future_sessions_needing_teacher)))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "end".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

/// The rows of the availability grid as typed (`win-{i}_day`, `win-{i}_from`, `win-{i}_to`).
fn window_rows_of(form: &Form) -> Vec<WindowInput> {
    (0..MAX_WINDOW_ROWS)
        .map(|i| WindowInput { weekday: form.text(&format!("win-{i}_day")), start: form.text(&format!("win-{i}_from")), end: form.text(&format!("win-{i}_to")) })
        .collect()
}

async fn availability(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let form = Form::parse(&body);
    match staff::replace_availability(&req, id, &window_rows_of(&form)).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "availability")))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "availability".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

async fn contact(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    // Someone who cannot see numbers must not type them.
    allow(&auth, &req.actor, Action::ChangeContactNumber)?;
    let form = Form::parse(&body).scoped("contact_");
    let outcome = match staff::phone_e164(&req.actor, &form.text("phone")) {
        Some(e164) => staff::set_contact(&req, id, &e164, &form.text("reason"), uuid_v7((config.now_ms)())).await.map(|_| ()),
        None => Err(Refused::Invalid(BTreeMap::from([("phone", "problem-phone-invalid")]))),
    };
    match outcome {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "contact")))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "contact".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

/// «تكليف بمجموعة»: the assignment of the group page, from the teacher's.
async fn assign_group(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageGroups);
    let form = Form::parse(&body).scoped("assign_");
    let input = crate::groups::AssignForm { staff_id: id.to_string(), starts_on: form.text("starts_on") };
    let outcome = match Uuid::parse_str(&form.text("group_id")) {
        Ok(group) => crate::groups::assign_teacher(&req, uuid_v7((config.now_ms)()), group, &input).await.map(|_| ()).map_err(|failed| match failed {
            crate::groups::Failed::Refused(refused) => refused,
            crate::groups::Failed::CapacityExceeded(_) => Refused::Code { code: ProblemCode::ValidationFailed, field: None },
        }),
        Err(_) => Err(Refused::Invalid(BTreeMap::from([("group_id", "validation-required")]))),
    };
    match outcome {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "assigned")))
        }
        Err(refused) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            refuse(&auth, &mut conn, refused, Back::Detail(id), Typed { key: "assign".into(), form, errors: BTreeMap::new() }).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_day_typed_becomes_the_exclusive_end() {
        assert_eq!(exclusive_text("2027-03-14"), "2027-03-15");
        assert_eq!(exclusive_text(" soon "), "soon");
        assert_eq!(exclusive_text(""), "");
    }

    #[test]
    fn a_form_view_names_fields_by_prefix_and_shows_what_was_typed_after_a_refusal() {
        let view = FormView::new("end", "/x".into(), &[("reason", String::new()), ("ends_on", "2027-01-01".into())]);
        assert_eq!(view.name("reason"), "end_reason");
        assert_eq!(FormView::new("", "/x".into(), &[]).name("kind"), "kind");
        let typed = Typed {
            key: "end".into(),
            form: Form::parse(b"reason=moved&ends_on=2027-02-02"),
            errors: BTreeMap::from([("reason".to_string(), "too short".to_string())]),
        };
        let shown = view.clone().overlay(Some(&typed));
        assert_eq!((shown.v("reason"), shown.v("ends_on"), shown.e("reason")), ("moved".into(), "2027-02-02".into(), "too short".into()));
        // Another form of the page is untouched.
        let other = FormView::new("change", "/y".into(), &[("title", "saved".into())]).overlay(Some(&typed));
        assert_eq!((other.v("title"), other.e("reason")), ("saved".to_string(), String::new()));
    }

    #[test]
    fn the_grid_reads_its_rows_by_index_and_skips_nothing_itself() {
        let form = Form::parse(b"win-0_day=7&win-0_from=08:00&win-0_to=12:00&win-2_day=1&win-2_from=13:00&win-2_to=17:00");
        let rows = window_rows_of(&form);
        assert_eq!(rows.len(), MAX_WINDOW_ROWS);
        assert_eq!(rows[0].weekday, "7");
        assert!(rows[1].is_blank(), "a missing index is a blank row, skipped by the rules");
        assert_eq!(rows[2].end, "17:00");
    }
}
