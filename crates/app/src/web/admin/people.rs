//! People and invitations, web (feature 001 T044, T047; FR-006, FR-007, FR-011, FR-017, FR-020).
//!
//! Director, or administrator with `manage_roles` (the access policy decides, after
//! `app.begin_request`). Every form posts to a URL of this module and answers with a redirect back to
//! the list (with a notice), or with the page again and a field message (422). The same rules run
//! for the Android app through `crate::api::admin::people`; both call `crate::people`.
//!
//! A person's email is shown to everyone who may open this page, except that a guardian's email
//! needs `contact_visibility` (data-model.md Person).

use std::collections::HashMap;

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::invitations::InvitationState;
use db::persons::{Audience, PeopleFilter, PeopleQuery, PersonEntry, PersonMembership};
use domain::{Action, Permission, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, ListDef, ListState, Row, RowActions, Action as DvAction};
use crate::ui::Cell;
use crate::web::listing;
use crate::web::directory_print;
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::people::{
    EmailOutcome, PersonInput, create_person, dispatch, invite_error_message, resend, set_email,
    validate_person,
};
use crate::services::Services;
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin";
    Router::new()
        .route(&format!("{base}/people"), get(list).post(add_person))
        .route(&format!("{base}/people/print"), post(print))
        .route(&format!("{base}/people/insurance"), post(insurance))
        .route(&format!("{base}/people/{{person_id}}/email"), post(save_email))
        .route(&format!("{base}/people/{{person_id}}/form-of-address"), post(save_form_of_address))
        .route(&format!("{base}/people/{{person_id}}/edit"), get(edit_person))
        .route(&format!("{base}/people/{{person_id}}"), post(save_contact))
        .route(&format!("{base}/invitations/{{invitation_id}}/revoke"), post(revoke_invitation))
        .route(&format!("{base}/invitations/{{invitation_id}}/resend"), post(resend_invitation))
}

// ---------------------------------------------------------------------------------------------
// Views

#[derive(Default, Clone)]
pub struct PersonErrors {
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
}

#[derive(Default, Clone)]
pub struct PersonForm {
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
    /// `f`, `m` or empty (012 FR-019).
    pub form_of_address: String,
    pub errors: PersonErrors,
}

pub struct InvitationView {
    pub id: Uuid,
    pub state: &'static str,
    pub label: String,
    pub note: String,
    pub can_act: bool,
    pub can_revoke: bool,
    pub resend_action: String,
    pub resend_label: String,
    pub dialog_id: String,
    pub revoke_label: String,
    pub revoke_title: String,
    pub revoke_body: String,
    pub revoke_confirm: String,
    pub cancel_label: String,
    pub revoke_action: String,
    pub reason_label: String,
}

/// A button that opens a dialog asking for a reason (components #1 and #35): ending a role (T071)
/// or a person's sessions (T072).
pub struct ActionDialog {
    pub dialog_id: String,
    pub open_label: String,
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub action: String,
    pub cancel_label: String,
    pub reason_label: String,
}

pub struct MembershipView {
    pub id: Uuid,
    pub kind: &'static str,
    pub status: String,
    pub role: String,
    pub window: String,
    pub grants: String,
    pub invitation: Option<InvitationView>,
    pub end_role: Option<ActionDialog>,
    pub end_sessions: Option<ActionDialog>,
}

pub struct PersonView {
    pub id: Uuid,
    pub name: String,
    pub latin: String,
    pub email: String,
    /// The form of address (012 FR-019): current value, its choices and where a change is posted.
    pub form_of_address: String,
    pub memberships: Vec<MembershipView>,
    pub email_hidden: bool,
    pub access_kind: &'static str,
    pub access_label: String,
    pub access_reason: String,
    pub relation: String,
    pub edit_href: String,
}

#[derive(Template)]
#[template(path = "admin/people.html")]
#[allow(dead_code)]
struct PeoplePage {
    list: DataView,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    can_add: bool,
    person_open: bool,
    notice: Option<String>,
    saved_href: String,
    problem: Option<String>,
    close_label: String,
    people_action: String,
    can_edit: bool,
    person_form_title: String,
    person: PersonForm,
    forms_of_address: Vec<Choice>,
    name_ar_label: String,
    name_latin_label: String,
    email_label: String,
    add_label: String,
}

/// What a request brings to the page besides the data: the search, the notice or problem to show,
/// and the forms as the person left them.
#[derive(Default)]
struct State_ {
    saved: Option<Uuid>,
    person_open: bool,
    q: String,
    /// The audience of the list; `None` is the staff.
    show: Option<Audience>,
    filter: Option<PeopleFilter>,
    role: Option<Role>,
    insured: Option<bool>,
    /// The number a mark just changed, from the address (049).
    marked: Option<String>,
    offset: i64,
    sort: String,
    /// The columns this device keeps (056).
    choice: crate::columns::Choice,
    notice: Option<&'static str>,
    problem: Option<String>,
    person: PersonForm,
}

