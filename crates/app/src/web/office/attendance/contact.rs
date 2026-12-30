//! Office absent pupils list and family call sheet web pages (feature 004 US6 T138; web-routes.md).
//!
//! A call is one contact attempt (015 FR-028). The dial link and the outcome form of a guardian's row
//! carry the same attempt id, so the attempt the dial opens and the outcome chosen afterwards are one
//! record, started and concluded by the people who did each; nothing here guesses that the call
//! connected. The sheet speaks like the student record's call sheet (`students::call`): the
//! relationship in words, the number in national form with the school's digits.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::contact::{self, StartAttemptInput};
use db::pupil_absences::AnnouncedPupil;
use domain::attendance::Mark;
use domain::students::Relationship;
use domain::{Action, Resource};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::api::attendance::map_contact_refusal;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name, with_return};
use crate::render::SchoolFormat;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{
    allow_action, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::call::{CallSheet, call_sheet as guardian_sheet};
use crate::web::students::common::chrome;
use crate::data_view::{Action as DvAction, ListDef, ListState, Row as DvRow, RowActions};
use crate::queue::{self, Frame, Item, Spec};
use crate::ui::Cell;
use db::context::Request;
use crate::web::{pupil_absences as absences, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/attendance/absent", get(absent_list))
        .route("/s/{slug}/{role}/attendance/absent/print", post(absent_print))
        .route("/s/{slug}/{role}/students/{studentId}/contact", get(call_sheet))
        .route("/s/{slug}/{role}/students/{studentId}/contact-attempts", post(log_attempt))
        .route("/s/{slug}/{role}/contact-attempts/{attemptId}/outcome", post(record_outcome))
}

/// One guardian of the pupil on the call sheet.
struct CallGuardianRow {
    guardian_id: String,
    name: String,
    relationship: String,
    /// The student record's call sheet for this guardian: who, the number in national form, the
    /// target of the dial link and its verification. `None` when there is no number to show.
    sheet: Option<CallSheet>,
    /// The id of this row's call: the dial link logs it and the outcome form concludes it. It is the
    /// id of the caller's own attempt of the day while that has no outcome, so a page reopened after
    /// dialling still concludes that attempt instead of starting a second one.
    client_id: String,
    /// "Called at 10:12 · outcome not recorded yet" while the caller's attempt is open.
    pending: String,
    write: Option<(String, String)>,
}

struct CallAttemptRow {
    /// The `id` of this row's outcome field (unique on the page, for its label).
    field_id: String,
    guardian_name: String,
    outcome_label: String,
    started_by: String,
    started_at: String,
    note: String,
    can_set_outcome: bool,
    outcome_action: String,
}

#[derive(Template)]
#[template(path = "attendance/office/call_sheet.html")]
struct CallSheetPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    attempt_action: String,
    /// 038 FR-024: a call about a presence request carries its purpose and the request.
    purpose: String,
    presence_request_id: String,
    /// The group list the back arrow returns to (038 FR-065), carried through the forms; empty without one.
    back: String,
    /// The day of the absent list this sheet was opened from, carried through the forms.
    date_input: String,
    /// The attendance entry the calls are about (004 FR-031); empty when the sheet was opened without one.
    mark_input: String,
    guardians: Vec<CallGuardianRow>,
    attempts: Vec<CallAttemptRow>,
}

const ABSENT_VIEWS: [&str; 4] = ["tocall", "called", "all", "announced"];
const ABSENT_SORTS: [&str; 3] = ["order", "name", "group"];
pub(crate) const ABSENT: ListDef<'static> = ListDef { views: &ABSENT_VIEWS, filters: &["date", "group"], aliases: &[] };

pub(crate) fn absent_spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "absent",
        base,
        title_key: "contact-absent-title",
        views: vec![("tocall", tr.t("contact-view-to-call")), ("called", tr.t("contact-called")), ("all", tr.t("dv-all")), ("announced", tr.t("contact-view-announced"))],
        filters: vec![("date", tr.t("ui-col-date")), ("group", tr.t("ui-col-group"))],
        columns: vec![("name", tr.t("ui-col-name"), 26), ("group", tr.t("ui-col-group"), 18), ("status", tr.t("ui-col-status"), 16), ("followup", tr.t("contact-col-followup"), 0)],
        search_label: Some(tr.t("contact-absent-search")),
        empty: tr.t("contact-absent-empty"),
    }
}

/// The rows of the list as the API gives them: a mark, or a pupil of the announced view (059).
pub(crate) struct Loaded {
    pub marks: Vec<contact::AbsentPupilItem>,
    pub announced: Vec<AnnouncedPupil>,
}

