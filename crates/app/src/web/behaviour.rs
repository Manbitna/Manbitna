//! Behaviour notes, web (feature 040; `specs/040-behaviour-notes/contracts/web-routes.md`).
//!
//! Teachers and directors write notes from the register row, the student record and the group page
//! (compose sheet: step 1 kind and motives, step 2 audience and the family's copy). Directors read
//! the feed «ملاحظات السلوك» and act on a note (acknowledge, staff thread, forward, call, follow-up);
//! teachers read their own notes in «ملاحظاتي». Guardians read the family copy behind their 005
//! child-specific item (`family/items/{noticeId}`); acknowledgement and private reply are 005's.
//!
//! Every form posts without JavaScript. A sheet that opens over a page is a page of its own with the
//! sheet open (`ui.js` makes it modal), so a link or a refused form always lands on it. Pushes to
//! families leave through 005's alert intents, announced after the commit (FR-043).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use db::behaviour::{self as bn, Audience, Kind, NoteRow, Refusal, direction, read, send, versions};
use db::context::{Actor, Request};
use i18n::{Args, Gender, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::behaviour::{family_motives, kind_word, motive_choices, motive_word};
use crate::data_view::{DataView, Filter as ListFilter, ListDef, ListState, Row, ViewTab};
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction, Stat};
use crate::web::attendance_ui::now_utc;
use crate::web::students::call::{CallSheet, call_sheet};
use crate::web::students::common::chrome;
use crate::web::{listing, no_store, render, see_other};

const BASE: &str = "/s/{slug}/{role}/behaviour-notes";

pub fn routes() -> Router<Config> {
    Router::new()
        .route(BASE, get(feed).post(send_notes))
        .route(&format!("{BASE}/print"), post(print))
        .route(&format!("{BASE}/new"), get(compose))
        .route(&format!("{BASE}/preview"), post(preview))
        .route(&format!("{BASE}/export.csv"), post(export))
        .route(&format!("{BASE}/{{id}}"), get(detail))
        .route(&format!("{BASE}/{{id}}/acknowledge"), post(acknowledge))
        .route(&format!("{BASE}/{{id}}/follow-up"), post(follow_up))
        .route(&format!("{BASE}/{{id}}/messages"), post(message))
        .route(&format!("{BASE}/{{id}}/forward"), get(forward_form).post(forward))
        .route(&format!("{BASE}/{{id}}/correct"), get(correct_form).post(correct))
        .route(&format!("{BASE}/{{id}}/withdraw"), get(withdraw_form).post(withdraw))
        .route(&format!("{BASE}/{{id}}/call"), get(call_form).post(call))
        .route("/s/{slug}/{role}/family/items/{id}", get(family_note))
        .route("/s/{slug}/{role}/family/items/{id}/acknowledge", post(family_acknowledge))
}

// ---------------------------------------------------------------------------------------------
// Paths and shared helpers

/// `/s/{slug}/{role}/behaviour-notes` for this caller.
pub fn base(a: &Actor) -> String {
    school_path(&a.school.slug, format_args!("/{}/behaviour-notes", a.role.as_str()))
}

/// The compose sheet for `students`, coming back to `ret` (a path of this school) after sending.
pub fn compose_href(a: &Actor, students: &[Uuid], session: Option<Uuid>, group: Option<Uuid>, ret: &str) -> String {
    let mut q: Vec<String> = students.iter().map(|s| format!("students={s}")).collect();
    q.extend(session.map(|s| format!("session={s}")));
    q.extend(group.map(|g| format!("group={g}")));
    if !ret.is_empty() {
        q.push(format!("ret={}", url_encode(ret)));
    }
    format!("{}/new?{}", base(a), q.join("&"))
}

/// The family's copy of a note, for a guardian (the 005 item's notice id).
pub fn family_href(a: &Actor, notice: Uuid) -> String {
    school_path(&a.school.slug, format_args!("/{}/family/items/{notice}", a.role.as_str()))
}

/// May this caller write notes at all (the row button, the header action, the group selection)?
pub fn writer(a: &Actor) -> bool {
    matches!(a.role, domain::Role::Teacher | domain::Role::Director)
}

/// The per-pupil counts of one lesson (FR-002), for the register rows; empty on any refusal.
pub async fn lesson_counts(req: &Request<'_>, session: Uuid) -> HashMap<Uuid, i64> {
    if !writer(&req.actor) {
        return HashMap::new();
    }
    read::lesson_counts(req, session).await.map(|v| v.into_iter().collect()).unwrap_or_default()
}

fn path_id(p: &HashMap<String, String>, auth: &Auth) -> Result<Uuid, Problem> {
    p.get("id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn refused(auth: &Auth, r: Refusal) -> Problem {
    match r {
        Refusal::Db(e) => auth.internal(e),
        r => auth.problem(crate::behaviour::refusal(&r).0),
    }
}

/// The form message of a refusal, or the generic problem title.
fn refusal_text(tr: Translator, r: &Refusal) -> String {
    let (code, key) = crate::behaviour::refusal(r);
    key.map_or_else(|| Problem::new(code, crate::http::Surface::Web, tr).title(), |k| tr.t(k))
}

fn status_of(r: &Refusal) -> StatusCode {
    match crate::behaviour::refusal(r).0 {
        ProblemCode::Forbidden => StatusCode::FORBIDDEN,
        ProblemCode::NotFound => StatusCode::NOT_FOUND,
        ProblemCode::StaleRevision => StatusCode::CONFLICT,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    }
}

/// A request a browser makes on its own (prefetch, prerender, preview): never a read (web/inbox.rs).
fn speculative(headers: &HeaderMap) -> bool {
    ["sec-purpose", "purpose", "x-purpose", "x-moz"].into_iter().any(|name| {
        headers.get_all(name).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).any(|t| {
            matches!(t.trim().to_ascii_lowercase().as_str(), "prefetch" | "prerender" | "preview")
        })
    })
}

use crate::behaviour::person_gender as gender_of;

fn sex_gender(sex: &str) -> Gender {
    crate::behaviour::gender(sex)
}

fn announce(queue: &Option<Extension<EventsQueue>>, school: Uuid, intents: Vec<Uuid>) -> impl std::future::Future<Output = ()> + '_ {
    crate::behaviour::announce(queue.as_ref().map(|q| &q.0), school, intents, Vec::new())
}

fn with_notice(path: &str, key: &str) -> String {
    let (path, anchor) = path.split_once('#').map_or((path, ""), |(p, a)| (p, a));
    let sep = if path.contains('?') { '&' } else { '?' };
    let anchor = if anchor.is_empty() { String::new() } else { format!("#{anchor}") };
    format!("{path}{sep}notice={key}{anchor}")
}

fn notice_text(tr: Translator, query: &Form) -> Option<String> {
    let key = query.get("notice")?;
    NOTICES.contains(&key).then(|| tr.t(key))
}

const NOTICES: [&str; 10] = [
    "behaviour-compose-sent",
    "behaviour-event-direction-acknowledged",
    "behaviour-event-forwarded",
    "behaviour-state-corrected",
    "behaviour-state-withdrawn",
    "behaviour-notice-follow-up-set",
    "behaviour-event-follow-up-done",
    "behaviour-event-follow-up-cleared",
    "behaviour-notice-message-sent",
    "behaviour-notice-call-saved",
];

// ---------------------------------------------------------------------------------------------
// Shared views

/// A kind as shown everywhere: icon and word, never colour alone (FR-005).
#[derive(Clone, Debug)]
pub struct KindView {
    pub code: &'static str,
    pub icon: &'static str,
    pub word: String,
}

pub(crate) fn kind_view(tr: Translator, k: Kind) -> KindView {
    KindView { code: k.code(), icon: k.icon(), word: kind_word(tr, k) }
}

