//! The student record and its identity correction, web (feature 002 T039, T040, T099, T110, T112;
//! US1, US4, US5, FR-003, FR-017 to FR-019).
//!
//! `GET …/students/{studentId}` shows the header, the tabs نظرة عامة, أولياء الأمور, المجموعات and
//! السجل (`?tab=`; with `HX-Request` only the panel is returned) and what the caller's role may see: the access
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
use super::common::{FormErrors, GroupField, allow, chrome, code_text, date_cfg, record_path, warning_texts};
use super::links::{ChangeFormView, EndFormView, change_form, end_form};
use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::lifecycle::{self, StatusInput, StatusOutcome};
use crate::render::SchoolFormat;
use crate::students::{Code, CorrectOutcome, CorrectionInput, LoadError, Loaded, status_word, student_name};
use crate::ui::{Detail, HeaderAction, Tab};
use crate::ui_forms::{Choice, DateCfg};
use db::students::HistoryCursor;
use domain::ports::EnrolmentPort;
use domain::students::StudentStatus;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/students/{student_id}";
    Router::new()
        .route(base, get(show))
        .route(&format!("{base}/edit"), get(edit_form).post(edit_save))
        .route(&format!("{base}/status"), get(status_form).post(status_save))
        .route(&format!("{base}/history"), get(history_page))
}

// ---------------------------------------------------------------------------------------------
// Views

pub struct InlineStudent {
    pub sex: String,
    pub sex_label: String,
    pub birth: String,
    pub birth_label: String,
    pub latin: String,
    pub email: String,
    pub insured: bool,
    pub insurance_edit: bool,
    pub insurance_label: String,
    pub editing: bool,
    pub errors: FormErrors,
    pub problem: Option<String>,
    pub reason: String,
}

