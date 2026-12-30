//! Invite from anywhere (feature 057): the one form, the one-tap post and the state shown beside a
//! person. Every list and page that offers an invitation takes its chip and buttons from here; the
//! rules themselves are [`crate::people::invite_or_resend`].

use std::collections::{BTreeSet, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse as _, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::invitations::{AccountRow, InvitationState};
use domain::{Action, Permission, Role};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::web::{no_store, render, see_other};
use crate::Config;
use crate::data_view::Action as DvAction;
use crate::forms::{Form, url_encode};
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::people::{self, InviteInput, Invited};
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::Cell;

pub(crate) fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/invite";
    Router::new()
        .route(base, get(form).post(send))
        .route(&format!("{base}/people"), get(suggestions))
        .route(&format!("{base}/guardians"), get(guardians))
        .route(&format!("{base}/review"), post(review))
        .route(&format!("{base}/bulk"), post(send_many))
        .route(&format!("{base}/{{invitation_id}}/resend"), post(resend))
        .route(&format!("{base}/{{invitation_id}}/cancel"), post(cancel))
}

fn allow(auth: &Auth, actor: &Actor) -> Result<(), Problem> {
    if may(actor, Action::ManageInvitations) { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

fn base(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/invite", actor.role.as_str()))
}

// ---------------------------------------------------------------------------------------------
// State, for any page that shows people

/// What an inviter sees of a person's account (057 data-model `AccountState.state`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Account {
    Has,
    Sent(Uuid),
    NoEmail,
    None,
}

fn account_of(row: &AccountRow, contacts: bool) -> Account {
    match row {
        AccountRow { has_account: true, .. } => Account::Has,
        AccountRow { pending: Some(id), .. } => Account::Sent(*id),
        // A guardian's address is not shown, so neither is its absence.
        AccountRow { has_email: false, guardian, .. } if !*guardian || contacts => Account::NoEmail,
        _ => Account::None,
    }
}

/// A person's state, and the one role their records point at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Known {
    account: Account,
    role: Option<Role>,
}

/// The states of `people`; empty for someone who may not invite, who then sees nothing at all.
pub(crate) async fn accounts(req: &Request<'_>, people: &[Uuid]) -> db::Result<HashMap<Uuid, Known>> {
    if !may(&req.actor, Action::ManageInvitations) || people.is_empty() {
        return Ok(HashMap::new());
    }
    let contacts = req.actor.has_permission(Permission::ContactVisibility);
    let rows = db::invitations::account_states(&req.tx, people).await?;
    Ok(rows.iter().map(|(id, row)| (*id, Known { account: account_of(row, contacts), role: role_of(row) })).collect())
}

/// The guardians of each pupil and their states, for a list of pupils (FR-023); empty for someone who may
/// not invite.
#[derive(Default)]
pub(crate) struct Families(HashMap<Uuid, Vec<(Uuid, String, Account)>>);

impl Families {
    pub(crate) async fn load(req: &Request<'_>, students: &[Uuid]) -> db::Result<Families> {
        if !may(&req.actor, Action::ManageInvitations) || students.is_empty() {
            return Ok(Families::default());
        }
        let contacts = req.actor.has_permission(Permission::ContactVisibility);
        let families = db::invitations::family_states(&req.tx, students, req.actor.school.today).await?;
        let of = |g: db::invitations::FamilyMember| (g.person_id, g.name, account_of(&g.account, contacts));
        Ok(Families(families.into_iter().map(|(student, guardians)| (student, guardians.into_iter().map(of).collect())).collect()))
    }

    /// The pupil's one state, and the guardians who can be invited (data-model `StudentRow.state`,
    /// `StudentRow.to_invite`). `None` without a guardian.
    fn of(&self, student: Uuid) -> Option<(Account, Vec<(Uuid, &str, Account)>)> {
        let mine = self.0.get(&student)?;
        let to_invite: Vec<(Uuid, &str, Account)> = mine
            .iter()
            .filter(|(_, _, a)| matches!(a, Account::None | Account::NoEmail))
            .map(|(id, name, a)| (*id, name.as_str(), *a))
            .collect();
        let state = if to_invite.iter().any(|(_, _, a)| *a == Account::None) {
            Account::None
        } else if !to_invite.is_empty() {
            Account::NoEmail
        } else {
            mine.iter().map(|(_, _, a)| *a).find(|a| matches!(a, Account::Sent(_))).unwrap_or(Account::Has)
        };
        Some((state, to_invite))
    }