/// The notices a redirect may carry, by the value of `?notice=`. Anything else shows nothing.
fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "person-created" => Some("person-created"),
        "contact-saved" => Some("erg-contact-saved"),
        "invite-sent" => Some("invite-sent"),
        "invite-queued" => Some("invite-queued"),
        "invite-revoked" => Some("invite-revoked"),
        "invite-resent" => Some("invite-resent"),
        "saved-notice" => Some("saved-notice"),
        // Ending a role and ending sessions (T071, T072) redirect here too.
        "membership-ended" => Some("membership-ended"),
        "sessions-ended" => Some("end-sessions-done"),
        _ => None,
    }
}

pub(crate) fn people_path(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/admin/people", actor.role.as_str()))
}

pub(crate) fn back_with_notice(actor: &Actor, notice: &str) -> Response {
    see_other(&format!("{}?notice={notice}", people_path(actor)))
}

/// The people page again with a problem banner and the given status (ending a role refused: the
/// last manager, a bad reason). Used by `crate::web::admin::memberships`.
pub(crate) async fn page_with_problem(
    req: &Request<'_>,
    auth: &Auth,
    problem: String,
    status: StatusCode,
) -> Result<Response, Problem> {
    let state = State_ { problem: Some(problem), ..kept(auth) };
    page_response(req, auth, &state, false, status).await
}

/// A school's weekdays, month names and digits for the date picker (ISO weekdays 1 to 7 become
/// JavaScript's 0 to 6, Sunday first).
pub(crate) fn date_cfg(actor: &Actor, tr: Translator) -> DateCfg {
    let s = &actor.school;
    let weekend: Vec<i16> = s.weekend_days.iter().map(|d| d % 7).collect();
    let first_day = weekend
        .iter()
        .copied()
        .find(|d| !weekend.contains(&((d + 1) % 7)))
        .map_or(0, |d| ((d + 1) % 7) as u8);
    DateCfg {
        weekend: weekend.iter().map(i16::to_string).collect::<Vec<_>>().join(","),
        first_day,
        calendar: match s.calendar_display.as_str() {
            "hijri" => "hijri",
            "both" => "both",
            _ => "gregory",
        },
        month_locale: match s.month_names.as_str() {
            "maghreb" => "ar-DZ",
            "egyptian" => "ar-EG",
            _ => "ar-SA",
        }
        .to_string(),
        digits: if s.digit_system == "arab" { "arab" } else { "latn" },
        open_label: tr.t("date-open"),
        prev_label: tr.t("date-prev-month"),
        next_label: tr.t("date-next-month"),
        close_label: tr.t("action-close"),
        to_label: tr.t("date-to"),
    }
}

fn status_kind(status: &str) -> &'static str {
    match status {
        "active" => "present",
        "invited" => "late",
        _ => "neutral",
    }
}

fn day(d: NaiveDate, tr: Translator) -> String {
    localise_digits(&d.to_string(), tr.digits)
}

fn membership_view(actor: &Actor, tr: Translator, person_id: Uuid, m: &PersonMembership, can_see_grants: bool) -> MembershipView {
    let _ = person_id;
    let window = match (m.starts_on, m.ends_on) {
        (_, Some(end)) => tr.t_args(
            "membership-window",
            &Args::new().str("from", day(m.starts_on, tr)).str("to", day(end, tr)),
        ),
        _ => String::new(),
    };
    let grants = if can_see_grants {
        m.grants.iter().map(|g| tr.t(g.permission.message_key())).collect::<Vec<_>>().join("، ")
    } else {
        String::new()
    };
    let base = school_path(&actor.school.slug, format_args!("/{}/admin/invitations", actor.role.as_str()));
    let invitation = m.invitation.as_ref().map(|i| {
        let label = tr.t(match i.state {
            InvitationState::Queued => "invite-status-queued",
            InvitationState::Pending => "invite-status-pending",
            InvitationState::Accepted => "invite-status-accepted",
            InvitationState::Expired => "invite-status-expired",
            InvitationState::Revoked => "invite-status-revoked",
        });
        let open = matches!(i.state, InvitationState::Queued | InvitationState::Pending | InvitationState::Expired)
            && m.status == "invited";
        let note = match i.state {
            InvitationState::Pending => {
                let days = (i.expires_at - chrono::Utc::now()).num_days().max(0);
                tr.t_args("invite-expires-in", &Args::new().num("count", days))
            }
            _ => String::new(),
        };
        InvitationView {
            id: i.invitation_id,
            state: i.state.as_str(),
            label,
            note,
            can_act: open && may(actor, Action::ManageInvitations),
            can_revoke: open && i.state != InvitationState::Expired && may(actor, Action::ManageInvitations),
            resend_action: format!("{base}/{}/resend", i.invitation_id),
            resend_label: tr.t("invite-resend"),
            dialog_id: format!("revoke-{}", i.invitation_id),
            revoke_label: tr.t("invite-revoke"),
            revoke_title: tr.t("invite-revoke"),
            revoke_body: tr.t("invite-revoke-body"),
            revoke_confirm: tr.t("invite-revoke"),
            cancel_label: tr.t("action-cancel"),
            revoke_action: format!("{base}/{}/revoke", i.invitation_id),
            reason_label: tr.t("field-reason-required"),
        }
    });
    let can_end = m.status == "active" && may(actor, Action::ManageMemberships);
    let admin = school_path(&actor.school.slug, format_args!("/{}/admin/memberships/{}", actor.role.as_str(), m.membership_id));
    let end_role = can_end.then(|| ActionDialog {
        dialog_id: format!("end-{}", m.membership_id),
        open_label: tr.t("membership-end-title"),
        title: tr.t("membership-end-title"),
        body: tr.t("membership-end-warning"),
        confirm: tr.t("membership-end-submit"),
        action: format!("{admin}/end"),
        cancel_label: tr.t("action-cancel"),
        reason_label: tr.t("membership-end-reason-label"),
    });
    let end_sessions = (can_end && may(actor, Action::EndSessions)).then(|| ActionDialog {
        dialog_id: format!("sessions-{}", m.membership_id),
        open_label: tr.t("end-sessions-action"),
        title: tr.t("end-sessions-action"),
        body: tr.t("end-sessions-confirm"),
        confirm: tr.t("end-sessions-action"),
        action: format!("{admin}/end-sessions"),
        cancel_label: tr.t("action-cancel"),
        reason_label: tr.t("field-reason-required"),
    });
    MembershipView {
        id: m.membership_id,
        kind: status_kind(&m.status),
        status: tr.t(match m.status.as_str() {
            "active" => "status-active",
            "invited" => "status-invited",
            _ => "status-ended",
        }),
        role: tr.t(m.role.message_key()),
        window,
        grants,
        invitation,
        end_role,
        end_sessions,
    }
}

