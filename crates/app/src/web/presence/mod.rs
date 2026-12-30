//! 038 guardian presence requests on the web (contracts/web-routes.md): the office's compose sheet,
//! list, tracking, group tracking and print page; the guardian's detail and answer; and the pieces
//! other pages show (pupil-record band, Today strip, cover-cancel option, guardian Home cards and the
//! child page's «طلبات المدرسة»). Office pages answer request handlers only (FR-005); the detail
//! answers a linked recipient guardian (FR-033). Nothing here logs a name, reason or note.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use db::context::{Actor, Request};
use db::presence::{self, GuardianState, HandoverInput, Refusal, RowState, SlotInput, Summary};
use domain::Permission;
use domain::presence::{CollectorKind, Reason, SlotPolicy, Source};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::api::presence::{answer_input, problem, send_input};
use crate::auth::Auth;
use crate::data_view::{DataView, ListState};
use crate::queue::{self, Frame};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::jobs::EventsQueue;
use crate::layout::Layout;
use crate::page::Shell;
use crate::presence::{self as words, Viewer};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{now_utc, private_no_store};
use crate::web::students::common::chrome;
use crate::web::{render, see_other};

pub(crate) mod lists;

pub fn routes() -> Router<Config> {
    let r = "/s/{slug}/{role}";
    Router::new()
        .route(&format!("{r}/students/{{studentId}}/presence/new"), get(compose))
        .route(&format!("{r}/students/{{studentId}}/presence"), post(send))
        .route(&format!("{r}/presence"), get(list))
        .route(&format!("{r}/presence/print"), post(list_print))
        .route(&format!("{r}/presence/groups/{{groupId}}"), get(group))
        .route(&format!("{r}/presence/groups/{{groupId}}/print"), get(print).post(group_print))
        .route(&format!("{r}/presence/{{requestId}}"), get(detail))
        .route(&format!("{r}/presence/{{requestId}}/someone-else"), get(detail))
        .route(&format!("{r}/presence/{{requestId}}/answer"), post(answer))
        .route(&format!("{r}/presence/{{requestId}}/remind"), post(remind))
        .route(&format!("{r}/presence/{{requestId}}/handover"), get(detail).post(handover))
        .route(&format!("{r}/presence/{{requestId}}/cancel"), get(detail).post(cancel))
        .route(&format!("{r}/presence/{{requestId}}/close"), post(close))
}

pub fn root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()))
}

/// The 004 call sheet opened for a request (FR-024).
fn call_href(actor: &Actor, r: &presence::RequestView) -> String {
    format!("{}/students/{}/contact?purpose=presence_request&request={}", root(actor), r.student_id, r.id)
}

/// Where the office adds and verifies a pupil's guardians (048 FR-016).
fn family_tab(actor: &Actor, student: Uuid) -> String {
    format!("{}/students/{student}?tab=guardians", root(actor))
}

/// The group list an action of one of its rows returns to (FR-065): `back` is `<group id>?<view and search>`. The
/// address is rebuilt from what the list knows, so nothing else can be put in it.
pub(crate) fn group_address(actor: &Actor, back: Option<&str>) -> Option<String> {
    let (id, query) = back?.split_once('?').unwrap_or((back?, ""));
    let base = format!("{}/presence/groups/{}", root(actor), Uuid::parse_str(id).ok()?);
    let form = Form::parse(query.as_bytes());
    Some(ListState::parse(lists::GROUP, form.pairs()).href(&base))
}

fn with_query(address: &str, query: &str) -> String {
    format!("{address}{}{query}", if address.contains('?') { '&' } else { '?' })
}

/// The numbers of a reminder in the address after it, in words (FR-065).
fn reminded_banner(tr: Translator, q: impl Fn(&str) -> Option<String>) -> Option<(String, String)> {
    let n = |k: &str| q(k).and_then(|v| v.parse::<u16>().ok()).map(i64::from);
    let told = presence::Reminded { reminded: n("reminded")?, unreachable: n("unreachable").unwrap_or(0) };
    let text = words::reminded_label(tr, told);
    (!text.is_empty()).then(|| (if told.unreachable > 0 { "warning" } else { "success" }.to_string(), text))
}

