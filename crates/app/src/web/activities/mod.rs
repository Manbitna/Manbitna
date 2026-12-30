//! School activities (feature 047): the direction's pages, and the printed list the API shares.
//! Reads and writes are `db::activities`; the rules are `domain::activities`.

use std::collections::{HashMap, HashSet};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::activities::{self, Activity, Choices, GroupKind, NewAnswer, People, Pupil, Refusal, Supervisor};
use db::context::{Actor, Request};
use domain::Action;
use domain::activities::{self as rules, Answer, Channel, State as Stage, SupervisorKind, View};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action as DvAction, Bulk, DataView, ListDef, ListState, Row, RowActions};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::{Cell, Detail, HeaderAction, Tab};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::directory_print::{self, Part, Table};
use crate::web::listing;
use crate::web::students::common::{allow, chrome, date_cfg};
use crate::web::{no_store, render, see_other};

pub mod family;
pub mod supervisor;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/office/activities";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/print"), post(print_activities))
        .route(&format!("{base}/new"), get(new_form))
        .route(&format!("{base}/pick/{{what}}"), post(pick))
        .route(&format!("{base}/{{id}}"), get(show).post(update))
        .route(&format!("{base}/{{id}}/edit"), get(edit_form))
        .route(&format!("{base}/{{id}}/publish"), post(publish))
        .route(&format!("{base}/{{id}}/invite"), post(invite))
        .route(&format!("{base}/{{id}}/remind"), post(remind))
        .merge(family::routes())
        .merge(supervisor::routes())
        .route(&format!("{base}/{{id}}/ask"), post(ask))
        .route(&format!("{base}/{{id}}/next"), get(next_form).post(next))
        .route(&format!("{base}/{{id}}/groups"), post(add_group))
        .route(&format!("{base}/{{id}}/supervisors/{{supervisor}}/reply"), post(record_reply))
        .route(&format!("{base}/{{id}}/discard"), post(discard))
        .route(&format!("{base}/{{id}}/cancel"), post(cancel))
        .route(&format!("{base}/{{id}}/print"), post(print))
        .route(&format!("{base}/{{id}}/students/{{student}}/answer"), get(answer_form).post(answer))
}

fn base(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/office/activities", actor.role.as_str()))
}

/// What the pages and the API do with a refusal that has no field to show it on.
pub(crate) fn problem(auth: &Auth, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::NotDraft => auth.problem(ProblemCode::NotADraft),
        Refusal::Closed => auth.problem(ProblemCode::StaleRevision),
        Refusal::ChatOff => auth.problem(ProblemCode::ValidationFailed),
        Refusal::NoStudents | Refusal::DayPassed | Refusal::Reason | Refusal::Supervisor | Refusal::Guardian | Refusal::Send => auth.problem(ProblemCode::ValidationFailed),
        Refusal::Db(e) => auth.internal(e),
    }
}

/// The field and message of a refusal the person can put right.
pub(crate) fn field_of(refusal: &Refusal) -> Option<(&'static str, &'static str)> {
    match refusal {
        Refusal::NoStudents => Some(("students", "activities-error-students")),
        Refusal::DayPassed => Some(("day", "activities-error-day")),
        Refusal::Supervisor => Some(("supervisors", "activities-error-supervisor")),
        Refusal::Guardian => Some(("guardian", "activities-error-guardian")),
        Refusal::ChatOff => Some(("kind", "activities-group-chat-off")),
        Refusal::Reason => Some(("reason", "activities-error-reason")),
        _ => None,
    }
}

pub(crate) fn kind_word(tr: Translator, kind: SupervisorKind) -> String {
    tr.t(match kind {
        SupervisorKind::Teacher => "activities-kind-teacher",
        SupervisorKind::Staff => "activities-kind-staff",
        SupervisorKind::Guardian => "activities-kind-guardian",
    })
}

/// «09:00–12:00» in the school's digits.
pub(crate) fn times(fmt: &SchoolFormat, a: &Activity) -> String {
    fmt.time_range(a.starts, a.ends)
}

/// The invitation's text in the school's language, which every guardian shares (005 stores one body).
/// Its first line is the title of the family's card; no pupil is named.
pub(crate) fn invitation_body(actor: &Actor, a: &Activity) -> String {
    let tr = crate::presence::school_translator(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut lines = vec![
        tr.t_args("activities-invitation-title", &Args::new().str("name", a.name.clone())),
        tr.t_args("activities-invitation-place", &Args::new().str("place", a.place.clone())),
        format!("{} · {}", fmt.date(a.day), times(&fmt, a)),
    ];
    lines.extend(a.bring.clone().map(|v| tr.t_args("activities-invitation-bring", &Args::new().str("bring", v))));
    lines.extend(a.reply_by.map(|by| tr.t_args("activities-invitation-reply-before", &Args::new().str("day", fmt.date(by)))));
    lines.extend(a.description.clone());
    lines.join("\n")
}

/// Invites every pupil not invited yet. The web page, the API and MCP share it; the caller commits
/// and then announces the alerts.
pub(crate) async fn send_invitations(req: &Request<'_>, id: Uuid, now_ms: u64) -> Result<activities::Sent, Refusal> {
    let a = activities::get(req, id).await?;
    activities::invite(req, id, &invitation_body(&req.actor, &a), uuid_v7(now_ms)).await
}

/// «مشرفو النشاط …» / «أسر نشاط …», in the school language.
pub(crate) fn group_name(actor: &Actor, kind: GroupKind, activity: &str) -> String {
    let key = match kind {
        GroupKind::Supervisors => "activities-group-supervisors-name",
        GroupKind::Families => "activities-group-families-name",
    };
    crate::presence::school_translator(actor).t_args(key, &Args::new().str("name", activity.to_string()))
}

/// What the person left ticked on the next-steps step.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NextChoices {
    pub invite: bool,
    pub ask: bool,
    pub supervisors_group: bool,
    pub families_group: bool,
}

/// Runs the ticked steps (FR-019). Each one skips what is already done, so a second run with the
/// same choices sends and creates nothing. The caller commits and then announces the alerts.
pub(crate) async fn run_next(req: &Request<'_>, id: Uuid, choices: NextChoices, now_ms: u64) -> Result<activities::Sent, Refusal> {
    let mut done = activities::Sent::default();
    if choices.invite {
        done = send_invitations(req, id, now_ms).await?;
    }
    if choices.ask {
        done.intents.extend(activities::ask(req, id).await?.intents);
    }
    let a = activities::get(req, id).await?;
    for (wanted, kind) in [(choices.supervisors_group, GroupKind::Supervisors), (choices.families_group, GroupKind::Families)] {
        if wanted {
            activities::create_group(req, id, kind, &group_name(&req.actor, kind, &a.name), uuid_v7(now_ms)).await?;
        }
    }
    Ok(done)
}