pub struct OverviewView {
    pub inline: Option<InlineStudent>,
    pub details: Vec<Detail>,
    /// 057 FR-005: the pupil's own account, under the details.
    pub invite: crate::web::invite::Offer,
    /// Empty for a caller who may not edit.
    pub edit_href: String,
    /// 048 FR-015: the pupil's other pages this caller may open, as (label, icon, href).
    pub links: Vec<(String, &'static str, String)>,
    /// What is owed (006 FR-019), for a tuition holder only.
    pub money: Option<MoneyView>,
}

pub struct MoneyView {
    /// Outstanding and overdue; empty when nothing is due.
    pub owed: Vec<Detail>,
    /// Per payer: the account and a new payment, as (label, icon, href).
    pub links: Vec<(String, &'static str, String)>,
}

async fn money_view(req: &Request<'_>, tr: Translator, student: Uuid) -> Result<MoneyView, db::tuition::TuitionError> {
    let b = crate::tuition::student_balance(req, student).await?;
    let money = crate::web::finance::Money::of(&req.actor, tr);
    let base = crate::web::finance::base(&req.actor);
    let record = crate::page::may(&req.actor, Action::RecordTuition);
    let owed = if b.outstanding > 0 {
        [("tuition-outstanding", b.outstanding), ("tuition-summary-overdue", b.overdue)].map(|(k, v)| Detail { label: tr.t(k), value: money.show(v), ltr: true }).into()
    } else {
        Vec::new()
    };
    let links = b
        .payers
        .iter()
        .flat_map(|p| {
            let account = (format!("{} · {}", tr.t("tuition-open-account"), p.name), "wallet", format!("{base}/payers/{}", p.id));
            let pay = record.then(|| (format!("{} · {}", tr.t("tuition-record-payment"), p.name), "banknote", format!("{base}/payers/{}/payments/new", p.id)));
            [Some(account), pay].into_iter().flatten()
        })
        .collect();
    Ok(MoneyView { owed, links })
}

pub struct FlagView {
    pub label: String,
    pub word: String,
    pub on: bool,
}

pub struct GuardianRow {
    pub id: Uuid,
    pub person_id: Uuid,
    /// 054: `(href, label)` of «مراسلة».
    pub write: Option<(String, String)>,
    /// 057: the guardian's account state and its invitation.
    pub invite: crate::web::invite::Offer,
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
    /// The guardian's record (office only; empty otherwise).
    pub record_href: String,
    /// The change already scheduled, as a line ("من 1 سبتمبر: الأم دافعة"); empty when none.
    pub scheduled: String,
    /// The change and end dialogs, for a caller who may write.
    pub change: Option<ChangeFormView>,
    pub end: Option<EndFormView>,
    /// The up and down buttons of the contact order.
    pub up: Option<ReorderForm>,
    pub down: Option<ReorderForm>,
}

/// A button that moves a guardian one place in the contact order: a form posting the whole order.
pub struct ReorderForm {
    pub action: String,
    pub label: String,
    pub ids: Vec<Uuid>,
}

/// The guardian rows for the student overview card.
pub struct GuardiansView {
    pub rows: Vec<GuardianRow>,
    pub reorder_action: String,
    pub reorder_snapshot: Vec<Uuid>,
    /// Flags and the desk verification are for the office (a finance officer sees the payer and
    /// charge flags only).
    pub show_flags: bool,
    pub show_verified: bool,
    pub add_href: String,
    /// Said, with the way to add one, when the pupil has no guardian; the office only.
    pub no_guardian: Option<String>,
    /// 038 FR-022: the presence band, for request handlers only.
    pub presence: Option<crate::web::presence::RecordBand>,
}

#[derive(Template)]
#[template(path = "students/record.html")]
#[allow(dead_code)]
struct RecordPage {
    photo: Option<String>,
    photo_action: String,
    photo_edit: bool,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    warnings: Vec<String>,
    header: HeaderView,
    tabs_label: String,
    tabs: Vec<Tab>,
    tab: String,
    overview: OverviewView,
    guardians: GuardiansView,
    groups: GroupsView,
    history: HistoryTabView,
    // 040 behaviour notes: the «السلوك» tab.
    behaviour: Option<crate::web::behaviour::StudentTab>,
}

/// A button of the record header that opens a status dialog.
pub struct StatusAction {
    pub dialog_id: String,
    pub label: String,
    pub variant: &'static str,
}

/// The status dialog (activate, withdraw, graduate, re-enrol) and the standalone page that shows a
/// refusal.
pub struct StatusDialog {
    pub uid: String,
    pub dialog_id: String,
    pub action: String,
    pub title: String,
    pub body: String,
    pub to: String,
    pub confirm: String,
    pub danger: bool,
    pub effective_on: String,
    pub reason: String,
    /// Approving an applicant needs none (FR-029).
    pub reason_optional: bool,
    /// The optional group of an approval or a re-enrolment (FR-024).
    pub gf: Option<GroupField>,
    pub errors: FormErrors,
    pub date_cfg: DateCfg,
}

/// The record header: the school ID, the status with its date and, for the office, what the status
/// can become.
pub struct HeaderView {
    pub school_number: String,
    pub status_label: String,
    pub since: String,
    pub adult: bool,
    pub actions: Vec<StatusAction>,
    /// Approve and decline of an applicant: shown on the page itself, never in a menu (048 FR-005).
    pub decide: Vec<StatusAction>,
    pub dialogs: Vec<StatusDialog>,
    /// 048 FR-024: what the phone header keeps at hand: the open groups, edit, and the «المزيد» links.
    pub groups: String,
    pub edit_href: String,
    pub more: Vec<(String, String)>,
}

/// One membership on the groups tab.
pub struct GroupRowView {
    pub group: String,
    pub group_href: String,
    pub programme: String,
    pub text: String,
    pub reason: String,
    pub open: bool,
    pub transfer_href: String,
}

#[derive(Default)]
pub struct GroupsView {
    pub rows: Vec<GroupRowView>,
    /// «إضافة إلى مجموعة», for the office and a pupil who can join one; empty otherwise.
    pub add_href: String,
    pub add_label: String,
    /// Feature 003's page of the student's groups, with the transfer notes and reasons in full.
    pub full_href: String,
}

/// One line of the history tab.
pub struct HistoryItemView {
    pub kind: String,
    pub action: String,
    pub text: String,
    pub when: String,
    pub actor: String,
    pub reason: String,
}

pub struct HistoryTabView {
    pub periods: Vec<String>,
    pub items: Vec<HistoryItemView>,
    pub next_href: Option<String>,
}

#[derive(Template)]
#[template(path = "students/_tab_groups.html")]
struct GroupsPanel {
    tr: Translator,
    groups: GroupsView,
}

#[derive(Template)]
#[template(path = "students/_tab_history.html")]
struct HistoryPanel {
    tr: Translator,
    history: HistoryTabView,
}

// 040 behaviour notes
#[derive(Template)]
#[template(path = "behaviour/_student_tab.html")]
struct BehaviourPanel {
    tr: Translator,
    behaviour: Option<crate::web::behaviour::StudentTab>,
}

/// The htmx answer of a status change: the record header, and the guardians panel out of band.
#[derive(Template)]
#[template(path = "students/_status_fragment.html")]
struct StatusFragment {
    tr: Translator,
    header: HeaderView,
    guardians: GuardiansView,
}

#[derive(Template)]
#[template(path = "students/status_op.html")]
#[allow(dead_code)]
struct StatusOpPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    d: StatusDialog,
}

#[derive(Template)]
#[template(path = "students/_tab_overview.html")]
struct OverviewPanel {
    tr: Translator,
    overview: OverviewView,
    guardians: GuardiansView,
}

fn overview_view(tr: Translator, fmt: &SchoolFormat, loaded: &Loaded, edit_href: String) -> OverviewView {
    let r = &loaded.record;
    let mut details = vec![Detail {
        label: tr.t("students-detail-school-number"),
        value: arabic::digits::localise_digits(&r.school_number, tr.digits),
        ltr: true,
    }];
    // The header says the name; only a second spelling is a fact of its own.
    if let (Some(_), Some(latin)) = (r.name_ar.as_deref(), r.name_latin.as_deref()) {
        details.push(Detail { label: tr.t("students-detail-latin"), value: latin.to_string(), ltr: true });
    }
    if loaded.perms.birth_sex {
        details.push(Detail { label: tr.t("students-detail-sex"), value: tr.t(&format!("sex-{}", r.sex.as_str())), ltr: false });
        details.push(Detail { label: tr.t("students-detail-dob"), value: fmt.date(r.date_of_birth), ltr: false });
    }
    details.push(Detail {
        label: tr.t("students-detail-status"),
        value: format!(
            "{} · {}",
            status_word(tr, r.status, r.sex),
            tr.t_args("students-status-since", &Args::new().str("date", fmt.date(r.status_since)))
        ),
        ltr: false,
    });
    if loaded.perms.write {
        if let Some(email) = r.email.as_deref().filter(|e| !e.is_empty()) {
            details.push(Detail { label: tr.t("field-email"), value: email.to_string(), ltr: true });
        }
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
    let inline = (!edit_href.is_empty() && loaded.perms.birth_sex).then(|| InlineStudent {
        sex: r.sex.as_str().to_string(),
        sex_label: tr.t(&format!("sex-{}", r.sex.as_str())),
        birth: r.date_of_birth.to_string(),
        birth_label: fmt.date(r.date_of_birth),
        latin: r.name_latin.clone().unwrap_or_default(),
        email: r.email.clone().unwrap_or_default(),
        insured: r.insured,
        insurance_edit: false,
        insurance_label: tr.t(if r.insured { "insurance-yes" } else { "insurance-no" }),
        editing: false,
        errors: FormErrors::default(),
        problem: None,
        reason: String::new(),
    });
    OverviewView { inline, details, invite: Default::default(), edit_href, links: Vec::new(), money: None }
}

/// What the guardian rows need beyond the loaded record: the actor (links and dialogs), the school's
/// date format and the changes already scheduled.
pub struct RowContext<'a> {
    pub actor: &'a db::context::Actor,
    pub fmt: &'a SchoolFormat,
    pub scheduled: &'a [db::relationships::ScheduledLinkChange],
}

fn guardians_view(tr: Translator, loaded: &Loaded, add_href: String, region: &str, ctx: &RowContext<'_>) -> GuardiansView {
    let perms = &loaded.perms;
    let region = region.to_string();
    let order: Vec<Uuid> = loaded.guardians.iter().map(|g| g.guardian_id).collect();
    let student_id = loaded.record.student_id;
    let reorder_action = format!("{}/guardians/reorder", record_path(ctx.actor, student_id));
    let move_form = |from: usize, to: usize, label: &str| {
        let mut ids = order.clone();
        ids.swap(from, to);
        ReorderForm { action: reorder_action.clone(), label: tr.t(label), ids }
    };
    let office = perms.write || perms.role == domain::Role::Director;
    let yes_no = |on: bool| tr.t(if on { "guardians-flag-yes" } else { "guardians-flag-no" });
    let rows = loaded
        .guardians
        .iter()
        .enumerate()
        .map(|(i, g)| {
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
            let scheduled = ctx
                .scheduled
                .iter()
                .find(|c| c.guardian_id == g.guardian_id)
                .map(|c| crate::links::effect_line(tr, ctx.fmt, c, &g.relationship, loaded.record.sex))
                .unwrap_or_default();
            let writable = perms.write && !loaded.record.status.is_archived();
            GuardianRow {
                person_id: g.person_id,
                write: None,
                invite: Default::default(),
                record_href: if perms.write { school_path(&ctx.actor.school.slug, format_args!("/{}/guardians/{}", ctx.actor.role.as_str(), g.guardian_id)) } else { String::new() },
                scheduled,
                change: writable.then(|| change_form(tr, ctx.actor, student_id, g, &loaded.guardians, loaded.today)),
                end: writable.then(|| end_form(tr, ctx.actor, student_id, g, &loaded.guardians, loaded.today)),
                up: (writable && i > 0).then(|| move_form(i, i - 1, "links-move-up")),
                down: (writable && i + 1 < order.len()).then(|| move_form(i, i + 1, "links-move-down")),
                id: g.guardian_id,
                priority: arabic::digits::localise_digits(&g.priority.to_string(), tr.digits),
                priority_label: tr.t_args("guardians-priority-label", &Args::new().str("number", arabic::digits::localise_digits(&g.priority.to_string(), tr.digits))),
                name: display_name(g.name_ar.as_deref(), g.name_latin.as_deref()),
                relationship: tr.t(domain::students::Relationship::parse(&g.relationship).map_or("relationship-other", |r| r.message_key())),
                verified,
                verified_label: tr.t(if verified { "link-verified" } else { "link-unverified" }),
                verified_by,
                flags,
                call,
                no_number,
            }
        })
        .collect();
    let missing = perms.write
        && !loaded.record.adult_learner
        && !loaded.record.status.is_archived()
        && !loaded.guardians.iter().any(|g| g.relationship != "self");
    GuardiansView { rows, reorder_action: if perms.write && !loaded.record.status.is_archived() && order.len() > 1 { reorder_action } else { String::new() }, reorder_snapshot: loaded.guardians.iter().map(|g| g.link_id).collect(), show_flags: perms.flags, show_verified: perms.flags && perms.write, no_guardian: missing.then(|| add_href.clone()), add_href, presence: None }
}

fn tab_of(query: &HashMap<String, String>) -> &'static str {
    match query.get("tab").map(String::as_str) {
        Some("groups") => "groups",
        Some("history") => "history",
        Some("behaviour") => "behaviour",
        _ => "overview",
    }
}

fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "students-invite-submitted" => Some("students-invite-submitted"),
        "students-invite-held" => Some("students-invite-held"),
        "students-invite-unconfirmed" => Some("students-invite-unconfirmed"),
        "students-invite-replayed" => Some("students-invite-replayed"),
        "students-created" => Some("students-created"),
        "saved-notice" => Some("saved-notice"),
        "guardians-added" => Some("guardians-added"),
        "links-changed" => Some("links-changed"),
        "links-changed-scheduled" => Some("links-changed-scheduled"),
        "links-ended" => Some("links-ended"),
        "links-reordered" => Some("links-reordered"),
        "status-changed" => Some("status-changed"),
        "students-grouped" => Some("students-grouped"),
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
    let tab = tab_of(&query);
    record(auth, headers, db, student_id, tab, query, None).await
}

/// `GET …/students/{studentId}/history`: the record on its history tab (T099).
async fn history_page(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    record(auth, headers, db, student_id, "history", query, None).await
}

/// The button and the dialog of the move from the student's status to `to`. `groups` are the choices of
/// a move to enrolled.
fn status_move(tr: Translator, actor: &db::context::Actor, loaded: &Loaded, to: StudentStatus, groups: &[db::groups::GroupRow], current: Option<Uuid>) -> (StatusAction, StatusDialog) {
    let r = &loaded.record;
    // A re-enrolment or an activation is the one primary action; leaving is quiet.
    let (variant, danger) = match to {
        StudentStatus::Enrolled => ("primary", false),
        StudentStatus::Withdrawn => ("secondary", true),
        _ => ("secondary", false),
    };
    let (label_key, title_key, body_key, confirm_key) = status_keys(r.status, to);
    let gender = if r.sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };
    let name = student_name(r.name_ar.as_deref(), r.name_latin.as_deref());
    let args = i18n::Args::new().gender(gender).str("name", name);
    let id = format!("status-{}", to.as_str());
    let action = StatusAction { dialog_id: id.clone(), label: tr.t_args(label_key, &args), variant };
    let dialog = StatusDialog {
        uid: format!("st-{}-", to.as_str()),
        dialog_id: id,
        action: format!("{}/status", record_path(actor, r.student_id)),
        title: tr.t_args(title_key, &args),
        body: tr.t_args(body_key, &args),
        to: to.as_str().to_string(),
        confirm: tr.t_args(confirm_key, &args),
        danger,
        effective_on: loaded.today.to_string(),
        reason: String::new(),
        reason_optional: (r.status, to) == (StudentStatus::Applicant, StudentStatus::Enrolled),
        gf: (to == StudentStatus::Enrolled).then(|| {
            let pick = crate::groups::GroupPick { group_id: current.map(|id| id.to_string()).unwrap_or_default(), ..Default::default() };
            let mut field = GroupField::new(tr, groups, &pick, &FormErrors::default());
            // A place already held needs no override.
            field.options.iter_mut().filter(|o| o.value == pick.group_id).for_each(|o| o.full = false);
            field
        }),
        errors: FormErrors::default(),
        date_cfg: date_cfg(actor, tr),
    };
    (action, dialog)
}

/// 049: the record's insurance toggle, for the office.
fn insurance_of(actor: &db::context::Actor, tr: Translator, loaded: &Loaded) -> Option<crate::web::listing::InsuranceToggle> {
    let base = super::common::base_path(actor);
    crate::page::may(actor, domain::Action::ManageInsurance)
        .then(|| crate::web::listing::insurance_toggle(tr, &base, loaded.record.student_id, loaded.record.insured))
}

