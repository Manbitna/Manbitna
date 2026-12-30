//! A pupil's announced absences on the web (059), for the guardians and the office:
//! `GET /s/{slug}/{role}/child/{studentId}/absences`. The list is the page; `?new=1`, `?change={id}` and
//! `?cancel={id}` open their form in a sheet over it, so everything works without script. The reason is on this
//! page and on no other (FR-013), and never in an address.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Days, NaiveDate};
use db::context::{Actor, Request};
use db::pupil_absences::{self as notices, Change, Notice, Refusal, Report, Written};
use domain::Action;
use domain::pupil_absence::{Category, Channel, DayError, REASON_MAX, Span};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name, with_return};
use crate::pupil_absences::{allow, by, channel, day_code, event_code, offered, state};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::attendance_ui::private_no_store;
use crate::web::students::common::{chrome, date_cfg};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    let p = "/s/{slug}/{role}/child/{studentId}/absences";
    Router::new()
        .route(p, get(show).post(report))
        .route(&format!("{p}/{{noticeId}}"), post(change))
        .route(&format!("{p}/{{noticeId}}/cancel"), post(cancel))
}

/// The page of a pupil's reports, in the caller's role.
pub fn path(actor: &Actor, student: Uuid) -> String {
    school_path(&actor.school.slug, format_args!("/{}/child/{student}/absences", actor.role.as_str()))
}

/// The days of a report as a person reads them: one day, or from one to another.
pub fn days_text(tr: Translator, fmt: &SchoolFormat, span: Span) -> String {
    if span.first == span.last {
        return fmt.session_day(span.first);
    }
    tr.t_args("absence-notice-range", &Args::new().str("from", fmt.session_day(span.first)).str("to", fmt.session_day(span.last)))
}

/// One report, as the list shows it.
pub struct Item {
    pub days: String,
    pub state: String,
    pub category: String,
    /// "Reported · you · Tuesday 29 December 08:10", latest first.
    pub history: Vec<String>,
    pub change_href: String,
    pub cancel_href: String,
}

/// The new or changed report in its sheet, with what was typed and why it was refused.
struct Editor {
    title: String,
    action: String,
    submit: String,
    client_id: String,
    version: String,
    /// `today`, `tomorrow` or `other`.
    day: String,
    days: Vec<Choice>,
    first: String,
    last: String,
    day_error: String,
    /// A guardian's started report keeps its first day.
    first_fixed: String,
    category: String,
    categories: Vec<Choice>,
    category_error: String,
    /// Asked of the office only.
    channels: Vec<Choice>,
    channel: String,
    channel_error: String,
    ask_reason: bool,
    reason: String,
    reason_error: String,
}

struct Canceller {
    action: String,
    version: String,
    days: String,
    body: String,
    ask_reason: bool,
    reason: String,
    reason_error: String,
}

#[derive(Template)]
#[template(path = "family/absences.html")]
struct AbsencesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    /// This page without a sheet.
    here: String,
    notice: Option<String>,
    problem: Option<String>,
    items: Vec<Item>,
    editor: Option<Editor>,
    canceller: Option<Canceller>,
    dates: DateCfg,
    reason_max: usize,
}

/// What the sheet over the list is about.
enum Sheet {
    None,
    New,
    Change(Uuid),
    Cancel(Uuid),
}

/// A refused form, shown again.
struct Again<'a> {
    form: &'a Form,
    refusal: Refused,
    status: StatusCode,
}

enum Refused {
    Day(String),
    Category,
    Channel,
    Reason,
    /// Said above the list, whose rows show the present state.
    Page(String),
}

