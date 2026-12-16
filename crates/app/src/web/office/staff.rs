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
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::Config;
use crate::auth::{Auth, Target};
use crate::calendar::Refused;
use crate::forms::Form;
use crate::http::{Db, InternalCause, Lease, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::people::{InviteInput, dispatch, invite, invite_error_message};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::staff::{self, Detail, EndForm, LoadError, StaffForm, UpdateForm, WindowInput};
use crate::ui::{Cell, Column, Detail as Fact, HeaderAction, TableRow};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{directory_print, no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let staff = "/s/{slug}/{role}/office/staff";
    Router::new()
        .route(staff, get(directory).post(create))
        .route(&format!("{staff}/new"), get(new_form))
        .route(&format!("{staff}/print"), post(print))
        .route(
            "/s/{slug}/{role}/admin/employees",
            get(directory).post(create),
        )
        .route("/s/{slug}/{role}/admin/employees/new", get(new_form))
        .route("/s/{slug}/{role}/admin/employees/print", post(print))
        .route(&format!("{staff}/{{id}}"), get(detail).post(update))
        .route(&format!("{staff}/{{id}}/end"), post(end))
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
            values: defaults
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect(),
            errors: BTreeMap::new(),
        }
    }

    /// The name (and id) of the field `field`.
    pub fn name(&self, field: &str) -> String {
        if self.prefix.is_empty() {
            field.to_string()
        } else {
            format!("{}_{field}", self.prefix)
        }
    }

    pub fn v(&self, field: &str) -> String {
        self.values.get(field).cloned().unwrap_or_default()
    }

    pub fn e(&self, field: &str) -> String {
        self.errors.get(field).cloned().unwrap_or_default()
    }

    /// What the person typed over the saved values, when this is the form that was refused.
    pub(crate) fn overlay(mut self, typed: Option<&Typed>) -> FormView {
        let Some(typed) = typed.filter(|t| t.key == self.prefix) else {
            return self;
        };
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
    school_path(
        &actor.school.slug,
        format_args!("/{}/office/staff", actor.role.as_str()),
    )
}

pub(crate) fn profile_path(actor: &Actor, id: Uuid) -> String {
    format!("{}/{id}", office(actor))
}

pub(crate) fn directory_path(actor: &Actor, directory: Directory) -> String {
    match directory {
        Directory::Teachers => office(actor),
        Directory::Employees => school_path(
            &actor.school.slug,
            format_args!("/{}/admin/employees", actor.role.as_str()),
        ),
    }
}

pub(crate) fn directory_title(directory: Directory) -> &'static str {
    match directory {
        Directory::Teachers => "teachers-directory-title",
        Directory::Employees => "employees-directory-title",
    }
}

fn directory_of(auth: &Auth) -> Directory {
    if [
        "/admin/employees",
        "/admin/employees/new",
        "/admin/employees/print",
    ]
    .iter()
    .any(|suffix| auth.path.ends_with(suffix))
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
    StaffKind::ALL
        .iter()
        .map(|k| Choice::new(k.as_str(), tr.t(&format!("staff-kind-{}", k.as_str()))))
        .collect()
}

/// `من 3 يناير` or `من … حتى …`: the last covered day is `ends_on − 1`.
fn dates_text(tr: Translator, fmt: &SchoolFormat, row: &StaffRow) -> String {
    match row.ends_on {
        None => tr.t_args(
            "staff-dates-open",
            &Args::new().str("from", fmt.date(row.starts_on)),
        ),
        Some(end) => tr.t_args(
            "staff-dates-range",
            &Args::new()
                .str("from", fmt.date(row.starts_on))
                .str("to", fmt.date(inclusive_end(end))),
        ),
    }
}

fn roles_text(tr: Translator, roles: &[String]) -> String {
    roles
        .iter()
        .filter_map(|r| Role::parse(r))
        .map(|r| tr.t(r.message_key()))
        .collect::<Vec<_>>()
        .join("، ")
}

/// The days of the week from the school's first teaching day, every one of them.
fn week_days(actor: &Actor) -> Vec<i16> {
    week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7])
}