/// The group the student is in now, which an approval keeps selected (002 FR-024).
async fn current_group(req: &Request<'_>, student_id: Uuid, today: chrono::NaiveDate) -> db::Result<Option<Uuid>> {
    let all = crate::Enrolments::new(req).list_for_student(student_id).await.map_err(|e| db::Error::Data(e.to_string()))?;
    Ok(all.iter().find(|g| g.ends_on.is_none_or(|end| end > today)).map(|g| g.group_id))
}

/// The header of a record: the status, its date and what it can become (office only).
async fn header_view(req: &Request<'_>, tr: Translator, loaded: &Loaded) -> db::Result<HeaderView> {
    let actor = &req.actor;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let r = &loaded.record;
    let groups = if crate::page::may(actor, Action::ViewGroups) {
        let all = crate::Enrolments::new(req).list_for_student(r.student_id).await.map_err(|e| db::Error::Data(e.to_string()))?;
        all.iter().filter(|g| g.ends_on.is_none_or(|end| end > loaded.today)).map(|g| g.group_label.as_str()).collect::<Vec<_>>().join(" · ")
    } else {
        String::new()
    };
    let record_href = record_path(actor, r.student_id);
    let mut more = Vec::new();
    if crate::web::behaviour::writer(actor) && r.status == StudentStatus::Enrolled {
        let back = format!("{record_href}?tab=behaviour");
        more.push((crate::web::behaviour::compose_href(actor, &[r.student_id], None, None, &back), tr.t("behaviour-note-action")));
    }
    if loaded.perms.write {
        more.push((format!("{record_href}/guardians/add"), tr.t("guardians-add-action")));
    }
    let mut actions = Vec::new();
    let mut decide = Vec::new();
    let mut dialogs = Vec::new();
    if loaded.perms.write {
        let next = lifecycle::next_statuses(r.status);
        let open = if next.contains(&StudentStatus::Enrolled) { crate::groups::open_groups(req).await? } else { Vec::new() };
        let current = if open.is_empty() { None } else { current_group(req, r.student_id, loaded.today).await? };
        for to in next {
            let (action, dialog) = status_move(tr, actor, loaded, to, &open, current);
            if r.status == StudentStatus::Applicant { decide.push(action) } else { actions.push(action) }
            dialogs.push(dialog);
        }
    }
    Ok(HeaderView {
        groups,
        edit_href: if loaded.perms.write { format!("{record_href}/edit") } else { String::new() },
        more,
        school_number: arabic::digits::localise_digits(&r.school_number, tr.digits),
        status_label: status_word(tr, r.status, r.sex),
        since: tr.t_args("students-status-since", &Args::new().str("date", fmt.date(r.status_since))),
        adult: r.adult_learner,
        actions,
        decide,
        dialogs,
    })
}

/// The Fluent keys of a move: the button, the dialog title, the dialog text and the confirm button.
/// Each takes the student's gender and name.
fn status_keys(from: StudentStatus, to: StudentStatus) -> (&'static str, &'static str, &'static str, &'static str) {
    match (from, to) {
        (StudentStatus::Applicant, StudentStatus::Enrolled) => ("status-activate", "status-activate-title", "status-activate-body", "status-activate-confirm"),
        (_, StudentStatus::Enrolled) => ("status-reenrol", "status-reenrol-title", "status-reenrol-body", "status-reenrol-confirm"),
        (StudentStatus::Applicant, StudentStatus::Withdrawn) => ("status-decline", "status-decline-title", "status-decline-body", "status-decline-confirm"),
        (_, StudentStatus::Withdrawn) => ("status-withdraw", "status-withdraw-title", "status-withdraw-body", "status-withdraw-confirm"),
        _ => ("status-graduate", "status-graduate-title", "status-graduate-body", "status-graduate-confirm"),
    }
}

/// The memberships of the student, read through the port of feature 003 (002 writes none).
async fn groups_view(req: &Request<'_>, tr: Translator, loaded: &Loaded, fmt: &SchoolFormat) -> db::Result<GroupsView> {
    let actor = &req.actor;
    let groups = crate::Enrolments::new(req).list_for_student(loaded.record.student_id).await.map_err(|e| db::Error::Data(e.to_string()))?;
    let manage = crate::page::may(actor, Action::ManageEnrolments);
    let office = school_path(&actor.school.slug, format_args!("/{}/office", actor.role.as_str()));
    let rows = groups
        .iter()
        .map(|g| {
            let open = g.ends_on.is_none_or(|end| end > loaded.today);
            let from = fmt.date(g.starts_on);
            let args = Args::new().str("name", g.group_label.clone()).str("from", from);
            let text = match g.ends_on {
                None => tr.t_args("groups-membership-open", &args),
                Some(end) => {
                    let last = if end > g.starts_on { end.pred_opt().unwrap_or(end) } else { end };
                    tr.t_args("groups-membership-range", &args.str("to", fmt.date(last)))
                }
            };
            GroupRowView {
                group: g.group_label.clone(),
                group_href: format!("{office}/groups/{}", g.group_id),
                programme: g.programme_name.clone(),
                text,
                reason: g.ended_reason.clone().filter(|_| g.ends_on.is_some()).unwrap_or_default(),
                open,
                transfer_href: if manage && open && !loaded.record.status.is_archived() {
                    format!("{office}/enrolments/transfer?student={}&from={}", loaded.record.student_id, g.group_id)
                } else {
                    String::new()
                },
            }
        })
        .collect();
    let can_join = manage && !loaded.record.status.is_archived();
    let record = record_path(actor, loaded.record.student_id);
    Ok(GroupsView {
        rows,
        add_href: if can_join { crate::page::with_return(&add_to_group_href(actor, loaded.record.student_id), &format!("{record}?tab=groups")) } else { String::new() },
        add_label: if can_join { tr.t("students-add-to-group") } else { String::new() },
        full_href: format!("{office}/students/{}/groups", loaded.record.student_id),
    })
}

/// The page that adds one pupil to a group.
fn add_to_group_href(actor: &db::context::Actor, student_id: Uuid) -> String {
    format!("{}/groups?id={student_id}", super::common::base_path(actor))
}