/// One row of the feed, «ملاحظاتي» and the student tab: uniform height, at most two motive chips.
#[derive(Clone, Debug)]
pub struct RowView {
    pub href: String,
    pub pupil: String,
    pub kind: KindView,
    pub chips: Vec<String>,
    pub more: String,
    pub author: String,
    pub when: String,
    pub state: String,
    pub unread: bool,
    pub withdrawn: bool,
}

/// What happened to a note, for its author and the direction (FR-024): the furthest step reached.
fn state_word(tr: Translator, r: &NoteRow) -> String {
    if r.withdrawn {
        return tr.t("behaviour-state-withdrawn");
    }
    let mut parts = Vec::new();
    if r.version > 1 {
        parts.push(tr.t("behaviour-state-corrected"));
    }
    if r.family.replies > 0 {
        parts.push(tr.t("behaviour-state-replied"));
    } else if r.family.acknowledged > 0 {
        parts.push(tr.t("behaviour-state-acknowledged"));
    } else if r.family.opened > 0 {
        parts.push(tr.t("behaviour-state-opened"));
    } else if r.forwarded {
        parts.push(tr.t("behaviour-state-forwarded"));
    }
    if r.direction_acknowledged {
        // The row has no director's form of address; the event history words it per director.
        parts.push(tr.t("behaviour-event-direction-acknowledged"));
    } else if r.read_by_direction {
        parts.push(tr.t("behaviour-state-read-direction"));
    }
    if parts.is_empty() {
        parts.push(tr.t("behaviour-state-sent"));
    }
    parts.join(" · ")
}

fn row_view(tr: Translator, fmt: &SchoolFormat, a: &Actor, r: &NoteRow) -> RowView {
    let words: Vec<String> = r.motives.iter().map(|m| motive_word(tr, m, &r.pupil.sex)).collect();
    let more = words.len().saturating_sub(2);
    RowView {
        href: format!("{}/{}", base(a), r.id),
        pupil: r.pupil.name.clone(),
        kind: kind_view(tr, r.kind),
        chips: words.into_iter().take(2).collect(),
        more: if more > 0 { tr.t_args("behaviour-more-motives", &Args::new().num("count", more as i64)) } else { String::new() },
        author: r.author_name.clone(),
        when: fmt.date(fmt.local_date(r.sent_at)),
        state: state_word(tr, r),
        unread: r.unread,
        withdrawn: r.withdrawn,
    }
}

// ---------------------------------------------------------------------------------------------
// Compose (T016, FR-002, FR-004 to FR-011)

/// What the compose sheet carries between its two steps (hidden fields).
#[derive(Clone, Debug, Default)]
struct Draft {
    /// `(student, client_note_id)`: the device id is made once, when the sheet first opens (FR-003).
    pupils: Vec<(Uuid, Uuid)>,
    kind: Option<Kind>,
    motives: Vec<String>,
    body: String,
    audience: Option<Audience>,
    session: Option<Uuid>,
    group: Option<Uuid>,
    /// The teacher whose slip the director is typing (061).
    written_by: Option<Uuid>,
}

fn uuid_field(form: &Form, name: &str) -> Option<Uuid> {
    form.get(name).and_then(|v| Uuid::parse_str(v.trim()).ok())
}

impl Draft {
    fn read(form: &Form, now_ms: u64) -> Draft {
        let mut pupils: Vec<(Uuid, Uuid)> = form
            .all("pupil")
            .iter()
            .filter_map(|v| v.split_once(':'))
            .filter_map(|(s, c)| Some((Uuid::parse_str(s).ok()?, Uuid::parse_str(c).ok()?)))
            .collect();
        for s in form.all("students").iter().flat_map(|v| v.split(',')) {
            if let Ok(id) = Uuid::parse_str(s.trim())
                && !pupils.iter().any(|(p, _)| *p == id)
            {
                pupils.push((id, uuid_v7(now_ms)));
            }
        }
        let kind = form.get("kind").and_then(Kind::parse);
        // Motives of another kind are left over from a kind switched in step 1 (the list is CSS-filtered).
        let motives = kind.map_or_else(Vec::new, |k| {
            let prefix = format!("{}.", k.code());
            form.all("motive").into_iter().filter(|m| m.starts_with(&prefix)).map(str::to_owned).collect()
        });
        Draft {
            pupils,
            kind,
            motives,
            body: form.get("body").unwrap_or_default().to_owned(),
            audience: form.get("audience").and_then(Audience::parse),
            session: uuid_field(form, "session"),
            group: uuid_field(form, "group"),
            written_by: uuid_field(form, "written_by"),
        }
    }

    fn notes(&self) -> send::NewNotes {
        send::NewNotes {
            pupils: self.pupils.iter().map(|(s, c)| send::NewPupil { client_note_id: *c, student_id: *s }).collect(),
            kind: self.kind.unwrap_or(Kind::Praise),
            motives: self.motives.clone(),
            body: Some(self.body.clone()).filter(|b| !b.trim().is_empty()),
            audience: self.audience.unwrap_or(Audience::Direction),
            group_id: self.group,
            session_ref: self.session,
            written_by: self.written_by,
        }
    }

    fn students(&self) -> Vec<Uuid> {
        self.pupils.iter().map(|(s, _)| *s).collect()
    }
}

pub struct MotiveChoice {
    pub key: &'static str,
    pub label: String,
    pub checked: bool,
    pub other: bool,
}

pub struct KindChoice {
    pub kind: KindView,
    pub checked: bool,
    pub motives: Vec<MotiveChoice>,
}

pub struct Choice {
    pub value: &'static str,
    pub label: String,
    pub checked: bool,
}

/// The family's copy of one pupil, as the guardians will read it (FR-011).
pub struct FamilyPreview {
    pub pupil_id: Uuid,
    pub name: String,
    pub client: Uuid,
    pub kind: KindView,
    pub motives: Vec<String>,
    pub body: String,
    pub from: String,
    pub when: String,
    pub recipients: String,
    pub no_recipient: bool,
}

#[derive(Template)]
#[template(path = "behaviour/compose.html")]
#[allow(dead_code)]
struct ComposePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    close_href: String,
    /// 1: kind and motives; 2: audience and the family's copy.
    step: u8,
    preview_action: String,
    send_action: String,
    about: String,
    many: bool,
    kinds: Vec<KindChoice>,
    body: String,
    counter: String,
    text_label: String,
    motives_label: String,
    text_required: bool,
    audiences: Vec<Choice>,
    pupils: Vec<FamilyPreview>,
    kind_code: String,
    motives: Vec<String>,
    session: String,
    group: String,
    written_by: String,
    error: Option<String>,
    focus_text: bool,
    audience_error: bool,
    push_line: String,
}

/// `ret` of this school, or `fallback`.
fn ret_or(auth: &Auth, a: &Actor, fallback: String) -> String {
    auth.return_to(&a.school.slug).map_or(fallback, |r| r.href)
}

/// The query part that keeps `ret` on the sheet's own posts.
fn ret_query(auth: &Auth, a: &Actor) -> String {
    auth.return_to(&a.school.slug).map_or_else(String::new, |r| format!("?ret={}", url_encode(&r.href)))
}