/// The pupils absent, late or excused on the chosen day (today without one), one row per mark; and in their own
/// view the pupils announced for that day, one row each (059 FR-009). The announced ones are in no other view,
/// because a row there may have no mark.
pub(crate) async fn absent_load(req: &Request<'_>, tr: Translator, state: &ListState, today: NaiveDate) -> db::Result<(Vec<Item>, Loaded)> {
    let date = NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").unwrap_or(today);
    let stored = db::attendance_settings::get(&req.tx).await?;
    // shortcut: the first 200 of a day, shown as "200+"; a school with more needs paging in SQL.
    let (raw, cut) = contact::absent_pupils(&req.tx, date, None, 200, 0).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let back = state.href(&format!("{root}/attendance/absent"));
    let items = raw
        .iter()
        .map(|i| {
            let followup = followup(tr, i.attempts, i.last_outcome.as_deref(), i.announced);
            let mark = Mark::parse(&i.mark).map(|mk| mark_label(&tr, &stored.settings.mark_labels, mk)).unwrap_or_else(|| i.mark.clone());
            let profile = crate::web::students::common::record_path(&req.actor, i.student_id);
            // The call opens where the call is, and remembers the day (015 FR-027) and the entry (004 FR-031).
            let call = format!("{root}/students/{}/contact?date={date}&mark={}", i.student_id, i.mark_id);
            Item {
                cut: false,
                id: i.mark_id,
                // Announced and not called: only in «الكل».
                views: [("tocall", i.to_call), ("called", i.concluded), ("all", true)].into_iter().filter(|(_, on)| *on).map(|(v, _)| v).collect(),
                filters: vec![("date", date.to_string(), fmt.session_day(date)), ("group", i.group_id.to_string(), i.group_label.clone())],
                search: format!("{} {}", i.student_name, i.group_label),
                sort: vec![("name", i.student_name.clone()), ("group", i.group_label.clone())],
                amount: 0,
                row: DvRow {
                    // The call page's back arrow returns here.
                    anchor: format!("pupil-{}", i.student_id),
                    name: i.student_name.clone(),
                    href: profile,
                    cells: vec![Cell::plain(i.student_name.clone()), Cell::plain(i.group_label.clone()), Cell::chip(i.mark.clone(), mark), Cell::plain(followup.clone())],
                    second: format!("{} · {followup}", i.group_label),
                    actions: RowActions {
                        button: Some(DvAction::link("phone", tr.t("contact-call-action"), call)),
                        items: vec![
                            DvAction::link("clipboard-check", tr.t("pupil-attendance-title"), format!("{root}/students/{}/attendance", i.student_id)),
                            // 059 FR-005: the family tells it on the phone; or what it already announced.
                            DvAction::link("calendar", tr.t(if i.announced { "absence-notice-title" } else { "absence-notice-office-record" }), {
                                let reports = absences::path(&req.actor, i.student_id);
                                with_return(&if i.announced { reports } else { format!("{reports}?new=1") }, &back)
                            }),
                        ],
                    },
                    ..DvRow::default()
                },
            }
        })
        .collect();
    let mut items: Vec<Item> = items;
    let (announced, more) = db::pupil_absences::announced(&req.tx, date, 200).await?;
    items.extend(announced.iter().map(|a| announced_item(req, tr, &fmt, &stored.settings.mark_labels, &root, &back, date, a)));
    crate::queue::mark_cut(&mut items, cut || more);
    Ok((items, Loaded { marks: raw, announced }))
}

/// What was done about the family: the last call, else that it announced the absence itself.
fn followup(tr: Translator, attempts: i64, outcome: Option<&str>, announced: bool) -> String {
    match (attempts, outcome) {
        (0, _) if announced => tr.t("contact-announced"),
        (0, _) => tr.t("contact-not-called"),
        (_, Some(o)) => format!("{}: {}", tr.t("contact-called"), tr.t(&format!("contact-outcome-{o}"))),
        _ => tr.t("contact-called"),
    }
}