/// A page of the history, as the tab shows it.
async fn history_view(
    req: &Request<'_>,
    auth: &Auth,
    tr: Translator,
    student_id: Uuid,
    cursor: Option<HistoryCursor>,
    fmt: &SchoolFormat,
) -> Result<HistoryTabView, Problem> {
    let (_, view) = lifecycle::history(req, student_id, cursor.as_ref(), None)
        .await
        .map_err(|e| auth.internal(e))?
        .map_err(|e| refusal(auth, e))?;
    let items = view
        .items
        .iter()
        .map(|e| HistoryItemView {
            kind: e.kind.clone(),
            action: e.action.clone(),
            text: lifecycle::summary(tr, e, view.sex),
            when: e.effective_on.map_or_else(|| fmt.datetime(e.occurred_at), |d| fmt.date(d)),
            actor: lifecycle::actor_name(e),
            reason: e.reason.clone().map(|r| localised_reason(tr, &r)).unwrap_or_default(),
        })
        .collect();
    let periods = view
        .periods
        .iter()
        .map(|p| {
            let from = fmt.date(p.started_on);
            match (p.ended_on, p.end_status) {
                (Some(to), Some(end)) => tr.t_args(
                    "history-period-ended",
                    &Args::new().str("from", from).str("to", fmt.date(to)).str("status", status_word(tr, end, view.sex)),
                ),
                _ => tr.t_args("history-period-open", &Args::new().str("from", from)),
            }
        })
        .collect();
    let base = format!("{}/history", record_path(&req.actor, student_id));
    Ok(HistoryTabView { periods, items, next_href: view.next.map(|c| format!("{base}?cursor={}", c.encode())) })
}

/// The fixed reasons the server writes (`enrolment`, `import`, `added`, `reorder`, `duplicate`) are
/// shown localised; anything else is the office's own words.
fn localised_reason(tr: Translator, reason: &str) -> String {
    match reason {
        "enrolment" | "import" | "added" | "reorder" | "duplicate" | "adult_learner" | "confirmed_distinct_at_enrolment" => tr.t(&format!("reason-{}", reason.replace('_', "-"))),
        other => other.to_string(),
    }
}