/// The facts of a record: kind, title, dates, roles and the reason it ended. No contact, no pay.
pub fn facts(tr: Translator, fmt: &SchoolFormat, row: &StaffRow) -> Vec<Fact> {
    let none = tr.t("staff-detail-none");
    let mut facts = vec![
        Fact {
            label: tr.t("staff-detail-kind"),
            value: tr.t(&format!("staff-kind-{}", row.kind)),
            ltr: false,
        },
        Fact {
            label: tr.t("staff-detail-title"),
            value: row.title.clone().unwrap_or_else(|| none.clone()),
            ltr: false,
        },
        Fact {
            label: tr.t("staff-detail-dates"),
            value: dates_text(tr, fmt, row),
            ltr: false,
        },
        Fact {
            label: tr.t("staff-detail-roles"),
            value: if row.roles.is_empty() {
                tr.t("staff-no-account")
            } else {
                roles_text(tr, &row.roles)
            },
            ltr: false,
        },
    ];
    if let Some(reason) = row.ended_reason.as_ref().filter(|_| row.ends_on.is_some()) {
        facts.push(Fact {
            label: tr.t("staff-detail-ended-reason"),
            value: reason.clone(),
            ltr: false,
        });
    }
    facts
}

/// One assignment of a record, for people.
pub struct AssignmentView {
    pub text: String,
}

pub fn assignment_views(
    tr: Translator,
    fmt: &SchoolFormat,
    detail: &Detail,
) -> Vec<AssignmentView> {
    detail
        .assignments
        .iter()
        .map(|a| {
            let args = Args::new()
                .str("name", a.group_label.clone())
                .str("from", fmt.date(a.starts_on));
            let text = match a.ends_on {
                None => tr.t_args("staff-assignment-open", &args),
                Some(end) => tr.t_args(
                    "staff-assignment-range",
                    &args.str("to", fmt.date(inclusive_end(end))),
                ),
            };
            AssignmentView { text }
        })
        .collect()
}

/// A window of the weekly set, for people: `الأحد 08:00 – 12:00`, in the school's digits.
pub fn window_lines(
    tr: Translator,
    fmt: &SchoolFormat,
    windows: &[Window],
    order: &[i16],
) -> Vec<String> {
    let mut sorted: Vec<&Window> = windows.iter().collect();
    sorted.sort_by_key(|w| {
        (
            order
                .iter()
                .position(|d| *d == w.weekday)
                .unwrap_or(usize::MAX),
            w.start,
        )
    });
    sorted
        .iter()
        .map(|w| {
            format!(
                "{} {}",
                tr.t(&format!("weekday-{}", w.weekday)),
                fmt.digits(&format!(
                    "{}–{}",
                    w.start.format("%H:%M"),
                    w.end.format("%H:%M")
                ))
            )
        })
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
        None => ContactView {
            display: String::new(),
            e164: String::new(),
            verified: false,
            has_number: false,
        },
    })
}

// ---------------------------------------------------------------------------------------------
// The directory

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
        roles: if row.roles.is_empty() {
            tr.t("staff-no-account")
        } else {
            roles_text(tr, &row.roles)
        },
        groups: groups
            .iter()
            .map(|g| g.label.clone())
            .collect::<Vec<_>>()
            .join("، "),
        state,
        chip_kind,
        chip_label,
    }
}

/// The directory as the data table (009 #31, 012 FR-031); the phone list comes from the same rows.
fn table(tr: Translator, rows: Vec<StaffRowView>) -> (Vec<Column>, Vec<TableRow>) {
    let column = |key: &str| Column {
        label: tr.t(key),
        ..Column::default()
    };
    let columns = [
        "ui-col-name",
        "ui-col-role",
        "ui-col-period",
        "ui-col-roles",
        "ui-col-group",
    ]
    .map(column)
    .to_vec();
    let rows = rows
        .into_iter()
        .map(|s| TableRow {
            cells: vec![
                Cell::link(s.name, s.href),
                Cell {
                    sub: s.title,
                    ..Cell::plain(s.kind)
                },
                Cell {
                    chip_kind: s.chip_kind.into(),
                    chip_label: s.chip_label,
                    ..Cell::plain(s.dates)
                },
                Cell::plain(s.roles),
                Cell::plain(if s.groups.is_empty() {
                    tr.t("ui-empty-cell")
                } else {
                    s.groups
                }),
            ],
            testid: "staff-row".into(),
            state: s.state.into(),
            ..TableRow::default()
        })
        .collect();
    (columns, rows)
}