/// One pupil of «مُبلَّغ عنهم»: the days, the mark if a sent register has one, call and cancel. Never the reason:
/// this list is printed and read by the assistant (059 FR-013).
#[allow(clippy::too_many_arguments)]
fn announced_item(req: &Request<'_>, tr: Translator, fmt: &SchoolFormat, labels: &domain::attendance::MarkLabels, root: &str, back: &str, date: NaiveDate, a: &AnnouncedPupil) -> Item {
    let (kind, word) = match a.mark.as_deref().and_then(Mark::parse) {
        Some(mark) => (mark.as_str(), mark_label(&tr, labels, mark)),
        None => ("unmarked", tr.t("contact-not-marked")),
    };
    let group = &a.session.group_label;
    let days = absences::days_text(tr, fmt, a.span);
    let call = if a.attempts > 0 { format!("{days} · {}", followup(tr, a.attempts, a.last_outcome.as_deref(), true)) } else { days };
    let reports = absences::path(&req.actor, a.student_id);
    let mark = a.mark_id.map(|m| format!("&mark={m}")).unwrap_or_default();
    Item {
        id: a.notice_id,
        views: vec!["announced"],
        filters: vec![("date", date.to_string(), fmt.session_day(date)), ("group", a.session.group_id.to_string(), group.clone())],
        search: format!("{} {group}", a.student_name),
        sort: vec![("name", a.student_name.clone()), ("group", group.clone())],
        row: DvRow {
            anchor: format!("pupil-{}", a.student_id),
            name: a.student_name.clone(),
            href: with_return(&reports, back),
            cells: vec![Cell::plain(a.student_name.clone()), Cell::plain(group.clone()), Cell::chip(kind, word), Cell::plain(call.clone())],
            second: format!("{group} · {call}"),
            actions: RowActions {
                button: Some(DvAction::link("phone", tr.t("contact-call-action"), format!("{root}/students/{}/contact?date={date}{mark}", a.student_id))),
                items: vec![
                    DvAction::link("clipboard-check", tr.t("pupil-attendance-title"), format!("{root}/students/{}/attendance", a.student_id)),
                    DvAction::link("x", tr.t("absence-notice-cancel"), with_return(&format!("{reports}?cancel={}", a.notice_id), back)),
                ],
            },
            ..DvRow::default()
        },
        ..Item::default()
    }
}

async fn absent_list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(ABSENT, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let (items, _) = absent_load(&req, tr, &state, school_today(&req.actor, now_utc(&config))).await.map_err(|e| auth.internal(e))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let list = queue::data_view(tr, &fmt, &state, &absent_spec(tr, format!("{root}/attendance/absent")), &items);
    let frame = Frame::default();
    queue::respond(&req, &auth, &headers, list, "contact-absent-title", frame).await
}