/// The list to print (FR-016): no notes, numbers only with the contact permission (checked by
/// `db::activities::pupils`), and the supervisors who confirmed.
fn table(tr: Translator, fmt: &SchoolFormat, a: &Activity, pupils: &[Pupil], supervisors: &[Supervisor], invited: bool, phones: bool) -> Table {
    let listed = pupils.iter().filter(|p| invited || rules::participant(false, a.consent_required, p.answer));
    let box_ = "☐".to_string();
    let rows: Vec<Vec<String>> = listed
        .map(|p| {
            let mut row = vec![p.name.clone(), fmt.date(p.born), p.groups.clone(), box_.clone(), box_.clone()];
            if phones {
                let numbers: Vec<String> = p
                    .guardians
                    .iter()
                    .filter_map(|g| g.phone.as_ref().map(|n| format!("{} {}", g.name, fmt.digits(n))))
                    .collect();
                row.push(numbers.join("، "));
            }
            row
        })
        .collect();
    let mut columns: Vec<String> =
        ["ui-col-name", "students-field-dob", "activities-col-group", "activities-col-departure", "activities-col-return"].map(|k| tr.t(k)).to_vec();
    if phones {
        columns.push(tr.t("activities-col-phones"));
    }
    let confirmed = supervisors.iter().filter(|s| s.accepted == Some(true)).map(|s| vec![s.name.clone(), kind_word(tr, s.kind)]).collect();
    Table {
        kind: "activity-list",
        title_key: "activities-print-title",
        title: String::new(),
        chips: vec![a.name.clone(), a.place.clone(), fmt.date(a.day), times(fmt, a)],
        columns,
        numeric: Vec::new(),
        days: Vec::new(),
        rows,
        total: Vec::new(),
        heading: tr.t(if invited { "activities-print-invited" } else { "activities-print-participants" }),
        more: vec![Part {
            heading: tr.t("activities-print-supervisors"),
            columns: ["ui-col-name", "activities-col-kind"].map(|k| tr.t(k)).to_vec(),
            numeric: Vec::new(),
            rows: confirmed,
            total: Vec::new(),
        }],
        filters: Default::default(),
        selected: false,
        truncated: false,
        for_family: false,
    }
}

/// The PDF of one activity's list. The print is kept in its history only when the document exists.
pub(crate) async fn print_list(req: Request<'_>, auth: &Auth, services: &Services, id: Uuid, invited: bool, phones: bool, pick: &Printed) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let phones = phones && req.actor.permissions.contains(&domain::Permission::ContactVisibility);
    let a = activities::get(&req, id).await.map_err(|r| problem(auth, r))?;
    let mut pupils = activities::pupils(&req, id, phones).await.map_err(|r| problem(auth, r))?;
    let q = arabic::normalise(&pick.q);
    pupils.retain(|p| in_view(&pick.view, p) && (q.is_empty() || arabic::normalise(&p.name).contains(&q)) && listing::chosen(pick.ids.as_deref(), p.student_id));
    let supervisors = activities::supervisors(&req, id).await.map_err(|r| problem(auth, r))?;
    crate::pdf::mark(&req).await.map_err(|e| auth.internal(e))?;
    activities::printed(&req, id, phones).await.map_err(|r| problem(auth, r))?;
    let head = crate::pdf::head(&req, services).await;
    let mut document = table(tr, &fmt, &a, &pupils, &supervisors, invited, phones);
    match pick.view.as_str() {
        "agreed" => document.heading = tr.t("activities-print-participants"),
        "declined" => document.heading = tr.t("activities-answer-declined"),
        "unanswered" => document.heading = tr.t("activities-answer-none"),
        _ => {}
    }
    if !pick.q.is_empty() {
        document.chips.push(pick.q.clone());
    }
    let html = directory_print::document(head, tr, |n| fmt.digits(n), document)
        .map_err(|e: askama::Error| auth.internal(e))?;
    let bytes = match crate::pdf::render(&req, services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => {
            crate::pdf::undo(&req).await.map_err(|e| auth.internal(e))?;
            return Err(crate::pdf::refuse(auth, req, error).await);
        }
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(crate::pdf::file(bytes, "activity-list"))
}

/// Opens the request and checks `ManageActivities` (FR-001): any other role is refused.
macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, Action::ManageActivities)?;
    };
}

/// A page's «not found»: a refusal never says that something exists.
fn hidden(auth: &Auth, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::Forbidden | Refusal::NotDraft => auth.problem(ProblemCode::NotFound),
        other => problem(auth, other),
    }
}

fn state_chip(tr: Translator, a: &Activity, today: NaiveDate) -> (&'static str, String) {
    let (kind, key) = match rules::state_word(a.state, a.day, today) {
        "draft" => ("neutral", "activities-state-draft"),
        "past" => ("neutral", "activities-state-past"),
        "cancelled" => ("absent", "activities-state-cancelled"),
        _ if a.unanswered() > 0 => ("late", "activities-state-waiting"),
        _ => ("present", "activities-state-published"),
    };
    (kind, tr.t(key))
}

fn confirmed(tr: Translator, fmt: &SchoolFormat, a: &Activity) -> String {
    match (a.state, a.consent_required) {
        (Stage::Draft, _) => "–".to_string(),
        (_, false) => tr.t("activities-not-asked"),
        _ => tr.t_args("activities-confirmed-of", &Args::new().str("agreed", fmt.digits(&a.agreed.to_string())).str("total", fmt.digits(&a.invited.to_string()))),
    }
}

// ---------------------------------------------------------------------------------------------
// The list (046)

const VIEWS: [&str; 3] = ["upcoming", "drafts", "past"];

#[derive(Template)]
#[template(path = "activities/list.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    notice: Option<String>,
    list: DataView,
}

fn list_state<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> ListState {
    ListState::parse(ListDef { views: &VIEWS, filters: &[], aliases: &[] }, pairs)
}