#[derive(Template)]
#[template(path = "office/staff.html")]
#[allow(dead_code)]
struct DirectoryPage {
    /// 012 FR-031: the summary numbers above the list.
    stats: Vec<crate::ui::Stat>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    search_action: String,
    q: String,
    kind: String,
    kinds: Vec<Choice>,
    on: String,
    date_cfg: DateCfg,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    next_href: Option<String>,
}

/// The table body alone: what typing in the search box swaps in.
#[derive(Template)]
#[template(path = "office/staff/_rows.html")]
#[allow(dead_code)]
struct DirectoryRows {
    tr: Translator,
    columns: Vec<Column>,
    table: Vec<TableRow>,
    next_href: Option<String>,
}

async fn directory(
    auth: Auth,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewStaffDirectory)?;
    let actor = &req.actor;
    let directory = directory_of(&auth);
    let title_key = directory_title(directory);
    let tr_title = crate::page::translator_for_actor(actor).t(title_key);
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = directory_path(actor, directory);
    let profile_base = office(actor);

    let q = query
        .get("q")
        .map(|q| q.trim().to_string())
        .unwrap_or_default();
    let kind = query
        .get("kind")
        .filter(|k| StaffKind::parse(k).is_some())
        .cloned()
        .unwrap_or_default();
    let on = query
        .get("on")
        .map(|d| d.trim().to_string())
        .unwrap_or_default();
    let on_date = domain::calendar::parse_date(&on).ok();
    let today = actor.school.today;
    let offset = directory_offset(
        query.get("cursor").map_or("", String::as_str),
        staff::PAGE_SIZE,
    );
    let listed = staff::list(
        &req,
        &db::staff::Query {
            q: Some(q.clone()).filter(|q| !q.is_empty()),
            kind: Some(kind.clone()).filter(|k| !k.is_empty()),
            active_on: on_date,
            directory: Some(directory),
            limit: staff::PAGE_SIZE + 1,
            offset,
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let next_href = (listed.len() as i64 > staff::PAGE_SIZE).then(|| {
        format!(
            "{base}?q={}&kind={}&on={}&cursor={}",
            crate::forms::url_encode(&q),
            crate::forms::url_encode(&kind),
            crate::forms::url_encode(&on),
            offset + staff::PAGE_SIZE
        )
    });
    let rows: Vec<StaffRowView> = listed
        .iter()
        .take(staff::PAGE_SIZE as usize)
        .map(|(row, groups)| row_view(row, groups, &profile_base, tr, &fmt, today))
        .collect();
    let (columns, table) = table(tr, rows);

    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(
            StatusCode::OK,
            &DirectoryRows {
                tr,
                columns,
                table,
                next_href,
            },
            &HeaderMap::new(),
        )?));
    }
    let mut kinds = vec![Choice::new("", tr.t("staff-filter-all-kinds"))];
    kinds.extend(kind_choices(tr));
    let c = db::summaries::staff(&req.tx, today, directory)
        .await
        .map_err(|e| auth.internal(e))?;
    let n = |v: i64| fmt.digits(&v.to_string());
    let stats = crate::ui::stats(
        tr,
        &[
            ("staff-stat-active", n(c[0]), ""),
            ("staff-stat-limited", n(c[1]), ""),
            ("staff-stat-ending", n(c[2]), "late"),
            ("staff-stat-starting", n(c[3]), ""),
        ],
    );
    let page = DirectoryPage {
        stats,
        layout,
        tr,
        shell,
        title: tr.t(title_key),
        actions: if may(actor, Action::ManageStaff) {
            vec![HeaderAction {
                icon: "user-plus".into(),
                label: tr.t(add_label(directory)),
                href: format!("{base}/new"),
            }]
        } else {
            Vec::new()
        },
        back_href: String::new(),
        notice: query
            .get("notice")
            .filter(|n| n.as_str() == "added")
            .map(|_| tr.t("staff-notice-added")),
        search_action: base,
        q,
        kind,
        kinds,
        on,
        date_cfg: date_cfg(actor, tr),
        columns,
        table,
        next_href,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn directory_offset(cursor: &str, batch_size: i64) -> i64 {
    cursor
        .parse()
        .ok()
        .filter(|n| (0..=i64::MAX - batch_size).contains(n))
        .unwrap_or_default()
}

async fn print(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let directory = directory_of(&auth);
    print_directory(auth, &db, directory, &body).await
}

/// The print batch of one staff directory; the web posts the form, the API (018) sends the same
/// fields as a query string.
pub(crate) async fn print_directory(
    auth: Auth,
    db: &Db,
    directory: Directory,
    body: &[u8],
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewStaffDirectory)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let form = Form::parse(body);
    let q = form.text("q");
    let kind = form.text("kind");
    let on = form.text("on");
    let offset = directory_offset(&form.text("cursor"), directory_print::BATCH_SIZE);
    let query = db::staff::Query {
        q: Some(q.trim().to_owned()).filter(|q| !q.is_empty()),
        kind: StaffKind::parse(&kind).map(|k| k.as_str().to_owned()),
        active_on: domain::calendar::parse_date(&on).ok(),
        directory: Some(directory),
        limit: directory_print::BATCH_SIZE + 1,
        offset,
    };
    let listed = db::staff::directory::list(&req.tx, &query, req.actor.school.today)
        .await
        .map_err(|e| auth.internal(e))?;
    let more = listed.len() as i64 > directory_print::BATCH_SIZE;
    let rows = listed
        .iter()
        .take(directory_print::BATCH_SIZE as usize)
        .map(|row| {
            vec![
                row.name(),
                tr.t(&format!("staff-kind-{}", row.kind)),
                row.title.clone().unwrap_or_default(),
                dates_text(tr, &fmt, row),
            ]
        })
        .collect();
    let batch = directory_print::Batch {
        kind: directory.as_str(),
        title_key: directory_title(directory),
        directory: directory_path(&req.actor, directory),
        filters: vec![("q", q), ("kind", kind), ("on", on)],
        next: more.then(|| (offset + directory_print::BATCH_SIZE).to_string()),
        columns: [
            "ui-col-name",
            "staff-kind-label",
            "staff-title-label",
            "ui-col-period",
        ]
        .map(|key| tr.t(key))
        .to_vec(),
        rows,
        cards: None,
    };
    directory_print::prepare(req, &auth, batch).await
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
}

