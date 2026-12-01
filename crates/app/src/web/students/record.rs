//! The student record and its identity correction, web (feature 002 T039, T040; US1, FR-003).
//!
//! `GET …/students/{studentId}` shows the header, the tabs نظرة عامة and أولياء الأمور (`?tab=`;
//! with `HX-Request` only the panel is returned) and what the caller's role may see: the access
//! policy (`crate::students::load`) answers 404 for an unknown or another school's id and 403
//! outside the caller's reach, before any field is read. `GET`/`POST …/students/{studentId}/edit`
//! corrects the identity fields (audited; a reason when more than a name changes).
//!
//! The guardians tab offers the call action (T058) to a caller the policy gave contact data: the
//! guardian's row opens the call sheet (`_call_sheet.html`), two taps from the record to the `tel:`
//! link. Without `contact_visibility` (and reach, for a teacher) there is no number, no email and no
//! call markup anywhere on the page.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use domain::Action;
use domain::students::Sex;
use i18n::{Args, Translator};
use uuid::Uuid;

use super::call::{CallSheet, call_sheet};
use super::common::{FormErrors, allow, chrome, code_text, date_cfg, day, home_path, record_path, warning_texts};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::students::{Code, CorrectOutcome, CorrectionInput, LoadError, Loaded, status_word, student_name};
use crate::ui::{Detail, HeaderAction, Tab};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/{student_id}";
    Router::new().route(base, get(show)).route(&format!("{base}/edit"), get(edit_form).post(edit_save))
}

// ---------------------------------------------------------------------------------------------
// Views

pub struct OverviewView {
    pub details: Vec<Detail>,
    /// Empty for a caller who may not edit.
    pub edit_href: String,
}

pub struct FlagView {
    pub label: String,
    pub word: String,
    pub on: bool,
}

pub struct GuardianRow {
    pub id: Uuid,
    pub priority: String,
    pub priority_label: String,
    pub name: String,
    pub relationship: String,
    pub verified: bool,
    pub verified_label: String,
    /// "بطاقة الهوية، بواسطة …"; empty when not verified.
    pub verified_by: String,
    pub flags: Vec<FlagView>,
    /// The call action and its sheet, only for a caller who got contact data and a guardian with a number.
    pub call: Option<CallSheet>,
    /// The guardian has contact data for this caller but no registered number.
    pub no_number: bool,
}

pub struct GuardiansView {
    pub rows: Vec<GuardianRow>,
    /// Flags and the desk verification are for the office (a finance officer sees the payer and
    /// charge flags only).
    pub show_flags: bool,
    pub show_verified: bool,
    pub add_href: String,
}

#[derive(Template)]
#[template(path = "students/record.html")]
#[allow(dead_code)]
struct RecordPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    warnings: Vec<String>,
    school_number: String,
    status_label: String,
    since: String,
    tabs_label: String,
    tabs: Vec<Tab>,
    tab: String,
    overview: OverviewView,
    guardians: GuardiansView,
}

#[derive(Template)]
#[template(path = "students/_tab_overview.html")]
struct OverviewPanel {
    tr: Translator,
    overview: OverviewView,
}

#[derive(Template)]
#[template(path = "students/_tab_guardians.html")]
struct GuardiansPanel {
    tr: Translator,
    guardians: GuardiansView,
}

fn overview_view(tr: Translator, loaded: &Loaded, edit_href: String) -> OverviewView {
    let r = &loaded.record;
    let mut details = vec![Detail {
        label: tr.t("students-detail-school-number"),
        value: arabic::digits::localise_digits(&r.school_number, tr.digits),
        ltr: true,
    }];
    if let Some(name) = r.name_ar.as_deref() {
        details.push(Detail { label: tr.t("students-detail-name"), value: name.to_string(), ltr: false });
    }
    if let (Some(_), Some(latin)) = (r.name_ar.as_deref(), r.name_latin.as_deref()) {
        details.push(Detail { label: tr.t("students-detail-latin"), value: latin.to_string(), ltr: true });
    } else if r.name_ar.is_none() {
        details.push(Detail { label: tr.t("students-detail-latin"), value: r.name_latin.clone().unwrap_or_default(), ltr: true });
    }
    if loaded.perms.birth_sex {
        details.push(Detail { label: tr.t("students-detail-sex"), value: tr.t(&format!("sex-{}", r.sex.as_str())), ltr: false });
        details.push(Detail { label: tr.t("students-detail-dob"), value: day(r.date_of_birth, tr), ltr: false });
    }
    details.push(Detail {
        label: tr.t("students-detail-status"),
        value: format!(
            "{} · {}",
            status_word(tr, r.status, r.sex),
            tr.t_args("students-status-since", &Args::new().str("date", day(r.status_since, tr)))
        ),
        ltr: false,
    });
    if loaded.perms.write {
        let account = match &r.account {
            None => tr.t("students-account-none"),
            Some(a) => tr.t(match a.status.as_str() {
                "active" => "status-active",
                "invited" => "status-invited",
                _ => "status-ended",
            }),
        };
        details.push(Detail { label: tr.t("students-detail-account"), value: account, ltr: false });
    }
    OverviewView { details, edit_href }
}

