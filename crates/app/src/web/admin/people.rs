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
use axum::extract::{Path, Query, RawQuery, State};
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

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::people::{
    EmailOutcome, InviteInput, PersonInput, create_person, dispatch, invite, invite_error_message,
    resend, set_email, validate_person,
};
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::HeaderAction;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::{no_store, render, see_other};

/// People per page of the list, and people in the invitation form's picker. A school of 002 has
/// hundreds of students and guardians among its people, so both default to the staff and the picker
/// searches by name instead of listing everyone.
const PAGE_SIZE: i64 = 30;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin";
    Router::new()
        .route(&format!("{base}/people"), get(list).post(add_person))
        .route(
            &format!("{base}/people/{{person_id}}/email"),
            post(save_email),
        )
        .route(
            &format!("{base}/people/{{person_id}}/form-of-address"),
            post(save_form_of_address),
        )
        .route(
            &format!("{base}/people/{{person_id}}/edit"),
            get(edit_person),
        )
        .route(&format!("{base}/people/{{person_id}}"), post(save_contact))
        .route(&format!("{base}/invitations"), post(add_invitation))
        .route(
            &format!("{base}/invitations/{{invitation_id}}/revoke"),
            post(revoke_invitation),
        )
        .route(
            &format!("{base}/invitations/{{invitation_id}}/resend"),
            post(resend_invitation),
        )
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

#[derive(Default, Clone)]
pub struct InviteErrors {
    pub person_id: String,
    pub role: String,
    pub starts_on: String,
    pub ends_on: String,
}

pub struct GrantChoice {
    pub value: String,
    pub label: String,
    pub hint: String,
    pub checked: bool,
}

/// A link of the list's filter (staff, guardians, students, everyone).
pub struct FilterLink {
    pub label: String,
    pub href: String,
    pub current: bool,
}

/// The search of the invitation form's person picker: a plain GET form that reloads the page with
/// the matching people in the select (no JavaScript needed).
pub struct PickerForm {
    pub action: String,
    pub q: String,
    pub search_label: String,
    pub submit_label: String,
    pub show_label: String,
    pub shows: Vec<Choice>,
    pub show: String,
    /// The list's own search and filter, carried so that a picker search does not reset the list.
    pub keep_q: String,
    pub keep_show: String,
    /// "More people match: narrow the search", or empty.
    pub more_note: String,
}

pub struct InviteForm {
    pub picker: PickerForm,
    pub people: Vec<Choice>,
    pub roles: Vec<Choice>,
    pub grants: Vec<GrantChoice>,
    pub person_id: String,
    pub role: String,
    pub starts_on: String,
    pub ends_on: String,
    pub errors: InviteErrors,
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
    fragment_only: bool,
    list_context: Vec<Choice>,
    /// 012 FR-031: the summary numbers above the list.
    stats: Vec<crate::ui::Stat>,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    can_add: bool,
    can_invite: bool,
    person_open: bool,
    invite_open: bool,
    admin_nav_label: String,
    admin_tabs: Vec<crate::ui::Tab>,
    notice: Option<String>,
    saved_href: String,
    problem: Option<String>,
    close_label: String,
    people_action: String,
    search_label: String,
    clear_label: String,
    q: String,
    cursor: String,
    filter_label: String,
    show: String,
    audiences: Vec<Choice>,
    filter: String,
    facets: Vec<FilterLink>,
    can_edit: bool,
    people: Vec<PersonView>,
    list_label: String,
    empty_text: String,
    next_href: Option<String>,
    next_label: String,
    person_form_title: String,
    person: PersonForm,
    forms_of_address: Vec<Choice>,
    name_ar_label: String,
    name_latin_label: String,
    email_label: String,
    add_label: String,
    invite: InviteForm,
    invite_form_title: String,
    invitations_action: String,
    person_label: String,
    role_label: String,
    grants_label: String,
    date_cfg: DateCfg,
    starts_label: String,
    ends_label: String,
    ends_help: String,
    invite_submit: String,
}