    /// The openapi `guardians_account` of a pupil in the list.
    pub(crate) fn json(&self, student: Uuid) -> Option<serde_json::Value> {
        let word = |a: Account| match a {
            Account::Has => "account",
            Account::Sent(_) => "sent",
            Account::NoEmail => "no_email",
            Account::None => "none",
        };
        let (state, to_invite) = self.of(student)?;
        let to_invite: Vec<_> = to_invite.iter().map(|(id, name, a)| serde_json::json!({ "person_id": id, "name": name, "state": word(*a) })).collect();
        Some(serde_json::json!({ "state": word(state), "to_invite": to_invite }))
    }

    /// The chip and the invite button of a pupil's row: one tap for one guardian, the short list for several.
    pub(crate) fn offer(&self, actor: &Actor, tr: Translator, student: Uuid, back: &str) -> Offer {
        let Some((state, to_invite)) = self.of(student) else { return Offer::default() };
        let shown = offer(actor, tr, Some(&Known { account: state, role: None }), student, Some(Role::Guardian), back);
        let button = match to_invite.as_slice() {
            [] => None,
            [(person, _, account)] => offer(actor, tr, Some(&Known { account: *account, role: None }), *person, Some(Role::Guardian), back).button,
            _ => {
                let href = format!("{}/guardians?student_id={student}&back={}", base(actor), url_encode(back));
                Some(DvAction { sheet: true, ..DvAction::link("mail", tr.t("invite-action"), href) })
            }
        };
        Offer { chip_kind: shown.chip_kind, chip_label: shown.chip_label, button, ..Offer::default() }
    }
}

/// The JSON API's `account` (contracts/invite.md), merged into every item that names a `person_id`.
/// Someone who may not invite gets no field. `role` is the person's one kind, when there is one.
pub(crate) async fn add_accounts(req: &Request<'_>, items: &mut [serde_json::Value]) -> db::Result<()> {
    let id = |item: &serde_json::Value| item["person_id"].as_str().and_then(|p| Uuid::parse_str(p).ok());
    let people: Vec<Uuid> = items.iter().filter_map(id).collect();
    let known = accounts(req, &people).await?;
    for item in items {
        let Some(Known { account, role }) = id(item).and_then(|p| known.get(&p)) else { continue };
        let (state, invitation) = match account {
            Account::Has => ("account", None),
            Account::Sent(id) => ("sent", Some(*id)),
            Account::NoEmail => ("no_email", None),
            Account::None => ("none", None),
        };
        // The guardian record already has an `account` object: these keys are added to it.
        let out = &mut item["account"];
        out["state"] = serde_json::json!(state);
        if let Some(invitation) = invitation {
            out["invitation_id"] = serde_json::json!(invitation);
        }
        if let Some(role) = role {
            out["role"] = serde_json::json!(role.as_str());
        }
    }
    Ok(())
}

/// The chip and the controls of one person in one place.
#[derive(Clone, Debug, Default)]
pub struct Offer {
    pub chip_kind: String,
    pub chip_label: String,
    /// The invite button, absent once invited or with an account.
    pub button: Option<DvAction>,
    /// Resend and cancel, while an invitation waits.
    pub items: Vec<DvAction>,
    pub sent: bool,
}

impl Offer {
    pub(crate) fn cell(&self) -> Cell {
        if self.chip_label.is_empty() { Cell::plain("–") } else { Cell::chip(self.chip_kind.clone(), self.chip_label.clone()) }
    }
}