async fn listing_of(req: &Request<'_>, auth: &Auth, tr: Translator, state: &ListState) -> Result<listing::Listing, Problem> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(&req.actor);
    let today = req.actor.school.today;
    let q = arabic::normalise(&state.q);
    let all = activities::list(req).await.map_err(|r| hidden(auth, r))?;
    let found: Vec<&Activity> = all
        .iter()
        .filter(|a| q.is_empty() || arabic::normalise(&format!("{} {}", a.name, a.place)).contains(&q))
        .collect();
    let count = |view: View| found.iter().filter(|a| rules::view(a.state, a.day, today) == Some(view)).count() as i64;
    let views = vec![
        ("upcoming", tr.t("activities-view-upcoming"), count(View::Upcoming)),
        ("drafts", tr.t("activities-view-drafts"), count(View::Drafts)),
        ("past", tr.t("activities-view-past"), count(View::Past)),
    ];
    let view = View::parse(&state.view).unwrap_or(View::Upcoming);
    let mut shown: Vec<&Activity> = found.into_iter().filter(|a| rules::view(a.state, a.day, today) == Some(view)).collect();
    // The newest past one first.
    if view == View::Past {
        shown.reverse();
    }
    let rows = shown
        .into_iter()
        .map(|a| {
            let href = format!("{base}/{}", a.id);
            let (chip_kind, chip_label) = state_chip(tr, a, today);
            Row {
                id: a.id.to_string(),
                name: a.name.clone(),
                href: href.clone(),
                second: format!("{} · {}", fmt.day_month(a.day), a.place),
                cells: vec![
                    Cell::plain(a.name.clone()),
                    // The full date, both calendars, is on the page the row opens.
                    Cell::plain(fmt.day_month(a.day)),
                    Cell::plain(a.place.clone()),
                    Cell::plain(fmt.digits(&a.invited.to_string())),
                    Cell::plain(confirmed(tr, &fmt, a)),
                    Cell::chip(chip_kind, chip_label),
                ],
                actions: RowActions { button: None, items: vec![DvAction::link("chevron-right", tr.t("activities-open"), href)] },
                ..Default::default()
            }
        })
        .collect();
    let mut place = listing::column(tr, "place", "activities-place", 18);
    place.optional = true;
    let mut state_column = listing::column(tr, "state", "activities-col-state", 16);
    state_column.trail = true;
    Ok(listing::Listing {
        id: "activities",
        title_key: "activities-title",
        base,
        search: Some(tr.t("activities-search")),
        views,
        filters: Vec::new(),
        columns: vec![
            listing::column(tr, "name", "activities-col-activity", 26),
            listing::column(tr, "day", "activities-day", 18),
            place,
            listing::column(tr, "students", "activities-col-students", 10),
            listing::column(tr, "confirmed", "activities-col-confirmed", 14),
            state_column,
        ],
        rows,
        paged: None,
        empty: tr.t("activities-empty"),
        bulk: Vec::new(),
    })
}

async fn list(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = list_state(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let found = listing_of(&req, &auth, tr, &state).await?;
    let view = listing::view_of(found, tr, &fmt, &state);
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(no_store(render(StatusCode::OK, &crate::data_view::Fragment { v: view }, &headers)?));
    }
    let title = tr.t("activities-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let page = ListPage {
        layout,
        tr,
        shell,
        title,
        actions: vec![HeaderAction { icon: "plus".into(), label: tr.t("activities-new"), href: format!("{}/new", base(&req.actor)) }],
        notice: (query.get("notice").map(String::as_str) == Some("discarded")).then(|| tr.t("activities-notice-discarded")),
        list: view,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn print_activities(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    print_listed(req, &auth, &services, &Form::parse(&body)).await
}

/// The list as printed, for the page and the apps.
pub(crate) async fn print_listed(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let state = list_state(listing::posted(form));
    let found = listing_of(&req, auth, tr, &state).await?;
    listing::print_listing(found, req, auth, services, tr, &state, form).await
}

// ---------------------------------------------------------------------------------------------
// The form

/// What the form holds, shown back after a refusal.
#[derive(Default)]
struct Values {
    client_id: String,
    name: String,
    place: String,
    day: String,
    starts: String,
    ends: String,
    description: String,
    bring: String,
    consent_required: bool,
    reply_by: String,
    groups: HashSet<Uuid>,
    students: HashSet<Uuid>,
    supervisors: HashSet<Uuid>,
}

fn ids(form: &Form, name: &str) -> HashSet<Uuid> {
    form.all(name).iter().filter_map(|v| v.parse().ok()).collect()
}

impl Values {
    fn of(form: &Form) -> Values {
        Values {
            client_id: form.text("client_id"),
            name: form.text("name"),
            place: form.text("place"),
            day: form.text("day"),
            starts: form.text("starts"),
            ends: form.text("ends"),
            description: form.text("description"),
            bring: form.text("bring"),
            consent_required: form.text("consent_required") == "1",
            reply_by: form.text("reply_by"),
            groups: ids(form, "group"),
            students: ids(form, "student"),
            supervisors: ids(form, "supervisor"),
        }
    }

    fn check(&self, today: NaiveDate) -> Result<rules::Details, rules::Errors> {
        rules::check(
            &rules::Raw {
                name: self.name.clone(),
                place: self.place.clone(),
                day: self.day.clone(),
                starts: self.starts.clone(),
                ends: self.ends.clone(),
                description: self.description.clone(),
                bring: self.bring.clone(),
                consent_required: self.consent_required,
                reply_by: self.reply_by.clone(),
            },
            today,
        )
    }

    fn people(&self) -> People {
        People {
            group_ids: self.groups.iter().copied().collect(),
            student_ids: self.students.iter().copied().collect(),
            supervisor_ids: self.supervisors.iter().copied().collect(),
        }
    }
}

struct Pick {
    value: String,
    label: String,
    checked: bool,
}

/// One searchable list of checkboxes: what is chosen stays listed whatever the search says.
struct Picker {
    name: &'static str,
    search: &'static str,
    label: String,
    url: String,
    options: Vec<Pick>,
}

impl Picker {
    fn of<'a>(base: &str, name: &'static str, search: &'static str, label: String, all: impl Iterator<Item = (Uuid, String, &'a str)>, chosen: &HashSet<Uuid>, q: &str) -> Picker {
        let q = arabic::normalise(q);
        let mut options: Vec<Pick> = all
            .filter_map(|(id, text, name_only)| {
                let checked = chosen.contains(&id);
                (checked || q.is_empty() || arabic::normalise(name_only).contains(&q)).then(|| Pick { value: id.to_string(), label: text, checked })
            })
            .collect();
        // Chosen first; the order of the names otherwise.
        options.sort_by_key(|o| !o.checked);
        Picker { name, search, label, url: format!("{base}/pick/{name}"), options }
    }
}

fn joined(name: &str, detail: &str) -> String {
    if detail.is_empty() { name.to_string() } else { format!("{name} · {detail}") }
}

fn student_picker(tr: Translator, base: &str, choices: &Choices, chosen: &HashSet<Uuid>, q: &str) -> Picker {
    let all = choices.students.iter().map(|s| (s.id, joined(&s.name, &s.groups), s.name.as_str()));
    Picker::of(base, "student", "q_student", tr.t("activities-search-students"), all, chosen, q)
}