fn id(p: &HashMap<String, String>, name: &str, auth: &Auth) -> Result<Uuid, Problem> {
    p.get(name).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn office(auth: &Auth, req: &Request<'_>) -> Result<(), Problem> {
    if domain::presence::is_request_handler(req.actor.role) { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

fn tz(actor: &Actor) -> chrono_tz::Tz {
    actor.school.timezone.parse().unwrap_or(chrono_tz::UTC)
}

/// A school-local date and time from a form; `None` when either is missing or malformed.
fn local_instant(actor: &Actor, date: &str, time: &str) -> Option<DateTime<Utc>> {
    let d = NaiveDate::parse_from_str(date.trim(), "%Y-%m-%d").ok()?;
    let t = NaiveTime::parse_from_str(time.trim(), "%H:%M").ok()?;
    Some(domain::absence::local_to_utc(tz(actor), d, t))
}

/// A short code a redirect carries back to the page (never free text).
fn refusal_code(r: &Refusal) -> &'static str {
    match r {
        Refusal::UrgentOpen(_) => "urgent-open",
        Refusal::Closed => "closed",
        Refusal::NoRecipient => "no-recipient",
        Refusal::Invalid("presence_reason_required") => "reason-required",
        Refusal::Invalid("presence_slots_invalid") => "slots-invalid",
        Refusal::Invalid("presence_answer_kind_invalid") => "answer-invalid",
        _ => "invalid",
    }
}

fn error_banner(tr: Translator, code: Option<&String>) -> Option<String> {
    let key = match code?.as_str() {
        "urgent-open" => "presence-problem-urgent-open",
        "closed" => "presence-problem-closed",
        "no-recipient" => "presence-problem-no-recipient",
        "reason-required" => "presence-problem-reason-required",
        "slots-invalid" => "presence-problem-slots-invalid",
        "answer-invalid" => "presence-problem-answer-invalid",
        _ => "problem-validation-failed",
    };
    Some(tr.t(key))
}

fn web_problem(auth: &Auth, r: Refusal) -> Problem {
    match r {
        // On the web an office page simply does not exist for others (FR-005).
        Refusal::NotHandler => auth.problem(ProblemCode::NotFound),
        r => problem(auth, r),
    }
}

// ---------------------------------------------------------------------------------------------
// Compose (FR-001 to FR-008)

pub struct Choice {
    pub value: String,
    pub label: String,
    pub checked: bool,
}

pub struct RecipientView {
    pub id: String,
    pub name: String,
    pub relationship: String,
    pub checked: bool,
    pub flags: String,
    pub app_active: bool,
}

#[derive(Template)]
#[template(path = "presence/compose.html")]
struct ComposePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    urgent: bool,
    urgent_href: String,
    meeting_href: String,
    student_name: String,
    problem: Option<String>,
    open_href: String,
    reasons: Vec<Choice>,
    policies: Vec<Choice>,
    recipients: Vec<RecipientView>,
    /// Linked guardians no request goes to until their relationship is verified: name and record.
    unverified: Vec<(String, String)>,
    unverified_text: String,
    /// The pupil's call sheet, with the contact permission only.
    call_href: String,
    escalation_line: String,
    /// The school as the push names it (037 FR-018).
    school: String,
    push_preview: String,
    in_app_preview: String,
    none_reachable: bool,
    confirm: bool,
    slots: Vec<usize>,
}

async fn compose(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student = id(&p, "studentId", &auth)?;
    let urgent = q.get("urgency").map(String::as_str) != Some("non_urgent");
    let extra = q.get("guardian").and_then(|g| Uuid::parse_str(g).ok());
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let r = presence::recipients(&req, student).await.map_err(|e| web_problem(&auth, e))?;
    let role_root = root(&req.actor);
    let base = format!("{role_root}/students/{student}");
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let title = tr0.t("presence-app-compose-title");
    let school = crate::page::display_name_for(tr0.lang, Some(&req.actor.school.name_ar), req.actor.school.name_latin.as_deref());
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let contact = req.actor.has_permission(domain::Permission::ContactVisibility);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let first = r.guardians.iter().map(|g| g.priority).min().unwrap_or(1);
    let recipients: Vec<RecipientView> = r
        .guardians
        .iter()
        .map(|g| {
            let mut flags = Vec::new();
            if g.receives_attendance {
                flags.push(tr.t("presence-app-flag-attendance"));
            }
            if g.number_verified {
                flags.push(tr.t("presence-app-flag-verified"));
            }
            flags.push(tr.t(if g.app_active { "presence-app-flag-app" } else { "presence-app-flag-no-app" }));
            RecipientView {
                id: g.guardian_id.to_string(),
                name: g.name.clone(),
                relationship: words::relationship(tr, &g.relationship),
                checked: g.default_selected(urgent, first) || Some(g.guardian_id) == extra,
                flags: flags.join(" · "),
                app_active: g.app_active,
            }
        })
        .collect();
    let none_reachable = !recipients.iter().any(|g| g.checked && g.app_active);
    let page = ComposePage {
        layout,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{base}?tab=guardians"),
        action: format!("{base}/presence"),
        urgent,
        urgent_href: format!("{base}/presence/new?urgency=urgent"),
        meeting_href: format!("{base}/presence/new?urgency=non_urgent"),
        unverified: r.unverified.iter().map(|(id, name)| (name.clone(), format!("{role_root}/guardians/{id}"))).collect(),
        unverified_text: tr.t_args("presence-guardians-unverified", &Args::new().str("name", r.student_name.clone())),
        call_href: if contact { format!("{base}/contact") } else { String::new() },
        student_name: r.student_name.clone(),
        problem: error_banner(tr, q.get("error")),
        open_href: r.open_urgent.filter(|_| urgent).map(|id| format!("{role_root}/presence/{id}")).unwrap_or_default(),
        reasons: Reason::CHOOSABLE
            .iter()
            .map(|x| Choice { value: x.code().into(), label: words::reason_label(tr, *x), checked: false })
            .collect(),
        policies: [SlotPolicy::Slots, SlotPolicy::SlotsOrPropose, SlotPolicy::GuardianProposes]
            .iter()
            .enumerate()
            .map(|(i, x)| Choice {
                value: x.code().into(),
                label: tr.t(&format!("presence-app-policy-{}", x.code().replace('_', "-"))),
                checked: i == 0,
            })
            .collect(),
        recipients,
        escalation_line: tr.t_args("presence-app-escalation-line", &Args::new().num("minutes", i64::from(r.escalation_minutes))),
        push_preview: tr.t_args(if urgent { "push-urgent-request" } else { "push-neutral" }, &Args::new().str("school", school.clone())),
        school,
        in_app_preview: words::notice_body(tr, urgent, None),
        none_reachable,
        confirm: q.get("error").is_some_and(|e| e == "no-recipient") || none_reachable,
        slots: (0..domain::presence::MAX_SLOTS).collect(),
        tr,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn send(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = id(&p, "studentId", &auth)?;
    let form = Form::parse(&body);
    let urgency = if form.get("urgency") == Some("non_urgent") { "non_urgent" } else { "urgent" };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let base = format!("{}/students/{student}", root(&req.actor));
    let back = |code: &str| see_other(&format!("{base}/presence/new?urgency={urgency}&error={code}"));
    let mut slots = Vec::new();
    for i in 0..domain::presence::MAX_SLOTS {
        let (d, t) = (form.text(&format!("slot_date_{i}")), form.text(&format!("slot_time_{i}")));
        if d.is_empty() && t.is_empty() {
            continue;
        }
        let Some(starts_at) = local_instant(&req.actor, &d, &t) else {
            return Ok(back("slots-invalid"));
        };
        let duration_min = form.text(&format!("slot_min_{i}")).parse().unwrap_or(30);
        slots.push(SlotInput { starts_at, duration_min });
    }
    let reply_by = form.optional("reply_by").map(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d"));
    let reply_by = match reply_by {
        Some(Ok(d)) => Some(d),
        Some(Err(_)) => return Ok(back("slots-invalid")),
        None => None,
    };
    let urgent = urgency == "urgent";
    let guardians = form.all("guardian").iter().filter_map(|g| Uuid::parse_str(g).ok()).collect();
    let Some(input) = send_input(
        urgency,
        if urgent { Some(form.get("reason").unwrap_or("")) } else { None }.filter(|r| !r.is_empty()),
        if urgent { form.optional("note") } else { None },
        if urgent { None } else { form.optional("subject") },
        if urgent { None } else { form.optional("message") },
        if urgent { None } else { form.get("slot_policy") },
        if urgent { Vec::new() } else { slots },
        if urgent { None } else { reply_by },
        guardians,
        form.get("confirm_no_recipient").is_some(),
    ) else {
        return Ok(back("invalid"));
    };
    let body_text = words::notice_body(words::school_translator(&req.actor), urgent, input.subject.as_deref());
    let key = crate::http::uuid_v7((config.now_ms)());
    match presence::send(&req, student, input, &body_text, key).await {
        Ok(sent) => {
            let delay = presence::escalation_minutes(&req.tx).await.map_err(|e| auth.internal(e))?;
            let school = req.actor.school_id;
            let to = format!("{}/presence/{}", root(&req.actor), sent.request_id);
            req.commit().await.map_err(|e| auth.internal(e))?;
            let scheduled = if urgent { vec![(sent.request_id, sent.next_escalation_at)] } else { Vec::new() };
            words::after_send(queue.as_ref().map(|q| &q.0), school, sent.intents, &scheduled, delay).await;
            Ok(private_no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(Refusal::UrgentOpen(open)) if !open.is_nil() => Ok(private_no_store(see_other(&format!("{}/presence/{open}", root(&req.actor))))),
        Err(e) => Ok(private_no_store(back(refusal_code(&e)))),
    }
}

// ---------------------------------------------------------------------------------------------
// Lists and tracking (FR-021, FR-022, FR-032)

fn chip_kind(s: RowState) -> &'static str {
    match s {
        RowState::CallMe | RowState::NoGuardian | RowState::NotReached => "absent",
        RowState::NoAnswer => "late",
        RowState::Coming | RowState::SomeoneElse | RowState::Answered | RowState::HandedOver => "present",
        RowState::Cancelled | RowState::Closed => "neutral",
    }
}

async fn list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(q): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = ListState::parse(lists::LIST, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, _) = lists::list_load(&req, tr, now_utc(&config)).await.map_err(|e| web_problem(&auth, e))?;
    let list = queue::data_view(tr, &fmt, &state, &lists::list_spec(tr, format!("{}/presence", root(&req.actor))), &items);
    let frame = Frame::default();
    queue::respond(&req, &auth, &headers, list, "presence-web-list-title", frame).await
}

async fn list_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &config, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(lists::LIST, form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = lists::list_load(&req, tr, now_utc(config)).await.map_err(|e| web_problem(&auth, e))?;
    queue::print(req, &auth, services, form, &state, &lists::list_spec(tr, String::new()), &items).await
}

async fn group_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, Path(p): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    print_group_rows(auth, &config, &db, &services, &p, &Form::parse(&body)).await
}

pub(crate) async fn print_group_rows(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, p: &HashMap<String, String>, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let g = load_group(&auth, &req, p).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(lists::GROUP, form.pairs().filter(|(k, _)| *k != "cursor"));
    let items = lists::group_items(&req, tr, &g.rows, now_utc(config), None);
    queue::print(req, &auth, services, form, &state, &lists::group_spec(tr, String::new()), &items).await
}

pub struct GuardianView {
    pub id: String,
    pub name: String,
    pub relationship: String,
    pub label: String,
    pub chip: &'static str,
    pub not_reached: bool,
    pub opened: String,
    pub call_href: String,
}

pub struct HistoryView {
    pub at: String,
    pub actor: String,
    pub label: String,
}

pub struct CollectorChoice {
    pub value: String,
    pub label: String,
}

#[derive(Template)]
#[template(path = "presence/tracking.html")]
struct TrackingPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    notice: Option<(String, String)>,
    /// Somebody still has to answer: the reminder is offered (FR-065).
    remindable: bool,
    /// Where the office adds or verifies a guardian, when the request reached none (FR-065).
    family_href: String,
    call_href: String,
    student_name: String,
    urgent: bool,
    open: bool,
    reason: String,
    note: String,
    waiting_place: String,
    subject: String,
    message: String,
    slots: Vec<String>,
    state_label: String,
    sent_line: String,
    replies: String,
    escalated_to: String,
    handover: String,
    cancel_reason: String,
    guardians: Vec<GuardianView>,
    history: Vec<HistoryView>,
    remind_action: String,
    handover_action: String,
    cancel_action: String,
    close_action: String,
    group_href: String,
    collectors: Vec<CollectorChoice>,
    open_dialog: String,
}

async fn detail(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    if !domain::presence::is_request_handler(req.actor.role) {
        return guardian_page(auth, req, request, q, headers).await;
    }
    let d = presence::office_detail(&req, request).await.map_err(|e| web_problem(&auth, e))?;
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let title = words::title(tr0, &d.request);
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = root(&req.actor);
    let can_call = req.actor.has_permission(Permission::ContactVisibility);
    let actor = req.actor.clone();
    req.commit().await.map_err(|e| auth.internal(e))?;
    let back = q.get("back").map(String::as_str);
    let group = group_address(&actor, back);
    let v = words::office_json(tr, &fmt, &d, Viewer::Office, can_call, now);
    let r = &d.request;
    let base = format!("{root}/presence/{}", r.id);
    let summary = Summary { request: r.clone(), guardians: d.guardians.clone(), state: presence::pupil_state(r.state, &d.guardians) };
    let counts = words::Counts::of(std::slice::from_ref(&summary));
    let guardians = d
        .guardians
        .iter()
        .map(|g: &GuardianState| {
            let s = g.row_state(r.state);
            GuardianView {
                id: g.guardian_id.to_string(),
                name: g.name.clone(),
                relationship: words::relationship(tr, &g.relationship),
                label: words::guardian_label(tr, &fmt, g, r),
                chip: chip_kind(s),
                not_reached: s == RowState::NotReached,
                opened: g.opened_at.map(|t| tr.t_args("presence-web-opened", &Args::new().str("time", fmt.time(t)))).unwrap_or_default(),
                // FR-024: the 004 call sheet, opened for this request; only with the contact permission.
                call_href: if can_call { call_href(&actor, r) } else { String::new() },
            }
        })
        .collect();
    let history = v["history"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|h| HistoryView {
                    at: h["at"].as_str().and_then(crate::api::presence::parse_time).map(|t| fmt.datetime(t)).unwrap_or_default(),
                    actor: h["actor"].as_str().unwrap_or_default().to_string(),
                    label: h["label"].as_str().unwrap_or_default().to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    let has_named = d.guardians.iter().any(|g| g.answer.as_ref().is_some_and(|a| a.other_name.is_some()));
    let mut collectors: Vec<CollectorChoice> = d
        .guardians
        .iter()
        .map(|g| CollectorChoice { value: format!("guardian:{}", g.guardian_id), label: format!("{} ({})", g.name, words::relationship(tr, &g.relationship)) })
        .collect();
    if has_named {
        collectors.push(CollectorChoice { value: "named_person".into(), label: tr.t("presence-app-collector-named") });
    }
    collectors.push(CollectorChoice { value: "other".into(), label: tr.t("presence-app-collector-other") });
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let page = TrackingPage {
        layout,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: group.clone().unwrap_or_else(|| r.group_id.map_or_else(|| format!("{root}/presence"), |g| format!("{root}/presence/groups/{g}"))),
        problem: error_banner(tr, q.get("error")),
        notice: reminded_banner(tr, |k| q.get(k).cloned()),
        remindable: d.guardians.iter().any(|g| g.answer.is_none()),
        family_href: if d.guardians.is_empty() { family_tab(&actor, r.student_id) } else { String::new() },
        call_href: if can_call { call_href(&actor, r) } else { String::new() },
        student_name: r.student_name.clone(),
        urgent: r.urgent,
        open: r.state == domain::presence::State::Open,
        reason: text("reasonLabel"),
        note: text("note"),
        waiting_place: text("waitingPlace"),
        subject: text("subject"),
        message: text("message"),
        slots: r.slots.iter().map(|s| words::slot_label(&fmt, tr, s.starts_at, s.duration_min)).collect(),
        state_label: words::state_label(tr, r.state),
        sent_line: tr.t_args("presence-web-sent-by", &Args::new().str("name", r.sent_by.clone()).str("time", fmt.datetime(r.sent_at))),
        replies: words::replies_label(tr, i64::from(summary.answered()), counts.total.max(1)),
        escalated_to: d.escalated_to.clone().map(|n| tr.t_args("presence-app-escalated-to", &Args::new().str("name", n))).unwrap_or_default(),
        handover: v["handover"]["collector"].as_str().map(|c| tr.t_args("presence-history-handed-over", &Args::new().str("collector", c.to_string()))).unwrap_or_default(),
        cancel_reason: r.cancel_reason.clone().map(|x| tr.t_args("presence-app-cancelled-reason", &Args::new().str("reason", x))).unwrap_or_default(),
        guardians,
        history,
        remind_action: format!("{base}/remind"),
        handover_action: match back.filter(|_| group.is_some()) {
            Some(back) => format!("{base}/handover?back={}", crate::forms::url_encode(back)),
            None => format!("{base}/handover"),
        },
        cancel_action: format!("{base}/cancel"),
        close_action: format!("{base}/close"),
        group_href: r.group_id.map(|g| format!("{root}/presence/groups/{g}")).unwrap_or_default(),
        collectors,
        open_dialog: auth.path.rsplit('/').next().filter(|s| *s == "handover" || *s == "cancel").unwrap_or_default().to_string(),
        tr,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn remind(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path(p): Path<HashMap<String, String>>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let to = format!("{}/presence/{request}", root(&req.actor));
    let done = group_address(&req.actor, q.get("back").map(String::as_str)).unwrap_or_else(|| to.clone());
    match presence::remind(&req, request).await {
        Ok((intent, told)) => {
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::inbox::delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
            Ok(private_no_store(see_other(&with_query(&done, &format!("reminded={}&unreachable={}", told.reminded, told.unreachable)))))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(e) => Ok(private_no_store(see_other(&format!("{to}?error={}", refusal_code(&e))))),
    }
}

async fn handover(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>, Query(q): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let form = Form::parse(&body);
    let who = form.text("collector");
    let (kind, guardian_id) = match who.split_once(':') {
        Some(("guardian", g)) => (CollectorKind::Guardian, Uuid::parse_str(g).ok()),
        _ => (CollectorKind::parse(&who).unwrap_or(CollectorKind::Other), None),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let to = format!("{}/presence/{request}", root(&req.actor));
    let done = group_address(&req.actor, q.get("back").map(String::as_str)).unwrap_or_else(|| to.clone());
    let input = HandoverInput { kind, guardian_id, name: form.optional("collector_name"), relationship: form.optional("collector_relationship") };
    match presence::hand_over(&req, request, input).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&done)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        // Corrected on the request's page, which still returns to the group.
        Err(e) => {
            let back = q.get("back").map(|b| format!("&back={}", crate::forms::url_encode(b))).unwrap_or_default();
            Ok(private_no_store(see_other(&format!("{to}?error={}{back}", refusal_code(&e)))))
        }
    }
}

async fn cancel(auth: Auth, Extension(db): Extension<Db>, queue: Option<Extension<EventsQueue>>, Path(p): Path<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let to = format!("{}/presence/{request}", root(&req.actor));
    match presence::cancel(&req, request, &form.text("reason")).await {
        Ok(intent) => {
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::inbox::delivery::announce(queue.as_ref().map(|q| &q.0), school, intent).await;
            Ok(private_no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(e) => Ok(private_no_store(see_other(&format!("{to}?error={}", refusal_code(&e))))),
    }
}

async fn close(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    office(&auth, &req)?;
    let to = format!("{}/presence/{request}", root(&req.actor));
    match presence::close(&req, request).await {
        Ok(()) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(private_no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(e) => Ok(private_no_store(see_other(&format!("{to}?error={}", refusal_code(&e))))),
    }
}

// ---------------------------------------------------------------------------------------------
// Group tracking and print (FR-021, FR-022, FR-025)

#[derive(Template)]
#[template(path = "presence/group.html")]
struct GroupPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    session_label: String,
    waiting_place: String,
    replies: String,
    notice: Option<(String, String)>,
    counts: Vec<String>,
    print_href: String,
    list: DataView,
    excluded: Vec<String>,
}

async fn load_group(auth: &Auth, req: &Request<'_>, p: &HashMap<String, String>) -> Result<presence::GroupView, Problem> {
    let g = id(p, "groupId", auth)?;
    office(auth, req)?;
    presence::group(req, g).await.map_err(|e| web_problem(auth, e))
}

fn counts_lines(tr: Translator, c: &words::Counts) -> Vec<String> {
    [
        ("presence-app-count-call-me", c.call_me),
        ("presence-app-count-no-guardian", c.no_guardian),
        ("presence-app-count-not-reached", c.not_reached),
        ("presence-app-count-no-answer", c.no_answer),
        ("presence-app-count-coming", c.coming),
        ("presence-app-count-someone-else", c.someone_else),
        ("presence-app-count-handed-over", c.handed_over),
    ]
    .iter()
    .map(|(k, n)| tr.t_args(k, &Args::new().num("total", *n)))
    .collect()
}

fn excluded_lines(tr: Translator, g: &presence::GroupView, names: &HashMap<Uuid, String>) -> Vec<String> {
    g.excluded
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|e| {
                    let cause = domain::presence::Exclusion::parse(e["cause"].as_str()?)?;
                    let student = Uuid::parse_str(e["studentId"].as_str()?).ok()?;
                    Some(format!("{} · {}", names.get(&student).cloned().unwrap_or_default(), tr.t(cause.label_key())))
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn group(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    Query(q): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let g = load_group(&auth, &req, &p).await?;
    let names: HashMap<Uuid, String> = presence::group_preview(&req, g.session_id)
        .await
        .map_err(|e| web_problem(&auth, e))?
        .into_iter()
        .map(|x| (x.student_id, x.name))
        .collect();
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let title = tr0.t("presence-ios-group-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = root(&req.actor);
    let state = ListState::parse(lists::GROUP, q.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let back = state.href(&g.id.to_string());
    let items = lists::group_items(&req, tr, &g.rows, now_utc(&config), Some(&back));
    let list = queue::data_view(tr, &fmt, &state, &lists::group_spec(tr, format!("{root}/presence/groups/{}", g.id)), &items);
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(private_no_store(render(StatusCode::OK, &crate::data_view::Fragment { v: list }, &headers)?));
    }
    req.commit().await.map_err(|e| auth.internal(e))?;
    let v = crate::api::presence::group_json(tr, &fmt, &g, now_utc(&config));
    let c = words::Counts::of(&g.rows);
    let page = GroupPage {
        layout,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}/office/today"),
        session_label: v["sessionLabel"].as_str().unwrap_or_default().to_string(),
        waiting_place: v["waitingPlace"].as_str().unwrap_or_default().to_string(),
        replies: words::replies_label(tr, c.answered, c.total),
        notice: reminded_banner(tr, |k| q.iter().find(|(name, _)| name == k).map(|(_, v)| v.clone())),
        counts: counts_lines(tr, &c),
        print_href: format!("{root}/presence/groups/{}/print", g.id),
        list,
        excluded: excluded_lines(tr, &g, &names),
        tr,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

#[derive(Template)]
#[template(path = "print/table.html")]
struct PrintPage {
    head: crate::pdf::Head,
    title: String,
    heading: String,
    more: Vec<crate::web::directory_print::Part>,
    chips: Vec<String>,
    columns: Vec<String>,
    numeric: Vec<usize>,
    days: Vec<(usize, String)>,
    total: Vec<String>,
    rows: Vec<Vec<String>>,
    empty: String,
    note: String,
}

/// FR-025: pupil, guardians asked, answer and collector; never the reason. Recorded in each history
/// once the PDF exists (045 FR-007). The last two columns leave room to write and sign at the door.
async fn print(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<crate::services::Services>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let g = load_group(&auth, &req, &p).await?;
    crate::pdf::mark(&req).await.map_err(|e| auth.internal(e))?;
    presence::printed(&req, g.id).await.map_err(|e| web_problem(&auth, e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut rows = Vec::with_capacity(g.rows.len());
    for s in &g.rows {
        // The hand-over is on the request detail; one read per pupil of a ≈40-pupil group.
        let d = presence::office_detail(&req, s.request.id).await.map_err(|e| web_problem(&auth, e))?;
        let v = words::office_json(tr, &fmt, &d, Viewer::Mcp, false, now_utc(&config));
        rows.push(vec![
            s.request.student_name.clone(),
            s.guardians.iter().map(|x| format!("{} ({})", x.name, words::relationship(tr, &x.relationship))).collect::<Vec<_>>().join("، "),
            words::row_state_label(tr, s.state),
            v["handover"]["collector"].as_str().unwrap_or_default().to_string(),
            String::new(),
        ]);
    }
    let label = crate::api::presence::group_json(tr, &fmt, &g, now_utc(&config))["sessionLabel"].as_str().unwrap_or_default().to_string();
    let page = PrintPage {
        heading: String::new(),
        more: Vec::new(),
        numeric: Vec::new(),
        days: Vec::new(),
        total: Vec::new(),
        head: crate::pdf::head(&req, &services).await,
        title: tr.t("presence-web-print-title"),
        chips: vec![label],
        columns: ["ui-col-name", "presence-app-recipients", "ui-col-status", "presence-app-collector-name", "pdf-signature"].map(|k| tr.t(k)).to_vec(),
        rows,
        empty: tr.t("directory-print-empty"),
        note: String::new(),
    };
    let html = page.render().map_err(|e| auth.internal(e))?;
    let bytes = match crate::pdf::render(&req, &services, &html).await {
        Ok(bytes) => bytes,
        Err(error) => {
            crate::pdf::undo(&req).await.map_err(|e| auth.internal(e))?;
            return Err(crate::pdf::refuse(&auth, req, error).await);
        }
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(crate::pdf::file(bytes, "collection-list"))
}

// ---------------------------------------------------------------------------------------------
// Guardian (FR-013 to FR-017, FR-031)

pub struct CoGuardianView {
    pub name: String,
    pub answer: String,
}

pub struct SlotView {
    pub id: String,
    pub label: String,
    pub chosen: bool,
}

#[derive(Template)]
#[template(path = "presence/guardian_detail.html")]
struct GuardianPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    student_name: String,
    urgent: bool,
    can_answer: bool,
    reason: String,
    note: String,
    waiting_place: String,
    subject: String,
    message: String,
    reply_by: String,
    state_line: String,
    my_answer: String,
    label_coming: String,
    label_someone: String,
    label_call_me: String,
    co_guardians: Vec<CoGuardianView>,
    school_phone: String,
    action: String,
    slots: Vec<SlotView>,
    can_propose: bool,
    reply_href: String,
    someone_open: bool,
}

async fn guardian_page(auth: Auth, req: Request<'_>, request: Uuid, q: HashMap<String, String>, headers: HeaderMap) -> Result<Response, Problem> {
    let d = presence::guardian_detail(&req, request).await.map_err(|e| web_problem(&auth, e))?;
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let title = words::title(tr0, &d.request);
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let me = words::gender(req.actor.form_of_address.as_deref());
    let root = root(&req.actor);
    let home = crate::web::students::common::home_path(&req.actor);
    let inbox_base = school_path(&req.actor.school.slug, format_args!("/{}/inbox", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    let v = words::guardian_json(tr, &fmt, &d, me);
    let r = &d.request;
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let my_answer = v["myAnswer"]["label"]
        .as_str()
        .map(|a| tr.t_args("presence-app-your-answer", &Args::new().str("answer", a.to_string())))
        .unwrap_or_else(|| v["labels"]["waiting"].as_str().unwrap_or_default().to_string());
    let state_line = match r.state {
        domain::presence::State::Open => String::new(),
        domain::presence::State::Cancelled => r.cancel_reason.clone().map_or_else(|| words::state_label(tr, r.state), |x| tr.t_args("presence-app-cancelled-reason", &Args::new().str("reason", x))),
        _ => v["handover"]["collector"]
            .as_str()
            .map(|c| tr.t_args("presence-history-handed-over", &Args::new().str("collector", c.to_string())))
            .unwrap_or_else(|| words::state_label(tr, r.state)),
    };
    let chosen = d.me.answer.as_ref().and_then(|a| a.slot_id);
    let page = GuardianPage {
        layout,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: home,
        problem: error_banner(tr, q.get("error")),
        student_name: r.student_name.clone(),
        urgent: r.urgent,
        can_answer: v["canAnswer"].as_bool().unwrap_or(false),
        reason: text("reasonLabel"),
        note: text("note"),
        waiting_place: text("waitingPlace"),
        subject: text("subject"),
        message: text("message"),
        reply_by: r.reply_by.map(|x| tr.t_args("presence-app-reply-by", &Args::new().str("date", fmt.date(x)))).unwrap_or_default(),
        state_line,
        my_answer,
        label_coming: v["labels"]["coming"].as_str().unwrap_or_default().to_string(),
        label_someone: v["labels"]["someoneElse"].as_str().unwrap_or_default().to_string(),
        label_call_me: v["labels"]["callMe"].as_str().unwrap_or_default().to_string(),
        co_guardians: d
            .others
            .iter()
            .map(|g| CoGuardianView {
                name: format!("{} ({})", g.name, words::relationship(tr, &g.relationship)),
                answer: g
                    .answer
                    .as_ref()
                    .map(|a| words::answer_label(tr, &fmt, a, words::gender(g.form.as_deref()), &r.slots))
                    .unwrap_or_else(|| tr.t("presence-app-no-answer-yet")),
            })
            .collect(),
        school_phone: d.school_phone.clone().unwrap_or_default(),
        action: format!("{root}/presence/{}/answer", r.id),
        slots: r
            .slots
            .iter()
            .map(|s| SlotView { id: s.id.to_string(), label: words::slot_label(&fmt, tr, s.starts_at, s.duration_min), chosen: Some(s.id) == chosen })
            .collect(),
        can_propose: r.slot_policy.is_some_and(SlotPolicy::allows_proposal),
        // 005 FR-013: the private reply of the item's notice.
        reply_href: format!("{inbox_base}/notices/{}", r.id),
        someone_open: auth.path.ends_with("/someone-else"),
        tr,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn answer(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let request = id(&p, "requestId", &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let to = format!("{}/presence/{request}", root(&req.actor));
    let proposed = match (form.optional("proposed_date"), form.optional("proposed_time")) {
        (Some(d), Some(t)) => local_instant(&req.actor, &d, &t),
        _ => None,
    };
    let Some(input) = answer_input(
        &form.text("kind"),
        form.text("eta_min").parse().ok(),
        form.optional("other_name"),
        form.optional("other_relationship"),
        form.optional("slot_id").and_then(|s| Uuid::parse_str(&s).ok()),
        proposed,
        Source::Web,
    ) else {
        return Ok(private_no_store(see_other(&format!("{to}?error=answer-invalid"))));
    };
    match presence::answer(&req, request, input).await {
        Ok(done) => {
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::inbox::delivery::announce_staff(queue.as_ref().map(|q| &q.0), school, done.staff_alerts).await;
            Ok(private_no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(Refusal::Missing) => Err(auth.problem(ProblemCode::NotFound)),
        Err(e) => Ok(private_no_store(see_other(&format!("{to}?error={}", refusal_code(&e))))),
    }
}

// ---------------------------------------------------------------------------------------------
// Pieces of other pages

/// The pupil record's band action, per-row action and running-request banner (FR-022). `None` for
/// anyone but a request handler, so a teacher or finance officer sees nothing.
pub struct RecordBand {
    pub compose_href: String,
    pub compose_label: String,
    pub row_label: String,
    pub banners: Vec<(String, String, String)>,
}

pub async fn record_band(req: &Request<'_>, tr: Translator, student: Uuid) -> db::Result<Option<RecordBand>> {
    if !domain::presence::is_request_handler(req.actor.role) {
        return Ok(None);
    }
    let open = match presence::for_student(req, student).await {
        Ok(rows) => rows,
        Err(Refusal::Db(e)) => return Err(e),
        Err(_) => Vec::new(),
    };
    let root = root(&req.actor);
    let banners = open
        .iter()
        .map(|s| {
            let answered = i64::from(s.answered());
            (
                tr.t(if s.request.urgent { "presence-web-banner-urgent" } else { "presence-web-banner-meeting" }),
                words::replies_label(tr, answered, 1),
                format!("{root}/presence/{}", s.request.id),
            )
        })
        .collect();
    Ok(Some(RecordBand {
        compose_href: format!("{root}/students/{student}/presence/new?urgency=urgent"),
        compose_label: tr.t("presence-app-compose-title"),
        row_label: tr.t("presence-web-ask"),
        banners,
    }))
}

/// The Today strip (FR-023): running urgent requests, one line each, with the tracking link; the
/// session row note «ردود الأولياء n/m»; and whether the rail shows a badge. Handlers only.
pub struct TodayPresence {
    pub by_session: HashMap<Uuid, (String, String)>,
}

/// The replies of each cancelled session's group request (038 FR-022), for the day's rows. The
/// unanswered urgent requests are Home's and الإشعارات's (046 FR-008).
pub async fn today(
    req: &Request<'_>,
    tr: Translator,
    day: NaiveDate,
) -> db::Result<Option<TodayPresence>> {
    if !domain::presence::is_request_handler(req.actor.role) {
        return Ok(None);
    }
    let fail = |e: Refusal| match e {
        Refusal::Db(e) => e,
        _ => db::Error::Data("presence".into()),
    };
    let groups = presence::groups_on(req, day).await.map_err(fail)?;
    let root = root(&req.actor);
    let by_session = groups
        .into_iter()
        .map(|(session, group, answered, total)| (session, (words::replies_label(tr, answered, total), format!("{root}/presence/groups/{group}"))))
        .collect();
    Ok(Some(TodayPresence { by_session }))
}

/// The group request as a confirmation shows it (FR-009 to FR-012, FR-053): counts, who is left out and
/// why, and what guardians will read for `why`.
pub struct CoverOption {
    pub pupils: String,
    /// The pupils nobody will be told about, empty when there are none (FR-065).
    pub without_recipient: String,
    pub included: bool,
    pub excluded: Vec<String>,
    pub preview: String,
    pub default_place: String,
}

pub fn cover_option(tr: Translator, pupils: &[presence::GroupPupil], why: Reason) -> CoverOption {
    let v = crate::api::presence::group_preview_json(tr, pupils, why);
    let n = |k: &str| v[k].as_i64().unwrap_or(0);
    CoverOption {
        pupils: tr.t_args(
            "presence-app-group-counts",
            &Args::new().num("students", n("pupilCount")).num("guardians", n("recipientCount")).num("total", n("withoutAppCount")),
        ),
        without_recipient: match n("withoutRecipient") {
            0 => String::new(),
            count => tr.t_args("presence-app-group-without-recipient", &Args::new().num("count", count)),
        },
        included: n("pupilCount") > 0,
        excluded: v["excluded"]
            .as_array()
            .map(|a| a.iter().map(|e| format!("{} · {}", e["name"].as_str().unwrap_or_default(), e["causeLabel"].as_str().unwrap_or_default())).collect())
            .unwrap_or_default(),
        preview: v["messagePreview"].as_str().unwrap_or_default().to_string(),
        default_place: tr.t("presence-waiting-place-default"),
    }
}

/// One guardian Home card or child-page row of a presence request (FR-018, FR-019).
pub struct GuardianCard {
    pub title: String,
    pub child: String,
    pub state: String,
    pub href: String,
    pub urgent: bool,
    pub open: bool,
}

/// The guardian's presence requests: open ones for Home (`student = None`), or every request of one
/// child for its page (open first, then past). Only presence items; others are 005's.
pub async fn guardian_cards(req: &Request<'_>, tr: Translator, student: Option<Uuid>, names: &[(Uuid, String)]) -> db::Result<Vec<GuardianCard>> {
    if req.actor.role != domain::Role::Guardian {
        return Ok(Vec::new());
    }
    let items = match db::inbox::child_items(req, student, student.is_none()).await {
        Ok(items) => items,
        Err(db::inbox::Refusal::Db(e)) => return Err(e),
        Err(_) => return Ok(Vec::new()),
    };
    let ids: Vec<Uuid> = items.iter().filter(|i| i.item_type == domain::presence::ITEM_TYPE).map(|i| i.notice_id).collect();
    // The guardian's own latest answer and the request state, in one read (no "opened" receipt).
    let rows = req
        .tx
        .query_typed(
            "SELECT r.id, r.state, mine.kind, slot.starts_at, slot.duration_min,
                    coalesce(hp.name_ar, hp.name_latin, h.collector_name), h.recorded_at
             FROM presence_requests r
             LEFT JOIN LATERAL (SELECT a.kind, a.slot_id FROM presence_answers a
                     JOIN guardians g ON g.school_id = a.school_id AND g.id = a.guardian_id
                     WHERE a.school_id = r.school_id AND a.request_id = r.id AND g.person_id = app.current_person_id()
                     ORDER BY a.created_at DESC, a.id DESC LIMIT 1) mine ON true
             LEFT JOIN presence_request_slots slot ON slot.school_id = r.school_id AND slot.id = mine.slot_id
             LEFT JOIN presence_handovers h ON h.school_id = r.school_id AND h.request_id = r.id
             LEFT JOIN guardians hg ON hg.school_id = h.school_id AND hg.id = h.guardian_id
             LEFT JOIN persons hp ON hp.school_id = hg.school_id AND hp.id = hg.person_id
             WHERE r.school_id = app.current_school_id() AND r.id = ANY ($1)",
            &[(&ids, db::tokio_postgres::types::Type::UUID_ARRAY)],
        )
        .await?;
    let me = words::gender(req.actor.form_of_address.as_deref());
    let root = root(&req.actor);
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, tr);
    Ok(items
        .iter()
        .filter(|i| i.item_type == domain::presence::ITEM_TYPE)
        .filter_map(|i| {
            let row = rows.iter().find(|r| r.get::<_, Uuid>(0) == i.notice_id)?;
            let state = domain::presence::State::parse(row.get::<_, &str>(1))?;
            let answered: Option<String> = row.get(2);
            let slot: Option<(chrono::DateTime<chrono::Utc>, i16)> = row.get::<_, Option<chrono::DateTime<chrono::Utc>>>(3).zip(row.get(4));
            let collector: Option<(String, chrono::DateTime<chrono::Utc>)> = row.get::<_, Option<String>>(5).zip(row.get(6));
            // FR-019: each row says how it ended (who collected the child, the chosen slot, cancelled).
            let line = match (state, answered, slot, collector) {
                (domain::presence::State::HandedOver, _, _, Some((who, at))) => {
                    tr.t_args("presence-app-collected", &Args::new().str("collector", who).str("time", fmt.datetime(at)))
                }
                (_, _, Some((at, minutes)), _) if state != domain::presence::State::Cancelled => {
                    tr.t_args("presence-answer-slot", &Args::new().gender(me).str("slot", words::slot_label(&fmt, tr, at, minutes)))
                }
                (domain::presence::State::Open, None, _, _) => tr.t_args("presence-waiting-for-you", &Args::new().gender(me)),
                (domain::presence::State::Open, Some(_), _, _) => tr.t_args("presence-web-answered", &Args::new().gender(me)),
                (s, _, _, _) => words::state_label(tr, s),
            };
            Some(GuardianCard {
                title: i.title.clone(),
                child: names.iter().find(|(id, _)| *id == i.student_id).map(|(_, n)| n.clone()).unwrap_or_default(),
                state: line,
                href: format!("{root}/presence/{}", i.notice_id),
                urgent: i.urgent,
                open: i.open,
            })
        })
        .collect())
}