fn id(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params.get(name).and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn choices<const N: usize>(tr: Translator, codes: [&str; N], prefix: &str) -> Vec<Choice> {
    codes.into_iter().map(|c| Choice::new(c, tr.t(&format!("{prefix}{c}")))).collect()
}

/// The pupil's reports as the list shows them, for this page and the child's page.
pub fn items(req: &Request<'_>, tr: Translator, list: &[Notice], base: &str, back: &str) -> Vec<Item> {
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let office = req.actor.role.is_office();
    let href = |what: &str, id: Uuid| with_return(&format!("{base}?{what}={id}"), back);
    list.iter()
        .map(|n| {
            let state = state(n, req.actor.school.today);
            let open = n.open(req.actor.school.today, office);
            Item {
                days: days_text(tr, &fmt, n.current().span),
                state: tr.t(&format!("absence-notice-state-{state}")),
                category: n.current().category.map(|c| tr.t(&format!("absence-notice-category-{}", c.code()))).unwrap_or_default(),
                history: (0..n.versions.len())
                    .map(|i| {
                        let v = &n.versions[i];
                        let who = if office { v.actor_name.clone() } else { tr.t(&format!("absence-notice-by-{}", by(v, req.actor.membership_id))) };
                        let mut parts = vec![tr.t(&format!("absence-notice-event-{}", event_code(n.event(i)))), who, fmt.datetime(v.at)];
                        if n.versions.len() > 1 {
                            parts.push(days_text(tr, &fmt, v.span));
                        }
                        if office {
                            parts.push(tr.t(&format!("absence-notice-channel-{}", v.channel.code())));
                            parts.extend(v.office_reason.clone());
                        }
                        parts.join(" · ")
                    })
                    .collect(),
                change_href: if open { href("change", n.id) } else { String::new() },
                cancel_href: if open { href("cancel", n.id) } else { String::new() },
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn editor(req: &Request<'_>, tr: Translator, current: Option<&Notice>, again: Option<&Again<'_>>, action: String, now_ms: u64) -> Editor {
    let today = req.actor.school.today;
    let office = req.actor.role.is_office();
    let form = again.map(|a| a.form);
    let typed = |name: &str| form.map(|f| f.text(name)).unwrap_or_default();
    let now = current.map(Notice::current);
    let fixed = now.filter(|v| !office && v.span.started(today)).map(|v| v.span.first);
    let (day, first, last) = match (form, now) {
        (Some(_), _) => (typed("day"), typed("first"), typed("last")),
        (None, Some(v)) => ("other".into(), v.span.first.to_string(), v.span.last.to_string()),
        (None, None) => ("today".into(), String::new(), String::new()),
    };
    let refused = again.map(|a| &a.refusal);
    let error = |on: bool, key: &str| if on { tr.t(key) } else { String::new() };
    Editor {
        title: tr.t(match (current.is_some(), office) {
            (true, _) => "absence-notice-change-title",
            (false, true) => "absence-notice-office-record",
            (false, false) => "absence-notice-action",
        }),
        action,
        submit: tr.t(match (current.is_some(), office) {
            (true, _) => "absence-notice-save",
            (false, true) => "action-save",
            (false, false) => "absence-notice-send",
        }),
        // Chosen when the form opens and kept through a refusal, so that a second tap records nothing twice.
        client_id: if current.is_none() { form.and_then(|f| Uuid::parse_str(&f.text("client_id")).ok()).unwrap_or_else(|| uuid_v7(now_ms)).to_string() } else { String::new() },
        version: now.map(|v| v.version.to_string()).unwrap_or_default(),
        day,
        // A change names its days; the shortcuts are for a new report.
        days: if current.is_some() {
            Vec::new()
        } else {
            vec![Choice::new("today", tr.t("absence-notice-today")), Choice::new("tomorrow", tr.t("absence-notice-tomorrow")), Choice::new("other", tr.t("absence-notice-other-days"))]
        },
        first,
        last,
        day_error: match refused {
            Some(Refused::Day(text)) => text.clone(),
            _ => String::new(),
        },
        first_fixed: fixed.map(|d| tr.t_args("absence-notice-first-fixed", &Args::new().str("date", SchoolFormat::new(&req.actor.school, tr).session_day(d)))).unwrap_or_default(),
        category: if form.is_some() { typed("category") } else { now.and_then(|v| v.category).map(|c| c.code().to_string()).unwrap_or_default() },
        categories: choices(tr, Category::ALL.map(Category::code), "absence-notice-category-"),
        category_error: error(matches!(refused, Some(Refused::Category)), "absence-notice-problem-category"),
        channels: if office && current.is_none() { choices(tr, [Channel::Phone.code(), Channel::Desk.code()], "absence-notice-channel-") } else { Vec::new() },
        channel: if form.is_some() { typed("channel") } else { Channel::Phone.code().into() },
        channel_error: error(matches!(refused, Some(Refused::Channel)), "absence-notice-problem-channel"),
        ask_reason: office && current.is_some(),
        reason: typed("reason"),
        reason_error: error(matches!(refused, Some(Refused::Reason)), "absence-notice-problem-reason"),
    }
}

async fn page(auth: &Auth, req: Request<'_>, student: Uuid, sheet: Sheet, notice: Option<&str>, again: Option<Again<'_>>, now_ms: u64) -> Result<Response, Problem> {
    let record = db::students::get(&req.tx, student).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let list = notices::of_student(&req.tx, student).await.map_err(|e| auth.internal(e))?;
    let can_report = record.status == domain::students::StudentStatus::Enrolled && offered(&req, student).await;
    let (tr, layout, shell) = chrome(&req, auth, &auth.translator.t("absence-notice-title")).await?;
    let actor = &req.actor;
    let office = actor.role.is_office();
    let base = path(actor, student);
    let back_href = auth.return_to(&actor.school.slug).map_or_else(
        || {
            let role = actor.role.as_str();
            if office { school_path(&actor.school.slug, format_args!("/{role}/students/{student}/attendance")) } else { school_path(&actor.school.slug, format_args!("/{role}/child/{student}")) }
        },
        |r| r.href,
    );
    let find = |id: Uuid| list.iter().find(|n| n.id == id && n.open(actor.school.today, office));
    let to = |suffix: String| with_return(&format!("{base}{suffix}"), &back_href);
    let (mut new_or_change, mut canceller) = (None, None);
    match sheet {
        Sheet::New if can_report => new_or_change = Some(editor(&req, tr, None, again.as_ref(), to(String::new()), now_ms)),
        Sheet::Change(id) => new_or_change = find(id).map(|n| editor(&req, tr, Some(n), again.as_ref(), to(format!("/{id}")), now_ms)),
        Sheet::Cancel(id) => {
            canceller = find(id).map(|n| {
                let span = n.current().span;
                let ends = span.started(actor.school.today) && !span.over(actor.school.today);
                Canceller {
                    action: to(format!("/{id}/cancel")),
                    version: n.current().version.to_string(),
                    days: days_text(tr, &SchoolFormat::new(&actor.school, tr), span),
                    body: tr.t(if ends { "absence-notice-cancel-started" } else { "absence-notice-cancel-body" }),
                    ask_reason: office,
                    reason: again.as_ref().map(|a| a.form.text("reason")).unwrap_or_default(),
                    reason_error: again.as_ref().filter(|a| matches!(a.refusal, Refused::Reason)).map(|_| tr.t("absence-notice-problem-reason")).unwrap_or_default(),
                }
            })
        }
        _ => {}
    }
    let problem = again.as_ref().and_then(|a| match &a.refusal {
        Refused::Page(text) => Some(text.clone()),
        _ => None,
    });
    let status = again.as_ref().map_or(StatusCode::OK, |a| a.status);
    let page = AbsencesPage {
        title: tr.t("absence-notice-title"),
        student_name: display_name(record.name_ar.as_deref(), record.name_latin.as_deref()),
        actions: if can_report {
            vec![HeaderAction { icon: "plus".into(), label: tr.t(if office { "absence-notice-office-record" } else { "absence-notice-action" }), href: to("?new=1".into()) }]
        } else {
            Vec::new()
        },
        here: to(String::new()),
        items: items(&req, tr, &list, &base, &back_href),
        back_href,
        // Only the words of this page: the address is anyone's to write.
        notice: notice
            .filter(|key| matches!(*key, "absence-notice-sent" | "absence-notice-recorded" | "absence-notice-changed" | "absence-notice-cancelled"))
            .map(|key| tr.t(key)),
        problem,
        editor: new_or_change,
        canceller,
        dates: date_cfg(actor, tr),
        reason_max: REASON_MAX,
        layout,
        tr,
        shell,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(render(status, &page, &HeaderMap::new())?))
}

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let student = id(&auth, &params, "studentId")?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req, Action::ReadPupilAbsenceNotice, student).await?;
    let named = |key: &str| query.get(key).and_then(|v| Uuid::parse_str(v).ok());
    let sheet = match (query.contains_key("new"), named("change"), named("cancel")) {
        (true, ..) => Sheet::New,
        (_, Some(id), _) => Sheet::Change(id),
        (_, _, Some(id)) => Sheet::Cancel(id),
        _ => Sheet::None,
    };
    page(&auth, req, student, sheet, query.get("notice").map(String::as_str), None, (config.now_ms)()).await
}

fn date(form: &Form, name: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&form.text(name), "%Y-%m-%d").ok()
}

/// The days of the form. `fixed` is the first day a guardian may no longer change.
fn span_of(form: &Form, today: NaiveDate, fixed: Option<NaiveDate>) -> Option<Span> {
    match form.text("day").as_str() {
        "today" => Some(Span { first: today, last: today }),
        "tomorrow" => Some(Span { first: today + Days::new(1), last: today + Days::new(1) }),
        _ => {
            let first = fixed.or_else(|| date(form, "first"))?;
            // One other day needs only the first field.
            Some(Span { first, last: if form.text("last").is_empty() { first.max(today) } else { date(form, "last")? } })
        }
    }
}

type Queue = Option<Extension<crate::jobs::EventsQueue>>;

/// Commits and goes back to the list with a word, or shows the refused form again.
#[allow(clippy::too_many_arguments)]
async fn answer(
    auth: &Auth,
    conn: &mut crate::http::Lease,
    student: Uuid,
    queue: Queue,
    form: &Form,
    sheet: Sheet,
    done: Result<(Written, &'static str), (Refused, StatusCode)>,
    now_ms: u64,
) -> Result<Response, Problem> {
    match done {
        Ok((written, word)) => {
            let req = auth.begin(conn).await?;
            let mut to = format!("{}?notice={word}", path(&req.actor, student));
            if let Some(back) = auth.return_to(&req.actor.school.slug) {
                to = with_return(&to, &back.href);
            }
            crate::inbox::delivery::announce_staff(queue.as_ref().map(|q| &q.0), req.actor.school_id, written.alerts).await;
            Ok(see_other(&to))
        }
        Err((refusal, status)) => {
            let req = auth.begin(conn).await?;
            // An overlap or a newer state is read in the list, not over it.
            let sheet = if matches!(refusal, Refused::Page(_)) { Sheet::None } else { sheet };
            page(auth, req, student, sheet, None, Some(Again { form, refusal, status }), now_ms).await
        }
    }
}

/// A refusal in the words of this page; anything else is a problem page.
fn refused(auth: &Auth, req: &Request<'_>, r: Refusal) -> Result<(Refused, StatusCode), Problem> {
    let tr = crate::page::translator_for_actor(&req.actor);
    let bad = StatusCode::UNPROCESSABLE_ENTITY;
    Ok(match r {
        Refusal::Days(DayError::Order) => (Refused::Day(tr.t("absence-notice-problem-order")), bad),
        Refusal::Days(e) => (Refused::Day(tr.t(day_code(e).title_key())), bad),
        Refusal::ReasonRequired => (Refused::Reason, bad),
        Refusal::Overlap(_) => (Refused::Page(tr.t(ProblemCode::PupilAbsenceOverlap.title_key())), StatusCode::CONFLICT),
        Refusal::Stale(_) => (Refused::Page(tr.t(ProblemCode::PupilAbsenceStale.title_key())), StatusCode::CONFLICT),
        other => return Err(crate::pupil_absences::problem(auth, req, other)),
    })
}

/// Runs one write in its own transaction, committed or rolled back before the page is read again.
macro_rules! write {
    ($auth:ident, $req:ident, $done:expr, $word:expr) => {
        match $done {
            Ok(done) => {
                $req.commit().await.map_err(|e| $auth.internal(e))?;
                Ok((done, $word))
            }
            Err(r) => {
                let r = refused(&$auth, &$req, r)?;
                $req.rollback().await.map_err(|e| $auth.internal(e))?;
                Err(r)
            }
        }
    };
}

async fn report(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Queue,
    body: Bytes,
) -> Result<Response, Problem> {
    let student = id(&auth, &params, "studentId")?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req, Action::AnnouncePupilAbsence, student).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let office = req.actor.role.is_office();
    let bad = StatusCode::UNPROCESSABLE_ENTITY;
    let told = form.optional("channel");
    let new = match (span_of(&form, req.actor.school.today, None), Category::parse(&form.text("category")), channel(office, Channel::Web, told.as_deref())) {
        (None, ..) => Err((Refused::Day(tr.t("validation-date-invalid")), bad)),
        (_, None, _) => Err((Refused::Category, bad)),
        (.., None) => Err((Refused::Channel, bad)),
        (Some(span), Some(category), Some(channel)) => {
            let id = Uuid::parse_str(&form.text("client_id")).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
            Ok(Report { id, student, span, category, channel })
        }
    };
    let done = match new {
        Ok(new) => write!(auth, req, notices::report(&req, new).await, if office { "absence-notice-recorded" } else { "absence-notice-sent" }),
        Err(r) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            Err(r)
        }
    };
    answer(&auth, &mut conn, student, queue, &form, Sheet::New, done, (config.now_ms)()).await
}

/// The report named in the path, when it is this pupil's and the caller may act on it.
async fn named(auth: &Auth, req: &Request<'_>, params: &HashMap<String, String>) -> Result<(Uuid, Notice), Problem> {
    let student = id(auth, params, "studentId")?;
    allow(auth, req, Action::AnnouncePupilAbsence, student).await?;
    let notice = notices::get(&req.tx, id(auth, params, "noticeId")?).await.map_err(|e| auth.internal(e))?;
    let notice = notice.filter(|n| n.student_id == student).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    Ok((student, notice))
}

fn seen(form: &Form) -> i16 {
    form.text("version").parse().unwrap_or(0)
}

async fn change(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Queue,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (student, notice) = named(&auth, &req, &params).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let today = req.actor.school.today;
    let span = notice.current().span;
    let fixed = Some(span.first).filter(|_| !req.actor.role.is_office() && span.started(today));
    let bad = StatusCode::UNPROCESSABLE_ENTITY;
    let reason = form.optional("reason");
    let done = match (span_of(&form, today, fixed), Category::parse(&form.text("category"))) {
        (Some(span), Some(category)) => {
            let c = Change { id: notice.id, version: seen(&form), channel: Channel::Web, reason: reason.as_deref() };
            write!(auth, req, notices::change(&req, c, span, category).await, "absence-notice-changed")
        }
        (days, _) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            Err((if days.is_none() { Refused::Day(tr.t("validation-date-invalid")) } else { Refused::Category }, bad))
        }
    };
    answer(&auth, &mut conn, student, queue, &form, Sheet::Change(notice.id), done, (config.now_ms)()).await
}

async fn cancel(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    queue: Queue,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let (student, notice) = named(&auth, &req, &params).await?;
    let reason = form.optional("reason");
    let c = Change { id: notice.id, version: seen(&form), channel: Channel::Web, reason: reason.as_deref() };
    let done = write!(auth, req, notices::cancel(&req, c).await, "absence-notice-cancelled");
    answer(&auth, &mut conn, student, queue, &form, Sheet::Cancel(notice.id), done, (config.now_ms)()).await
}