const STAFF_ACCESS_ROLES: [Role; 4] = [
    Role::Director,
    Role::Administrator,
    Role::Teacher,
    Role::FinanceOfficer,
];

async fn build_new(
    req: &Request<'_>,
    auth: &Auth,
    pq: &str,
    typed: Option<&Typed>,
    problem: Option<String>,
) -> Result<NewPage, Problem> {
    let actor = &req.actor;
    let directory = directory_of(auth);
    let title_key = add_label(directory);
    let tr_title = crate::page::translator_for_actor(actor).t(title_key);
    let (tr, layout, shell) = chrome(req, auth, &tr_title).await?;
    let base = directory_path(actor, directory);
    // The people who match the picker's search: anyone of the school may become staff.
    let found = db::persons::list_people(
        &req.tx,
        &db::persons::PeopleQuery {
            audience: db::persons::Audience::All,
            q: Some(pq.to_string()).filter(|q| !q.trim().is_empty()),
            limit: 31,
            ..db::persons::PeopleQuery::default()
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let more = found.len() > 30;
    let mut people = vec![Choice::new("", tr.t("staff-person-new"))];
    people.extend(found.iter().take(30).map(|p| {
        Choice::new(
            p.person_id.to_string(),
            crate::page::display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
        )
    }));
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
        && let Some(person) = db::persons::get_person(&req.tx, id)
            .await
            .map_err(|e| auth.internal(e))?
    {
        people.insert(
            1,
            Choice::new(
                id.to_string(),
                crate::page::display_name(person.name_ar.as_deref(), person.name_latin.as_deref()),
            ),
        );
    }
    let access_roles = if may(actor, Action::ManageInvitations) {
        std::iter::once(Choice::new("", tr.t("staff-add-without-login")))
            .chain(
                STAFF_ACCESS_ROLES.map(|role| Choice::new(role.as_str(), tr.t(role.message_key()))),
            )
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
        more_note: if more {
            tr.t("person-pick-more")
        } else {
            String::new()
        },
        access_roles,
    })
}

async fn new_form(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageStaff)?;
    let pq = query.get("pq").cloned().unwrap_or_default();
    let page = build_new(&req, &auth, &pq, None, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// The last day typed becomes the exclusive end the rules take; anything else goes through as typed.
fn exclusive_text(last: &str) -> String {
    domain::calendar::parse_date(last).map_or_else(
        |_| last.trim().to_string(),
        |d| exclusive_end(d).to_string(),
    )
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
        ends_on: if form.text("ends_on").is_empty() {
            String::new()
        } else {
            exclusive_text(&form.text("ends_on"))
        },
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

fn staff_submission_id(actor: &Actor, submission: Uuid) -> Uuid {
    // A client-supplied key must not address a primary key in another tenant or membership.
    let mut hash = Sha256::new();
    hash.update(b"staff-submission");
    hash.update(actor.school_id.as_bytes());
    hash.update(actor.membership_id.as_bytes());
    hash.update(submission.as_bytes());
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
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
    if !requested.is_empty() {
        allow(auth, &req.actor, Action::ManageInvitations)?;
    }
    let submission = Uuid::parse_str(&form.text("submission_id"))
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    let id = staff_submission_id(&req.actor, submission);
    let known = db::staff::stints::lock_submission(&req, id)
        .await
        .map_err(|e| auth.internal(e))?;
    if known {
        mark("save");
        let notice = if requested.is_empty() {
            "added"
        } else {
            "invite-replayed"
        };
        return Ok(see_other(&back_to(auth, id, notice)));
    }
    let now_ms = (config.now_ms)();
    let attempt = async {
        let role = if requested.is_empty() {
            None
        } else {
            Some(
                Role::parse(&requested)
                    .filter(|role| STAFF_ACCESS_ROLES.contains(role))
                    .ok_or_else(|| {
                        Refused::Invalid(BTreeMap::from([(
                            "access_role",
                            "validation-choice-invalid",
                        )]))
                    })?,
            )
        };
        let staff_form = staff_form_of(
            &form,
            directory_of(auth).teaching() || role == Some(Role::Teacher),
        );
        let row = staff::create(&req, now_ms, id, &staff_form).await?;
        if let Some(role) = role {
            let input = InviteInput {
                person_id: row.person_id,
                role,
                grants: Vec::new(),
                starts_on: None,
                ends_on: None,
            };
            invite(&req, &input, &services.settings.app_origin, now_ms)
                .await
                .map(|sent| (row.person_id, Some(sent)))
                .map_err(|error| {
                    let Some((field, key)) = invite_error_message(&error) else {
                        return Refused::Internal(error.to_string());
                    };
                    let field = match field {
                        "role" => "access_role",
                        "person_id" if staff_form.person_id.is_empty() => "email",
                        "person_id" => "person_id",
                        _ => "access_role",
                    };
                    Refused::Invalid(BTreeMap::from([(field, key)]))
                })
        } else {
            Ok((row.person_id, None))
        }
    }
    .await;
    mark("save");
    let (person_id, sent) = match attempt {
        Ok(sent) => sent,
        Err(Refused::Internal(cause)) => return Err(auth.internal(cause)),
        Err(Refused::NotFound) => return Err(auth.problem(ProblemCode::NotFound)),
        Err(refused) => {
            let rolled_back = req.rollback().await;
            mark("rollback");
            rolled_back.map_err(|e| auth.internal(e))?;
            let response = refuse(
                auth,
                &mut conn,
                refused,
                Back::New,
                Typed {
                    key: String::new(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await;
            mark("redisplay");
            return response;
        }
    };
    if let Some(photo) = photo {
        crate::profile_photos::set(
            &req,
            auth,
            services,
            person_id,
            photo,
            db::profile_photos::Change::StaffCreation,
            now_ms,
        )
        .await?;
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let committed = req.commit().await;
    mark("commit");
    committed.map_err(|e| {
        Problem::new(ProblemCode::Internal, auth.surface, tr)
            .with_cause(e)
            .with_page_body("staff-save-unconfirmed")
    })?;
    let Some(sent) = sent else {
        return Ok(see_other(&back_to(auth, id, "added")));
    };
    let dispatched = dispatch(db, conn, &services.invitations, sent, now_ms).await;
    mark("dispatch");
    match dispatched {
        Ok(record) => {
            let notice = if record.state == InvitationState::Queued {
                "invite-held"
            } else {
                "invite-submitted"
            };
            Ok(see_other(&back_to(auth, id, notice)))
        }
        Err(error) => {
            let mut response = see_other(&back_to(auth, id, "invite-unconfirmed"));
            response
                .extensions_mut()
                .insert(InternalCause(error.to_string()));
            Ok(response)
        }
    }
}

/// `/s/{slug}/{role}/office/staff` of the request's target.
fn base_of(auth: &Auth) -> String {
    match &auth.target {
        Target::Role { slug, role } => {
            school_path(slug, format_args!("/{}/office/staff", role.as_str()))
        }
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
    layout: Layout,
    tr: Translator,
    photo: Option<String>,
    photo_action: String,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    invite_recovery: Option<String>,
    invite_recovery_href: String,
    problem: Option<String>,
    facts: Vec<Fact>,
    manage: bool,
    ended: bool,
    date_cfg: DateCfg,
    kinds: Vec<Choice>,
    change: FormView,
    end: FormView,
    assignments: Vec<AssignmentView>,
    availability_action: String,
    availability_error: String,
    windows: Vec<WindowRowView>,
    window_lines: Vec<String>,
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
}

const SPARE_WINDOW_ROWS: usize = 3;
const MAX_WINDOW_ROWS: usize = 40;

async fn build_detail(
    req: &Request<'_>,
    auth: &Auth,
    id: Uuid,
    view: &View,
) -> Result<DetailPage, Problem> {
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
    let directory = if row.teaching {
        Directory::Teachers
    } else {
        Directory::Employees
    };
    let directory_href = directory_path(actor, directory);
    let shell = shell.at(&directory_href);
    let manage = may(actor, Action::ManageStaff);
    let ended = row.ends_on.is_some_and(|e| e <= today);
    let typed = view.typed.as_ref();
    let order = week_days(actor);

    let change = FormView::new(
        "change",
        format!("{base}/{id}"),
        &[
            ("title", row.title.clone().unwrap_or_default()),
            ("kind", row.kind.clone()),
        ],
    )
    .overlay(typed);
    let end = FormView::new(
        "end",
        format!("{base}/{id}/end"),
        &[("ends_on", String::new()), ("reason", String::new())],
    )
    .overlay(typed);

    // The weekly grid: the saved windows, then spare rows; what was typed over it after a refusal.
    let mut windows: Vec<WindowRowView> = Vec::new();
    let typed_rows = typed
        .filter(|t| t.key == "availability")
        .map(|t| window_rows_of(&t.form));
    let saved: Vec<(String, String, String)> = match &typed_rows {
        Some(rows) => rows
            .iter()
            .map(|r| (r.weekday.clone(), r.start.clone(), r.end.clone()))
            .collect(),
        None => {
            let mut sorted = detail.availability.clone();
            sorted.sort_by_key(|w| {
                (
                    order
                        .iter()
                        .position(|d| *d == w.weekday)
                        .unwrap_or(usize::MAX),
                    w.start,
                )
            });
            sorted
                .iter()
                .map(|w| {
                    (
                        w.weekday.to_string(),
                        w.start.format("%H:%M").to_string(),
                        w.end.format("%H:%M").to_string(),
                    )
                })
                .collect()
        }
    };
    for (i, (day, from, to)) in saved
        .into_iter()
        .chain(std::iter::repeat_n(
            (String::new(), String::new(), String::new()),
            SPARE_WINDOW_ROWS,
        ))
        .enumerate()
    {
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
    day_choices.extend(
        order
            .iter()
            .map(|d| Choice::new(d.to_string(), tr.t(&format!("weekday-{d}")))),
    );

    let contact = contact_view(&detail, actor);
    let contact_form = contact
        .as_ref()
        .filter(|_| manage && may(actor, Action::ChangeContactNumber))
        .map(|c| ContactForm {
            form: FormView::new(
                "contact",
                format!("{base}/{id}/contact"),
                &[("phone", String::new()), ("reason", String::new())],
            )
            .overlay(typed),
            asks_reason: c.has_number,
        });

    Ok(DetailPage {
        layout,
        tr,
        photo: crate::profile_photos::photo_url(
            req,
            crate::profile_photos::Subject::Staff(id),
            row.person_id,
        )
        .await
        .map_err(|e| auth.internal(e))?,
        photo_action: crate::profile_photos::photo_path(
            actor,
            crate::profile_photos::Subject::Staff(id),
        ),
        shell,
        title: row.name(),
        // 019 FR-001: a teacher's week (teacher of record, cover marked), from their page.
        no_actions: if row.teaching && may(actor, Action::ViewSchedule) {
            vec![HeaderAction {
                href: format!("{base}/{id}/timetable"),
                icon: "calendar".into(),
                label: tr.t("subject-timetable-action"),
            }]
        } else {
            Vec::new()
        },
        back_href: directory_href,
        notice: view.notice.clone(),
        invite_recovery: view.invite_recovery.clone(),
        invite_recovery_href: if view.invite_recovery.is_some()
            && may(actor, Action::ManagePeople)
            && may(actor, Action::ManageInvitations)
        {
            format!(
                "{}/{}/edit",
                crate::web::admin::people::people_path(actor),
                row.person_id
            )
        } else {
            String::new()
        },
        problem: view.problem.clone(),
        facts: facts(tr, &fmt, row),
        manage,
        ended,
        date_cfg: date_cfg(actor, tr),
        kinds: kind_choices(tr),
        change,
        end,
        assignments: assignment_views(tr, &fmt, &detail),
        availability_action: format!("{base}/{id}/availability"),
        availability_error: typed
            .filter(|t| t.key == "availability")
            .map(|t| t.errors.get("windows").cloned().unwrap_or_default())
            .unwrap_or_default(),
        windows,
        window_lines: window_lines(tr, &fmt, &detail.availability, &order),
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
        "contact" => Some(tr.t("staff-notice-contact")),
        _ => None,
    }
}

fn id_of(params: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    params
        .get("id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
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
    let view = View {
        notice: notice_text(tr, &query),
        invite_recovery,
        ..View::default()
    };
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
async fn refuse(
    auth: &Auth,
    conn: &mut Lease,
    refused: Refused,
    back: Back,
    mut typed: Typed,
) -> Result<Response, Problem> {
    let (status, errors, banner): (
        StatusCode,
        BTreeMap<&'static str, &'static str>,
        Option<&'static str>,
    ) = match refused {
        Refused::NotFound => return Err(auth.problem(ProblemCode::NotFound)),
        Refused::Internal(cause) => return Err(auth.internal(cause)),
        Refused::Invalid(errors) => (StatusCode::UNPROCESSABLE_ENTITY, errors, None),
        Refused::Code { code, field } => {
            let mut errors = BTreeMap::new();
            if let Some(field) = field {
                errors.insert(field, code.title_key());
            }
            (
                code.status(),
                errors,
                field.is_none().then(|| code.title_key()),
            )
        }
    };
    let req = auth.begin(conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    typed.errors = errors
        .iter()
        .map(|(field, key)| ((*field).to_string(), tr.t(key)))
        .collect();
    let problem = Some(tr.t(banner.unwrap_or("problem-validation-failed")));
    let response = match back {
        Back::New => {
            let pq = typed.form.text("pq");
            let page = build_new(&req, auth, &pq, Some(&typed), problem).await?;
            render(status, &page, &HeaderMap::new())?
        }
        Back::Detail(id) => {
            let view = View {
                problem,
                typed: Some(typed),
                ..View::default()
            };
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
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = id_of(&params, &auth)?;
    begin!(auth, db, conn, req, Action::ManageStaff);
    let all = Form::parse(&body);
    let form = all.scoped("change_");
    let input = UpdateForm {
        title: Some(form.text("title")),
        kind: Some(form.text("kind")),
        ..UpdateForm::default()
    };
    match staff::update(&req, id, &input).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "saved")))
        }
        Err(refused) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                refused,
                Back::Detail(id),
                Typed {
                    key: "change".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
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
    let input = EndForm {
        ends_on: exclusive_text(&form.text("ends_on")),
        reason: form.text("reason"),
    };
    match staff::end(&req, id, &input).await {
        Ok(ended) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!(
                "{}&n={}",
                back_to(&auth, id, "ended"),
                ended.future_sessions_needing_teacher
            )))
        }
        Err(refused) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                refused,
                Back::Detail(id),
                Typed {
                    key: "end".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
        }
    }
}

/// The rows of the availability grid as typed (`win-{i}_day`, `win-{i}_from`, `win-{i}_to`).
fn window_rows_of(form: &Form) -> Vec<WindowInput> {
    (0..MAX_WINDOW_ROWS)
        .map(|i| WindowInput {
            weekday: form.text(&format!("win-{i}_day")),
            start: form.text(&format!("win-{i}_from")),
            end: form.text(&format!("win-{i}_to")),
        })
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
            drop(req);
            refuse(
                &auth,
                &mut conn,
                refused,
                Back::Detail(id),
                Typed {
                    key: "availability".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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
        Some(e164) => staff::set_contact(
            &req,
            id,
            &e164,
            &form.text("reason"),
            uuid_v7((config.now_ms)()),
        )
        .await
        .map(|_| ()),
        None => Err(Refused::Invalid(BTreeMap::from([(
            "phone",
            "problem-phone-invalid",
        )]))),
    };
    match outcome {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&back_to(&auth, id, "contact")))
        }
        Err(refused) => {
            drop(req);
            refuse(
                &auth,
                &mut conn,
                refused,
                Back::Detail(id),
                Typed {
                    key: "contact".into(),
                    form,
                    errors: BTreeMap::new(),
                },
            )
            .await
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
        let view = FormView::new(
            "end",
            "/x".into(),
            &[("reason", String::new()), ("ends_on", "2027-01-01".into())],
        );
        assert_eq!(view.name("reason"), "end_reason");
        assert_eq!(FormView::new("", "/x".into(), &[]).name("kind"), "kind");
        let typed = Typed {
            key: "end".into(),
            form: Form::parse(b"reason=moved&ends_on=2027-02-02"),
            errors: BTreeMap::from([("reason".to_string(), "too short".to_string())]),
        };
        let shown = view.clone().overlay(Some(&typed));
        assert_eq!(
            (shown.v("reason"), shown.v("ends_on"), shown.e("reason")),
            ("moved".into(), "2027-02-02".into(), "too short".into())
        );
        // Another form of the page is untouched.
        let other = FormView::new("change", "/y".into(), &[("title", "saved".into())])
            .overlay(Some(&typed));
        assert_eq!(
            (other.v("title"), other.e("reason")),
            ("saved".to_string(), String::new())
        );
    }

    #[test]
    fn the_grid_reads_its_rows_by_index_and_skips_nothing_itself() {
        let form = Form::parse(b"win-0_day=7&win-0_from=08:00&win-0_to=12:00&win-2_day=1&win-2_from=13:00&win-2_to=17:00");
        let rows = window_rows_of(&form);
        assert_eq!(rows.len(), MAX_WINDOW_ROWS);
        assert_eq!(rows[0].weekday, "7");
        assert!(
            rows[1].is_blank(),
            "a missing index is a blank row, skipped by the rules"
        );
        assert_eq!(rows[2].end, "17:00");
    }
}