/// `role` is what the place gives (data-model `Invite.role`), else the person's own; with neither the
/// button opens the form.
/// `back` is the address of the page, for a browser without the script.
pub(crate) fn offer(actor: &Actor, tr: Translator, known: Option<&Known>, person: Uuid, role: Option<Role>, back: &str) -> Offer {
    let Some(Known { account, role: own }) = known else { return Offer::default() };
    // FR-012: a pupil is never invited by one tap outside their own page; the button opens the form.
    let role = role.or(own.filter(|r| *r != Role::Student));
    let base = base(actor);
    let chip = |kind: &str, key: &str| Offer { chip_kind: kind.into(), chip_label: tr.t(key), ..Offer::default() };
    let post = |icon: &str, label: String, post: String, fields: Vec<(String, String)>| DvAction {
        label,
        icon: icon.into(),
        post,
        fields,
        hx: true,
        ..DvAction::default()
    };
    let back_field = ("back".to_string(), back.to_string());
    let link = || {
        let role = role.map_or(String::new(), |r| format!("&as={}", r.as_str()));
        let mut action = DvAction::link("mail", tr.t("invite-action"), format!("{base}?person={person}{role}&back={}", url_encode(back)));
        action.sheet = true;
        action
    };
    let invite = || match role {
        Some(role) => post(
            "mail",
            tr.t("invite-action"),
            base.clone(),
            vec![("person_id".into(), person.to_string()), ("role".into(), role.as_str().into()), back_field.clone()],
        ),
        None => link(),
    };
    match account {
        Account::Has => chip("present", "invite-state-account"),
        Account::NoEmail => Offer { button: Some(link()), ..chip("unmarked", "invite-state-no-email") },
        Account::None => Offer { button: Some(invite()), ..chip("unmarked", "invite-state-none") },
        Account::Sent(id) => Offer {
            sent: true,
            items: vec![
                post("send", tr.t("invite-resend"), format!("{base}/{id}/resend"), vec![back_field.clone()]),
                DvAction { danger: true, ..post("x", tr.t("invite-revoke"), format!("{base}/{id}/cancel"), vec![back_field.clone()]) },
            ],
            ..chip("late", "invite-state-sent")
        },
    }
}

/// [`offer`] for the one person of a record page.
pub(crate) async fn offer_for(req: &Request<'_>, tr: Translator, person: Uuid, role: Option<Role>, back: &str) -> db::Result<Offer> {
    Ok(offer(&req.actor, tr, accounts(req, &[person]).await?.get(&person), person, role, back))
}

// ---------------------------------------------------------------------------------------------
// The form

#[derive(Default)]
pub struct Values {
    person: Option<Uuid>,
    role: Option<Role>,
    email: String,
    grants: Vec<String>,
    starts_on: String,
    ends_on: String,
    back: String,
}

#[derive(Default)]
pub struct Errors {
    pub person: String,
    pub role: String,
    pub email: String,
    pub starts_on: String,
    pub ends_on: String,
    pub form: String,
}

pub struct Who {
    pub name: String,
    pub kinds: String,
}

pub struct Permit {
    pub value: String,
    pub label: String,
    pub hint: String,
    pub checked: bool,
}

#[derive(Template)]
#[template(path = "invite/page.html")]
struct FormPage {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    action: String,
    close_href: String,
    back: String,
    back_query: String,
    who: Option<Who>,
    person_id: String,
    change_href: String,
    email: String,
    ask_email: bool,
    email_refused: bool,
    roles: Vec<crate::ui_forms::Choice>,
    role: String,
    permits: Vec<Permit>,
    date_cfg: crate::ui_forms::DateCfg,
    starts_on: String,
    ends_on: String,
    errors: Errors,
}

/// The address a form returns to: a page of the same school, else the home.
fn safe_back(actor: &Actor, back: &str) -> String {
    let root = school_path(&actor.school.slug, format_args!(""));
    let ours = back.starts_with(&format!("{root}/")) && !back.contains("..") && !back.contains('\\');
    if ours { back.to_string() } else { school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str())) }
}