async fn record(auth: Auth, headers: HeaderMap, db: Db, student_id: Uuid, tab: &'static str, query: HashMap<String, String>, failure: Option<InlineFailure>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    let actor = &req.actor;
    let (tr, layout, shell) = chrome(&req, &auth, &student_name(loaded.record.name_ar.as_deref(), loaded.record.name_latin.as_deref())).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let record_href = record_path(actor, student_id);
    let edit_href = if loaded.perms.write { format!("{record_href}/edit") } else { String::new() };
    let add_href = if loaded.perms.write { format!("{record_href}/guardians/add") } else { String::new() };
    let mut overview = overview_view(tr, &fmt, &loaded, edit_href);
    let status = failure.as_ref().map_or(StatusCode::OK, |f| f.status);
    if let Some(inline) = &mut overview.inline {
        inline.insurance_edit = crate::page::may(actor, Action::ManageInsurance);
        if let Some(f) = failure {
            inline.editing = true;
            inline.sex = f.values.sex;
            inline.birth = f.values.date_of_birth;
            inline.latin = f.values.name_latin;
            inline.email = f.values.email;
            if let Some(insured) = f.insured { inline.insured = insured; }
            inline.reason = f.values.reason;
            inline.errors = f.errors;
            inline.problem = f.problem;
        }
    }
    // 049: the record states it; the edit page changes it.
    if let Some(i) = insurance_of(actor, tr, &loaded) {
        overview.details.push(Detail { label: tr.t("insurance-col"), value: i.status, ltr: false });
    }
    let mut guardians = guardians_view(tr, &loaded, add_href, &actor.school.phone_region, &RowContext { actor, fmt: &fmt, scheduled: &loaded.scheduled });
    let writer = crate::web::conversations::Writer::load(&req).await.map_err(|e| auth.internal(e))?;
    for row in &mut guardians.rows {
        row.write = writer.link(row.person_id, db::conversations::direct::Audience::Guardian);
    }
    // 057: each guardian and, under the header, the pupil.
    let pupil = loaded.record.person_id;
    let people: Vec<Uuid> = guardians.rows.iter().map(|row| row.person_id).chain([pupil]).collect();
    let accounts = crate::web::invite::accounts(&req, &people).await.map_err(|e| auth.internal(e))?;
    for row in &mut guardians.rows {
        row.invite = crate::web::invite::offer(actor, tr, accounts.get(&row.person_id), row.person_id, Some(domain::Role::Guardian), &record_href);
    }
    // The pupil's own: invite sits in the header band, state inside details (057 FR-005, FR-006).
    if !loaded.record.status.is_archived() {
        overview.invite = crate::web::invite::offer(actor, tr, accounts.get(&pupil), pupil, None, &record_href);
    }
    if !loaded.record.status.is_archived() {
        guardians.presence = crate::web::presence::record_band(&req, tr, student_id).await.map_err(|e| auth.internal(e))?;
    }
    let can_groups = crate::page::may(actor, Action::ViewGroups);
    let can_history = matches!(actor.role, domain::Role::Director | domain::Role::Administrator | domain::Role::Teacher);
    // A tab the caller may not open falls back to the overview.
    let tab = match tab {
        "groups" if !can_groups => "overview",
        "history" if !can_history => "overview",
        "behaviour" if !crate::web::behaviour::writer(actor) => "overview",
        t => t,
    };
    // 040 behaviour notes (FR-025, FR-026): the pupil's notes the caller may read.
    let behaviour = if tab == "behaviour" {
        Some(crate::web::behaviour::student_tab(&req, tr, student_id).await.map_err(|e| match e {
            db::behaviour::Refusal::Db(e) => auth.internal(e),
            _ => auth.problem(ProblemCode::Forbidden),
        })?)
    } else {
        None
    };
    let groups = if tab == "groups" { groups_view(&req, tr, &loaded, &fmt).await.map_err(|e| auth.internal(e))? } else { GroupsView::default() };
    let cursor = query.get("cursor").and_then(|c| HistoryCursor::decode(c));
    let history = if tab == "history" {
        history_view(&req, &auth, tr, student_id, cursor, &fmt).await?
    } else {
        HistoryTabView { periods: Vec::new(), items: Vec::new(), next_href: None }
    };

    // The browser's Back asks for the whole page again, not for the panel.
    let panel_only = headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request");
    // 029: a teacher on this page may reach the pupil through cover, which gives no progress.
    let can_progress = match actor.role {
        domain::Role::Director | domain::Role::Administrator => true,
        domain::Role::Teacher => (!panel_only || tab == "overview") && crate::web::attendance_ui::allow_action(&req, Action::ViewProgress, &domain::Resource::Student { school_id: actor.school_id, student_id }, actor.school.today).await,
        _ => false,
    };
    if can_groups {
        overview.links.push((tr.t("students-tab-groups"), "users", format!("{record_href}?tab=groups")));
    }
    // 019 FR-001: the student's week; a teacher on this page already reaches the student.
    if matches!(actor.role, domain::Role::Director | domain::Role::Administrator | domain::Role::Teacher) {
        overview.links.push((tr.t("subject-timetable-action"), "calendar", format!("{record_href}/timetable")));
    }
    if can_progress {
        overview.links.push((tr.t("progress-open"), "book-open", crate::web::progress::href(&actor.school.slug, actor.role, student_id)));
    }
    if tab == "overview" && crate::page::may(actor, Action::ViewTuition) {
        overview.money = Some(money_view(&req, tr, student_id).await.map_err(|e| auth.internal(e))?);
    }
    if panel_only {
        let response = match tab {
            "groups" => render(StatusCode::OK, &GroupsPanel { tr, groups }, &headers)?,
            "history" => render(StatusCode::OK, &HistoryPanel { tr, history }, &headers)?,
            "behaviour" => render(StatusCode::OK, &BehaviourPanel { tr, behaviour }, &headers)?,
            _ => render(StatusCode::OK, &OverviewPanel { tr, overview, guardians }, &headers)?,
        };
        return Ok(no_store(response));
    }
    let header = header_view(&req, tr, &loaded).await.map_err(|e| auth.internal(e))?;
    let r = &loaded.record;
    // The list this record was opened from, kept on its tabs (`ret`).
    let from_list = auth.return_to(&actor.school.slug).map(|r| r.href);
    let tab_href = |key: &str| {
        let href = format!("{record_href}?tab={key}");
        from_list.as_deref().map_or_else(|| href.clone(), |list| crate::page::with_return(&href, list))
    };
    let tab_link = |key: &str, label: &str| Tab { label: tr.t(label), href: tab_href(key), selected: tab == key, badge: String::new() };
    let mut tabs = vec![tab_link("overview", "students-tab-overview")];
    if can_groups {
        tabs.push(tab_link("groups", "students-tab-groups"));
    }
    if can_history {
        tabs.push(tab_link("history", "students-tab-history"));
    }
    // 040 behaviour notes
    if crate::web::behaviour::writer(actor) {
        tabs.push(tab_link("behaviour", "behaviour-tab"));
    }
    // What the page is mostly for: a pupil with no group is put in one, any other is corrected.
    let joins = loaded.perms.write && header.groups.is_empty() && !r.status.is_archived() && crate::page::may(actor, Action::ManageEnrolments);
    let page = RecordPage {
        photo: crate::profile_photos::photo_url_of(actor, crate::profile_photos::Subject::Student(student_id), r.photo.map(|(revision, _)| revision)),
        photo_action: crate::profile_photos::photo_path(actor, crate::profile_photos::Subject::Student(student_id)),
        photo_edit: loaded.perms.write,
        layout,
        tr,
        shell,
        title: student_name(r.name_ar.as_deref(), r.name_latin.as_deref()),
        no_actions: {
            let mut a = Vec::new();
            // 038 FR-022: the first action on every tab, for request handlers.
            if let Some(p) = &guardians.presence {
                a.push(HeaderAction { href: p.compose_href.clone(), icon: "bell".into(), label: p.compose_label.clone() });
            }
            // The filled one (students.css), whatever its place.
            if joins {
                let href = crate::page::with_return(&add_to_group_href(actor, student_id), &format!("{record_href}?tab=groups"));
                a.push(HeaderAction { href, icon: "plus".into(), label: tr.t("students-add-to-group") });
            } else if !overview.edit_href.is_empty() {
                a.push(HeaderAction { href: overview.edit_href.clone(), icon: "pencil".into(), label: tr.t("students-edit-action") });
            }
            // 019 FR-001: the student's week; a teacher on this page already reaches the student.
            if matches!(actor.role, domain::Role::Director | domain::Role::Administrator | domain::Role::Teacher) {
                a.push(HeaderAction { href: format!("{record_href}/timetable"), icon: "calendar".into(), label: tr.t("subject-timetable-action") });
            }
            if can_progress {
                a.push(HeaderAction { href: crate::web::progress::href(&actor.school.slug, actor.role, student_id), icon: "book-open".into(), label: tr.t("progress-open") });
            }
            // 040 behaviour notes (FR-004): «ملاحظة سلوك» about this pupil, back to the tab.
            if crate::web::behaviour::writer(actor) && r.status == StudentStatus::Enrolled {
                a.push(HeaderAction {
                    href: crate::web::behaviour::compose_href(actor, &[student_id], None, None, &format!("{record_href}?tab=behaviour")),
                    icon: "message-circle".into(),
                    label: tr.t("behaviour-note-action"),
                });
            }
            if !guardians.add_href.is_empty() {
                a.push(HeaderAction { href: guardians.add_href.clone(), icon: "user-plus".into(), label: tr.t("guardians-add-action") });
            }
            a
        },
        back_href: from_list.unwrap_or_else(|| super::common::base_path(actor)),
        notice: query.get("notice").and_then(|n| notice_key(n)).map(|k| tr.t(k)),
        warnings: warning_texts(query.get("warn").map_or("", String::as_str), tr),
        header,
        tabs_label: tr.t("students-tabs-label"),
        tabs,
        tab: tab.to_string(),
        overview,
        guardians,
        groups,
        history,
        behaviour,
    };
    Ok(no_store(render(status, &page, &headers)?))
}

// ---------------------------------------------------------------------------------------------
// Status (T110)

fn status_dialog_of(d: StatusDialog, input: &StatusInput, errors: FormErrors) -> StatusDialog {
    StatusDialog {
        uid: d.uid,
        dialog_id: d.dialog_id,
        action: d.action,
        title: d.title,
        body: d.body,
        to: input.to.clone(),
        confirm: d.confirm,
        danger: d.danger,
        effective_on: input.effective_on.clone(),
        reason: input.reason.clone(),
        reason_optional: d.reason_optional,
        gf: d.gf.map(|gf| GroupField {
            value: input.group.group_id.clone(),
            reason: input.group.capacity_override_reason.clone(),
            error: errors.get("group_id"),
            reason_error: errors.get("capacity_override_reason"),
            ..gf
        }),
        errors,
        date_cfg: d.date_cfg,
    }
}