fn guardians_view(tr: Translator, loaded: &Loaded, add_href: String, region: &str) -> GuardiansView {
    let perms = &loaded.perms;
    let region = region.to_string();
    let office = perms.write || perms.role == domain::Role::Director;
    let yes_no = |on: bool| tr.t(if on { "guardians-flag-yes" } else { "guardians-flag-no" });
    let rows = loaded
        .guardians
        .iter()
        .map(|g| {
            let mut flags = Vec::new();
            if perms.flags {
                if office {
                    flags.push(FlagView { label: tr.t("guardians-flag-attendance"), word: yes_no(g.receives_attendance), on: g.receives_attendance });
                }
                flags.push(FlagView { label: tr.t("guardians-flag-charges"), word: yes_no(g.can_see_charges), on: g.can_see_charges });
                flags.push(FlagView { label: tr.t("guardians-flag-payer"), word: yes_no(g.is_payer), on: g.is_payer });
            }
            let verified = g.link_verification.is_some();
            let verified_by = match &g.link_verification {
                Some(stamp) => {
                    let by = display_name(stamp.verified_by_name_ar.as_deref(), stamp.verified_by_name_latin.as_deref());
                    let document = domain::students::VerificationDocument::parse(&stamp.document).map(|d| tr.t(d.message_key())).unwrap_or_default();
                    tr.t_args("guardians-verified-by", &Args::new().str("document", document).str("name", by))
                }
                None => String::new(),
            };
            let call = call_sheet(tr, loaded.record.sex, &region, g);
            let no_number = g.contact.as_ref().is_some_and(|c| c.number.is_none());
            GuardianRow {
                id: g.guardian_id,
                priority: arabic::digits::localise_digits(&g.priority.to_string(), tr.digits),
                priority_label: tr.t_args("guardians-priority-label", &Args::new().str("number", arabic::digits::localise_digits(&g.priority.to_string(), tr.digits))),
                name: display_name(g.name_ar.as_deref(), g.name_latin.as_deref()),
                relationship: tr.t(domain::students::Relationship::parse(&g.relationship).map_or("relationship-other", |r| r.message_key())),
                verified,
                verified_label: tr.t(if verified { "verified-chip-verified" } else { "verified-chip-unverified" }),
                verified_by,
                flags,
                call,
                no_number,
            }
        })
        .collect();
    GuardiansView { rows, show_flags: perms.flags, show_verified: perms.flags && perms.write, add_href }
}

fn tab_of(query: &HashMap<String, String>) -> &'static str {
    if query.get("tab").is_some_and(|t| t == "guardians") { "guardians" } else { "overview" }
}

fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "students-created" => Some("students-created"),
        "saved-notice" => Some("saved-notice"),
        "guardians-added" => Some("guardians-added"),
        _ => None,
    }
}

fn student_id_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("student_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn refusal(auth: &Auth, e: LoadError) -> Problem {
    auth.problem(match e {
        LoadError::NotFound => ProblemCode::NotFound,
        LoadError::Forbidden => ProblemCode::Forbidden,
    })
}

// ---------------------------------------------------------------------------------------------
// The record