fn kinds(tr: Translator, row: &AccountRow) -> String {
    [(row.staff, "people-filter-staff"), (row.guardian, "people-filter-guardians"), (row.student, "people-filter-students")]
        .into_iter()
        .filter(|(is, _)| *is)
        .map(|(_, key)| tr.t(key))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The one role a person's records point at; staff may be a teacher or not, so the form asks.
fn role_of(row: &AccountRow) -> Option<Role> {
    match (row.guardian, row.student, row.staff) {
        (true, false, false) => Some(Role::Guardian),
        (false, true, false) => Some(Role::Student),
        _ => None,
    }
}

async fn build(req: &Request<'_>, auth: &Auth, values: Values, errors: Errors) -> Result<FormPage, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let back = safe_back(actor, &values.back);
    let contacts = actor.has_permission(Permission::ContactVisibility);
    let mut who = None;
    let (mut email, mut ask_email, mut email_refused, mut role) = (values.email.clone(), false, false, values.role);
    if let Some(id) = values.person {
        let rows = db::invitations::account_states(&req.tx, &[id]).await.map_err(|e| auth.internal(e))?;
        if let (Some(row), Some(person)) = (rows.get(&id), db::persons::get_person(&req.tx, id).await.map_err(|e| auth.internal(e))?) {
            role = role.or_else(|| role_of(row));
            who = Some(Who { name: display_name(person.name_ar.as_deref(), person.name_latin.as_deref()), kinds: kinds(tr, row) });
            let may_edit = may(actor, Action::ManagePeople) && (!row.guardian || contacts);
            let visible = !row.guardian || contacts;
            if visible && email.is_empty() {
                email = person.email.clone().unwrap_or_default();
            }
            ask_email = may_edit;
            email_refused = !may_edit && !row.has_email;
        }
    }
    let permits = role.map_or_else(Vec::new, |role| {
        Permission::ALL
            .iter()
            .filter(|p| p.applies_to(role))
            .map(|p| Permit {
                value: p.as_str().into(),
                label: tr.t(p.message_key()),
                hint: match p {
                    Permission::ContactVisibility => tr.t("permission-contact-visibility-hint"),
                    Permission::SalaryVisibility => tr.t("permission-salary-visibility-hint"),
                    _ => String::new(),
                },
                checked: values.grants.iter().any(|g| g == p.as_str()),
            })
            .collect()
    });
    let action = base(actor);
    Ok(FormPage {
        layout: layout_for_actor(actor, tr, tr.t("invite-title")),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        tr,
        change_href: format!("{action}?back={}", url_encode(&back)),
        action,
        back_query: url_encode(&back),
        close_href: back.clone(),
        back,
        person_id: values.person.filter(|_| who.is_some()).map(|id| id.to_string()).unwrap_or_default(),
        who,
        email,
        ask_email,
        email_refused,
        roles: std::iter::once(crate::ui_forms::Choice::new("", tr.t("action-choose")))
            .chain(Role::ALL.iter().map(|r| crate::ui_forms::Choice::new(r.as_str(), tr.t(r.message_key()))))
            .collect(),
        role: role.map(|r| r.as_str().to_string()).unwrap_or_default(),
        permits,
        date_cfg: crate::web::admin::people::date_cfg(actor, tr),
        starts_on: values.starts_on,
        ends_on: values.ends_on,
        errors,
    })
}

async fn form(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>, RawQuery(raw): RawQuery) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    // A change of role reloads the form with what was ticked so far.
    let all = Form::parse(raw.as_deref().unwrap_or_default().as_bytes());
    let text = |name: &str| query.get(name).cloned().unwrap_or_default();
    let values = Values {
        person: Uuid::parse_str(&text("person")).or_else(|_| Uuid::parse_str(&text("person_id"))).ok(),
        role: Role::parse(&text("role")).or_else(|| Role::parse(&text("as"))),
        email: String::new(),
        grants: all.all("grants").iter().map(|g| (*g).to_string()).collect(),
        starts_on: text("starts_on"),
        ends_on: text("ends_on"),
        back: text("back"),
    };
    Ok(no_store(render(StatusCode::OK, &build(&req, &auth, values, Errors::default()).await?, &HeaderMap::new())?))
}

pub struct Suggestion {
    pub name: String,
    pub kinds: String,
    pub href: String,
    pub chip_kind: String,
    pub chip_label: String,
}

#[derive(Template)]
#[template(path = "invite/_suggestions.html")]
struct Suggestions {
    tr: Translator,
    searched: bool,
    people: Vec<Suggestion>,
}