async fn absent_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_absent(auth, &config, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_absent(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(ABSENT, form.pairs().filter(|(k, _)| *k != "cursor"));
    let tr = crate::page::translator_for_actor(&req.actor);
    let (items, _) = absent_load(&req, tr, &state, school_today(&req.actor, now_utc(config))).await.map_err(|e| auth.internal(e))?;
    queue::print(req, &auth, services, form, &state, &absent_spec(tr, String::new()), &items).await
}

async fn call_sheet(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    // A pupil this school does not have has no call sheet (never a sheet of nobody).
    let Some(sex) = contact::student_sex(&req.tx, student_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let linked = db::relationships::guardians_of(&req.tx, student_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let raw_attempts = contact::list_attempts_for_student(&req.tx, student_id)
        .await
        .map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("contact-call-sheet-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let region = req.actor.school.phone_region.clone();
    let gender = if sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };

    let writer = crate::web::conversations::Writer::load(&req).await.map_err(|e| auth.internal(e))?;
    let mark = query.get("mark").and_then(|s| Uuid::parse_str(s).ok());
    let guardians = linked
        .iter()
        .map(|g| {
            // The caller's own call of the day about the same entry that has no outcome yet: the dial and the outcome form
            // of this row go on referring to it.
            let open = raw_attempts.iter().find(|a| {
                a.guardian_id == g.guardian_id
                    && a.attendance_mark_id == mark
                    && a.outcome.is_none()
                    && a.started_by_membership == req.actor.membership_id
                    && fmt.local_date(a.started_at) == today
            });
            CallGuardianRow {
                write: writer.link(g.person_id, db::conversations::direct::Audience::Guardian),
                guardian_id: g.guardian_id.to_string(),
                name: display_name(g.name_ar.as_deref(), g.name_latin.as_deref()),
                relationship: tr.t_args(
                    Relationship::parse(&g.relationship).map_or("relationship-other", Relationship::message_key),
                    &Args::new().gender(gender),
                ),
                sheet: guardian_sheet(tr, sex, &region, g),
                client_id: open.map_or_else(|| uuid_v7((config.now_ms)()), |a| a.id).to_string(),
                pending: open
                    .map(|a| tr.t_args("contact-pending-outcome", &Args::new().str("time", fmt.time(a.started_at))))
                    .unwrap_or_default(),
            }
        })
        .collect();

    let attempts = raw_attempts
        .iter()
        .map(|a| CallAttemptRow {
            field_id: format!("attempt-outcome-{}", a.id),
            guardian_name: a.guardian_name.clone(),
            outcome_label: a
                .outcome
                .as_deref()
                .map(|o| tr.t(&format!("contact-outcome-{o}")))
                .unwrap_or_else(|| tr.t("contact-called")),
            started_by: a.started_by.clone(),
            started_at: fmt.datetime(a.started_at),
            note: a.note.clone().unwrap_or_default(),
            can_set_outcome: a.outcome.is_none(),
            outcome_action: format!("{root}/contact-attempts/{}/outcome", a.id),
        })
        .collect();

    let date = query.get("date").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let presence_request = (query.get("purpose").map(String::as_str) == Some("presence_request"))
        .then(|| query.get("request").and_then(|s| Uuid::parse_str(s).ok()))
        .flatten();
    let back = query.get("back").map(String::as_str);
    let group = crate::web::presence::group_address(&req.actor, back);
    let returns = group.is_some();
    let page = CallSheetPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: match (group, presence_request) {
            (Some(group), _) => format!("{group}#pupil-{student_id}"),
            (None, Some(request)) => format!("{root}/presence/{request}"),
            (None, None) => format!("{root}/attendance/absent?date={}#pupil-{student_id}", date.unwrap_or(today)),
        },
        notice: query.get("notice").map(|k| tr.t(k)),
        attempt_action: format!("{root}/students/{student_id}/contact-attempts"),
        purpose: if presence_request.is_some() { "presence_request".into() } else { "absence_follow_up".into() },
        presence_request_id: presence_request.map(|id| id.to_string()).unwrap_or_default(),
        back: back.filter(|_| returns).unwrap_or_default().to_string(),
        date_input: date.unwrap_or(today).to_string(),
        mark_input: mark.map(|m| m.to_string()).unwrap_or_default(),
        guardians,
        attempts,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

/// Where a form on the call sheet returns to: the sheet again, with the day and the entry it was opened from and a
/// word that the call was saved.
fn sheet_path(root: &str, student_id: Uuid, form: &Form) -> String {
    let day = form
        .get("date")
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .map(|d| format!("&date={d}"))
        .unwrap_or_default();
    let mark = form
        .get("attendance_mark_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .map(|m| format!("&mark={m}"))
        .unwrap_or_default();
    let presence = form
        .get("presence_request_id")
        .filter(|s| !s.trim().is_empty())
        .map(|r| format!("&purpose=presence_request&request={}", r.trim()))
        .unwrap_or_default();
    let back = form.get("back").filter(|s| !s.is_empty()).map(|b| format!("&back={}", crate::forms::url_encode(b))).unwrap_or_default();
    format!("{root}/students/{student_id}/contact?notice=contact-saved-toast{day}{mark}{presence}{back}")
}

async fn log_attempt(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let client_id = form
        .get("client_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .unwrap_or_else(|| uuid_v7((config.now_ms)()));
    let guardian_id = form
        .get("guardian_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let purpose = form.get("purpose").unwrap_or("absence_follow_up");
    let attendance_mark_id = form.get("attendance_mark_id").and_then(|s| Uuid::parse_str(s.trim()).ok());
    // The dial's beacon sends no `outcome` at all. A form that sends one empty chose nothing: it is
    // refused instead of becoming an attempt that quietly has no outcome, and none is ever assumed.
    if form.get("outcome").is_some_and(|s| s.trim().is_empty()) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    let outcome = form.get("outcome").filter(|s| !s.trim().is_empty());
    let note = form.get("note").filter(|s| !s.trim().is_empty());

    contact::start_attempt(
        &req,
        &StartAttemptInput {
            client_id,
            student_id,
            guardian_id,
            attendance_mark_id,
            purpose,
            presence_request_id: form.get("presence_request_id").and_then(|s| Uuid::parse_str(s.trim()).ok()),
            outcome,
            note,
            on: today,
            now,
        },
    )
    .await
    .map_err(|r| map_contact_refusal(r, &auth))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&sheet_path(&root, student_id, &form))))
}

async fn record_outcome(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let attempt_id = params
        .get("attemptId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id: Uuid::nil() }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let outcome = form.get("outcome").unwrap_or("");
    let note = form.get("note").filter(|s| !s.trim().is_empty());
    let updated = contact::record_outcome(&req, attempt_id, outcome, note, now)
        .await
        .map_err(|r| map_contact_refusal(r, &auth))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&sheet_path(&root, updated.student_id, &form))))
}