async fn show(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(&req, &auth, &student_name(loaded.record.name_ar.as_deref(), loaded.record.name_latin.as_deref())).await?;
    let record_href = record_path(actor, student_id);
    let edit_href = if loaded.perms.write { format!("{record_href}/edit") } else { String::new() };
    let add_href = if loaded.perms.write { format!("{record_href}/guardians/add") } else { String::new() };
    let overview = overview_view(tr, &loaded, edit_href);
    let guardians = guardians_view(tr, &loaded, add_href, &actor.school.phone_region);
    let tab = tab_of(&query);

    if headers.contains_key("hx-request") {
        let response = if tab == "guardians" {
            render(StatusCode::OK, &GuardiansPanel { tr, guardians }, &headers)?
        } else {
            render(StatusCode::OK, &OverviewPanel { tr, overview }, &headers)?
        };
        return Ok(no_store(response));
    }
    let r = &loaded.record;
    let mut tabs = vec![
        Tab { label: tr.t("students-tab-overview"), href: format!("{record_href}?tab=overview"), selected: tab == "overview", badge: String::new() },
        Tab { label: tr.t("students-tab-guardians"), href: format!("{record_href}?tab=guardians"), selected: tab == "guardians", badge: String::new() },
    ];
    // The group history is feature 003's page (`office/students/{id}/groups`), for the office.
    if crate::page::may(actor, domain::Action::ViewGroups) {
        let href = format!("/s/{}/{}/office/students/{}/groups", actor.school.slug, actor.role.as_str(), r.student_id);
        tabs.push(Tab { label: tr.t("students-tab-groups"), href, selected: false, badge: String::new() });
    }
    let page = RecordPage {
        layout,
        tr,
        shell,
        title: student_name(r.name_ar.as_deref(), r.name_latin.as_deref()),
        no_actions: Vec::new(),
        back_href: home_path(actor),
        notice: query.get("notice").and_then(|n| notice_key(n)).map(|k| tr.t(k)),
        warnings: warning_texts(query.get("warn").map_or("", String::as_str), tr),
        school_number: arabic::digits::localise_digits(&r.school_number, tr.digits),
        status_label: status_word(tr, r.status, r.sex),
        since: tr.t_args("students-status-since", &Args::new().str("date", day(r.status_since, tr))),
        tabs_label: tr.t("students-tabs-label"),
        tabs,
        tab: tab.to_string(),
        overview,
        guardians,
    };
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

// ---------------------------------------------------------------------------------------------
// Edit

#[derive(Default, Clone)]
struct EditForm {
    name_ar: String,
    name_latin: String,
    sex: String,
    date_of_birth: String,
    school_number: String,
    adult_learner: bool,
    reason: String,
}

#[derive(Template)]
#[template(path = "students/edit.html")]
#[allow(dead_code)]
struct EditPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    action: String,
    form: EditForm,
    errors: FormErrors,
    sexes: Vec<Choice>,
    date_cfg: DateCfg,
}

fn sex_choices(tr: Translator) -> Vec<Choice> {
    Sex::ALL.iter().map(|s| Choice::new(s.as_str(), tr.t(&format!("sex-{}", s.as_str())))).collect()
}

async fn edit_page(
    req: &Request<'_>,
    auth: &Auth,
    student_id: Uuid,
    form: EditForm,
    errors: FormErrors,
    problem: Option<String>,
) -> Result<EditPage, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &crate::page::translator_for_actor(&req.actor).t("students-edit-title")).await?;
    let record_href = record_path(&req.actor, student_id);
    Ok(EditPage {
        layout,
        tr,
        shell,
        title: tr.t("students-edit-title"),
        no_actions: Vec::new(),
        back_href: record_href.clone(),
        problem,
        action: format!("{record_href}/edit"),
        form,
        errors,
        sexes: sex_choices(tr),
        date_cfg: date_cfg(&req.actor, tr),
    })
}

async fn edit_form(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let Some(r) = db::students::get(&req.tx, student_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let form = EditForm {
        name_ar: r.name_ar.unwrap_or_default(),
        name_latin: r.name_latin.unwrap_or_default(),
        sex: r.sex.as_str().to_string(),
        date_of_birth: r.date_of_birth.to_string(),
        school_number: r.school_number,
        adult_learner: r.adult_learner,
        reason: String::new(),
    };
    let page = edit_page(&req, &auth, student_id, form, FormErrors::default(), None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn edit_save(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let f = Form::parse(&body);
    let input = CorrectionInput {
        name_ar: Some(f.text("name_ar")),
        name_latin: Some(f.text("name_latin")),
        sex: Some(f.text("sex")),
        date_of_birth: Some(f.text("date_of_birth")),
        school_number: Some(f.text("school_number")),
        adult_learner: Some(f.get("adult_learner").is_some()),
        reason: f.text("reason"),
    };
    let values = EditForm {
        name_ar: input.name_ar.clone().unwrap_or_default(),
        name_latin: input.name_latin.clone().unwrap_or_default(),
        sex: input.sex.clone().unwrap_or_default(),
        date_of_birth: input.date_of_birth.clone().unwrap_or_default(),
        school_number: input.school_number.clone().unwrap_or_default(),
        adult_learner: input.adult_learner.unwrap_or(false),
        reason: input.reason.clone(),
    };
    match crate::students::correct(&req, student_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        CorrectOutcome::Saved { warnings, .. } => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let mut to = format!("{}?notice=saved-notice", record_path(&actor, student_id));
            if !warnings.is_empty() {
                to.push_str(&format!("&warn={}", super::common::warn_param(&warnings)));
            }
            Ok(see_other(&to))
        }
        CorrectOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        CorrectOutcome::Invalid(errors) => {
            let page = edit_page(&req, &auth, student_id, values, FormErrors::from_errors(&errors, tr), None).await?;
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?))
        }
        CorrectOutcome::Problem(code) => {
            let mut errors = FormErrors::default();
            let problem = if code == Code::SchoolNumberTaken {
                errors.put("school_number", code_text(code, tr));
                None
            } else {
                Some(code_text(code, tr))
            };
            let page = edit_page(&req, &auth, student_id, values, errors, problem).await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
    }
}