#[derive(Template)]
#[template(path = "admin/_people_rows.html")]
struct PeopleRows {
    fragment_only: bool,
    stats: Vec<crate::ui::Stat>,
    list_context: Vec<Choice>,
    can_invite: bool,
    tr: Translator,
    facets: Vec<FilterLink>,
    can_edit: bool,
    next_href: Option<String>,
    next_label: String,
    people: Vec<PersonView>,
    list_label: String,
    empty_text: String,
}

/// What a request brings to the page besides the data: the search, the notice or problem to show,
/// and the forms as the person left them.
#[derive(Default)]
struct State_ {
    saved: Option<Uuid>,
    person_open: bool,
    invite_open: bool,
    q: String,
    /// The audience of the list; `None` is the staff.
    show: Option<Audience>,
    filter: Option<PeopleFilter>,
    /// The picker's search text and audience (`None` is the staff).
    pq: String,
    pshow: Option<Audience>,
    offset: i64,
    notice: Option<&'static str>,
    problem: Option<String>,
    person: PersonForm,
    invite: InviteValues,
}

#[derive(Default, Clone)]
struct InviteValues {
    person_id: String,
    role: String,
    grants: Vec<String>,
    starts_on: String,
    ends_on: String,
    errors: InviteErrors,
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
    school_path(
        &actor.school.slug,
        format_args!("/{}/admin/people", actor.role.as_str()),
    )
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
    let state = State_ {
        problem: Some(problem),
        ..State_::default()
    };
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
        weekend: weekend
            .iter()
            .map(i16::to_string)
            .collect::<Vec<_>>()
            .join(","),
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
        digits: if s.digit_system == "arab" {
            "arab"
        } else {
            "latn"
        },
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

fn membership_view(
    actor: &Actor,
    tr: Translator,
    person_id: Uuid,
    m: &PersonMembership,
    can_see_grants: bool,
) -> MembershipView {
    let _ = person_id;
    let window = match (m.starts_on, m.ends_on) {
        (_, Some(end)) => tr.t_args(
            "membership-window",
            &Args::new()
                .str("from", day(m.starts_on, tr))
                .str("to", day(end, tr)),
        ),
        _ => String::new(),
    };
    let grants = if can_see_grants {
        m.grants
            .iter()
            .map(|g| tr.t(g.permission.message_key()))
            .collect::<Vec<_>>()
            .join("، ")
    } else {
        String::new()
    };
    let base = school_path(
        &actor.school.slug,
        format_args!("/{}/admin/invitations", actor.role.as_str()),
    );
    let invitation = m.invitation.as_ref().map(|i| {
        let label = tr.t(match i.state {
            InvitationState::Queued => "invite-status-queued",
            InvitationState::Pending => "invite-status-pending",
            InvitationState::Accepted => "invite-status-accepted",
            InvitationState::Expired => "invite-status-expired",
            InvitationState::Revoked => "invite-status-revoked",
        });
        let open = matches!(
            i.state,
            InvitationState::Queued | InvitationState::Pending | InvitationState::Expired
        ) && m.status == "invited";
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
            can_revoke: open
                && i.state != InvitationState::Expired
                && may(actor, Action::ManageInvitations),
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
    let admin = school_path(
        &actor.school.slug,
        format_args!(
            "/{}/admin/memberships/{}",
            actor.role.as_str(),
            m.membership_id
        ),
    );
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
    let pending = p
        .memberships
        .iter()
        .filter(|m| m.status == "invited")
        .filter_map(|m| m.invitation.as_ref())
        .find(|i| i.state == InvitationState::Pending);
    let invitation = pending.or_else(|| {
        p.memberships
            .iter()
            .filter_map(|m| m.invitation.as_ref())
            .max_by_key(|i| i.expires_at)
    });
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
    let mut relations: Vec<String> = p
        .memberships
        .iter()
        .map(|m| crate::page::role_title(tr, m.role, p.form_of_address.as_deref()))
        .collect();
    if p.guardian_record && !p.memberships.iter().any(|m| m.role == Role::Guardian) {
        relations.push(tr.t(Role::Guardian.message_key()));
    }
    if p.student_record && !p.memberships.iter().any(|m| m.role == Role::Student) {
        relations.push(tr.t(Role::Student.message_key()));
    }
    if p.staff_record && relations.is_empty() {
        relations.push(tr.t("people-filter-staff"));
    }
    relations.dedup();
    if relations.is_empty() {
        relations.push(tr.t("erg-person-added"));
    }
    PersonView {
        id: p.person_id,
        name: display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
        latin: match (&p.name_ar, &p.name_latin) {
            (Some(_), Some(latin)) => latin.clone(),
            _ => String::new(),
        },
        email: if email_shown {
            p.email.clone().unwrap_or_default()
        } else {
            String::new()
        },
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
        access_reason: if reason.is_empty() {
            String::new()
        } else {
            tr.t(reason)
        },
        relation: relations.join("، "),
        edit_href: school_path(
            &actor.school.slug,
            format_args!("/{}/admin/people/{}/edit", actor.role.as_str(), p.person_id),
        ),
    }
}

fn context_query(state: &State_) -> String {
    let mut query = format!("?show={}", state.show.unwrap_or(Audience::Staff).as_str());
    if !state.q.is_empty() {
        query.push_str(&format!("&q={}", crate::forms::url_encode(&state.q)));
    }
    if let Some(filter) = state.filter {
        query.push_str(&format!("&filter={}", filter.as_str()));
    }
    if state.offset > 0 {
        query.push_str(&format!("&cursor={}", state.offset));
    }
    query
}

fn edit_context(form: &Form) -> State_ {
    State_ {
        q: form.text("q"),
        show: Audience::parse(&form.text("show")),
        filter: PeopleFilter::parse(&form.text("filter")),
        offset: form.text("cursor").parse::<i64>().unwrap_or(0).max(0),
        ..State_::default()
    }
}

fn context_fields(state: &State_) -> Vec<Choice> {
    vec![
        Choice::new("q", state.q.clone()),
        Choice::new("show", state.show.unwrap_or(Audience::Staff).as_str()),
        Choice::new(
            "filter",
            state.filter.map(PeopleFilter::as_str).unwrap_or_default(),
        ),
        Choice::new("cursor", state.offset.to_string()),
    ]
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
#[template(
    source = r#"{% extends "layouts/app.html" %}
{% import "components/navigation.html" as nav %}
{% block page %}
{{ nav::page_header(tr.t("erg-person-edit"), no_actions, edit.return_href, tr.t("action-back")) }}
{% include "admin/_person_edit.html" %}
{% endblock %}"#,
    ext = "html"
)]
struct PersonEditPage {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    no_actions: Vec<HeaderAction>,
    edit: PersonEdit,
}

async fn edit_response(
    req: &Request<'_>,
    auth: &Auth,
    id: Uuid,
    state: &State_,
    values: Option<&Form>,
    errors: &crate::people::FieldErrors,
    enhanced: bool,
    status: StatusCode,
) -> Result<Response, Problem> {
    let person = db::persons::get_person(&req.tx, id)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let (tr, layout, shell) = crate::web::students::common::chrome(
        req,
        auth,
        &translator_for_actor(&req.actor).t("erg-person-edit"),
    )
    .await?;
    let row = person_view(&req.actor, tr, &person);
    let mut choices = vec![Choice::new("", tr.t("erg-address-unset"))];
    choices.extend(crate::people::form_of_address_choices(tr));
    let edit = PersonEdit {
        email: values
            .and_then(|f| f.get("email"))
            .map(str::to_owned)
            .unwrap_or_else(|| row.email.clone()),
        form_of_address: values
            .and_then(|f| f.get("form_of_address"))
            .map(str::to_owned)
            .unwrap_or_else(|| row.form_of_address.clone()),
        email_error: errors.get("email").map(|key| tr.t(key)).unwrap_or_default(),
        address_error: errors
            .get("form_of_address")
            .map(|key| tr.t(key))
            .unwrap_or_default(),
        has_account: person.memberships.iter().any(|m| m.has_account),
        enhanced,
        action: format!("{}/{}", people_path(&req.actor), id),
        return_href: format!(
            "{}{}#person-{id}",
            people_path(&req.actor),
            context_query(state)
        ),
        context: context_fields(state),
        address_choices: choices,
        person: row,
    };
    let response = if enhanced {
        render(status, &PersonEditFragment { tr, edit }, &HeaderMap::new())?
    } else {
        render(
            status,
            &PersonEditPage {
                layout,
                shell,
                tr,
                no_actions: Vec::new(),
                edit,
            },
            &HeaderMap::new(),
        )?
    };
    Ok(no_store(response))
}

async fn edit_person(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = params
        .get("person_id")
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let state = State_ {
        q: query.get("q").cloned().unwrap_or_default(),
        show: query.get("show").and_then(|v| Audience::parse(v)),
        filter: query.get("filter").and_then(|v| PeopleFilter::parse(v)),
        offset: query
            .get("cursor")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0)
            .max(0),
        ..State_::default()
    };
    edit_response(
        &req,
        &auth,
        id,
        &state,
        None,
        &Default::default(),
        headers.contains_key("hx-request"),
        StatusCode::OK,
    )
    .await
}

async fn save_contact(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = params
        .get("person_id")
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManagePeople)?;
    let form = Form::parse(&body);
    let state = edit_context(&form);
    match crate::people::update_contact(&req, id, form.get("email"), form.get("form_of_address"))
        .await
        .map_err(|e| auth.internal(e))?
    {
        crate::people::ContactOutcome::Saved => {
            let href = format!(
                "{}{}&notice=contact-saved&saved={id}#person-{id}",
                people_path(&req.actor),
                context_query(&state)
            );
            req.commit().await.map_err(|e| auth.internal(e))?;
            if headers.contains_key("hx-request") {
                let mut response = no_store(axum::response::IntoResponse::into_response(
                    StatusCode::NO_CONTENT,
                ));
                response
                    .headers_mut()
                    .insert("hx-redirect", href.parse().map_err(|e| auth.internal(e))?);
                Ok(response)
            } else {
                Ok(see_other(&href))
            }
        }
        crate::people::ContactOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        crate::people::ContactOutcome::Forbidden => Err(auth.problem(ProblemCode::Forbidden)),
        crate::people::ContactOutcome::Invalid(errors) => {
            drop(req);
            let req = auth.begin(&mut conn).await?;
            edit_response(
                &req,
                &auth,
                id,
                &state,
                Some(&form),
                &errors,
                headers.contains_key("hx-request"),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Building the page

async fn build(
    req: &Request<'_>,
    auth: &Auth,
    state: &State_,
    fragment_only: bool,
) -> Result<(PeoplePage, Vec<PersonEntry>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let show = state.show.unwrap_or(Audience::Staff);
    let pshow = state.pshow.unwrap_or(Audience::Staff);
    let query = PeopleQuery {
        q: Some(state.q.clone()).filter(|q| !q.trim().is_empty()),
        audience: show,
        limit: PAGE_SIZE + 1,
        offset: state.offset,
        filter: state.filter,
        ..PeopleQuery::default()
    };
    let (mut entries, counts) = db::persons::list_people_with_facets(&req.tx, &query)
        .await
        .map_err(|e| auth.internal(e))?;
    let has_more = entries.len() as i64 > PAGE_SIZE;
    entries.truncate(PAGE_SIZE as usize);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;

    let people: Vec<PersonView> = entries
        .iter()
        .map(|p| {
            let mut row = person_view(actor, tr, p);
            row.edit_href.push_str(&context_query(state));
            row
        })
        .collect();
    let saved_name = if let Some(id) = state.saved.filter(|_| may(actor, Action::ManagePeople)) {
        if let Some(p) = people.iter().find(|p| p.id == id) {
            Some(p.name.clone())
        } else {
            db::persons::person_names(&req.tx, id)
                .await
                .map_err(|e| auth.internal(e))?
                .map(|(ar, latin)| display_name(ar.as_deref(), latin.as_deref()))
        }
    } else {
        None
    };
    // The invitation form's picker: the people matching its own search (name, with or without
    // diacritics, Latin name or email), staff first by default. The person already chosen stays in
    // the list when a refused form is shown again.
    let mut candidates = if may(actor, Action::ManageInvitations) && !fragment_only {
        db::persons::list_people(
            &req.tx,
            &PeopleQuery {
                q: Some(state.pq.clone()).filter(|q| !q.trim().is_empty()),
                audience: pshow,
                limit: PAGE_SIZE + 1,
                ..PeopleQuery::default()
            },
        )
        .await
        .map_err(|e| auth.internal(e))?
    } else {
        Vec::new()
    };
    let more_candidates = candidates.len() as i64 > PAGE_SIZE;
    candidates.truncate(PAGE_SIZE as usize);
    if let Ok(chosen) = Uuid::parse_str(&state.invite.person_id)
        && !candidates.iter().any(|p| p.person_id == chosen)
        && let Some(person) = db::persons::get_person(&req.tx, chosen)
            .await
            .map_err(|e| auth.internal(e))?
    {
        candidates.insert(0, person);
    }
    let mut person_options = vec![Choice::new("", tr.t("action-choose"))];
    person_options.extend(candidates.iter().map(|p| {
        let name = display_name(p.name_ar.as_deref(), p.name_latin.as_deref());
        // The office is told here that a person without an email cannot have an account yet (FR-008).
        let label = if p.email.is_none()
            && (!p.is_guardian() || actor.has_permission(Permission::ContactVisibility))
        {
            format!("{name} ({})", tr.t("person-option-no-email"))
        } else {
            name
        };
        Choice::new(p.person_id.to_string(), label)
    }));
    let audience_choices = |current: Audience| -> Vec<Choice> {
        let _ = current;
        Audience::ALL
            .iter()
            .map(|a| Choice::new(a.as_str(), tr.t(&format!("people-filter-{}", a.as_str()))))
            .collect()
    };
    let selected: Vec<&str> = state.invite.grants.iter().map(String::as_str).collect();
    let grants = Permission::ALL
        .iter()
        .map(|g| GrantChoice {
            value: g.as_str().to_string(),
            label: tr.t(g.message_key()),
            hint: match g {
                Permission::ContactVisibility => tr.t("permission-contact-visibility-hint"),
                Permission::SalaryVisibility => tr.t("permission-salary-visibility-hint"),
                _ => String::new(),
            },
            checked: selected.contains(&g.as_str()),
        })
        .collect();
    let base = people_path(actor);
    let list_href = |show: Audience, cursor: i64| {
        let mut href = format!("{base}?show={}", show.as_str());
        if cursor > 0 {
            href.push_str(&format!("&cursor={cursor}"));
        }
        if !state.q.trim().is_empty() {
            href.push_str(&format!("&q={}", crate::forms::url_encode(&state.q)));
        }
        if let Some(filter) = state.filter {
            href.push_str(&format!("&filter={}", filter.as_str()));
        }
        href
    };
    let next_href = has_more.then(|| list_href(show, state.offset + PAGE_SIZE));
    let facets = [
        (None, "erg-filter-all", counts.all),
        (
            Some(PeopleFilter::WithoutEmail),
            "erg-filter-without-email",
            counts.without_email,
        ),
        (
            Some(PeopleFilter::AddressUnset),
            "erg-filter-address-unset",
            counts.address_unset,
        ),
        (
            Some(PeopleFilter::Invited),
            "erg-filter-invited",
            counts.invited,
        ),
    ]
    .into_iter()
    .map(|(filter, key, count)| {
        let context = State_ {
            q: state.q.clone(),
            show: state.show,
            filter,
            ..State_::default()
        };
        FilterLink {
            label: tr.t_args(key, &Args::new().num("count", count)),
            href: format!("{base}{}", context_query(&context)),
            current: state.filter == filter,
        }
    })
    .collect();
    let fmt = crate::render::SchoolFormat::new(&actor.school, tr);
    let n = |v: i64| fmt.digits(&v.to_string());
    let stats = crate::ui::stats(
        tr,
        &[
            ("people-stat-persons", n(counts.all), ""),
            ("erg-stat-linked", n(counts.linked), "present"),
            ("people-stat-invited", n(counts.invited), ""),
        ],
    );
    let page = PeoplePage {
        fragment_only,
        list_context: context_fields(state),
        stats,
        layout: layout_for_actor(actor, tr, tr.t("people-title")),
        tr,
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("people-title"),
        no_actions: [
            (Action::ManagePeople, "#add-person", "plus", "people-add"),
            (
                Action::ManageInvitations,
                "#invite-person",
                "mail",
                "erg-invite-action",
            ),
        ]
        .into_iter()
        .filter(|(action, _, _, _)| may(actor, *action))
        .map(|(_, href, icon, key)| HeaderAction {
            href: href.into(),
            icon: icon.into(),
            label: tr.t(key),
        })
        .collect(),
        can_add: may(actor, Action::ManagePeople),
        can_invite: may(actor, Action::ManageInvitations),
        person_open: state.person_open,
        invite_open: state.invite_open,
        admin_nav_label: tr.t("admin-nav-label"),
        admin_tabs: crate::web::admin::nav::tabs(actor, tr, "people"),
        notice: if state.notice == Some("erg-contact-saved") {
            saved_name.as_ref().map(|name| {
                tr.t_args(
                    "erg-contact-saved-person",
                    &Args::new().str("name", name.clone()),
                )
            })
        } else {
            state.notice.map(|k| tr.t(k))
        },
        saved_href: state
            .saved
            .filter(|_| saved_name.is_some())
            .map(|id| format!("{base}/{id}/edit{}", context_query(state)))
            .unwrap_or_default(),
        problem: state.problem.clone(),
        close_label: tr.t("action-close"),
        people_action: base.clone(),
        search_label: tr.t("people-search-label"),
        clear_label: tr.t("action-close"),
        q: state.q.clone(),
        cursor: state.offset.to_string(),
        filter_label: tr.t("people-filter-label"),
        show: show.as_str().to_string(),
        audiences: audience_choices(show),
        filter: state
            .filter
            .map(PeopleFilter::as_str)
            .unwrap_or_default()
            .into(),
        facets,
        can_edit: may(actor, Action::ManagePeople),
        empty_text: tr.t("people-empty"),
        people,
        list_label: tr.t("people-list-label"),
        next_href,
        next_label: tr.t("action-continue"),
        person_form_title: tr.t("person-form-title"),
        forms_of_address: crate::people::form_of_address_choices(tr),
        person: state.person.clone(),
        name_ar_label: tr.t("field-name-ar"),
        name_latin_label: tr.t("field-name-latin"),
        email_label: tr.t("field-email"),
        add_label: tr.t("people-add"),
        invite: InviteForm {
            picker: PickerForm {
                action: base.clone(),
                q: state.pq.clone(),
                search_label: tr.t("person-pick-search-label"),
                submit_label: tr.t("action-search"),
                show_label: tr.t("people-filter-label"),
                shows: audience_choices(pshow),
                show: pshow.as_str().to_string(),
                keep_q: state.q.clone(),
                keep_show: show.as_str().to_string(),
                more_note: if more_candidates {
                    tr.t("person-pick-more")
                } else {
                    String::new()
                },
            },
            people: person_options,
            roles: std::iter::once(Choice::new("", tr.t("action-choose")))
                .chain(
                    Role::ALL
                        .iter()
                        .map(|r| Choice::new(r.as_str(), tr.t(r.message_key()))),
                )
                .collect(),
            grants,
            person_id: state.invite.person_id.clone(),
            role: state.invite.role.clone(),
            starts_on: state.invite.starts_on.clone(),
            ends_on: state.invite.ends_on.clone(),
            errors: state.invite.errors.clone(),
        },
        invite_form_title: tr.t("invite-form-title"),
        invitations_action: school_path(
            &actor.school.slug,
            format_args!("/{}/admin/invitations", actor.role.as_str()),
        ),
        person_label: tr.t("field-person"),
        role_label: tr.t("invite-role-label"),
        grants_label: tr.t("invite-initial-grants-label"),
        date_cfg: date_cfg(actor, tr),
        starts_label: tr.t("invite-starts-on"),
        ends_label: tr.t("invite-ends-on"),
        ends_help: tr.t("invite-ends-help"),
        invite_submit: tr.t("invite-submit"),
    };
    Ok((page, entries))
}

async fn page_response(
    req: &Request<'_>,
    auth: &Auth,
    state: &State_,
    fragment: bool,
    status: StatusCode,
) -> Result<Response, Problem> {
    let (page, _) = build(req, auth, state, fragment).await?;
    let headers = HeaderMap::new();
    let response = if fragment {
        render(
            status,
            &PeopleRows {
                fragment_only: true,
                stats: page.stats,
                list_context: page.list_context,
                can_invite: page.can_invite,
                tr: page.tr,
                facets: page.facets,
                can_edit: page.can_edit,
                next_href: page.next_href,
                next_label: page.next_label,
                people: page.people,
                list_label: page.list_label,
                empty_text: page.empty_text,
            },
            &headers,
        )?
    } else {
        render(status, &page, &headers)?
    };
    Ok(no_store(response))
}

// ---------------------------------------------------------------------------------------------
// Handlers

fn allow(auth: &Auth, actor: &Actor, action: Action) -> Result<(), Problem> {
    if may(actor, action) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::Forbidden))
    }
}

async fn list(
    auth: Auth,
    headers: HeaderMap,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    RawQuery(raw): RawQuery,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewPeople)?;
    let search_form = Form::parse(raw.as_deref().unwrap_or_default().as_bytes());
    let state = State_ {
        saved: query.get("saved").and_then(|v| Uuid::parse_str(v).ok()),
        invite_open: query.contains_key("pq") || query.contains_key("pshow"),
        invite: if query.contains_key("pq") {
            InviteValues {
                person_id: search_form.text("person_id"),
                role: search_form.text("role"),
                grants: search_form
                    .all("grants")
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
                starts_on: search_form.text("starts_on"),
                ends_on: search_form.text("ends_on"),
                errors: Default::default(),
            }
        } else {
            Default::default()
        },
        q: query.get("q").cloned().unwrap_or_default(),
        show: query.get("show").and_then(|s| Audience::parse(s)),
        filter: query.get("filter").and_then(|s| PeopleFilter::parse(s)),
        pq: query.get("pq").cloned().unwrap_or_default(),
        pshow: query.get("pshow").and_then(|s| Audience::parse(s)),
        offset: query
            .get("cursor")
            .and_then(|c| c.parse::<i64>().ok())
            .unwrap_or(0)
            .max(0),
        notice: query.get("notice").and_then(|n| notice_key(n)),
        ..State_::default()
    };
    page_response(
        &req,
        &auth,
        &state,
        headers.contains_key("hx-request") && !query.contains_key("pq"),
        StatusCode::OK,
    )
    .await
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
                    crate::people::set_form_of_address(&req, entry.person_id, Some(f))
                        .await
                        .map_err(|e| auth.internal(e))?;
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
    let state = State_ {
        person_open: true,
        person,
        ..State_::default()
    };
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
    match set_email(&req, person_id, form.get("email"))
        .await
        .map_err(|e| auth.internal(e))?
    {
        EmailOutcome::Saved => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back_with_notice(&actor, "saved-notice"))
        }
        EmailOutcome::NoSuchPerson => Err(auth.problem(ProblemCode::NotFound)),
        EmailOutcome::Refused(key) => {
            let state = State_ {
                problem: Some(tr.t(key)),
                ..State_::default()
            };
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
    let person_id = params
        .get("person_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let form = Form::parse(&body);
    let value = crate::people::parse_form_of_address(&form.text("form_of_address"))
        .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?;
    match crate::people::set_form_of_address(&req, person_id, value)
        .await
        .map_err(|e| auth.internal(e))?
    {
        crate::people::FormOfAddressOutcome::Saved => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(back_with_notice(&actor, "saved-notice"))
        }
        crate::people::FormOfAddressOutcome::NoSuchPerson => {
            Err(auth.problem(ProblemCode::NotFound))
        }
        crate::people::FormOfAddressOutcome::Refused => Err(auth.problem(ProblemCode::Forbidden)),
    }
}