/// The dialog of the move to `to`, for the standalone page. `only_offered` limits it to the arrows the
/// diagram has from the current status (the page that opens a dialog); a refused submission shows the
/// dialog of the status that was asked for, so its message has a form to sit in.
/// Every address keeps the list it was opened from (`ret`).
async fn dialog_for(req: &Request<'_>, auth: &Auth, tr: Translator, loaded: &Loaded, to: &str, only_offered: bool) -> db::Result<Option<StatusDialog>> {
    let Some(target) = StudentStatus::parse(to).filter(|s| *s != StudentStatus::Applicant) else { return Ok(None) };
    if only_offered && !lifecycle::next_statuses(loaded.record.status).contains(&target) {
        return Ok(None);
    }
    let open = if target == StudentStatus::Enrolled { crate::groups::open_groups(req).await? } else { Vec::new() };
    let current = if open.is_empty() { None } else { current_group(req, loaded.record.student_id, loaded.today).await? };
    let mut dialog = status_move(tr, &req.actor, loaded, target, &open, current).1;
    if let Some(back) = auth.return_to(&req.actor.school.slug) {
        dialog.action = crate::page::with_return(&dialog.action, &back.href);
    }
    Ok(Some(dialog))
}

/// Where a status change goes back to: the list it was opened from, or the record.
fn status_back(auth: &Auth, actor: &db::context::Actor, student_id: Uuid) -> String {
    auth.return_to(&actor.school.slug).map_or_else(|| record_path(actor, student_id), |r| r.href)
}

/// The same change as a sheet over the applicants' list (FR-029).
#[derive(Template)]
#[template(path = "students/status_sheet.html")]
struct StatusSheet {
    tr: Translator,
    back_href: String,
    d: StatusDialog,
}

async fn status_page(
    req: &Request<'_>,
    auth: &Auth,
    student_id: Uuid,
    d: StatusDialog,
    problem: Option<String>,
) -> Result<StatusOpPage, Problem> {
    let (tr, layout, shell) = chrome(req, auth, &d.title).await?;
    Ok(StatusOpPage {
        layout,
        tr,
        shell,
        title: d.title.clone(),
        no_actions: Vec::new(),
        back_href: status_back(auth, &req.actor, student_id),
        problem,
        d,
    })
}

async fn status_form(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let student_id = student_id_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::WriteStudents)?;
    let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let to = query.get("to").map_or("", String::as_str);
    let Some(dialog) = dialog_for(&req, &auth, tr, &loaded, to, true).await.map_err(|e| auth.internal(e))? else { return Err(auth.problem(ProblemCode::NotFound)) };
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        let sheet = StatusSheet { tr, back_href: status_back(&auth, &req.actor, student_id), d: dialog };
        return Ok(no_store(render(StatusCode::OK, &sheet, &headers)?));
    }
    let page = status_page(&req, &auth, student_id, dialog, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn status_save(
    auth: Auth,
    State(config): State<Config>,
    headers: HeaderMap,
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
    let input = StatusInput { to: f.text("to"), effective_on: f.text("effective_on"), reason: f.text("reason"), group: super::common::read_pick(&f) };
    let outcome = lifecycle::change_status(&req, student_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))?;
    // A refused group comes after the status was written: nothing of it stays.
    let req = if matches!(outcome, StatusOutcome::Changed(_)) {
        req
    } else {
        req.rollback().await.map_err(|e| auth.internal(e))?;
        auth.begin(&mut conn).await?
    };
    let refuse = |errors: FormErrors, problem: Option<String>, status: StatusCode| {
        let (req, auth, input) = (&req, &auth, &input);
        async move {
            let loaded = crate::students::load(req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(auth, e))?;
            let Some(dialog) = dialog_for(req, auth, tr, &loaded, &input.to, false).await.map_err(|e| auth.internal(e))? else {
                // Not a status the dialogs know (`applicant`, or nonsense).
                return Err(auth.problem(ProblemCode::ValidationFailed));
            };
            let page = status_page(req, auth, student_id, status_dialog_of(dialog, input, errors), problem).await?;
            Ok::<Response, Problem>(no_store(render(status, &page, &HeaderMap::new())?))
        }
    };
    match outcome {
        StatusOutcome::Changed(_) => {
            if headers.contains_key("hx-request") {
                // The htmx answer: the header and, out of band, the guardians panel.
                let loaded = crate::students::load(&req, student_id).await.map_err(|e| auth.internal(e))?.map_err(|e| refusal(&auth, e))?;
                let fmt = SchoolFormat::new(&req.actor.school, tr);
                let header = header_view(&req, tr, &loaded).await.map_err(|e| auth.internal(e))?;
                let guardians = guardians_view(tr, &loaded, String::new(), &req.actor.school.phone_region, &RowContext { actor: &req.actor, fmt: &fmt, scheduled: &[] });
                let response = render(StatusCode::OK, &StatusFragment { tr, header, guardians }, &headers)?;
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(no_store(response));
            }
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let back = status_back(&auth, &actor, student_id);
            Ok(see_other(&format!("{back}{}notice=status-changed", if back.contains('?') { '&' } else { '?' })))
        }
        StatusOutcome::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        StatusOutcome::Invalid(errors) => refuse(FormErrors::from_errors(&errors, tr), None, StatusCode::UNPROCESSABLE_ENTITY).await,
        StatusOutcome::GroupFull(_) => refuse(super::common::full_error(tr), None, StatusCode::CONFLICT).await,
        StatusOutcome::Problem(code) => refuse(FormErrors::default(), Some(code_text(code, tr)), code.status()).await,
    }
}

// ---------------------------------------------------------------------------------------------
// Edit

#[derive(Default, Clone)]
struct EditForm {
    name_ar: String,
    name_latin: String,
    email: String,
    sex: String,
    date_of_birth: String,
    school_number: String,
    adult_learner: bool,
    reason: String,
}