fn person_view(actor: &Actor, tr: Translator, p: &PersonEntry) -> PersonView {
    let sees_contacts = actor.has_permission(Permission::ContactVisibility);
    let email_shown = !p.is_guardian() || sees_contacts;
    let has_account = p.memberships.iter().any(|m| m.has_account);
    let pending = p.memberships.iter().filter(|m| m.status == "invited").filter_map(|m| m.invitation.as_ref()).find(|i| i.state == InvitationState::Pending);
    let invitation = pending.or_else(|| p.memberships.iter().filter_map(|m| m.invitation.as_ref()).max_by_key(|i| i.expires_at));
    let (access_kind, access_key, reason) = if has_account {
        ("present", "erg-account-linked", "")
    } else if pending.is_some() {
        ("late", "erg-account-invited", "")
    } else {
        let key = match invitation.map(|i| i.state) {
            Some(InvitationState::Queued) => "invite-status-queued",
            Some(InvitationState::Expired) => "invite-status-expired",
            Some(InvitationState::Revoked) => "invite-status-revoked",
            _ if email_shown && p.email.is_none() => "erg-account-needs-email",
            _ => "erg-account-not-invited",
        };
        ("neutral", "erg-account-none", key)
    };
    let mut relations: Vec<String> = p.memberships.iter().map(|m| crate::page::role_title(tr, m.role, p.form_of_address.as_deref())).collect();
    if p.guardian_record && !p.memberships.iter().any(|m| m.role == Role::Guardian) { relations.push(tr.t(Role::Guardian.message_key())); }
    if p.student_record && !p.memberships.iter().any(|m| m.role == Role::Student) { relations.push(tr.t(Role::Student.message_key())); }
    if p.staff_record && relations.is_empty() { relations.push(tr.t("people-filter-staff")); }
    relations.dedup();
    if relations.is_empty() { relations.push(tr.t("erg-person-added")); }
    PersonView {
        id: p.person_id,
        name: display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
        latin: match (&p.name_ar, &p.name_latin) {
            (Some(_), Some(latin)) => latin.clone(),
            _ => String::new(),
        },
        email: if email_shown { p.email.clone().unwrap_or_default() } else { String::new() },
        // A guardian's email is the contact data of research R6: without the grant the page neither
        // shows it nor offers to add one.
        form_of_address: p.form_of_address.clone().unwrap_or_default(),
        memberships: p
            .memberships
            .iter()
            .map(|m| membership_view(actor, tr, p.person_id, m, true))
            .collect(),
        email_hidden: !email_shown,
        access_kind,
        access_label: tr.t(access_key),
        access_reason: if reason.is_empty() { String::new() } else { tr.t(reason) },
        relation: relations.join("، "),
        edit_href: school_path(&actor.school.slug, format_args!("/{}/admin/people/{}/edit", actor.role.as_str(), p.person_id)),
    }
}

fn context_query(state: &State_) -> String {
    let mut query = format!("?show={}", state.show.unwrap_or(Audience::Staff).as_str());
    if !state.q.is_empty() { query.push_str(&format!("&q={}", crate::forms::url_encode(&state.q))); }
    if let Some(filter) = state.filter { query.push_str(&format!("&filter={}", filter.as_str())); }
    if let Some(role) = state.role { query.push_str(&format!("&role={}", role.as_str())); }
    if state.offset > 0 { query.push_str(&format!("&cursor={}", state.offset)); }
    query
}