fn parse_day(text: &str) -> Result<Option<NaiveDate>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(&arabic::digits::fold_digits(text), "%Y-%m-%d")
        .map(Some)
        .map_err(|_| ())
}

async fn add_invitation(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ManageInvitations)?;
    let tr = translator_for_actor(&req.actor);
    let (form, photo) = crate::profile_photos::form(&headers, &body, &auth)?;
    let mut values = InviteValues {
        person_id: form.text("person_id"),
        role: form.text("role"),
        grants: form.all("grants").iter().map(|g| g.to_string()).collect(),
        starts_on: form.text("starts_on"),
        ends_on: form.text("ends_on"),
        errors: InviteErrors::default(),
    };
    let person_id = Uuid::parse_str(&values.person_id).ok();
    let role = Role::parse(&values.role);
    let starts_on = parse_day(&values.starts_on);
    let ends_on = parse_day(&values.ends_on);
    if person_id.is_none() {
        values.errors.person_id = tr.t("validation-required");
    }
    if role.is_none() {
        values.errors.role = tr.t("validation-required");
    }
    if starts_on.is_err() {
        values.errors.starts_on = tr.t("validation-date-invalid");
    }
    if ends_on.is_err() {
        values.errors.ends_on = tr.t("validation-date-invalid");
    }
    let (Some(person_id), Some(role), Ok(starts_on), Ok(ends_on)) =
        (person_id, role, starts_on, ends_on)
    else {
        let state = State_ {
            invite_open: true,
            pq: form.text("pq"),
            pshow: Audience::parse(&form.text("pshow")),
            invite: values,
            ..edit_context(&form)
        };
        return page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    let input = InviteInput {
        person_id,
        role,
        grants: values
            .grants
            .iter()
            .filter_map(|g| Permission::parse(g))
            .collect(),
        starts_on,
        ends_on,
    };
    if photo.is_some() && !crate::profile_photos::eligible_role(role) {
        return Err(crate::profile_photos::invalid(&auth));
    }
    let now_ms = (config.now_ms)();
    match invite(&req, &input, &services.settings.app_origin, now_ms).await {
        Ok(sent) => {
            if let Some(photo) = photo {
                crate::profile_photos::set(
                    &req,
                    &auth,
                    &services,
                    person_id,
                    photo,
                    db::profile_photos::Change::Invitation,
                    now_ms,
                )
                .await?;
            }
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            let record = dispatch(&db, conn, &services.invitations, sent, now_ms)
                .await
                .map_err(|e| auth.internal(e))?;
            let notice = if record.state == InvitationState::Queued {
                "invite-queued"
            } else {
                "invite-sent"
            };
            Ok(back_with_notice(&actor, notice))
        }
        Err(error) => match invite_error_message(&error) {
            Some((field, key)) => {
                let text = tr.t(key);
                match field {
                    "person_id" => values.errors.person_id = text,
                    "role" => values.errors.role = text,
                    "ends_on" => values.errors.ends_on = text,
                    _ => {
                        let state = State_ {
                            invite_open: true,
                            pq: form.text("pq"),
                            pshow: Audience::parse(&form.text("pshow")),
                            problem: Some(text),
                            invite: values,
                            ..edit_context(&form)
                        };
                        return page_response(
                            &req,
                            &auth,
                            &state,
                            false,
                            StatusCode::UNPROCESSABLE_ENTITY,
                        )
                        .await;
                    }
                }
                let state = State_ {
                    invite_open: true,
                    pq: form.text("pq"),
                    pshow: Audience::parse(&form.text("pshow")),
                    invite: values,
                    ..edit_context(&form)
                };
                page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
            }
            None => Err(auth.internal(error)),
        },
    }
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
    let state = State_ {
        problem,
        ..State_::default()
    };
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
            let notice = if record.state == InvitationState::Queued {
                "invite-queued"
            } else {
                "invite-resent"
            };
            Ok(back_with_notice(&actor, notice))
        }
        Err(error) => match invite_error_message(&error) {
            Some((_, key)) => {
                let state = State_ {
                    problem: Some(tr.t(key)),
                    ..State_::default()
                };
                page_response(&req, &auth, &state, false, StatusCode::UNPROCESSABLE_ENTITY).await
            }
            None => Err(auth.internal(error)),
        },
    }
}