struct InlineFailure {
    values: EditForm,
    errors: FormErrors,
    problem: Option<String>,
    insured: Option<bool>,
    status: StatusCode,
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
    insurance: Option<crate::web::listing::InsuranceToggle>,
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
    let insurance = match crate::students::load(req, student_id).await.map_err(|e| auth.internal(e))? {
        Ok(loaded) => insurance_of(&req.actor, tr, &loaded),
        Err(_) => None,
    };
    Ok(EditPage {
        insurance,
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
        email: r.email.unwrap_or_default(),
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
    let inline = f.get("inline") == Some("1");
    let submitted_email = if inline { f.get("email").map(|_| f.text("email")) } else { None };
    let (new_email, email_error) = match submitted_email.as_deref().map(str::trim) {
        None => (None, None),
        Some("") => (Some(None), None),
        Some(raw) => match crate::code::normalise_email(raw) {
            Some(normalised) => (Some(Some(normalised)), None),
            None => (None, Some(("validation-email-invalid", StatusCode::UNPROCESSABLE_ENTITY))),
        },
    };
    let input = CorrectionInput {
        name_ar: (!inline).then(|| f.text("name_ar")),
        name_latin: f.get("name_latin").map(|_| f.text("name_latin")),
        sex: f.get("sex").map(|_| f.text("sex")),
        date_of_birth: f.get("date_of_birth").map(|_| f.text("date_of_birth")),
        school_number: (!inline).then(|| f.text("school_number")),
        adult_learner: (!inline).then(|| f.get("adult_learner").is_some()),
        reason: f.text("reason"),
    };
    // The full edit page is the non-JavaScript and validation fallback. A partial
    // inline submission must not clear fields that were absent from the card.
    let existing = if inline { db::students::get(&req.tx, student_id).await.map_err(|e| auth.internal(e))? } else { None };
    let values = EditForm {
        name_ar: input.name_ar.clone().or_else(|| existing.as_ref().and_then(|r| r.name_ar.clone())).unwrap_or_default(),
        name_latin: input.name_latin.clone().or_else(|| existing.as_ref().and_then(|r| r.name_latin.clone())).unwrap_or_default(),
        email: submitted_email.clone().or_else(|| existing.as_ref().and_then(|r| r.email.clone())).unwrap_or_default(),
        sex: input.sex.clone().or_else(|| existing.as_ref().map(|r| r.sex.as_str().to_string())).unwrap_or_default(),
        date_of_birth: input.date_of_birth.clone().or_else(|| existing.as_ref().map(|r| r.date_of_birth.to_string())).unwrap_or_default(),
        school_number: input.school_number.clone().or_else(|| existing.as_ref().map(|r| r.school_number.clone())).unwrap_or_default(),
        adult_learner: input.adult_learner.or_else(|| existing.as_ref().map(|r| r.adult_learner)).unwrap_or(false),
        reason: input.reason.clone(),
    };
    match crate::students::correct(&req, student_id, &input, (config.now_ms)()).await.map_err(|e| auth.internal(e))? {
        CorrectOutcome::Saved { warnings, .. } => {
            if inline && let Some((key, err_status)) = email_error {
                let mut errors = FormErrors::default();
                errors.put("email", tr.t(key));
                let insured = f.get("insurance").and_then(crate::web::listing::insured_value);
                req.rollback().await.map_err(|e| auth.internal(e))?;
                drop(conn);
                return record(auth, HeaderMap::new(), db, student_id, "overview", HashMap::new(),
                    Some(InlineFailure { values, errors, problem: None, insured, status: err_status })).await;
            }
            if inline && let Some(next_email) = new_email {
                let existing_email = existing
                    .as_ref()
                    .and_then(|r| r.email.as_deref())
                    .map(|e| crate::code::normalise_email(e.trim()).unwrap_or_else(|| e.trim().to_ascii_lowercase()));
                if next_email != existing_email {
                    let Some(person_id) = existing.as_ref().map(|r| r.person_id) else {
                        return Err(auth.problem(ProblemCode::NotFound));
                    };
                    match db::persons::set_person_email(&req.tx, person_id, next_email.as_deref()).await.map_err(|e| auth.internal(e))? {
                        db::persons::EmailChange::NoSuchPerson => return Err(auth.problem(ProblemCode::NotFound)),
                        db::persons::EmailChange::Taken => {
                            let mut errors = FormErrors::default();
                            errors.put("email", tr.t("validation-email-taken"));
                            let insured = f.get("insurance").and_then(crate::web::listing::insured_value);
                            req.rollback().await.map_err(|e| auth.internal(e))?;
                            drop(conn);
                            return record(auth, HeaderMap::new(), db, student_id, "overview", HashMap::new(),
                                Some(InlineFailure { values, errors, problem: None, insured, status: StatusCode::CONFLICT })).await;
                        }
                        db::persons::EmailChange::Changed { old } => {
                            let event = db::audit::AuditEvent::new("person.updated", "person", person_id).change(
                                "person.has_email",
                                serde_json::json!(old.is_some()),
                                serde_json::json!(next_email.is_some()),
                            );
                            db::audit::audit(&req.tx, &req, req.request_id, &event).await.map_err(|e| auth.internal(e))?;
                        }
                    }
                }
            }
            if inline && let Some(value) = f.get("insurance") {
                allow(&auth, &req.actor, Action::ManageInsurance)?;
                let insured = crate::web::listing::insured_value(value).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
                crate::web::listing::mark_insured(&req, db::insurance::Rows::Students, &[student_id], insured).await.map_err(|e| auth.internal(e))?;
            }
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
            let mut errors = FormErrors::from_errors(&errors, tr);
            if inline && let Some((key, _)) = email_error {
                errors.put("email", tr.t(key));
            }
            if inline {
                let insured = f.get("insurance").and_then(crate::web::listing::insured_value);
                req.rollback().await.map_err(|e| auth.internal(e))?;
                drop(conn);
                return record(auth, HeaderMap::new(), db, student_id, "overview", HashMap::new(),
                    Some(InlineFailure { values, errors, problem: None, insured, status: StatusCode::UNPROCESSABLE_ENTITY })).await;
            }
            let page = edit_page(&req, &auth, student_id, values, errors, None).await?;
            Ok(no_store(render(StatusCode::UNPROCESSABLE_ENTITY, &page, &HeaderMap::new())?))
        }
        CorrectOutcome::Problem(code) => {
            let mut errors = FormErrors::default();
            if inline && let Some((key, _)) = email_error {
                errors.put("email", tr.t(key));
            }
            let problem = if code == Code::SchoolNumberTaken {
                errors.put("school_number", code_text(code, tr));
                None
            } else {
                Some(code_text(code, tr))
            };
            if inline {
                let insured = f.get("insurance").and_then(crate::web::listing::insured_value);
                req.rollback().await.map_err(|e| auth.internal(e))?;
                drop(conn);
                return record(auth, HeaderMap::new(), db, student_id, "overview", HashMap::new(),
                    Some(InlineFailure { values, errors, problem, insured, status: code.status() })).await;
            }
            let page = edit_page(&req, &auth, student_id, values, errors, problem).await?;
            Ok(no_store(render(code.status(), &page, &HeaderMap::new())?))
        }
    }
}