/// The list as it was when a form of this page was sent (013 FR-036).
fn kept(auth: &Auth) -> State_ {
    listed(|name| auth.filters.get(name).map(String::as_str))
}

/// The list's own state in an address or a form: the data view's names, and the older `filter` and
/// numeric `cursor` (046).
fn listed<'a>(get: impl Fn(&str) -> Option<&'a str>) -> State_ {
    State_ {
        q: get("q").unwrap_or_default().to_string(),
        show: get("show").and_then(Audience::parse),
        filter: get("view").or_else(|| get("filter")).and_then(PeopleFilter::parse),
        // Carried as `list_role` by this page's forms: the invitation form has a `role` of its own.
        role: get("list_role").or_else(|| get("role")).and_then(Role::parse),
        insured: get("insurance").and_then(listing::insured_value),
        sort: get("sort").unwrap_or_default().to_string(),
        marked: get("marked").map(str::to_string),
        offset: get("cursor").and_then(|v| v.trim_start_matches("o:").parse::<i64>().ok()).unwrap_or(0).max(0),
        ..State_::default()
    }
}

fn edit_context(form: &Form) -> State_ {
    listed(|name| form.get(name))
}

fn context_fields(state: &State_) -> Vec<Choice> {
    vec![Choice::new("q", state.q.clone()), Choice::new("show", state.show.unwrap_or(Audience::Staff).as_str()), Choice::new("filter", state.filter.map(PeopleFilter::as_str).unwrap_or_default()), Choice::new("list_role", state.role.map(Role::as_str).unwrap_or_default()), Choice::new("cursor", state.offset.to_string()), Choice::new("insurance", insured_text(state.insured))]
}

struct PersonEdit {
    person: PersonView,
    email: String,
    form_of_address: String,
    email_error: String,
    address_error: String,
    has_account: bool,
    enhanced: bool,
    action: String,
    return_href: String,
    context: Vec<Choice>,
    address_choices: Vec<Choice>,
}

#[derive(Template)]
#[template(path = "admin/_person_edit.html")]
struct PersonEditFragment {
    tr: Translator,
    edit: PersonEdit,
}

#[derive(Template)]
#[template(source = r#"{% extends "layouts/app.html" %}
{% import "components/navigation.html" as nav %}
{% block page %}
{{ nav::page_header(tr.t("erg-person-edit"), no_actions, edit.return_href, tr.t("action-back")) }}
{% include "admin/_person_edit.html" %}
{% endblock %}"#, ext = "html")]
struct PersonEditPage {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    no_actions: Vec<HeaderAction>,
    edit: PersonEdit,
}