#[allow(clippy::too_many_arguments)]
async fn compose_page(
    req: &Request<'_>,
    auth: &Auth,
    d: &Draft,
    step: u8,
    error: Option<String>,
    focus_text: bool,
    audience_error: bool,
    status: StatusCode,
) -> Result<Response, Problem> {
    let a = &req.actor;
    let pupils = read::compose(req, &d.students()).await.map_err(|r| refused(auth, r))?;
    if pupils.is_empty() {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let tr0 = crate::page::translator_for_actor(a);
    let (tr, layout, shell) = chrome(req, auth, &tr0.t("behaviour-compose-title")).await?;
    let fmt = SchoolFormat::new(&a.school, tr);
    // One wording for the labels: the pupils' shared sex, else the first pupil's (each preview is exact).
    let sex = pupils[0].pupil.sex.clone();
    let kind = d.kind.unwrap_or(Kind::Praise);
    let kinds = Kind::ALL
        .iter()
        .map(|k| KindChoice {
            kind: kind_view(tr, *k),
            checked: *k == kind,
            motives: motive_choices(tr, *k, &sex)
                .into_iter()
                .map(|(key, label)| MotiveChoice { key, label, checked: d.motives.iter().any(|m| m == key), other: key.ends_with(".other") })
                .collect(),
        })
        .collect();
    let name = crate::page::display_name(a.person_name_ar.as_deref(), a.person_name_latin.as_deref());
    let mut from = crate::behaviour::signature(tr, a.role.as_str(), a.form_of_address.as_deref(), &name);
    if let Some(writer) = d.written_by {
        // The family preview is signed by the teacher who wrote the slip.
        if let Some(t) = db::paper::teachers(&req.tx, a.school.today).await.map_err(|e| auth.internal(e))?.into_iter().find(|t| t.person_id == writer) {
            from = crate::behaviour::signature(tr, "teacher", None, &t.name);
        }
    }
    let body = d.body.trim().to_owned();
    let previews = pupils
        .iter()
        .map(|p| FamilyPreview {
            pupil_id: p.pupil.id,
            name: p.pupil.name.clone(),
            client: d.pupils.iter().find(|(s, _)| *s == p.pupil.id).map_or_else(Uuid::nil, |(_, c)| *c),
            kind: kind_view(tr, kind),
            motives: family_motives(tr, &d.motives, &p.pupil.sex),
            body: body.clone(),
            from: from.clone(),
            when: fmt.date(a.school.today),
            recipients: tr.t_args("behaviour-compose-recipients", &Args::new().num("count", p.guardian_recipients)),
            no_recipient: p.guardian_recipients == 0,
        })
        .collect();
    let has_other = d.motives.iter().any(|m| m.ends_with(".other"));
    let audiences = Audience::ALL
        .iter()
        .map(|au| Choice { value: au.code(), label: tr.t(&format!("behaviour-audience-{}", au.code())), checked: d.audience == Some(*au) })
        .collect();
    let rq = ret_query(auth, a);
    let page = ComposePage {
        layout,
        tr,
        shell,
        title: tr.t("behaviour-compose-title"),
        no_actions: Vec::new(),
        close_href: ret_or(auth, a, base(a)),
        step,
        preview_action: format!("{}/preview{rq}", base(a)),
        send_action: format!("{}{rq}", base(a)),
        about: if pupils.len() == 1 {
            tr.t_args("behaviour-compose-about", &Args::new().str("name", pupils[0].pupil.name.clone()))
        } else {
            tr.t_args("behaviour-compose-about-many", &Args::new().num("count", pupils.len() as i64))
        },
        many: pupils.len() > 1,
        kinds,
        counter: tr.t_args("behaviour-compose-counter", &Args::new().num("count", body.chars().count() as i64)),
        body,
        text_label: tr.t(if has_other { "behaviour-compose-text-required" } else { "behaviour-compose-text" }),
        motives_label: tr.t_args("behaviour-compose-motives-count", &Args::new().num("count", d.motives.len() as i64)),
        text_required: has_other,
        audiences,
        pupils: previews,
        kind_code: kind.code().to_owned(),
        motives: d.motives.clone(),
        session: d.session.map(|s| s.to_string()).unwrap_or_default(),
        group: d.group.map(|g| g.to_string()).unwrap_or_default(),
        written_by: d.written_by.map(|w| w.to_string()).unwrap_or_default(),
        error,
        focus_text,
        audience_error,
        push_line: crate::behaviour::push_line(tr, a),
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// `GET …/behaviour-notes/new?students=…&session=…&group=…&ret=…`: step 1, the pupils chosen.
async fn compose(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, RawQuery(q): RawQuery) -> Result<Response, Problem> {
    let form = Form::parse(q.unwrap_or_default().as_bytes());
    let d = Draft { kind: Some(Kind::Praise), ..Draft::read(&form, (cfg.now_ms)()) };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !writer(&req.actor) || d.pupils.is_empty() {
        return Err(auth.problem(if writer(&req.actor) { ProblemCode::NotFound } else { ProblemCode::Forbidden }));
    }
    compose_page(&req, &auth, &d, 1, None, false, false, StatusCode::OK).await
}

/// `POST …/behaviour-notes/preview`: step 1 checked, then step 2 (or step 1 again with `back`).
async fn preview(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let d = Draft::read(&form, (cfg.now_ms)());
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !writer(&req.actor) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if form.get("back").is_some() {
        return compose_page(&req, &auth, &d, 1, None, false, false, StatusCode::OK).await;
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    if d.kind.is_none() {
        return compose_page(&req, &auth, &d, 1, Some(tr.t("behaviour-error-kind")), false, false, StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    match send::check(&req, &d.notes()).await {
        Ok(_) => compose_page(&req, &auth, &d, 2, None, false, false, StatusCode::OK).await,
        Err(r @ Refusal::Invalid(_)) => {
            let focus = matches!(r, Refusal::Invalid("body"));
            compose_page(&req, &auth, &d, 1, Some(refusal_text(tr, &r)), focus, false, StatusCode::UNPROCESSABLE_ENTITY).await
        }
        Err(r) => Err(refused(&auth, r)),
    }
}

/// The answer to a replayed offline note (static/sw/register.js): JSON with the refusal's words.
fn replay_answer(status: StatusCode, message: Option<String>) -> Response {
    let body = serde_json::json!({ "ok": message.is_none(), "message": message }).to_string();
    let mut r = (status, body).into_response();
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    no_store(r)
}

/// `POST …/behaviour-notes`: sends (FR-009: one note per pupil) and goes back to where it came from
/// with a confirmation (FR-002). A replay of the offline queue (`X-Mb-Replay`) gets JSON.
async fn send_notes(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let replay = headers.contains_key("x-mb-replay");
    let form = Form::parse(&body);
    let d = Draft::read(&form, (cfg.now_ms)());
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    if !writer(&req.actor) {
        if replay {
            return Ok(replay_answer(StatusCode::FORBIDDEN, Some(tr.t("behaviour-error-reach"))));
        }
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    if d.audience.is_none() || d.kind.is_none() {
        if replay {
            return Ok(replay_answer(StatusCode::UNPROCESSABLE_ENTITY, Some(tr.t("behaviour-compose-audience-required"))));
        }
        let step = if d.kind.is_none() { 1 } else { 2 };
        return compose_page(&req, &auth, &d, step, Some(tr.t("behaviour-compose-audience-required")), false, true, StatusCode::UNPROCESSABLE_ENTITY).await;
    }
    let item_body = crate::behaviour::item_body(&req.actor);
    match send::send(&req, &d.notes(), crate::behaviour::keys((cfg.now_ms)()), &item_body).await {
        Ok(sent) => {
            let school = req.actor.school_id;
            let first = d.pupils.first().map(|(s, _)| *s);
            let to = match auth.return_to(&req.actor.school.slug) {
                Some(r) => {
                    let anchor = first.map_or_else(String::new, |s| format!("#bn-note-{s}"));
                    with_notice(&format!("{}{anchor}", r.href), "behaviour-compose-sent")
                }
                None => with_notice(&base(&req.actor), "behaviour-compose-sent"),
            };
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            crate::behaviour::announce(queue.as_ref().map(|q| &q.0), school, sent.alert_intents, sent.staff_alerts.clone()).await;
            if replay {
                return Ok(replay_answer(StatusCode::OK, None));
            }
            Ok(no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(r) if replay => Ok(replay_answer(status_of(&r), Some(refusal_text(tr, &r)))),
        Err(r @ (Refusal::Invalid(_) | Refusal::PupilsUnconfirmed)) => {
            let step = if matches!(r, Refusal::Invalid("motives" | "body")) { 1 } else { 2 };
            let focus = matches!(r, Refusal::Invalid("body"));
            compose_page(&req, &auth, &d, step, Some(refusal_text(tr, &r)), focus, false, StatusCode::UNPROCESSABLE_ENTITY).await
        }
        Err(r) => Err(refused(&auth, r)),
    }
}

// ---------------------------------------------------------------------------------------------
// Feed and «ملاحظاتي» (T045, T064; FR-019, FR-024)

#[derive(Template)]
#[template(path = "behaviour/feed.html")]
#[allow(dead_code)]
struct FeedPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    director: bool,
    stats: Vec<Stat>,
    list: DataView,
    export_action: String,
    export_fields: Vec<(String, String)>,
}

fn filter_of(q: &Form) -> read::Filter {
    let before = q.get("before").and_then(|c| {
        let (t, id) = c.split_once('_')?;
        Some((DateTime::<Utc>::from_timestamp_micros(t.parse().ok()?)?, Uuid::parse_str(id).ok()?))
    });
    read::Filter {
        unread: q.get("unread").is_some_and(|v| v == "1"),
        kind: q.get("kind").and_then(Kind::parse),
        follow_up: q.get("follow_up").is_some_and(|v| v == "1"),
        group: uuid_field(q, "group"),
        author: uuid_field(q, "author"),
        student: uuid_field(q, "student"),
        before,
        limit: None,
    }
}

/// The filter's own query, without the cursor.
fn filter_pairs(f: &read::Filter) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if f.unread {
        out.push(("unread".into(), "1".into()));
    }
    if let Some(k) = f.kind {
        out.push(("kind".into(), k.code().into()));
    }
    if f.follow_up {
        out.push(("follow_up".into(), "1".into()));
    }
    for (name, v) in [("group", f.group), ("author", f.author), ("student", f.student)] {
        if let Some(v) = v {
            out.push((name.into(), v.to_string()));
        }
    }
    out
}

/// The old quick buttons are views; a teacher has no follow-ups. `student` comes from a pupil's page.
fn state_of<'p>(director: bool, pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    let views: &[&str] = if director { &["all", "unread", "follow_up"] } else { &["all", "unread"] };
    let filters: &[&str] = if director { &["group", "kind", "author", "student"] } else { &["group", "kind", "student"] };
    ListState::parse(ListDef { views, filters, aliases: &[("unread", "1", "view", "unread"), ("follow_up", "1", "view", "follow_up")] }, pairs)
}

/// The notes of a state, a page or `limit` of them, and the figures above the list.
async fn note_list(req: &Request<'_>, tr: Translator, state: &ListState, limit: Option<i64>) -> Result<(DataView, read::Filter, read::Summary), Refusal> {
    let a = &req.actor;
    // A chosen heading sorts the whole list, not one page of the query.
    let sorting = !state.sort.is_empty() && limit.is_none();
    let limit = if sorting { Some(listing::ALL_ROWS) } else { limit };
    let director = a.role == domain::Role::Director;
    let id = |name| Uuid::parse_str(state.filter(name)).ok();
    let filter = read::Filter {
        unread: state.view == "unread",
        kind: Kind::parse(state.filter("kind")),
        follow_up: state.view == "follow_up",
        group: id("group"),
        author: id("author"),
        student: id("student"),
        before: state.cursor.as_deref().filter(|_| !sorting).and_then(|c| {
            let (t, id) = c.split_once('_')?;
            Some((DateTime::<Utc>::from_timestamp_micros(t.parse().ok()?)?, Uuid::parse_str(id).ok()?))
        }),
        limit,
    };
    let page = read::list(req, &filter).await?;
    let fmt = SchoolFormat::new(&a.school, tr);
    let here = base(a);
    let title = tr.t(if director { "behaviour-feed-title" } else { "behaviour-mine-title" });
    let mut list = listing::empty_list(tr, "behaviour", title, here.clone(), state, tr.t("behaviour-feed-empty"));
    let views = [("all", "behaviour-filter-all"), ("unread", "behaviour-filter-unread"), ("follow_up", "behaviour-filter-follow-up")];
    list.views = views[..if director { 3 } else { 2 }]
        .iter()
        .map(|(key, label)| ViewTab { label: tr.t(label), count: String::new(), href: state.with_view(&here, key), selected: *key == state.view })
        .collect();
    // shortcut: group and teacher choices come from the rows of this page (no extra query); a filtered
    // page keeps its own choice. Upgrade to a list query if schools ask for every group up front.
    let mut groups: Vec<(String, String)> = Vec::new();
    let mut authors: Vec<(String, String)> = Vec::new();
    for r in &page.rows {
        for (choices, id, label) in [(&mut groups, r.group_id, r.group_label.clone()), (&mut authors, Some(r.author_membership_id), Some(r.author_name.clone()))] {
            if let (Some(id), Some(label)) = (id, label)
                && !choices.iter().any(|c| c.0 == id.to_string())
            {
                choices.push((id.to_string(), label));
            }
        }
    }
    let kinds = ["praise", "concern", "incident"].map(|k| (k.to_string(), tr.t(&format!("behaviour-kind-{k}")))).into();
    let mut filters = vec![("group", "behaviour-filter-group", groups), ("kind", "behaviour-filter-kind", kinds)];
    if director {
        filters.push(("author", "behaviour-filter-teacher", authors));
    }
    list.filters = filters
        .into_iter()
        .filter(|(name, _, choices)| !choices.is_empty() || !state.filter(name).is_empty())
        .map(|(name, label, choices)| ListFilter { name: name.into(), label: tr.t(label), choices, value: state.filter(name).to_string(), remove_href: state.without(&here, name), ..ListFilter::default() })
        .collect();
    list.columns = vec![
        listing::column(tr, "pupil", "behaviour-col-pupil", 0),
        listing::column(tr, "kind", "behaviour-col-kind", 12),
        listing::column(tr, "motives", "behaviour-col-motives", 26),
        listing::column(tr, "author", "behaviour-col-author", 16),
        listing::column(tr, "date", "behaviour-col-date", 14),
        listing::column(tr, "state", "behaviour-col-state", 14),
    ];
    if !director {
        list.columns.remove(3);
    }
    list.rows = page
        .rows
        .iter()
        .map(|r| {
            let row = row_view(tr, &fmt, a, r);
            let kind = tr.t(&format!("behaviour-kind-{}", r.kind.code()));
            let motives = r.motives.iter().map(|m| motive_word(tr, m, &r.pupil.sex)).collect::<Vec<_>>().join(" · ");
            let state = if row.unread { format!("{} · {}", tr.t("behaviour-unread"), row.state) } else { row.state };
            let mut cells = vec![Cell::plain(row.pupil.clone()), Cell::plain(kind.clone()), Cell::plain(listing::dash(motives)), Cell::plain(row.author), Cell::plain(row.when.clone()), Cell::plain(state)];
            if !director {
                cells.remove(3);
            }
            Row {
                id: r.id.to_string(),
                name: row.pupil,
                href: row.href,
                second: if row.unread { format!("{kind} · {} · {}", row.when, tr.t("behaviour-unread")) } else { format!("{kind} · {}", row.when) },
                cells,
                testid: "bn-row".into(),
                data_state: if r.withdrawn { "withdrawn".into() } else if r.unread { "unread".into() } else { String::new() },
                ..Row::default()
            }
        })
        .collect();
    list.total = if filter.unread { page.summary.unread } else { page.summary.total };
    list.next_href = page.next.map(|(at, id)| state.with_cursor(&here, &format!("{}_{id}", at.timestamp_micros())));
    if sorting {
        list.next_href = None;
        return Ok((listing::paged(list, state, &fmt), filter, page.summary));
    }
    list.link_headings(state);
    list.counted(&fmt);
    Ok((list, filter, page.summary))
}

/// `GET …/behaviour-notes`: the director's feed, a teacher's own notes.
pub(crate) async fn feed(auth: Auth, Extension(db): Extension<Db>, RawQuery(q): RawQuery, headers: HeaderMap) -> Result<Response, Problem> {
    let q = Form::parse(q.unwrap_or_default().as_bytes());
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let a = &req.actor;
    if !writer(a) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let director = a.role == domain::Role::Director;
    let tr = crate::page::translator_for_actor(a);
    let state = state_of(director, q.pairs());
    let (list, filter, s) = note_list(&req, tr, &state, None).await.map_err(|r| refused(&auth, r))?;
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = list.label.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&a.school, tr);
    let stat = |label: &str, value: i64| Stat { value: fmt.digits(&value.to_string()), label: tr.t(label), kind: String::new() };
    let mut stats = vec![stat("behaviour-feed-summary-total", s.total), stat("behaviour-feed-summary-unread", s.unread)];
    if director {
        stats.push(stat("behaviour-feed-summary-incidents", s.incidents_open));
        stats.push(stat("behaviour-feed-summary-follow-ups", s.follow_ups_due));
    }
    let page = FeedPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: crate::page::home_path(&a.school.slug, a.role),
        notice: notice_text(tr, &q),
        director,
        stats,
        list,
        export_action: format!("{}/export.csv", base(a)),
        export_fields: filter_pairs(&filter),
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_notes(auth, &db, &services, &Form::parse(&body)).await
}

/// The document of a posted state and selection, for the web and the API: the columns of the list,
/// never the text of a note (that is the audited export, FR-031a of 040).
pub(crate) async fn print_notes(auth: Auth, db: &Db, services: &Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !writer(&req.actor) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let director = req.actor.role == domain::Role::Director;
    let mut state = state_of(director, form.pairs());
    state.cursor = None;
    let limit = Some(crate::web::directory_print::MAX_ROWS as i64 + 1);
    let (list, ..) = note_list(&req, crate::page::translator_for_actor(&req.actor), &state, limit).await.map_err(|r| refused(&auth, r))?;
    listing::print_rows(req, &auth, services, list, &state, "behaviour", if director { "behaviour-feed-title" } else { "behaviour-mine-title" }, form).await
}

/// `POST …/behaviour-notes/export.csv`: the director's audited CSV (FR-031a), the feed's filters or a
/// pupil's tab, with a required purpose.
async fn export(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let filter = read::Filter { before: None, ..filter_of(&form) };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let rows = bn::export::export(&req, &filter, &form.text("purpose"), uuid_v7((cfg.now_ms)())).await.map_err(|r| refused(&auth, r))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let csv = crate::behaviour::export_csv(tr, &rows);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let mut r = (StatusCode::OK, csv).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    let name = url_encode(&tr.t("behaviour-export-file"));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"behaviour-notes.csv\"; filename*=UTF-8''{name}")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(no_store(r))
}

// ---------------------------------------------------------------------------------------------
// The student tab «السلوك» (T064, FR-025, FR-026)

/// The tab of the student record: the pupil's notes the caller may read, the director's term
/// counts and the export form.
pub struct StudentTab {
    pub rows: Vec<RowView>,
    pub terms: Vec<String>,
    pub export_action: String,
    pub export_fields: Vec<(String, String)>,
    pub director: bool,
}

pub async fn student_tab(req: &Request<'_>, tr: Translator, student: Uuid) -> Result<StudentTab, Refusal> {
    let a = &req.actor;
    let fmt = SchoolFormat::new(&a.school, tr);
    let t = read::timeline(req, student).await?;
    Ok(StudentTab {
        rows: t.rows.iter().map(|r| row_view(tr, &fmt, a, r)).collect(),
        terms: t
            .terms
            .iter()
            .map(|c| {
                tr.t_args(
                    "behaviour-term-row",
                    &Args::new().str("term", c.label.clone()).num("praise", c.praise).num("concern", c.concern).num("incident", c.incident),
                )
            })
            .collect(),
        export_action: format!("{}/export.csv", base(a)),
        export_fields: vec![("student".into(), student.to_string())],
        director: a.role == domain::Role::Director,
    })
}

// ---------------------------------------------------------------------------------------------
// The note (T045, T058; FR-017, FR-020 to FR-023, FR-027 to FR-030)

pub struct HistoryItem {
    pub text: String,
    pub detail: String,
    pub who: String,
    pub when: String,
}

pub struct MessageView {
    pub sender: String,
    pub body: String,
    pub when: String,
    pub mine: bool,
}

pub struct GuardianTick {
    pub id: Uuid,
    pub label: String,
}

pub struct CallRow {
    pub guardian_id: Uuid,
    pub who: String,
    pub client_id: Uuid,
    pub sheet: Option<CallSheet>,
}

/// Which form is open over the note.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sheet {
    None,
    Forward,
    Correct,
    Withdraw,
    Call,
}

#[derive(Template)]
#[template(path = "behaviour/detail.html")]
#[allow(dead_code)]
struct DetailPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    href: String,
    kind: KindView,
    motives: Vec<String>,
    body: String,
    pupil: String,
    meta: String,
    audience: String,
    state: String,
    withdrawn: bool,
    history: Vec<HistoryItem>,
    messages: Vec<MessageView>,
    message_id: Uuid,
    direction: bool,
    acknowledged: bool,
    may_correct: bool,
    may_withdraw: bool,
    may_forward: bool,
    may_call: bool,
    follow_up: String,
    follow_up_set: bool,
    /// «متابعة: 3 ديسمبر 2026», while a follow-up is set.
    follow_up_line: String,
    push_line: String,
    sheet: &'static str,
    // The forward sheet.
    guardians: Vec<GuardianTick>,
    family: Option<FamilyPreview>,
    // The correct sheet.
    version: i16,
    kinds: Vec<KindChoice>,
    current_body: String,
    with_family: bool,
    // The call sheet.
    calls: Vec<CallRow>,
}

fn history(tr: Translator, fmt: &SchoolFormat, d: &direction::Detail) -> Vec<HistoryItem> {
    let sex = &d.row.pupil.sex;
    let mut items: Vec<(DateTime<Utc>, HistoryItem)> = d
        .versions
        .iter()
        .map(|v| {
            let text = match &v.reason {
                Some(reason) if v.version > 1 => tr.t_args("behaviour-event-corrected", &Args::new().str("reason", reason.clone())),
                _ => tr.t("behaviour-event-written"),
            };
            let mut detail = vec![kind_word(tr, v.kind)];
            detail.extend(v.motives.iter().map(|m| motive_word(tr, m, sex)));
            if let Some(b) = &v.body {
                detail.push(b.clone());
            }
            (v.at, HistoryItem { text, detail: detail.join(" · "), who: v.actor_name.clone(), when: fmt.datetime(v.at) })
        })
        .collect();
    for e in &d.events {
        let (text, detail) = match e.kind.as_str() {
            "direction_acknowledged" => (
                tr.t_args("behaviour-state-acknowledged-direction", &Args::new().gender(gender_of(e.actor_form.as_deref()))),
                String::new(),
            ),
            "forwarded" => (
                tr.t("behaviour-event-forwarded"),
                e.direction_word.as_ref().map_or_else(String::new, |w| format!("{}: {w}", tr.t("behaviour-family-direction-word"))),
            ),
            "called" => (
                tr.t_args(
                    "behaviour-event-called",
                    &Args::new().str("outcome", e.call_outcome.as_ref().map_or_else(String::new, |o| tr.t(&format!("contact-outcome-{o}")))),
                ),
                e.call_note.clone().unwrap_or_default(),
            ),
            "follow_up_set" => (
                tr.t_args("behaviour-event-follow-up-set", &Args::new().str("date", e.follow_up_on.map(|d| fmt.date(d)).unwrap_or_default())),
                String::new(),
            ),
            "follow_up_done" => (tr.t("behaviour-event-follow-up-done"), String::new()),
            "follow_up_cleared" => (tr.t("behaviour-event-follow-up-cleared"), String::new()),
            "withdrawn" => (tr.t_args("behaviour-event-withdrawn", &Args::new().str("reason", e.reason.clone().unwrap_or_default())), String::new()),
            _ => continue,
        };
        items.push((e.at, HistoryItem { text, detail, who: e.actor_name.clone(), when: fmt.datetime(e.at) }));
    }
    items.sort_by_key(|(at, _)| *at);
    items.into_iter().map(|(_, i)| i).collect()
}

fn kind_choices(tr: Translator, kind: Kind, motives: &[String], sex: &str) -> Vec<KindChoice> {
    Kind::ALL
        .iter()
        .map(|k| KindChoice {
            kind: kind_view(tr, *k),
            checked: *k == kind,
            motives: motive_choices(tr, *k, sex)
                .into_iter()
                .map(|(key, label)| MotiveChoice { key, label, checked: motives.iter().any(|m| m == key), other: key.ends_with(".other") })
                .collect(),
        })
        .collect()
}

/// The note page, with `sheet` open over it.
#[allow(clippy::too_many_arguments)]
async fn detail_page(
    req: &Request<'_>,
    auth: &Auth,
    cfg: &Config,
    id: Uuid,
    record_read: bool,
    sheet: Sheet,
    notice: Option<String>,
    problem: Option<String>,
    status: StatusCode,
) -> Result<Response, Problem> {
    let a = &req.actor;
    let d = direction::detail(req, id, record_read).await.map_err(|r| refused(auth, r))?;
    let r = &d.row;
    let tr0 = crate::page::translator_for_actor(a);
    let title = tr0.t_args("behaviour-detail-title", &Args::new().str("name", r.pupil.name.clone()));
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&a.school, tr);
    let may_forward = d.direction && !r.withdrawn && r.notice_id.is_none() && !r.forwarded;
    let may_call = d.direction && !r.withdrawn && a.has_permission(domain::Permission::ContactVisibility);
    let sheet = match sheet {
        Sheet::Forward if may_forward => Sheet::Forward,
        Sheet::Correct if d.may_correct => Sheet::Correct,
        Sheet::Withdraw if d.may_withdraw => Sheet::Withdraw,
        Sheet::Call if may_call => Sheet::Call,
        Sheet::None => Sheet::None,
        _ => return Err(auth.problem(ProblemCode::Forbidden)),
    };
    let mut guardians = Vec::new();
    let mut family = None;
    if sheet == Sheet::Forward {
        let (_, list) = direction::forward_preview(req, id).await.map_err(|r| refused(auth, r))?;
        let g = sex_gender(&r.pupil.sex);
        guardians = list
            .iter()
            .map(|x| GuardianTick {
                id: x.guardian_id,
                label: format!(
                    "{} — {}",
                    tr.t_args(
                        domain::students::Relationship::parse(&x.relationship).map_or("relationship-other", domain::students::Relationship::message_key),
                        &Args::new().gender(g)
                    ),
                    x.name
                ),
            })
            .collect();
        family = Some(FamilyPreview {
            pupil_id: r.pupil.id,
            name: r.pupil.name.clone(),
            client: Uuid::nil(),
            kind: kind_view(tr, r.kind),
            motives: family_motives(tr, &r.motives, &r.pupil.sex),
            body: r.body.clone().unwrap_or_default(),
            from: crate::behaviour::signature(tr, &r.author_role, r.author_form.as_deref(), &r.author_name),
            when: fmt.date(fmt.local_date(r.sent_at)),
            recipients: tr.t_args("behaviour-compose-recipients", &Args::new().num("count", list.len() as i64)),
            no_recipient: list.is_empty(),
        });
    }
    let mut calls = Vec::new();
    if sheet == Sheet::Call {
        let sex = domain::students::Sex::parse(&r.pupil.sex).unwrap_or(domain::students::Sex::Male);
        let linked = db::relationships::guardians_of(&req.tx, r.pupil.id, a.school.today).await.map_err(|e| auth.internal(e))?;
        let now_ms = (cfg.now_ms)();
        calls = linked
            .iter()
            .map(|g| {
                let sheet = call_sheet(tr, sex, &a.school.phone_region, g);
                CallRow {
                    guardian_id: g.guardian_id,
                    who: sheet.as_ref().map_or_else(|| crate::page::display_name(g.name_ar.as_deref(), g.name_latin.as_deref()), |c| c.who.clone()),
                    client_id: uuid_v7(now_ms),
                    sheet,
                }
            })
            .collect();
    }
    let href = format!("{}/{id}", base(a));
    let page = DetailPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: base(a),
        notice,
        problem,
        kind: kind_view(tr, r.kind),
        motives: r.motives.iter().map(|m| motive_word(tr, m, &r.pupil.sex)).collect(),
        body: r.body.clone().unwrap_or_default(),
        pupil: r.pupil.name.clone(),
        meta: [Some(r.author_name.clone()), r.group_label.clone(), Some(fmt.datetime(r.sent_at))].into_iter().flatten().collect::<Vec<_>>().join(" · "),
        audience: tr.t(&format!("behaviour-audience-{}", r.audience.code())),
        state: state_word(tr, r),
        withdrawn: r.withdrawn,
        history: history(tr, &fmt, &d),
        messages: d
            .messages
            .iter()
            .map(|m| MessageView { sender: m.sender_name.clone(), body: m.body.clone(), when: fmt.datetime(m.at), mine: m.sender_membership_id == a.membership_id })
            .collect(),
        message_id: uuid_v7((cfg.now_ms)()),
        direction: d.direction,
        acknowledged: r.direction_acknowledged,
        may_correct: d.may_correct,
        may_withdraw: d.may_withdraw,
        may_forward,
        may_call,
        follow_up: r.follow_up_on.map(|d| d.to_string()).unwrap_or_default(),
        follow_up_set: r.follow_up_on.is_some(),
        follow_up_line: r.follow_up_on.map(|d| tr.t_args("behaviour-state-follow-up", &Args::new().str("date", fmt.date(d)))).unwrap_or_default(),
        push_line: crate::behaviour::push_line(tr, a),
        sheet: match sheet {
            Sheet::None => "",
            Sheet::Forward => "forward",
            Sheet::Correct => "correct",
            Sheet::Withdraw => "withdraw",
            Sheet::Call => "call",
        },
        guardians,
        family,
        version: r.version,
        kinds: kind_choices(tr, r.kind, &r.motives, &r.pupil.sex),
        current_body: r.body.clone().unwrap_or_default(),
        with_family: r.notice_id.is_some(),
        calls,
        href,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

/// `GET …/behaviour-notes/{id}`: the note; a real visit records a read (FR-030).
async fn detail(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
    RawQuery(q): RawQuery,
) -> Result<Response, Problem> {
    if speculative(&headers) {
        return Ok(no_store(StatusCode::TOO_EARLY.into_response()));
    }
    let id = path_id(&p, &auth)?;
    let q = Form::parse(q.unwrap_or_default().as_bytes());
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let response = detail_page(&req, &auth, &cfg, id, true, Sheet::None, notice_text(tr, &q), None, StatusCode::OK).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(response)
}

async fn sheet_page(auth: Auth, db: Db, cfg: Config, p: HashMap<String, String>, sheet: Sheet) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    detail_page(&req, &auth, &cfg, id, false, sheet, None, None, StatusCode::OK).await
}

async fn forward_form(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    sheet_page(auth, db, cfg, p, Sheet::Forward).await
}

async fn correct_form(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    sheet_page(auth, db, cfg, p, Sheet::Correct).await
}

async fn withdraw_form(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    sheet_page(auth, db, cfg, p, Sheet::Withdraw).await
}

async fn call_form(auth: Auth, Extension(db): Extension<Db>, State(cfg): State<Config>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    sheet_page(auth, db, cfg, p, Sheet::Call).await
}

/// After an action: back to the note with a confirmation, or the note again with the form open
/// and the refusal (a stale or withdrawn note shows its newer state).
#[allow(clippy::too_many_arguments)]
async fn after(
    req: Request<'_>,
    auth: &Auth,
    cfg: &Config,
    id: Uuid,
    outcome: Result<Vec<Uuid>, Refusal>,
    sheet: Sheet,
    done: &str,
    queue: &Option<Extension<EventsQueue>>,
) -> Result<Response, Problem> {
    match outcome {
        Ok(intents) => {
            let school = req.actor.school_id;
            let to = with_notice(&format!("{}/{id}", base(&req.actor)), done);
            req.commit().await.map_err(|e| auth.internal(e))?;
            announce(queue, school, intents).await;
            Ok(no_store(see_other(&to)))
        }
        Err(Refusal::Db(e)) => Err(auth.internal(e)),
        Err(r @ (Refusal::Missing | Refusal::Forbidden)) => Err(refused(auth, r)),
        Err(r) => {
            // Shown on the same transaction, then rolled back: the refused change is never kept.
            let tr = crate::page::translator_for_actor(&req.actor);
            let keep = if matches!(r, Refusal::Invalid(_)) { sheet } else { Sheet::None };
            detail_page(&req, auth, cfg, id, false, keep, None, Some(refusal_text(tr, &r)), status_of(&r)).await
        }
    }
}

async fn acknowledge(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = direction::acknowledge(&req, id).await.map(|_| Vec::new());
    after(req, &auth, &cfg, id, outcome, Sheet::None, "behaviour-event-direction-acknowledged", &queue).await
}

async fn follow_up(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let (change, done) = if form.get("clear").is_some() {
        (direction::FollowUp::Clear, "behaviour-event-follow-up-cleared")
    } else if form.get("done").is_some() {
        (direction::FollowUp::Done, "behaviour-event-follow-up-done")
    } else {
        let day = NaiveDate::parse_from_str(&form.text("on"), "%Y-%m-%d").map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
        (direction::FollowUp::On(day), "behaviour-notice-follow-up-set")
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = direction::set_follow_up(&req, id, change).await.map(|()| Vec::new());
    after(req, &auth, &cfg, id, outcome, Sheet::None, done, &queue).await
}

async fn message(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mid = uuid_field(&form, "message_id").unwrap_or_else(|| uuid_v7((cfg.now_ms)()));
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let outcome = direction::send_staff_message(&req, id, mid, &form.text("text")).await.map(|_| Vec::new());
    after(req, &auth, &cfg, id, outcome, Sheet::None, "behaviour-notice-message-sent", &queue).await
}

async fn forward(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let ticked: Vec<Uuid> = form.all("guardian").iter().filter_map(|g| Uuid::parse_str(g).ok()).collect();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let item_body = crate::behaviour::item_body(&req.actor);
    let keys = crate::behaviour::keys((cfg.now_ms)());
    let word = form.optional("word");
    let f = direction::Forward {
        guardian_ids: &ticked,
        direction_word: word.as_deref(),
        ack_requested: form.get("ack").is_some(),
        draft_key: keys.draft,
        publish_key: keys.publish,
        item_body: &item_body,
    };
    let outcome = direction::forward(&req, id, &f).await;
    after(req, &auth, &cfg, id, outcome, Sheet::Forward, "behaviour-event-forwarded", &queue).await
}

async fn correct(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let d = Draft::read(&form, (cfg.now_ms)());
    let expected: i16 = form.get("version").and_then(|v| v.parse().ok()).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let item_body = crate::behaviour::item_body(&req.actor);
    let body_text = Some(d.body.as_str()).filter(|b| !b.trim().is_empty());
    let reason = form.text("reason");
    let c = versions::Correction {
        expected_version: expected,
        kind: d.kind.unwrap_or(Kind::Praise),
        motives: &d.motives,
        body: body_text,
        reason: &reason,
        key: uuid_v7((cfg.now_ms)()),
        item_body: &item_body,
    };
    let outcome = versions::correct(&req, id, &c).await.map(|i| i.into_iter().collect());
    after(req, &auth, &cfg, id, outcome, Sheet::Correct, "behaviour-state-corrected", &queue).await
}

async fn withdraw(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    // FR-035: a withdrawal alerts nobody.
    let outcome = versions::withdraw(&req, id, &form.text("reason")).await.map(|()| Vec::new());
    after(req, &auth, &cfg, id, outcome, Sheet::Withdraw, "behaviour-state-withdrawn", &queue).await
}

async fn call(
    auth: Auth,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let guardian = uuid_field(&form, "guardian_id").ok_or_else(invalid)?;
    let client = uuid_field(&form, "client_id").ok_or_else(invalid)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let note = form.optional("note");
    let outcome = direction::record_call(&req, id, client, guardian, &form.text("outcome"), note.as_deref(), now_utc(&cfg)).await.map(|()| Vec::new());
    after(req, &auth, &cfg, id, outcome, Sheet::Call, "behaviour-notice-call-saved", &queue).await
}

// ---------------------------------------------------------------------------------------------
// The family's copy (T034, T058; FR-016, FR-017, FR-028, FR-029)

pub struct FamilyVersionView {
    pub kind: KindView,
    pub motives: Vec<String>,
    pub body: String,
    pub when: String,
}

#[derive(Template)]
#[template(path = "behaviour/family_note.html")]
#[allow(dead_code)]
struct FamilyNotePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    current: FamilyVersionView,
    first: Option<FamilyVersionView>,
    from: String,
    corrected: bool,
    withdrawn: Option<String>,
    withdrawn_line: String,
    /// The director's signed word of a forward (FR-021), apart from the author's text.
    direction_word: Option<String>,
    direction_word_label: String,
    acknowledged: bool,
    may_acknowledge: bool,
    acknowledge_action: String,
    reply_action: String,
    notice_id: Uuid,
    student_id: Uuid,
    revision: i32,
    command: Uuid,
    reply_command: Uuid,
    may_reply: bool,
}

/// `GET …/family/items/{noticeId}`: the note behind a guardian's 005 item. Showing it records the
/// opening (005 FR-012), never an acknowledgement.
async fn family_note(
    auth: Auth,
    Extension(db): Extension<Db>,
    State(cfg): State<Config>,
    Path(p): Path<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if speculative(&headers) {
        return Ok(no_store(StatusCode::TOO_EARLY.into_response()));
    }
    let id = path_id(&p, &auth)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if req.actor.role != domain::Role::Guardian {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let not_found = || auth.problem(ProblemCode::NotFound);
    let mut notice = db::inbox::get_notice(&req, id).await.map_err(|e| crate::inbox::problem(&auth, e))?.ok_or_else(not_found)?;
    let note = read::family_note(&req, id).await.map_err(|r| refused(&auth, r))?.ok_or_else(not_found)?;
    let navigation = headers.get("sec-fetch-mode").and_then(|v| v.to_str().ok()).is_none_or(|v| v.eq_ignore_ascii_case("navigate"));
    if navigation && notice.is_recipient && !notice.archived && notice.state == "not_opened" && note.withdrawn_reason.is_none() {
        match db::inbox::record_receipt(&req, id, notice.reference.sequence, uuid_v7((cfg.now_ms)()), db::inbox::ReceiptEvent::Opened).await {
            Ok(e) => notice.state = e.as_str().to_owned(),
            Err(db::inbox::Refusal::Revision | db::inbox::Refusal::Missing | db::inbox::Refusal::AcknowledgementUnavailable) => {}
            Err(e) => return Err(crate::inbox::problem(&auth, e)),
        }
    }
    let tr0 = crate::page::translator_for_actor(&req.actor);
    let (tr, layout, shell) = chrome(&req, &auth, &tr0.t("behaviour-family-title")).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let view = |v: &read::FamilyVersion| FamilyVersionView {
        kind: kind_view(tr, v.kind),
        motives: family_motives(tr, &v.motives, &note.sex),
        body: v.body.clone().unwrap_or_default(),
        when: fmt.datetime(v.at),
    };
    let withdrawn = note.withdrawn_reason.clone();
    let open = notice.is_recipient && !notice.archived && withdrawn.is_none();
    let inbox = school_path(&req.actor.school.slug, format_args!("/{}/inbox", req.actor.role.as_str()));
    let page = FamilyNotePage {
        layout,
        tr,
        shell,
        title: tr.t("behaviour-family-title"),
        no_actions: Vec::new(),
        back_href: school_path(&req.actor.school.slug, format_args!("/{}/child/{}", req.actor.role.as_str(), note.student_id)),
        current: view(note.current()),
        first: note.corrected().then(|| view(&note.versions[0])),
        from: crate::behaviour::signature(tr, &note.author_role, note.author_form.as_deref(), &note.author_name),
        corrected: note.corrected(),
        withdrawn_line: note
            .withdrawn_by
            .as_ref()
            .map(|(role, form)| crate::behaviour::withdrawn_line(tr, role, form.as_deref()))
            .unwrap_or_default(),
        withdrawn,
        direction_word: note.direction_word.clone(),
        direction_word_label: tr.t("behaviour-family-direction-word"),
        acknowledged: notice.state == "acknowledged",
        may_acknowledge: open && notice.state != "acknowledged" && notice.flags.request_acknowledgement,
        acknowledge_action: format!("{}/acknowledge", family_href(&req.actor, id)),
        reply_action: format!("{inbox}/threads"),
        notice_id: id,
        student_id: note.student_id,
        revision: notice.reference.sequence,
        command: uuid_v7((cfg.now_ms)()),
        reply_command: uuid_v7((cfg.now_ms)()),
        may_reply: open,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

/// `POST …/family/items/{noticeId}/acknowledge`: 005's acknowledgement, then back to the note.
async fn family_acknowledge(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&p, &auth)?;
    let form = Form::parse(&body);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let revision: i32 = form.get("revision").and_then(|v| v.parse().ok()).ok_or_else(invalid)?;
    let command = uuid_field(&form, "command").ok_or_else(invalid)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    db::inbox::record_receipt(&req, id, revision, command, db::inbox::ReceiptEvent::Acknowledged)
        .await
        .map_err(|e| crate::inbox::problem(&auth, e))?;
    // FR-035: the note's author learns the family acknowledged it.
    let alerts = crate::behaviour::family_answered(&req, Some(id), None).await.map_err(|e| auth.internal(e))?;
    let school = req.actor.school_id;
    let to = family_href(&req.actor, id);
    req.commit().await.map_err(|e| auth.internal(e))?;
    crate::behaviour::announce(queue.as_ref().map(|q| &q.0), school, Vec::new(), alerts).await;
    Ok(no_store(see_other(&to)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_reads_pupils_once_and_drops_motives_of_another_kind() {
        let s = uuid_v7(1);
        let c = uuid_v7(2);
        let form = Form::parse(
            format!("pupil={s}:{c}&students={s}&kind=concern&motive=praise.tidy&motive=concern.talking&audience=both&body=x").as_bytes(),
        );
        let d = Draft::read(&form, 1);
        assert_eq!(d.pupils, vec![(s, c)], "the device id survives and a pupil is not added twice");
        assert_eq!(d.motives, vec!["concern.talking".to_string()]);
        assert_eq!(d.audience, Some(Audience::Both));
    }

    #[test]
    fn a_notice_goes_before_the_anchor() {
        assert_eq!(with_notice("/s/x/teacher/r#bn-note-1", "k"), "/s/x/teacher/r?notice=k#bn-note-1");
        assert_eq!(with_notice("/s/x/teacher/r?tab=a", "k"), "/s/x/teacher/r?tab=a&notice=k");
    }
}

/// One note on the guardian's child page, in «ملاحظات المعلّمين» (FR-015): kind, current motives, date;
/// it opens the note's family page. Never the text, other pupils or recipients.
#[derive(Clone, Debug)]
pub struct FamilyRow {
    pub href: String,
    pub kind: KindView,
    pub motives: String,
    pub when: String,
    pub open: bool,
    pub corrected: bool,
    pub withdrawn: bool,
}

/// The rows of a child's «ملاحظات المعلّمين» (open first, then past, as 005 lists them), in one query
/// for the notes after 005's list of the child's items.
pub async fn family_rows(req: &Request<'_>, tr: Translator, student: Uuid) -> Result<Vec<FamilyRow>, Refusal> {
    let items = db::inbox::child_items(req, Some(student), false).await.map_err(Refusal::from)?;
    let items: Vec<_> = items.into_iter().filter(|i| i.item_type == bn::ITEM_TYPE).collect();
    let notices: Vec<Uuid> = items.iter().map(|i| i.notice_id).collect();
    let notes = bn::read::family_notes(req, &notices).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut notes = notes;
    // Newest first, by the date the note was written (FR-015).
    notes.sort_by(|a, b| b.1.sent_at.cmp(&a.1.sent_at).then(b.0.cmp(&a.0)));
    Ok(notes
        .into_iter()
        .filter_map(|(notice, note)| {
            let item = items.iter().find(|i| i.notice_id == notice)?;
            let current = note.current();
            Some(FamilyRow {
                href: family_href(&req.actor, notice),
                kind: kind_view(tr, current.kind),
                motives: family_motives(tr, &current.motives, &note.sex).join(" · "),
                when: fmt.date(fmt.local_date(note.sent_at)),
                open: item.open,
                corrected: note.corrected(),
                withdrawn: note.withdrawn_reason.is_some(),
            })
        })
        .collect())
}

/// An open note's Home action card (FR-014): «قراءة الملاحظة», or «قراءة الإشادة» in the calmer style for
/// praise; it leaves Home once acknowledged (the 005 item closes for the family).
#[derive(Clone, Debug)]
pub struct HomeCard {
    pub href: String,
    pub label: String,
    pub child: String,
    pub kind: KindView,
    pub praise: bool,
    pub when: String,
}

/// The guardian's open notes, over all children, in one query after 005's list (`names`: the children).
pub async fn home_cards(req: &Request<'_>, tr: Translator, names: &[(Uuid, String)]) -> Result<Vec<HomeCard>, Refusal> {
    let items = db::inbox::child_items(req, None, true).await.map_err(Refusal::from)?;
    let notices: Vec<Uuid> = items.iter().filter(|i| i.item_type == bn::ITEM_TYPE).map(|i| i.notice_id).collect();
    if notices.is_empty() {
        return Ok(Vec::new());
    }
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let mut notes = bn::read::family_notes(req, &notices).await?;
    notes.sort_by(|a, b| b.1.sent_at.cmp(&a.1.sent_at).then(b.0.cmp(&a.0))); // newest first
    Ok(notes
        .into_iter()
        .filter(|(_, n)| n.withdrawn_reason.is_none())
        .map(|(notice, n)| {
            let kind = n.current().kind;
            HomeCard {
                href: family_href(&req.actor, notice),
                label: tr.t(if kind == Kind::Praise { "behaviour-family-read-praise" } else { "behaviour-family-read" }),
                child: names.iter().find(|(id, _)| *id == n.student_id).map(|(_, name)| name.clone()).unwrap_or_default(),
                kind: kind_view(tr, kind),
                praise: kind == Kind::Praise,
                when: fmt.date(fmt.local_date(n.sent_at)),
            }
        })
        .collect())
}