fn supervisor_picker(tr: Translator, base: &str, choices: &Choices, chosen: &HashSet<Uuid>, q: &str) -> Picker {
    let all = choices.supervisors.iter().map(|c| (c.person_id, joined(&c.name, &kind_word(tr, c.kind)), c.name.as_str()));
    Picker::of(base, "supervisor", "q_supervisor", tr.t("activities-search-supervisors"), all, chosen, q)
}

#[derive(Template)]
#[template(path = "activities/_pick.html")]
struct PickFragment {
    p: Picker,
}

/// The htmx search of a picker. Writes nothing.
async fn pick(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Path((_, _, what)): Path<(String, String, String)>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let tr = translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let choices = activities::choices(&req).await.map_err(|r| hidden(&auth, r))?;
    let base = base(&req.actor);
    let p = match what.as_str() {
        "student" => student_picker(tr, &base, &choices, &ids(&form, "student"), &form.text("q_student")),
        "supervisor" => supervisor_picker(tr, &base, &choices, &ids(&form, "supervisor"), &form.text("q_supervisor")),
        _ => return Err(auth.problem(ProblemCode::NotFound)),
    };
    Ok(no_store(render(StatusCode::OK, &PickFragment { p }, &headers)?))
}

#[derive(Template)]
#[template(path = "activities/form.html")]
#[allow(dead_code)]
struct FormPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    form: Values,
    date_cfg: DateCfg,
    groups: Vec<Pick>,
    students: Picker,
    supervisors: Picker,
    errors: HashMap<&'static str, String>,
    /// Editing what is already published: no draft buttons.
    published: bool,
}