async fn edit_response(req: &Request<'_>, auth: &Auth, id: Uuid, state: &State_, values: Option<&Form>, errors: &crate::people::FieldErrors, enhanced: bool, status: StatusCode) -> Result<Response, Problem> {
    let person = db::persons::get_person(&req.tx, id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let (tr, layout, shell) = crate::web::students::common::chrome(req, auth, &translator_for_actor(&req.actor).t("erg-person-edit")).await?;
    let mut row = person_view(&req.actor, tr, &person);
    // The invitation and role actions of this page return to the list it was opened from.
    let from = format!("?sent_from={}", crate::forms::url_encode(&format!("{}{}", people_path(&req.actor), context_query(state))));
    for m in &mut row.memberships {
        if let Some(i) = &mut m.invitation {
            i.resend_action.push_str(&from);
            i.revoke_action.push_str(&from);
        }
        for d in [&mut m.end_role, &mut m.end_sessions].into_iter().flatten() {
            d.action.push_str(&from);
        }
    }
    let mut choices = vec![Choice::new("", tr.t("erg-address-unset"))];
    choices.extend(crate::people::form_of_address_choices(tr));
    let edit = PersonEdit {
        email: values.and_then(|f| f.get("email")).map(str::to_owned).unwrap_or_else(|| row.email.clone()),
        form_of_address: values.and_then(|f| f.get("form_of_address")).map(str::to_owned).unwrap_or_else(|| row.form_of_address.clone()),
        email_error: errors.get("email").map(|key| tr.t(key)).unwrap_or_default(),
        address_error: errors.get("form_of_address").map(|key| tr.t(key)).unwrap_or_default(),
        has_account: person.memberships.iter().any(|m| m.has_account),
        enhanced,
        action: format!("{}/{}", people_path(&req.actor), id),
        return_href: format!("{}{}#person-{id}", people_path(&req.actor), context_query(state)),
        context: context_fields(state),
        address_choices: choices,
        person: row,
    };
    let response = if enhanced {
        render(status, &PersonEditFragment { tr, edit }, &HeaderMap::new())?
    } else {
        render(status, &PersonEditPage { layout, shell, tr, no_actions: Vec::new(), edit }, &HeaderMap::new())?
    };
    Ok(no_store(response))
}

async fn edit_person(auth: Auth, Path(params): Path<HashMap<String, String>>, headers: HeaderMap, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = params.get("person_id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let state = listed(|name| query.get(name).map(String::as_str));
    edit_response(&req, &auth, id, &state, None, &Default::default(), headers.contains_key("hx-request"), StatusCode::OK).await
}

async fn save_contact(auth: Auth, Path(params): Path<HashMap<String, String>>, headers: HeaderMap, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let id = params.get("person_id").and_then(|v| Uuid::parse_str(v).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let form = Form::parse(&body);
    let state = edit_context(&form);
    match crate::people::update_contact(&req, id, form.get("email"), form.get("form_of_address")).await.map_err(|e| auth.internal(e))? {
        crate::people::ContactOutcome::Saved => {
            let href = format!("{}{}&notice=contact-saved&saved={id}#person-{id}", people_path(&req.actor), context_query(&state));
            req.commit().await.map_err(|e| auth.internal(e))?;
            if headers.contains_key("hx-request") {
                let mut response = no_store(axum::response::IntoResponse::into_response(StatusCode::NO_CONTENT));
                response.headers_mut().insert("hx-redirect", href.parse().map_err(|e| auth.internal(e))?);
                Ok(response)
            } else { Ok(see_other(&href)) }
        }
        crate::people::ContactOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        crate::people::ContactOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        crate::people::ContactOutcome::Invalid(errors) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            edit_response(&req, &auth, id, &state, Some(&form), &errors, headers.contains_key("hx-request"), StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Building the page

async fn build(req: &Request<'_>, auth: &Auth, state: &State_) -> Result<PeoplePage, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let list = listing(req, auth, tr, state, Some(state.offset)).await?;
    let data = view(list, tr, actor, state);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;

    let saved_name = if let Some(id) = state.saved.filter(|_| may(actor, Action::ManagePeople)) {
        db::persons::person_names(&req.tx, id).await.map_err(|e| auth.internal(e))?
            .map(|(ar, latin)| display_name(ar.as_deref(), latin.as_deref()))
    } else { None };
    let base = people_path(actor);
    let page = PeoplePage {
        list: data,
        layout: layout_for_actor(actor, tr, tr.t("people-title")),
        tr,
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("people-title"),
        no_actions: [
            (Action::ManagePeople, "#add-person".to_string(), "plus", "people-add"),
            (Action::ManageInvitations, school_path(&actor.school.slug, format_args!("/{}/invite?back={}", actor.role.as_str(), url_encode(&base))), "mail", "erg-invite-action"),
        ].into_iter().filter(|(action, _, _, _)| may(actor, *action))
            .map(|(_, href, icon, key)| HeaderAction { href, icon: icon.into(), label: tr.t(key) }).collect(),
        can_add: may(actor, Action::ManagePeople),
        person_open: state.person_open,
        notice: if state.notice == Some("erg-contact-saved") {
            saved_name.as_ref().map(|name| tr.t_args("erg-contact-saved-person", &Args::new().str("name", name.clone())))
        } else { state.notice.map(|k| tr.t(k)).or_else(|| listing::marked_notice(tr, state.marked.as_deref())) },
        saved_href: state.saved.filter(|_| saved_name.is_some()).map(|id| format!("{base}/{id}/edit{}", context_query(state))).unwrap_or_default(),
        problem: state.problem.clone(),
        close_label: tr.t("action-close"),
        people_action: base.clone(),
        can_edit: may(actor, Action::ManagePeople),
        person_form_title: tr.t("person-form-title"),
        forms_of_address: crate::people::form_of_address_choices(tr),
        person: state.person.clone(),
        name_ar_label: tr.t("field-name-ar"),
        name_latin_label: tr.t("field-name-latin"),
        email_label: tr.t("field-email"),
        add_label: tr.t("people-add"),
    };
    Ok(page)
}

async fn page_response(
    req: &Request<'_>,
    auth: &Auth,
    state: &State_,
    fragment: bool,
    status: StatusCode,
) -> Result<Response, Problem> {
    let page = build(req, auth, state).await?;
    let headers = HeaderMap::new();
    let response = if fragment {
        render(status, &crate::data_view::Fragment { v: page.list }, &headers)?
    } else {
        render(status, &page, &headers)?
    };
    Ok(no_store(response))
}

// ---------------------------------------------------------------------------------------------
// The list, on the data view (046)

const VIEWS: [(&str, Option<PeopleFilter>); 4] = [
    ("all", None),
    ("without-email", Some(PeopleFilter::WithoutEmail)),
    ("address-unset", Some(PeopleFilter::AddressUnset)),
    ("invited", Some(PeopleFilter::Invited)),
];

fn insured_text(insured: Option<bool>) -> &'static str {
    match insured {
        Some(true) => "insured",
        Some(false) => "not-insured",
        None => "",
    }
}

/// The state as the data view reads it: the view is the facet, the staff is the unfiltered audience.
fn list_state(state: &State_) -> ListState {
    let cursor = format!("o:{}", state.offset);
    let pairs = [
        ("view", state.filter.map(PeopleFilter::as_str).unwrap_or_default()),
        ("show", state.show.filter(|s| *s != Audience::Staff).map(Audience::as_str).unwrap_or_default()),
        ("role", state.role.map(Role::as_str).unwrap_or_default()),
        ("insurance", insured_text(state.insured)),
        ("q", state.q.as_str()),
        ("sort", state.sort.as_str()),
        ("cursor", if state.offset > 0 { cursor.as_str() } else { "" }),
    ];
    let mut list = ListState::parse(
        ListDef { views: &VIEWS.map(|(key, _)| key), filters: &["show", "role", "insurance"], aliases: &[] },
        pairs,
    );
    list.choice = state.choice.clone();
    list
}

fn view(list: listing::Listing, tr: Translator, actor: &Actor, state: &State_) -> DataView {
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    listing::view_of(list, tr, &fmt, &list_state(state))
}

/// The list's rows: one page from `page`, or (`None`, for the print) every result up to the print's
/// limit. The same rows, so a selected id the list does not hold prints nothing.
async fn listing(req: &Request<'_>, auth: &Auth, tr: Translator, state: &State_, page: Option<i64>) -> Result<listing::Listing, Problem> {
    let writer = crate::web::conversations::Writer::load(req).await.map_err(|e| auth.internal(e))?;
    let actor = &req.actor;
    // A role filter looks across audiences unless one was asked for.
    let audience = state.show.unwrap_or(if state.role.is_some() { Audience::All } else { Audience::Staff });
    let office = may(actor, Action::ManageInsurance);
    // A chosen heading sorts the whole list, not one page of the query.
    let page = page.filter(|_| list_state(state).sort.is_empty());
    let mut query = PeopleQuery {
        q: Some(state.q.clone()).filter(|q| !q.trim().is_empty()),
        audience,
        role: state.role,
        limit: if page.is_some() { listing::PAGE as i64 } else { directory_print::MAX_ROWS as i64 + 1 },
        offset: page.unwrap_or(0),
        filter: state.filter,
        insured: state.insured.filter(|_| office),
        ..PeopleQuery::default()
    };
    let (mut entries, counts) = db::persons::list_people_with_facets(&req.tx, &query).await.map_err(|e| auth.internal(e))?;
    // The last person of a page no longer matches: the first page, not an empty one.
    if entries.is_empty() && query.offset > 0 {
        query.offset = 0;
        entries = db::persons::list_people_with_facets(&req.tx, &query).await.map_err(|e| auth.internal(e))?.0;
    }
    let count = |filter| match filter {
        None => counts.all,
        Some(PeopleFilter::WithoutEmail) => counts.without_email,
        Some(PeopleFilter::AddressUnset) => counts.address_unset,
        Some(PeopleFilter::Invited) => counts.invited,
    };
    let base = people_path(actor);
    let insured = if office {
        let ids: Vec<Uuid> = entries.iter().map(|p| p.person_id).collect();
        db::insurance::statuses(&req.tx, db::insurance::Rows::Persons, &ids).await.map_err(|e| auth.internal(e))?
    } else {
        Default::default()
    };
    let people: Vec<Uuid> = entries.iter().map(|p| p.person_id).collect();
    let accounts = crate::web::invite::accounts(req, &people).await.map_err(|e| auth.internal(e))?;
    let rows = entries
        .iter()
        .map(|p| {
            let mut row = row(actor, tr, state, &writer, p);
            let invite = crate::web::invite::offer(actor, tr, accounts.get(&p.person_id), p.person_id, None, &base);
            row.actions.button = invite.button;
            row.actions.items.extend(invite.items);
            if office {
                let mine = insured.get(&p.person_id).map(|s| s.insured);
                row.cells.insert(4, listing::insurance_cell(tr, mine));
                if let Some(mine) = mine {
                    row.actions.items.push(listing::insurance_action(tr, &base, p.person_id, mine, &list_state(state)));
                }
            }
            row
        })
        .collect();
    let views = VIEWS
        .into_iter()
        .map(|(key, filter)| (key, tr.t(&format!("people-view-{key}")), count(filter)))
        .collect();
    let choices = |list: Vec<(&str, String)>| list.into_iter().map(|(v, l)| (v.to_string(), l)).collect();
    let mut show = listing::filter(
        "show",
        tr.t("people-filter-label"),
        choices(Audience::ALL.iter().filter(|a| **a != Audience::Staff).map(|a| (a.as_str(), tr.t(&format!("people-filter-{}", a.as_str())))).collect()),
    );
    show.any = tr.t("people-filter-staff");
    let role = listing::filter("role", tr.t("invite-role-label"), choices(Role::ALL.iter().map(|r| (r.as_str(), tr.t(r.message_key()))).collect()));
    let mut email = listing::column(tr, "email", "ui-col-email", 22);
    email.optional = true;
    let mut access = listing::column(tr, "access", "erg-person-access", 18);
    access.trail = true;
    access.kind = crate::data_view::FieldKind::Additional;
    Ok(listing::Listing {
        id: "people",
        title_key: "people-title",
        base: base.clone(),
        search: Some(tr.t("people-search-label")),
        views,
        filters: if office { vec![show, role, listing::insurance_filter(tr)] } else { vec![show, role] },
        columns: vec![
            listing::column(tr, "name", "people-col-name", 24),
            listing::recommended(listing::column(tr, "birth", "students-field-dob", 14)),
            listing::recommended(listing::column(tr, "relation", "erg-person-relation", 18)),
            listing::recommended(email),
            access,
        ].into_iter().enumerate().fold(Vec::new(), |mut all, (i, column)| {
            // 049: where form of address was.
            if i == 4 && office {
                all.push(listing::insurance_column(tr));
            }
            all.push(column);
            all
        }),
        rows,
        paged: page.map(|_| count(state.filter)),
        empty: tr.t("people-empty"),
        bulk: if office { listing::insurance_bulk(tr, &base) } else { Vec::new() },
    })
}

fn row(actor: &Actor, tr: Translator, state: &State_, writer: &crate::web::conversations::Writer, p: &PersonEntry) -> Row {
    let mut person = person_view(actor, tr, p);
    person.edit_href.push_str(&context_query(state));
    let email = if person.email_hidden {
        Cell::plain(tr.t("erg-email-hidden"))
    } else if person.email.is_empty() {
        Cell::plain(tr.t("erg-email-unset"))
    } else {
        Cell { ltr: true, ..Cell::plain(person.email.clone()) }
    };
    let birth = p.date_of_birth.map(|d| crate::web::students::common::day(d, tr)).unwrap_or_default();
    // The phone row shows the birth date by default (056 FR-020), so it leads the second line.
    let second = [&person.latin, &birth, &person.access_reason].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    let edit = may(actor, Action::ManagePeople).then(|| person.edit_href.clone());
    let mut items = Vec::new();
    items.extend(writer.row(p.person_id, db::conversations::direct::Audience::Staff).or_else(|| writer.row(p.person_id, db::conversations::direct::Audience::Guardian)));
    if let Some(href) = &edit {
        items.push(DvAction::link("pencil", tr.t("action-edit"), href.clone()));
    }
    if let Some(href) = &edit
        && may(actor, Action::ManageMemberships)
        && p.memberships.iter().any(|m| m.status == "active")
    {
        items.push(DvAction { danger: true, ..DvAction::link("log-out", tr.t("membership-end-title"), href.clone()) });
    }
    Row {
        id: person.id.to_string(),
        name: person.name.clone(),
        href: edit.unwrap_or_default(),
        cells: vec![
            Cell::plain(person.name),
            Cell::plain(if birth.is_empty() { "–".to_string() } else { birth }),
            Cell::plain(person.relation),
            email,
            Cell::chip(person.access_kind, person.access_label),
        ],
        second,
        actions: RowActions { button: None, items },
        day: None,
        selected: false,
        ..Default::default()
    }
}

/// 049: marks the selected people (or every one of the state) insured or not.
async fn insurance(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let insured = query.get("insured").is_some_and(|v| v == "true");
    let (href, _) = mark(req, &auth, &Form::parse(&body), insured).await?;
    Ok(see_other(&href))
}

/// The web's and the API's mark: the list's address afterwards, and how many changed.
pub(crate) async fn mark(req: Request<'_>, auth: &Auth, form: &Form, insured: bool) -> Result<(String, usize), Problem> {
    allow(auth, &req.actor, Action::ViewPeople)?;
    allow(auth, &req.actor, Action::ManageInsurance)?;
    let tr = translator_for_actor(&req.actor);
    let state = listed(|name| form.get(name));
    let list = listing(&req, auth, tr, &state, None).await?;
    let selected = listing::selection(form);
    let ids: Vec<Uuid> = match listing::one_of(form) {
        Some(one) => vec![one],
        None if listing::nothing_chosen(form) => Vec::new(),
        None => list.rows.iter().filter_map(|r| Uuid::parse_str(&r.id).ok()).filter(|id| listing::chosen(selected.as_deref(), *id)).collect(),
    };
    let changed = listing::mark_insured(&req, db::insurance::Rows::Persons, &ids, insured).await.map_err(|e| auth.internal(e))?;
    let href = listing::marked_href(&list_state(&state), &list.base, changed);
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok((href, changed))
}

async fn print(auth: Auth, headers: HeaderMap, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewPeople)?;
    print_people(req, &auth, &services, &headers, &Form::parse(&body)).await
}

/// The web's and the API's print of the list.
pub(crate) async fn print_people(req: Request<'_>, auth: &Auth, services: &Services, headers: &HeaderMap, form: &Form) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let mut state = listed(|name| form.get(name));
    state.choice = crate::columns::Choice::printing(headers, form, "people", &req.actor);
    let list = listing(&req, auth, tr, &state, None).await?;
    listing::print_listing(list, req, auth, services, tr, &list_state(&state), form).await
}

// ---------------------------------------------------------------------------------------------
// Handlers

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

async fn list(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewPeople)?;
    // Old links to the invitation sheet open the form itself (057).
    if let Some(person) = query.get("invite").and_then(|v| Uuid::parse_str(v).ok()) {
        let to = school_path(&req.actor.school.slug, format_args!("/{}/invite?person={person}&back={}", req.actor.role.as_str(), url_encode(&people_path(&req.actor))));
        return Ok(see_other(&to));
    }
    let state = State_ {
        saved: query.get("saved").and_then(|v| Uuid::parse_str(v).ok()),
        notice: query.get("notice").and_then(|n| notice_key(n)),
        choice: crate::columns::Choice::of(&headers, "people", &req.actor),
        ..listed(|name| query.get(name).map(String::as_str))
    };
    page_response(&req, &auth, &state, headers.contains_key("hx-request"), StatusCode::OK).await
}

async fn add_person(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let tr = translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let values = PersonForm {
        name_ar: form.text("name_ar"),
        name_latin: form.text("name_latin"),
        email: form.text("email"),
        form_of_address: form.text("form_of_address"),
        errors: PersonErrors::default(),
    };
    let input = PersonInput {
        name_ar: Some(values.name_ar.clone()),
        name_latin: Some(values.name_latin.clone()),
        email: Some(values.email.clone()),
    };
    let errors = match validate_person(&input) {
        Ok(valid) => match create_person(&req, &valid, (config.now_ms)()).await {
            Ok(entry) => {
                // 012 FR-019: an unknown value is ignored (the radio offers only f and m).
                if let Ok(Some(f)) = crate::people::parse_form_of_address(&values.form_of_address) {
                    crate::people::set_form_of_address(&req, entry.person_id, Some(f)).await.map_err(|e| auth.internal(e))?;
                }
                let actor = req.actor.clone();
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(back_with_notice(&actor, "person-created"));
            }
            Err(errors) => errors,
        },
        Err(errors) => errors,
    };
    if errors.contains_key("") {
        return Err(auth.problem(ProblemCode::Internal));
    }
    let mut person = values;
    for (field, key) in errors {
        let text = tr.t(key);
        match field {
            "name_ar" => person.errors.name_ar = text,
            "name_latin" => person.errors.name_latin = text,
            _ => person.errors.email = text,
        }
    }
    let state = State_ { person_open: true, person, ..kept(&auth) };
    page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
}

async fn save_email(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let tr = translator_for_actor(&req.actor);
    let person_id = params
        .get("person_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let form = Form::parse(&body);
    match set_email(&req, person_id, form.get("email")).await.map_err(|e| auth.internal(e))? {
        EmailOutcome::Saved => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back_with_notice(&actor, "saved-notice"))
        }
        EmailOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        EmailOutcome::Refused(key) => {
            let state = State_ { problem: Some(tr.t(key)), ..kept(&auth) };
            page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
        }
    }
}

/// Changes an existing person's form of address (012 FR-019: set when a person is added or edited).
async fn save_form_of_address(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let person_id = params.get("person_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let form = Form::parse(&body);
    let value = crate::people::parse_form_of_address(&form.text("form_of_address")).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    match crate::people::set_form_of_address(&req, person_id, value).await.map_err(|e| auth.internal(e))? {
        crate::people::FormOfAddressOutcome::Saved => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back_with_notice(&actor, "saved-notice"))
        }
        crate::people::FormOfAddressOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        crate::people::FormOfAddressOutcome::Refused => Err(auth.problem(ProblemCode::Forbidden)),
    }
}

pub(crate) fn parse_day(text: &str) -> Result<Option<NaiveDate>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(&arabic::digits::fold_digits(text), "%Y-%m-%d").map(Some).map_err(|_| ())
}