async fn suggestions(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let q = query.get("q").map(|q| q.trim()).unwrap_or_default();
    let back = safe_back(actor, query.get("back").map_or("", String::as_str));
    let hits = db::persons::search_names(&req.tx, q, 8).await.map_err(|e| auth.internal(e))?;
    let ids: Vec<Uuid> = hits.iter().map(|h| h.person_id).collect();
    let rows = db::invitations::account_states(&req.tx, &ids).await.map_err(|e| auth.internal(e))?;
    let contacts = actor.has_permission(Permission::ContactVisibility);
    let people = hits
        .iter()
        .filter_map(|hit| {
            let row = rows.get(&hit.person_id)?;
            let account = account_of(row, contacts);
            let shown = offer(actor, tr, Some(&Known { account, role: role_of(row) }), hit.person_id, None, &back);
            Some(Suggestion {
                name: display_name(hit.name_ar.as_deref(), hit.name_latin.as_deref()),
                kinds: kinds(tr, row),
                href: if account == Account::Has {
                    String::new()
                } else {
                    format!("{}?person={}&back={}", base(actor), hit.person_id, url_encode(&back))
                },
                chip_kind: shown.chip_kind,
                chip_label: shown.chip_label,
            })
        })
        .collect();
    let page = Suggestions { tr, searched: !q.is_empty(), people };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

// ---------------------------------------------------------------------------------------------
// Sending, resending and cancelling

/// JSON safe in a response header: anything beyond ASCII escaped.
fn header_json(value: &serde_json::Value) -> Option<HeaderValue> {
    let mut out = String::new();
    for unit in value.to_string().encode_utf16() {
        match u8::try_from(unit) {
            Ok(byte) if byte.is_ascii() => out.push(char::from(byte)),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    HeaderValue::from_str(&out).ok()
}

/// With the script: a toast (with its undo) and the page's content read again. Without: back.
fn done(headers: &HeaderMap, back: &str, notice: &str, message: String, undo: Option<(String, String)>) -> Response {
    if !headers.contains_key("hx-request") {
        let join = if back.contains('?') { '&' } else { '?' };
        return see_other(&if notice.is_empty() { back.to_string() } else { format!("{back}{join}notice={notice}") });
    }
    let mut toast = serde_json::json!({ "message": message });
    if let Some((label, url)) = undo {
        toast["undo"] = serde_json::json!({ "label": label, "url": url, "method": "POST" });
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Some(value) = header_json(&serde_json::json!({ "toast": toast, "invite-done": true })) {
        response.headers_mut().insert("HX-Trigger", value);
    }
    no_store(response)
}

/// The form again with what was wrong; with the script it replaces the sheet where it is.
async fn refused(req: &Request<'_>, auth: &Auth, headers: &HeaderMap, values: Values, errors: Errors) -> Result<Response, Problem> {
    let page = build(req, auth, values, errors).await?;
    let hx = headers.contains_key("hx-request");
    let status = if hx { StatusCode::OK } else { StatusCode::UNPROCESSABLE_ENTITY };
    let mut response = no_store(render(status, &page, &HeaderMap::new())?);
    if hx {
        for (name, value) in [("HX-Retarget", "#invite-slot"), ("HX-Reswap", "innerHTML"), ("HX-Reselect", "#invite-sheet")] {
            response.headers_mut().insert(name, HeaderValue::from_static(value));
        }
    }
    Ok(response)
}

async fn send(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let (form, photo) = crate::profile_photos::form(&headers, &body, &auth)?;
    let values = Values {
        person: Uuid::parse_str(&form.text("person_id")).ok(),
        role: Role::parse(&form.text("role")),
        email: form.text("email"),
        grants: form.all("grants").iter().map(|g| (*g).to_string()).collect::<BTreeSet<_>>().into_iter().collect(),
        starts_on: form.text("starts_on"),
        ends_on: form.text("ends_on"),
        back: form.text("back"),
    };
    let mut errors = Errors::default();
    let day = |text: &str| crate::web::admin::people::parse_day(text);
    let (starts_on, ends_on) = (day(&values.starts_on), day(&values.ends_on));
    if values.person.is_none() {
        errors.person = tr.t("validation-required");
    }
    if values.role.is_none() {
        errors.role = tr.t("validation-required");
    }
    if starts_on.is_err() {
        errors.starts_on = tr.t("validation-date-invalid");
    }
    if ends_on.is_err() {
        errors.ends_on = tr.t("validation-date-invalid");
    }
    let (Some(person_id), Some(role), Ok(starts_on), Ok(ends_on)) = (values.person, values.role, starts_on, ends_on) else {
        return refused(&req, &auth, &headers, values, errors).await;
    };
    let Some(person) = db::persons::get_person(&req.tx, person_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    if photo.is_some() && !crate::profile_photos::eligible_role(role) {
        return Err(crate::profile_photos::invalid(&auth));
    }
    // A typed address is saved first, under the people rules (FR-009).
    let typed = values.email.trim();
    if !typed.is_empty() && person.email.as_deref() != Some(typed.to_lowercase().as_str()) {
        match people::set_email(&req, person_id, Some(typed)).await.map_err(|e| auth.internal(e))? {
            people::EmailOutcome::Saved => {}
            people::EmailOutcome::NoSuchPerson => return Err(auth.problem(ProblemCode::NotFound)),
            people::EmailOutcome::Refused(key) => {
                errors.email = tr.t(key);
                req.rollback().await.map_err(|e| auth.internal(e))?;
                let req = auth.begin(&mut conn).await?;
                return refused(&req, &auth, &headers, values, errors).await;
            }
        }
    }
    let input = InviteInput {
        person_id,
        role,
        grants: values.grants.iter().filter_map(|g| Permission::parse(g)).collect(),
        starts_on,
        ends_on,
    };
    let back = safe_back(&req.actor, &values.back);
    let name = display_name(person.name_ar.as_deref(), person.name_latin.as_deref());
    let now_ms = (config.now_ms)();
    let sent = match people::invite_or_resend(&req, &input, &services.settings.app_origin, now_ms).await {
        Ok(Invited::Sent(sent)) => *sent,
        Ok(Invited::Already(_)) => {
            // No undo: that invitation may be a colleague's, sent earlier.
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(done(&headers, &back, "invite-sent", tr.t_args("invite-sent-to", &Args::new().str("name", name)), None));
        }
        Err(error) => {
            let Some((field, key)) = people::invite_error_message(&error) else {
                return Err(auth.internal(error));
            };
            match field {
                "person_id" if key == "invite-no-email" => errors.email = tr.t(key),
                "person_id" => errors.person = tr.t(key),
                "role" => errors.role = tr.t(key),
                "ends_on" => errors.ends_on = tr.t(key),
                _ => errors.form = tr.t(key),
            }
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            return refused(&req, &auth, &headers, values, errors).await;
        }
    };
    if let Some(photo) = photo {
        crate::profile_photos::set(&req, &auth, &services, person_id, photo, db::profile_photos::Change::Invitation, now_ms).await?;
    }
    let base = base(&req.actor);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let record = people::dispatch(&db, conn, &services.invitations, sent, now_ms).await.map_err(|e| auth.internal(e))?;
    let (notice, key) = if record.state == InvitationState::Queued { ("invite-queued", "invite-queued-to") } else { ("invite-sent", "invite-sent-to") };
    let undo = (tr.t("invite-undo"), format!("{base}/{}/cancel", record.invitation_id));
    Ok(done(&headers, &back, notice, tr.t_args(key, &Args::new().str("name", name)), Some(undo)))
}

// ---------------------------------------------------------------------------------------------
// Many at once (user story 3)

pub struct CountLine {
    pub key: &'static str,
    pub label: String,
    pub count: String,
}

#[derive(Template)]
#[template(path = "invite/bulk.html")]
struct BulkPage {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    title: String,
    no_actions: Vec<crate::ui::HeaderAction>,
    /// `review`, `sending` (some remain) or `done`.
    state: &'static str,
    progress: String,
    lines: Vec<CountLine>,
    unverified: String,
    submit: String,
    action: String,
    back: String,
    /// What earlier parts counted, for the next one to add to.
    carried: Vec<(&'static str, usize)>,
    people: Vec<Uuid>,
}

/// The summary of a bulk invitation of `people` as guardians, before the day's allowance is read. The caller
/// ends its request, then answers with [`Review::page`].
pub(crate) struct Review {
    page: BulkPage,
    fmt: crate::render::SchoolFormat,
    plan: people::InvitePlan,
    school: Uuid,
}

async fn bulk_page(req: &Request<'_>, auth: &Auth, back: &str) -> Result<BulkPage, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash()).await.map_err(|e| auth.internal(e))?;
    let title = tr.t("invite-bulk-title");
    Ok(BulkPage {
        layout: layout_for_actor(actor, tr, title.clone()),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        tr,
        title,
        no_actions: Vec::new(),
        state: "review",
        progress: String::new(),
        lines: Vec::new(),
        unverified: String::new(),
        submit: String::new(),
        action: format!("{}/bulk", base(actor)),
        back: safe_back(actor, back),
        carried: Vec::new(),
        people: Vec::new(),
    })
}

impl BulkPage {
    fn count(&mut self, fmt: &crate::render::SchoolFormat, counts: &people::InviteCounts) {
        let tr = self.tr;
        let sent = if self.state == "review" { "invite-bulk-now" } else { "invite-bulk-sent" };
        self.lines = [
            ("invited", sent, counts.invited),
            ("queued", "invite-bulk-later", counts.queued),
            ("already_sent", "invite-bulk-already", counts.already_sent),
            ("has_account", "invite-bulk-account", counts.has_account),
            ("no_email", "invite-bulk-no-email", counts.no_email),
            ("remaining", "invite-bulk-left", counts.remaining.len()),
        ]
        .into_iter()
        .filter(|(_, _, n)| *n > 0)
        .map(|(key, label, n)| CountLine { key, label: tr.t(label), count: fmt.digits(&n.to_string()) })
        .collect();
        if counts.unverified > 0 {
            self.unverified = tr.t_args("invite-bulk-unverified", &Args::new().num("count", counts.unverified as i64));
        }
    }
}

pub(crate) async fn plan_review(req: &Request<'_>, auth: &Auth, people: &[Uuid], back: &str) -> Result<Review, Problem> {
    allow(auth, &req.actor)?;
    let page = bulk_page(req, auth, back).await?;
    let plan = people::plan_invitations(req, people).await.map_err(|e| auth.internal(e))?;
    Ok(Review { fmt: crate::render::SchoolFormat::new(&req.actor.school, page.tr), page, plan, school: req.actor.school_id })
}

impl Review {
    /// Reads the day's allowance in a transaction of its own, so the caller's is over by now.
    pub(crate) async fn page(self, auth: &Auth, db: &Db, services: &Services, now_ms: u64) -> Result<Response, Problem> {
        let Review { mut page, fmt, plan, school } = self;
        let room = crate::jobs::invitation_room(db, &services.invitations, school, now_ms).await.map_err(|e| auth.internal(e))?;
        let counts = plan.summary(room);
        page.count(&fmt, &counts);
        page.submit = page.tr.t_args("invite-bulk-confirm", &Args::new().num("count", plan.eligible.len() as i64));
        page.carried = skipped(&counts);
        page.people = plan.eligible.iter().map(|(id, _)| *id).collect();
        Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
    }
}

/// The skipped people of the summary: only the others are posted back, so the result repeats these.
fn skipped(counts: &people::InviteCounts) -> Vec<(&'static str, usize)> {
    vec![("already_sent", counts.already_sent), ("has_account", counts.has_account), ("no_email", counts.no_email)]
}

fn posted_people(form: &Form) -> Vec<Uuid> {
    form.all("person_id").iter().filter_map(|id| Uuid::parse_str(id).ok()).collect()
}

/// `POST …/invite/review`: the summary of the people posted (the short list's «invite them all»).
async fn review(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let review = plan_review(&req, &auth, &posted_people(&form), &form.text("back")).await?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    review.page(&auth, &db, &services, (config.now_ms)()).await
}

/// `POST …/invite/bulk`: after the summary, invites at most 50 and shows what is done and what is left.
async fn send_many(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    body: Bytes,
) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let now_ms = (config.now_ms)();
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let mut page = bulk_page(&req, &auth, &form.text("back")).await?;
    let fmt = crate::render::SchoolFormat::new(&req.actor.school, page.tr);
    let school = req.actor.school_id;
    let plan = people::plan_invitations(&req, &posted_people(&form)).await.map_err(|e| auth.internal(e))?;
    let (counts, messages) = people::invite_many(&req, plan, &services.settings.app_origin, now_ms).await.map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;
    let mut counts = people::dispatch_many(&db, conn, &services.invitations, school, counts, messages, now_ms).await.map_err(|e| auth.internal(e))?;
    // The totals so far travel in the page: they are words for the reader, nothing is decided by them.
    let earlier = |name: &str| form.text(name).parse::<usize>().unwrap_or(0).min(100_000);
    counts.invited += earlier("invited");
    counts.queued += earlier("queued");
    counts.unverified += earlier("unverified");
    counts.already_sent += earlier("already_sent");
    counts.has_account += earlier("has_account");
    counts.no_email += earlier("no_email");
    page.state = if counts.remaining.is_empty() { "done" } else { "sending" };
    page.progress = page.tr.t(if counts.remaining.is_empty() { "invite-bulk-done" } else { "invite-bulk-sending" });
    page.count(&fmt, &counts);
    page.submit = page.tr.t("action-continue");
    page.carried = skipped(&counts);
    page.carried.extend([("invited", counts.invited), ("queued", counts.queued), ("unverified", counts.unverified)]);
    page.people = counts.remaining;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

pub struct GuardianOffer {
    pub name: String,
    pub offer: Offer,
}

#[derive(Template)]
#[template(path = "invite/guardians.html")]
struct GuardiansPage {
    layout: Layout,
    shell: Shell,
    tr: Translator,
    title: String,
    action: String,
    back: String,
    guardians: Vec<GuardianOffer>,
    people: Vec<Uuid>,
}

/// `GET …/invite/guardians?student_id=`: the guardians of one pupil who can be invited (FR-023).
async fn guardians(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let actor = &req.actor;
    let not_found = || auth.problem(ProblemCode::NotFound);
    let student = query.get("student_id").and_then(|id| Uuid::parse_str(id).ok()).ok_or_else(not_found)?;
    let record = db::students::get(&req.tx, student).await.map_err(|e| auth.internal(e))?.ok_or_else(not_found)?;
    let families = Families::load(&req, &[student]).await.map_err(|e| auth.internal(e))?;
    let to_invite = families.of(student).map(|(_, to_invite)| to_invite).unwrap_or_default();
    let page = bulk_page(&req, &auth, query.get("back").map_or("", String::as_str)).await?;
    let name = display_name(record.name_ar.as_deref(), record.name_latin.as_deref());
    let page = GuardiansPage {
        title: page.tr.t_args("invite-guardians-of", &Args::new().str("name", name)),
        guardians: to_invite
            .iter()
            .map(|(id, name, account)| GuardianOffer {
                name: (*name).to_string(),
                offer: offer(actor, page.tr, Some(&Known { account: *account, role: None }), *id, Some(Role::Guardian), &page.back),
            })
            .collect(),
        people: to_invite.iter().map(|(id, _, _)| *id).collect(),
        action: format!("{}/review", base(actor)),
        layout: page.layout,
        shell: page.shell,
        tr: page.tr,
        back: page.back,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

fn invitation_id(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params
        .get("invitation_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

async fn resend(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    Extension(services): Extension<Services>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let back = safe_back(&req.actor, &Form::parse(&body).text("back"));
    let id = invitation_id(&auth, &params)?;
    let now_ms = (config.now_ms)();
    match people::resend(&req, id, &services.settings.app_origin, now_ms).await {
        Ok(sent) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            people::dispatch(&db, conn, &services.invitations, sent, now_ms).await.map_err(|e| auth.internal(e))?;
            Ok(done(&headers, &back, "invite-resent", tr.t("invite-resent"), None))
        }
        Err(error) => match people::invite_error_message(&error) {
            Some((_, key)) => Ok(done(&headers, &back, "", tr.t(key), None)),
            None => Err(auth.internal(error)),
        },
    }
}

async fn cancel(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor)?;
    let tr = translator_for_actor(&req.actor);
    let back = safe_back(&req.actor, &Form::parse(&body).text("back"));
    let id = invitation_id(&auth, &params)?;
    match db::invitations::revoke(&req, id, "cancelled by the inviter").await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(done(&headers, &back, "invite-revoked", tr.t("invite-revoked"), None))
        }
        Err(error) => match people::invite_error_message(&error) {
            Some((_, key)) => Ok(done(&headers, &back, "", tr.t(key), None)),
            None => Err(auth.internal(error)),
        },
    }
}