async fn form_page(req: &Request<'_>, auth: &Auth, form: Values, errors: rules::Errors, id: Option<Uuid>, published: bool, status: StatusCode) -> Result<Response, Problem> {
    let title = translator_for_actor(&req.actor).t(if id.is_some() { "activities-edit" } else { "activities-new" });
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = base(&req.actor);
    let choices = activities::choices(req).await.map_err(|r| hidden(auth, r))?;
    let groups = choices
        .groups
        .iter()
        .map(|g| Pick { value: g.id.to_string(), label: joined(&g.label, &fmt.digits(&g.students.to_string())), checked: form.groups.contains(&g.id) })
        .collect();
    let target = id.map_or_else(|| base.clone(), |id| format!("{base}/{id}"));
    let page = FormPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: target.clone(),
        action: target,
        date_cfg: date_cfg(&req.actor, tr),
        groups,
        students: student_picker(tr, &base, &choices, &form.students, ""),
        supervisors: supervisor_picker(tr, &base, &choices, &form.supervisors, ""),
        errors: errors.into_iter().map(|(field, key)| (field, tr.t(key))).collect(),
        form,
        published,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn new_form(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Values { client_id: uuid_v7((config.now_ms)()).to_string(), consent_required: true, ..Values::default() };
    form_page(&req, &auth, form, Default::default(), None, false, StatusCode::OK).await
}

async fn edit_form(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    stored_form(&req, &auth, id, Default::default(), StatusCode::OK).await
}

/// Whether the activity can still be changed: published and its day not gone by.
fn open(actor: &Actor, a: &Activity) -> bool {
    a.state == Stage::Published && a.day >= actor.school.today
}

/// The form of a stored activity, with what still stops a draft from being published.
async fn stored_form(req: &Request<'_>, auth: &Auth, id: Uuid, errors: rules::Errors, status: StatusCode) -> Result<Response, Problem> {
    let a = activities::get(req, id).await.map_err(|r| hidden(auth, r))?;
    let published = open(&req.actor, &a);
    if a.state != Stage::Draft && !published {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let pupils = activities::pupils(req, id, false).await.map_err(|r| hidden(auth, r))?;
    let supervisors = activities::supervisors(req, id).await.map_err(|r| hidden(auth, r))?;
    let form = Values {
        client_id: id.to_string(),
        name: a.name,
        place: a.place,
        day: a.day.to_string(),
        starts: a.starts.format("%H:%M").to_string(),
        ends: a.ends.format("%H:%M").to_string(),
        description: a.description.unwrap_or_default(),
        bring: a.bring.unwrap_or_default(),
        consent_required: a.consent_required,
        reply_by: a.reply_by.map(|d| d.to_string()).unwrap_or_default(),
        // The invited list is kept as pupils: a class chosen earlier does not add its newcomers.
        groups: HashSet::new(),
        students: pupils.iter().map(|p| p.student_id).collect(),
        supervisors: supervisors.iter().map(|s| s.person_id).collect(),
    };
    form_page(req, auth, form, errors, Some(id), published, status).await
}

/// Saves the form: a new draft, or changes to a draft or a published activity. A draft is published
/// when the person asked to.
async fn save(auth: Auth, db: Db, config: Config, queue: Option<EventsQueue>, existing: Option<Uuid>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Form::parse(&body);
    let values = Values::of(&form);
    let published = match existing {
        Some(id) => open(&req.actor, &activities::get(&req, id).await.map_err(|r| hidden(&auth, r))?),
        None => false,
    };
    let publish = !published && form.text("intent") == "publish";
    let details = match values.check(req.actor.school.today) {
        Ok(details) => details,
        Err(errors) => return form_page(&req, &auth, values, errors, existing, published, StatusCode::UNPROCESSABLE_ENTITY).await,
    };
    let now_ms = (config.now_ms)();
    let id = existing.or_else(|| values.client_id.parse().ok()).unwrap_or_else(|| uuid_v7(now_ms));
    let saved = match existing {
        Some(id) => activities::update(&req, id, &details, &values.people(), uuid_v7(now_ms), |a| invitation_body(&req.actor, a)).await,
        None => activities::create(&req, id, &details, &values.people()).await.map(|()| activities::Sent::default()),
    };
    let saved = match saved {
        Ok(sent) if publish => activities::publish(&req, id).await.map(|()| sent),
        other => other,
    };
    let sent = match saved {
        Ok(sent) => sent,
        Err(refusal) => {
            let Some(field) = field_of(&refusal) else { return Err(hidden(&auth, refusal)) };
            // Nothing of the refused save is kept.
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            return form_page(&req, &auth, values, rules::Errors::from([field]), existing, published, StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    };
    let to = match () {
        () if publish => format!("{}/{id}/next", base(&req.actor)),
        () if sent.count > 0 => format!("{}/{id}?notice=reasked&count={}", base(&req.actor), sent.count),
        () if published => format!("{}/{id}?notice=changed", base(&req.actor)),
        () => format!("{}/{id}?notice=saved", base(&req.actor)),
    };
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref(), school, sent.intents).await;
    Ok(see_other(&to))
}

async fn add(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, body: Bytes) -> Result<Response, Problem> {
    save(auth, db, config, queue.map(|q| q.0), None, body).await
}

async fn update(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    save(auth, db, config, queue.map(|q| q.0), Some(id), body).await
}

async fn cancel(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let sent = activities::cancel(&req, id, &Form::parse(&body).text("reason")).await.map_err(|r| hidden(&auth, r))?;
    let school = req.actor.school_id;
    let to = format!("{}/{id}?notice=cancelled", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
    Ok(see_other(&to))
}

// ---------------------------------------------------------------------------------------------
// One activity

struct SupervisorLine {
    id: Uuid,
    client_id: Uuid,
    /// The office may record this reply: the other of what stands, both when nothing does.
    accept: bool,
    decline: bool,
    name: String,
    detail: String,
    chip_kind: &'static str,
    chip_label: String,
    write: Option<(String, String)>,
}

#[derive(Template)]
#[template(path = "activities/show.html")]
#[allow(dead_code)]
struct ShowPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subtitle: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    notice: Option<String>,
    draft: bool,
    /// Published and not over: it can still be changed or cancelled.
    open: bool,
    cancelled: Option<String>,
    tabs: Vec<Tab>,
    tab: &'static str,
    students: Option<DataView>,
    supervisors: Vec<SupervisorLine>,
    cover_href: String,
    clashing: bool,
    facts: Vec<Detail>,
    can_invite: bool,
    can_remind: bool,
    remind_effect: String,
    can_ask: bool,
    groups: Vec<GroupLine>,
    /// The groups still to create, by kind.
    can_create: Vec<(&'static str, String)>,
    chat_off: bool,
}

struct GroupLine {
    title: String,
    members: String,
    href: String,
}

const ANSWER_VIEWS: [&str; 4] = ["all", "agreed", "declined", "unanswered"];

fn answer_chip(tr: Translator, a: &Activity, answer: Option<Answer>) -> (&'static str, String) {
    let (kind, key) = match answer {
        _ if !a.consent_required => ("neutral", "activities-not-asked"),
        Some(Answer::Agree) => ("present", "activities-answer-agreed"),
        Some(Answer::Decline) => ("absent", "activities-answer-declined"),
        None => ("unmarked", "activities-answer-none"),
    };
    (kind, tr.t(key))
}

/// The view and the search of the pupil list; the addresses of its actions carry them, so an answer returns to the
/// same place (FR-033).
fn pupils_state(views: &[&str], query: &HashMap<String, String>) -> ListState {
    ListState::parse(ListDef { views, filters: &[], aliases: &[] }, query.iter().map(|(k, v)| (k.as_str(), v.as_str())))
}

fn pupil_list(req: &Request<'_>, tr: Translator, a: &Activity, pupils: &[Pupil], can_record: bool, can_remind: bool, can_phones: bool, query: &HashMap<String, String>, now_ms: u64) -> DataView {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = format!("{}/{}", base(&req.actor), a.id);
    let views: &[&str] = if a.consent_required { &ANSWER_VIEWS } else { &ANSWER_VIEWS[..1] };
    let state = pupils_state(views, query);
    let family = |p: &Pupil| school_path(&req.actor.school.slug, format_args!("/{}/students/{}?tab=guardians", req.actor.role.as_str(), p.student_id));
    let q = arabic::normalise(&state.q);
    let found: Vec<&Pupil> = pupils.iter().filter(|p| q.is_empty() || arabic::normalise(&p.name).contains(&q)).collect();
    let labels = ["activities-view-all", "activities-answer-agreed", "activities-answer-declined", "activities-answer-none"];
    let tabs = views.iter().zip(labels).map(|(key, label)| (*key, tr.t(label), found.iter().filter(|p| in_view(key, p)).count() as i64)).collect();
    let rows = found
        .iter()
        .filter(|p| in_view(&state.view, p))
        .map(|p| {
            let guardian = if p.no_guardian() {
                tr.t("activities-no-guardian")
            } else if p.adult {
                tr.t("activities-adult")
            } else {
                p.answered_by.clone().or_else(|| p.guardians.first().map(|g| g.name.clone())).unwrap_or_default()
            };
            let (chip_kind, chip_label) = answer_chip(tr, a, p.answer);
            let record = state.href(&format!("{base}/students/{}/answer", p.student_id));
            let born = fmt.date(p.born);
            let mut actions: Vec<DvAction> = p
                .guardians
                .iter()
                .filter_map(|g| g.phone.as_ref().map(|n| DvAction::link("phone", tr.t_args("activities-call", &Args::new().str("name", g.name.clone())), format!("tel:{n}"))))
                .collect();
            // FR-033: a phone answer of the first recipient guardian, in one action.
            let said = |answer: Answer, icon: &str, label: &str| DvAction {
                icon: icon.into(),
                label: tr.t(label),
                post: record.clone(),
                fields: vec![
                    ("client_id".into(), uuid_v7(now_ms).to_string()),
                    ("answer".into(), answer.as_str().into()),
                    ("guardian".into(), if p.adult { String::new() } else { p.guardians.first().map(|g| g.id.to_string()).unwrap_or_default() }),
                    ("channel".into(), Channel::Phone.as_str().into()),
                ],
                ..Default::default()
            };
            let waiting = can_record && p.answer.is_none();
            if waiting {
                actions.push(said(Answer::Decline, "x", "activities-record-decline"));
            }
            if can_record {
                actions.push(DvAction::link("pencil", tr.t("activities-record"), record.clone()));
            }
            if can_remind && p.invited && p.answer.is_none() {
                actions.push(DvAction {
                    icon: "bell".into(),
                    label: tr.t("activities-remind-one"),
                    post: state.href(&format!("{base}/remind")),
                    fields: vec![("student".into(), p.student_id.to_string())],
                    ..Default::default()
                });
            }
            if p.no_guardian() {
                actions.push(DvAction::link("users", tr.t("presence-manage-guardians"), family(p)));
            }
            Row {
                id: p.student_id.to_string(),
                name: p.name.clone(),
                href: if can_record { record.clone() } else { String::new() },
                second: joined(&born, &joined(&p.groups, &guardian)),
                cells: vec![Cell::plain(p.name.clone()), Cell::plain(born), Cell::plain(p.groups.clone()), if p.no_guardian() { Cell::link(guardian, family(p)) } else { Cell::plain(guardian) }, Cell::chip(chip_kind, chip_label)],
                actions: RowActions { button: waiting.then(|| said(Answer::Agree, "check", "activities-record-agree")), items: actions },
                ..Default::default()
            }
        })
        .collect();
    let mut answer_column = listing::column(tr, "answer", "activities-col-answer", 14);
    answer_column.trail = true;
    let mut guardian = listing::column(tr, "guardian", "activities-col-guardian", 20);
    guardian.optional = true;
    // A selection can be printed with the guardians' numbers (FR-016).
    let bulk = can_phones
        .then(|| Bulk { icon: "phone".into(), label: tr.t("activities-print-with-phones"), action: format!("{base}/print?phones=1"), same_tab: false })
        .into_iter()
        .collect();
    let list = listing::Listing {
        id: "activity-students",
        title_key: "activities-tab-students",
        base,
        search: Some(tr.t("activities-search-students")),
        views: tabs,
        filters: Vec::new(),
        columns: vec![
            listing::column(tr, "name", "ui-col-name", 23),
            listing::column(tr, "born", "students-field-dob", 16),
            listing::column(tr, "group", "activities-col-group", 27),
            guardian,
            answer_column,
        ],
        rows,
        paged: None,
        empty: tr.t("activities-no-students"),
        bulk,
    };
    listing::view_of(list, tr, &fmt, &state)
}

fn in_view(view: &str, p: &Pupil) -> bool {
    match view {
        "agreed" => p.answer == Some(Answer::Agree),
        "declined" => p.answer == Some(Answer::Decline),
        "unanswered" => p.answer.is_none(),
        _ => true,
    }
}

/// What the list on screen holds, which its print follows; the default holds everything.
#[derive(Default)]
pub(crate) struct Printed {
    view: String,
    q: String,
    ids: Option<Vec<Uuid>>,
}

async fn show(auth: Auth, headers: HeaderMap, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let a = activities::get(&req, id).await.map_err(|r| hidden(&auth, r))?;
    let can_phones = req.actor.permissions.contains(&domain::Permission::ContactVisibility);
    let pupils = activities::pupils(&req, id, can_phones).await.map_err(|r| hidden(&auth, r))?;
    let now = activities::now(&req).await.map_err(|e| auth.internal(e))?;
    let can_record = rules::office_can_record(req.actor.role, &a.timing(), now);
    let tr = translator_for_actor(&req.actor);
    let can_remind = rules::guardian_can_answer(&a.timing(), now);
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        let v = pupil_list(&req, tr, &a, &pupils, can_record, can_remind, can_phones, &query, (config.now_ms)());
        return Ok(no_store(render(StatusCode::OK, &crate::data_view::Fragment { v }, &headers)?));
    }
    let title = a.name.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let base = format!("{}/{id}", base(&req.actor));
    let tab = match query.get("tab").map(String::as_str) {
        Some("supervisors") => "supervisors",
        Some("conversation") => "conversation",
        Some("details") => "details",
        _ => "students",
    };
    let tabs = [("students", "activities-tab-students"), ("supervisors", "activities-tab-supervisors"), ("conversation", "activities-tab-conversation"), ("details", "activities-tab-details")]
        .map(|(key, label)| Tab {
            label: tr.t(label),
            href: format!("{base}?tab={key}"),
            selected: key == tab,
            badge: match key {
                "students" => fmt.digits(&a.invited.to_string()),
                "supervisors" => fmt.digits(&a.supervisors.to_string()),
                _ => String::new(),
            },
        })
        .to_vec();
    let supervisors = activities::supervisors(&req, id).await.map_err(|r| hidden(&auth, r))?;
    let clashes = activities::clashes(&req, a.day, a.starts, a.ends).await.map_err(|r| hidden(&auth, r))?;
    let mut clashing = false;
    let open = open(&req.actor, &a);
    let can_ask = open && supervisors.iter().any(|s| !s.asked);
    let writer = crate::web::conversations::Writer::load(&req).await.map_err(|e| auth.internal(e))?;
    let supervisors: Vec<SupervisorLine> = supervisors
        .into_iter()
        .map(|s| {
            let sessions: Vec<String> = clashes
                .iter()
                .filter(|c| c.person_id == s.person_id && s.kind != SupervisorKind::Guardian)
                .map(|c| format!("{} {}", c.group, fmt.time_range(c.starts, c.ends)))
                .collect();
            let mut detail = kind_word(tr, s.kind);
            if !sessions.is_empty() {
                clashing = true;
                detail = format!("{detail} · {} {}", tr.t("activities-clash"), sessions.join("، "));
            }
            let (chip_kind, key) = match s.accepted {
                Some(true) => ("present", "activities-reply-accepted"),
                Some(false) => ("absent", "activities-reply-declined"),
                None if s.asked => ("unmarked", "activities-reply-none"),
                None => ("neutral", "activities-reply-not-asked"),
            };
            SupervisorLine {
                write: writer.link(s.person_id, db::conversations::direct::Audience::Staff).or_else(|| writer.link(s.person_id, db::conversations::direct::Audience::Guardian)),
                id: s.id,
                client_id: uuid_v7((config.now_ms)()),
                accept: open && s.accepted != Some(true),
                decline: open && s.accepted != Some(false),
                name: s.name,
                detail,
                chip_kind,
                chip_label: tr.t(key),
            }
        })
        .collect();
    let fact = |key: &str, value: String| Detail { label: tr.t(key), value, ltr: false };
    let mut facts = vec![
        fact("activities-day", fmt.session_day(a.day)),
        fact("activities-time", times(&fmt, &a)),
        fact("activities-place", a.place.clone()),
    ];
    facts.extend(a.description.clone().map(|v| fact("activities-description", v)));
    facts.extend(a.bring.clone().map(|v| fact("activities-bring", v)));
    facts.push(fact(
        "activities-consent",
        match a.reply_by {
            Some(by) => tr.t_args("activities-reply-before", &Args::new().str("day", fmt.date(by))),
            None => tr.t("activities-not-asked"),
        },
    ));
    let draft = a.state == Stage::Draft;
    let unanswered = pupils.iter().filter(|p| p.invited && p.answer.is_none()).count();
    let mut actions = Vec::new();
    if can_remind && unanswered > 0 {
        actions.push(HeaderAction { icon: "bell".into(), label: tr.t("activities-remind"), href: "#remind-activity".into() });
    }
    if draft || open {
        actions.push(HeaderAction { icon: "pencil".into(), label: tr.t("activities-edit"), href: format!("{base}/edit") });
    }
    if open {
        actions.push(HeaderAction { icon: "circle-x".into(), label: tr.t("activities-cancel"), href: "#cancel-activity".into() });
    }
    let cancelled = a.cancel_reason.clone().map(|reason| tr.t_args("activities-cancelled-banner", &Args::new().str("reason", reason)));
    let students = (tab == "students").then(|| pupil_list(&req, tr, &a, &pupils, can_record, can_remind, can_phones, &query, (config.now_ms)()));
    let notice = match query.get("notice").map(String::as_str) {
        Some("saved") => Some(tr.t("activities-notice-saved")),
        Some("published") => Some(tr.t("activities-notice-published")),
        Some("sent") => Some(tr.t("activities-notice-sent")),
        Some("changed") => Some(tr.t("activities-notice-changed")),
        Some("cancelled") => Some(tr.t("activities-notice-cancelled")),
        Some("answered") => Some(tr.t("activities-notice-answered")),
        Some(done @ ("invited" | "reminded" | "asked" | "reasked")) => {
            let count = query.get("count").and_then(|c| c.parse::<i64>().ok()).unwrap_or(0);
            let key = match done {
                "invited" => "activities-notice-invited",
                "asked" => "activities-notice-asked",
                "reasked" => "activities-notice-reasked",
                _ => "activities-notice-reminded",
            };
            Some(tr.t_args(key, &Args::new().str("count", fmt.digits(&count.to_string()))))
        }
        _ => None,
    };
    let chat_off = tab == "conversation" && !db::conversations::settings::get(&req).await.map_err(|e| auth.internal(format!("{e:?}")))?.group_chat_enabled;
    let mut groups = Vec::new();
    let mut can_create = Vec::new();
    if tab == "conversation" {
        let found = activities::groups(&req, id).await.map_err(|r| hidden(&auth, r))?;
        for kind in [GroupKind::Supervisors, GroupKind::Families] {
            let title = tr.t(match kind {
                GroupKind::Supervisors => "activities-group-supervisors",
                GroupKind::Families => "activities-group-families",
            });
            match found.iter().find(|g| g.kind == kind) {
                Some(g) => groups.push(GroupLine {
                    title,
                    members: tr.t_args("activities-group-members", &Args::new().str("count", fmt.digits(&g.members.to_string()))),
                    href: school_path(&req.actor.school.slug, format_args!("/{}/conversations/{}", req.actor.role.as_str(), g.conversation_id)),
                }),
                None if open && !chat_off => can_create.push((kind.as_str(), tr.t(match kind {
                    GroupKind::Supervisors => "activities-next-group-supervisors",
                    GroupKind::Families => "activities-next-group-families",
                }))),
                None => {}
            }
        }
    }
    let page = ShowPage {
        layout,
        tr,
        shell,
        title,
        subtitle: format!("{} · {} · {}", fmt.session_day(a.day), times(&fmt, &a), a.place),
        actions,
        back_href: self::base(&req.actor),
        action: base,
        notice,
        draft,
        open,
        cancelled,
        tabs,
        tab,
        students,
        supervisors,
        cover_href: school_path(&req.actor.school.slug, format_args!("/{}/cover", req.actor.role.as_str())),
        clashing,
        facts,
        can_invite: open && pupils.iter().any(Pupil::invitable),
        can_remind: can_remind && unanswered > 0,
        remind_effect: tr.t_args("activities-remind-effect", &Args::new().str("count", SchoolFormat::new(&req.actor.school, tr).digits(&unanswered.to_string()))),
        can_ask,
        groups,
        can_create,
        chat_off,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn publish(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    match activities::publish(&req, id).await {
        Ok(()) => {
            let to = format!("{}/{id}/next", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        // The draft's form says what is missing.
        Err(refusal) => match field_of(&refusal) {
            Some(field) => stored_form(&req, &auth, id, rules::Errors::from([field]), StatusCode::UNPROCESSABLE_ENTITY).await,
            None => Err(hidden(&auth, refusal)),
        },
    }
}

async fn invite(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let sent = send_invitations(&req, id, (config.now_ms)()).await.map_err(|r| hidden(&auth, r))?;
    let school = req.actor.school_id;
    let to = format!("{}/{id}?notice=invited&count={}", base(&req.actor), sent.count);
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
    Ok(see_other(&to))
}

fn with_notice(address: &str, notice: &str) -> String {
    format!("{address}{}{notice}", if address.contains('?') { '&' } else { '?' })
}

async fn remind(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>, Query(query): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let student = Form::parse(&body).text("student").parse().ok();
    let sent = activities::remind(&req, id, student).await.map_err(|r| hidden(&auth, r))?;
    let school = req.actor.school_id;
    let to = with_notice(&pupils_state(&ANSWER_VIEWS, &query).href(&format!("{}/{id}", base(&req.actor))), &format!("notice=reminded&count={}", sent.count));
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
    Ok(see_other(&to))
}

async fn ask(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let sent = activities::ask(&req, id).await.map_err(|r| hidden(&auth, r))?;
    let school = req.actor.school_id;
    let to = format!("{}/{id}?tab=supervisors&notice=asked&count={}", base(&req.actor), sent.count);
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, sent.intents).await;
    Ok(see_other(&to))
}

async fn record_reply(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id, supervisor)): Path<(String, String, Uuid, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let (Ok(client_id), "1" | "0") = (form.text("client_id").parse::<Uuid>(), form.text("accepted").as_str()) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    begin!(auth, db, conn, req);
    activities::record_reply(&req, id, supervisor, client_id, form.text("accepted") == "1").await.map_err(|r| hidden(&auth, r))?;
    let to = format!("{}/{id}?tab=supervisors&notice=answered", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn discard(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    activities::discard(&req, id).await.map_err(|r| hidden(&auth, r))?;
    let to = format!("{}?notice=discarded", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// The list's own print (FR-016, 046): the view on screen chooses who, a selection narrows it.
async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, Path((_, _, id)): Path<(String, String, Uuid)>, Query(query): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Form::parse(&body);
    let pick = Printed { view: form.text("view").to_string(), q: form.text("q").to_string(), ids: listing::selection(&form) };
    print_list(req, &auth, &services, id, true, query.contains_key("phones"), &pick).await
}

// ---------------------------------------------------------------------------------------------
// What could be done after publishing (FR-019)

/// One proposed step: its checkbox, and who it would not reach.
struct Step {
    name: &'static str,
    label: String,
    help: String,
    checked: bool,
}

#[derive(Template)]
#[template(path = "activities/next.html")]
#[allow(dead_code)]
struct NextPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    later_href: String,
    steps: Vec<Step>,
}

async fn next_form(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let found = activities::next_steps(&req, id).await.map_err(|r| hidden(&auth, r))?;
    let title = translator_for_actor(&req.actor).t("activities-next-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let without = |n: i64| match n {
        0 => String::new(),
        n => tr.t_args("activities-next-without-app", &Args::new().str("count", fmt.digits(&n.to_string()))),
    };
    let counted = |key: &str, n: i64| tr.t_args(key, &Args::new().str("count", fmt.digits(&n.to_string())));
    let mut steps = Vec::new();
    if found.invite > 0 {
        steps.push(Step { name: "invite", label: counted("activities-next-invite", found.invite), help: without(found.invite_unreachable), checked: true });
    }
    if found.ask > 0 {
        steps.push(Step { name: "ask", label: counted("activities-next-ask", found.ask), help: without(found.ask_unreachable), checked: true });
    }
    if found.chat && !found.has_group(GroupKind::Supervisors) {
        steps.push(Step { name: "supervisors_group", label: tr.t("activities-next-group-supervisors"), help: String::new(), checked: true });
    }
    if found.chat && !found.has_group(GroupKind::Families) {
        // Off unless the person wants it: it puts families in one room (FR-020).
        steps.push(Step { name: "families_group", label: tr.t("activities-next-group-families"), help: tr.t("activities-next-group-families-help"), checked: false });
    }
    let base = format!("{}/{id}", base(&req.actor));
    let page = NextPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base.clone(),
        action: format!("{base}/next"),
        later_href: format!("{base}?notice=published"),
        steps,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn next(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Form::parse(&body);
    let on = |name: &str| form.text(name) == "1";
    let choices = NextChoices { invite: on("invite"), ask: on("ask"), supervisors_group: on("supervisors_group"), families_group: on("families_group") };
    let done = run_next(&req, id, choices, (config.now_ms)()).await.map_err(|r| hidden(&auth, r))?;
    let school = req.actor.school_id;
    let to = format!("{}/{id}?notice=sent", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::inbox::delivery::announce_all(queue.as_ref().map(|q| &q.0), school, done.intents).await;
    Ok(see_other(&to))
}

async fn add_group(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let Some(kind) = GroupKind::parse(&Form::parse(&body).text("kind")) else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let choices = NextChoices { supervisors_group: kind == GroupKind::Supervisors, families_group: kind == GroupKind::Families, ..Default::default() };
    run_next(&req, id, choices, (config.now_ms)()).await.map_err(|r| hidden(&auth, r))?;
    let to = format!("{}/{id}?tab=conversation", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

// ---------------------------------------------------------------------------------------------
// An answer taken by phone or at the desk (FR-012)

#[derive(Template)]
#[template(path = "activities/answer.html")]
#[allow(dead_code)]
struct AnswerPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    client_id: String,
    student_name: String,
    current: Vec<Detail>,
    calls: Vec<Call>,
    guardians: Vec<Choice>,
    guardian: String,
    answers: Vec<Choice>,
    channels: Vec<Choice>,
    channel: &'static str,
    error: Option<String>,
}

/// A recipient guardian to call from the answer sheet, with the number in national form (contact permission only).
struct Call {
    label: String,
    tel: String,
    number: String,
}

#[allow(clippy::too_many_arguments)]
async fn answer_page(req: &Request<'_>, auth: &Auth, config: &Config, id: Uuid, student: Uuid, query: &HashMap<String, String>, error: Option<&str>, status: StatusCode) -> Result<Response, Problem> {
    let a = activities::get(req, id).await.map_err(|r| hidden(auth, r))?;
    if !rules::office_can_record(req.actor.role, &a.timing(), activities::now(req).await.map_err(|e| auth.internal(e))?) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let pupil = activities::pupils(req, id, true)
        .await
        .map_err(|r| hidden(auth, r))?
        .into_iter()
        .find(|p| p.student_id == student)
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let title = translator_for_actor(&req.actor).t("activities-record");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut current = Vec::new();
    if let Some(answer) = pupil.answer {
        let how = tr.t(match pupil.channel {
            Some(Channel::Phone) => "activities-channel-phone",
            Some(Channel::Desk) => "activities-channel-desk",
            _ => "activities-channel-app",
        });
        let said = tr.t(if answer == Answer::Agree { "activities-answer-agreed" } else { "activities-answer-declined" });
        let who = pupil.answered_by.clone().unwrap_or_default();
        let at = pupil.answered_at.map(|at| fmt.datetime(at)).unwrap_or_default();
        let parts = [said, who, how, at];
        current.push(Detail { label: tr.t("activities-current-answer"), value: parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · "), ltr: false });
    }
    if let Some(note) = pupil.note.clone() {
        current.push(Detail { label: tr.t("activities-note"), value: note, ltr: false });
    }
    let base = format!("{}/{id}", base(&req.actor));
    let state = pupils_state(&ANSWER_VIEWS, query);
    let calls = pupil
        .guardians
        .iter()
        .filter_map(|g| {
            let tel = g.phone.clone()?;
            let number = arabic::digits::localise_digits(&domain::phone::display(&tel, &req.actor.school.phone_region), tr.digits);
            Some(Call { label: tr.t_args("activities-call", &Args::new().str("name", g.name.clone())), tel, number })
        })
        .collect();
    let guardians: Vec<Choice> = pupil.guardians.iter().map(|g| Choice::new(g.id.to_string(), g.name.clone())).collect();
    let page = AnswerPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: state.href(&base),
        action: state.href(&format!("{base}/students/{student}/answer")),
        client_id: uuid_v7((config.now_ms)()).to_string(),
        student_name: pupil.name,
        current,
        calls,
        guardian: guardians.first().map(|c| c.value.clone()).unwrap_or_default(),
        guardians: if pupil.adult { Vec::new() } else { guardians },
        answers: vec![Choice::new("agree", tr.t("activities-answer-agree")), Choice::new("decline", tr.t("activities-answer-decline"))],
        channels: vec![Choice::new("phone", tr.t("activities-channel-phone")), Choice::new("desk", tr.t("activities-channel-desk"))],
        channel: "phone",
        error: error.map(|key| tr.t(key)),
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn answer_form(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, id, student)): Path<(String, String, Uuid, Uuid)>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    answer_page(&req, &auth, &config, id, student, &query, None, StatusCode::OK).await
}

async fn answer(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, id, student)): Path<(String, String, Uuid, Uuid)>, Query(query): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req);
    let form = Form::parse(&body);
    let parsed = (
        form.text("client_id").parse::<Uuid>().ok(),
        Answer::parse(&form.text("answer")),
        rules::note(&form.text("note")),
        Channel::parse(&form.text("channel")).filter(|c| matches!(c, Channel::Phone | Channel::Desk)),
    );
    let new = match parsed {
        (Some(client_id), Some(said), Ok(note), Some(channel)) => NewAnswer {
            id: client_id,
            student_id: student,
            answer: said,
            note,
            guardian_id: form.text("guardian").parse().ok(),
            channel,
        },
        (_, said, note, _) => {
            let key = if said.is_none() { "activities-error-answer" } else { note.err().unwrap_or("activities-error-channel") };
            return answer_page(&req, &auth, &config, id, student, &query, Some(key), StatusCode::UNPROCESSABLE_ENTITY).await;
        }
    };
    if let Err(refusal) = activities::record_answer(&req, id, &new).await {
        let Some((_, key)) = field_of(&refusal) else { return Err(hidden(&auth, refusal)) };
        return answer_page(&req, &auth, &config, id, student, &query, Some(key), StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    let to = with_notice(&pupils_state(&ANSWER_VIEWS, &query).href(&format!("{}/{id}", base(&req.actor))), "notice=answered");
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