fn invitation_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("invitation_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn revoke_invitation(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let id = invitation_id(&auth, &params)?;
    let reason = Form::parse(&body).text("reason");
    let problem = if reason.chars().count() < 3 {
        Some(tr.t("validation-reason-required"))
    } else {
        match db::invitations::revoke(&req, id, &reason).await {
            Ok(_) => {
                let actor = req.actor.clone();
                req.commit().await.map_err(|e| auth.internal(e))?;
                return Ok(back_with_notice(&actor, "invite-revoked"));
            }
            Err(e) => match invite_error_message(&e) {
                Some((_, key)) => Some(tr.t(key)),
                None => return Err(auth.internal(e)),
            },
        }
    };
    let state = State_ { problem, ..kept(&auth) };
    page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
}

async fn resend_invitation(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let id = invitation_id(&auth, &params)?;
    let now_ms = (config.now_ms)();
    match resend(&req, id, &services.settings.app_origin, now_ms).await {
        Ok(sent) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let record = dispatch(&db, conn, &services.invitations, sent, now_ms)
                .await
                .map_err(|e| auth.internal(e))?;
            let notice = if record.state == InvitationState::Queued { "invite-queued" } else { "invite-resent" };
            Ok(back_with_notice(&actor, notice))
        }
        Err(error) => match invite_error_message(&error) {
            Some((_, key)) => {
                let state = State_ { problem: Some(tr.t(key)), ..kept(&auth) };
                page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
            }
            None => Err(auth.internal(error)),
        },
    }
}
