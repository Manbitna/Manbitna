//! People and invitation administration, the part web and API share (feature 001 T044, T047;
//! FR-006, FR-007, FR-020, FR-025).
//!
//! Both surfaces call the same functions, so they apply the same rules: the same validation, the
//! same database calls (which write the audit trail in the transaction), and the same hand-off of a
//! new invitation to the email queue. The web pages and the JSON endpoints only read the request and
//! shape the answer.
//!
//! A new invitation goes in two steps. [`invite`] runs inside the request and returns a [`Sent`]
//! holding the raw token (the only moment it exists besides the email). After the request's
//! transaction has committed, [`dispatch`] queues the email: the queue consumer reads the committed
//! invitation, so it must not be sent before the commit.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use db::context::{Actor, Request};
use db::invitations::{InvitationRecord, InvitationState, InviteError, NewInvitation};
use db::persons::{EmailChange, NewPerson, PersonEntry};
use domain::auth::{INVITATION_VALIDITY_DAYS, invitation_expires_at};
use domain::{Permission, Role};
use uuid::Uuid;

use crate::auth::Token;
use crate::code::normalise_email;
use crate::http::{Db, Lease, uuid_v7};
use crate::jobs::{JobError, submit_invitation, submit_invitations};
use crate::mail::{InvitationContent, InvitationSender, QueuedInvitation, SchoolIdentity, Submitted};
use crate::page::display_name;

/// A message key per field name: what is wrong with a submitted form. The pages and the API turn the
/// keys into localised text, so no wording is decided here.
pub type FieldErrors = BTreeMap<&'static str, &'static str>;

/// A person as submitted, before checking.
#[derive(Clone, Debug, Default)]
pub struct PersonInput {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub email: Option<String>,
}

/// A person that passed [`validate_person`].
#[derive(Clone, Debug)]
pub struct ValidPerson {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// Lower-cased and trimmed.
    pub email: Option<String>,
}

fn blank(value: &Option<String>) -> Option<String> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// A person needs an Arabic or a Latin name; an email, if given, must look like one (FR-006,
/// FR-008).
pub fn validate_person(input: &PersonInput) -> Result<ValidPerson, FieldErrors> {
    let mut errors = FieldErrors::new();
    let name_ar = blank(&input.name_ar);
    let name_latin = blank(&input.name_latin);
    if name_ar.is_none() && name_latin.is_none() {
        errors.insert("name_ar", "validation-name-required");
    }
    let email = match blank(&input.email) {
        None => None,
        Some(raw) => match normalise_email(&raw) {
            Some(email) => Some(email),
            None => {
                errors.insert("email", "validation-email-invalid");
                None
            }
        },
    };
    if errors.is_empty() {
        Ok(ValidPerson { name_ar, name_latin, email })
    } else {
        Err(errors)
    }
}

fn internal<E>(_: E) -> FieldErrors {
    FieldErrors::from([("", "server-error-body")])
}

/// Adds a person to the actor's school and audits it (`person.created`). An address another person
/// of the school already has is refused with `Err`.
pub async fn create_person(
    req: &Request<'_>,
    person: &ValidPerson,
    now_ms: u64,
) -> Result<PersonEntry, FieldErrors> {
    if let Some(email) = &person.email {
        let taken = req
            .tx
            .query_typed(
                "SELECT 1 FROM persons WHERE email = $1::text::citext",
                &[(email, db::tokio_postgres::types::Type::TEXT)],
            )
            .await
            .map_err(internal)?;
        if !taken.is_empty() {
            return Err(FieldErrors::from([("email", "validation-email-taken")]));
        }
    }
    let id = uuid_v7(now_ms);
    db::persons::insert_person(
        &req.tx,
        req.actor.school_id,
        &NewPerson {
            id,
            name_ar: person.name_ar.as_deref(),
            name_latin: person.name_latin.as_deref(),
            email: person.email.as_deref(),
        },
    )
    .await
    .map_err(internal)?;
    let event = db::audit::AuditEvent::new("person.created", "person", id)
        .change("person.name_ar", serde_json::Value::Null, serde_json::json!(person.name_ar))
        .change("person.name_latin", serde_json::Value::Null, serde_json::json!(person.name_latin))
        .change("person.has_email", serde_json::Value::Null, serde_json::json!(person.email.is_some()));
    db::audit::audit(&req.tx, req, req.request_id, &event).await.map_err(internal)?;
    db::persons::get_person(&req.tx, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| FieldErrors::from([("", "server-error-body")]))
}

/// How [`set_email`] ended.
#[derive(Debug, PartialEq, Eq)]
pub enum EmailOutcome {
    Saved,
    /// No such person in this school.
    NoSuchPerson,
    /// The address is invalid or another person's: the message key of the problem.
    Refused(&'static str),
}

/// Adds or corrects a person's email address before an invitation is sent (and audits it,
/// `person.updated`). A blank address removes it.
pub async fn set_email(req: &Request<'_>, person_id: Uuid, email: Option<&str>) -> Result<EmailOutcome, db::Error> {
    if !crate::page::may(&req.actor, domain::Action::ManagePeople) {
        return Ok(EmailOutcome::Refused("problem-forbidden"));
    }
    let Some(person) = db::persons::get_person(&req.tx, person_id).await? else {
        return Ok(EmailOutcome::NoSuchPerson);
    };
    if person.is_guardian() && !req.actor.has_permission(Permission::ContactVisibility) {
        return Ok(EmailOutcome::Refused("problem-forbidden"));
    }
    write_email(req, person_id, email).await
}

async fn write_email(req: &Request<'_>, person_id: Uuid, email: Option<&str>) -> Result<EmailOutcome, db::Error> {
    let email = match email.map(str::trim).filter(|e| !e.is_empty()) {
        None => None,
        Some(raw) => match normalise_email(raw) {
            Some(email) => Some(email),
            None => return Ok(EmailOutcome::Refused("validation-email-invalid")),
        },
    };
    match db::persons::set_person_email(&req.tx, person_id, email.as_deref()).await? {
        EmailChange::NoSuchPerson => Ok(EmailOutcome::NoSuchPerson),
        EmailChange::Taken => Ok(EmailOutcome::Refused("validation-email-taken")),
        EmailChange::Changed { old } => {
            // The trail records that the address changed, not the addresses themselves.
            let event = db::audit::AuditEvent::new("person.updated", "person", person_id).change(
                "person.has_email",
                serde_json::json!(old.is_some()),
                serde_json::json!(email.is_some()),
            );
            db::audit::audit(&req.tx, req, req.request_id, &event).await?;
            Ok(EmailOutcome::Saved)
        }
    }
}

pub enum ContactOutcome {
    Saved,
    NoSuchPerson,
    Forbidden,
    Invalid(FieldErrors),
}

/// FR-034: the caller commits only Saved; every other outcome must roll back the request.
/// An omitted email is unchanged, so someone without contact visibility can edit the address form.
pub async fn update_contact(req: &Request<'_>, person_id: Uuid, email: Option<&str>, form_of_address: Option<&str>) -> Result<ContactOutcome, db::Error> {
    if !crate::page::may(&req.actor, domain::Action::ManagePeople) {
        return Ok(ContactOutcome::Forbidden);
    }
    let mut errors = FieldErrors::new();
    let address = match parse_form_of_address(form_of_address.unwrap_or_default()) {
        Ok(value) => value,
        Err(key) => { errors.insert("form_of_address", key); None }
    };
    if let Some(email) = email.filter(|e| !e.trim().is_empty()) && normalise_email(email.trim()).is_none() {
        errors.insert("email", "validation-email-invalid");
    }
    if !errors.is_empty() { return Ok(ContactOutcome::Invalid(errors)); }
    let Some(person) = db::persons::get_person(&req.tx, person_id).await? else { return Ok(ContactOutcome::NoSuchPerson); };
    if email.is_some() && person.is_guardian() && !req.actor.has_permission(Permission::ContactVisibility) {
        return Ok(ContactOutcome::Forbidden);
    }
    if let Some(email) = email {
        match write_email(req, person_id, Some(email)).await? {
            EmailOutcome::Saved => {},
            EmailOutcome::NoSuchPerson => return Ok(ContactOutcome::NoSuchPerson),
            EmailOutcome::Refused("problem-forbidden") => return Ok(ContactOutcome::Forbidden),
            EmailOutcome::Refused(key) => return Ok(ContactOutcome::Invalid(FieldErrors::from([("email", key)]))),
        }
    }
    match set_form_of_address(req, person_id, address).await? {
        FormOfAddressOutcome::Saved => Ok(ContactOutcome::Saved),
        FormOfAddressOutcome::NoSuchPerson => Ok(ContactOutcome::NoSuchPerson),
        FormOfAddressOutcome::Refused => Ok(ContactOutcome::Forbidden),
    }
}

/// The choices of the form-of-address field (012 FR-019): feminine, masculine, or not said.
pub fn form_of_address_choices(tr: i18n::Translator) -> Vec<crate::ui_forms::Choice> {
    vec![
        crate::ui_forms::Choice::new("f", tr.t("form-of-address-f")),
        crate::ui_forms::Choice::new("m", tr.t("form-of-address-m")),
    ]
}

/// A submitted form of address: `None` when left empty, `Err` for anything but `f` or `m`.
pub fn parse_form_of_address(text: &str) -> Result<Option<&'static str>, &'static str> {
    match text.trim() {
        "" => Ok(None),
        "f" => Ok(Some("f")),
        "m" => Ok(Some("m")),
        _ => Err("validation-choice-invalid"),
    }
}

/// How [`set_form_of_address`] ended.
#[derive(Debug, PartialEq, Eq)]
pub enum FormOfAddressOutcome {
    Saved,
    /// No such person in this school.
    NoSuchPerson,
    /// The role may not edit people (012 FR-019: only those who may already edit the person).
    Refused,
}

/// Sets a person's grammatical form of address (`f`, `m`, or `None`; 012 FR-019) and audits it
/// (`person.updated`). Only a role that may already edit people or staff records may change it.
pub async fn set_form_of_address(req: &Request<'_>, person_id: Uuid, value: Option<&str>) -> Result<FormOfAddressOutcome, db::Error> {
    if !crate::page::may(&req.actor, domain::Action::ManagePeople) && !crate::page::may(&req.actor, domain::Action::ManageStaff) {
        return Ok(FormOfAddressOutcome::Refused);
    }
    match db::persons::set_form_of_address(&req.tx, person_id, value).await? {
        None => Ok(FormOfAddressOutcome::NoSuchPerson),
        Some(old) if old.as_deref() == value => Ok(FormOfAddressOutcome::Saved),
        Some(old) => {
            let event = db::audit::AuditEvent::new("person.updated", "person", person_id).change(
                "person.form_of_address",
                serde_json::json!(old),
                serde_json::json!(value),
            );
            db::audit::audit(&req.tx, req, req.request_id, &event).await?;
            Ok(FormOfAddressOutcome::Saved)
        }
    }
}

/// An invitation as submitted.
#[derive(Clone, Debug)]
pub struct InviteInput {
    pub person_id: Uuid,
    pub role: Role,
    pub grants: Vec<Permission>,
    pub starts_on: Option<NaiveDate>,
    /// Exclusive end of the membership window.
    pub ends_on: Option<NaiveDate>,
}

/// What [`invite`] and [`resend`] return: the stored invitation, and the message to queue once the
/// request has committed. The raw token lives only in the message's link.
pub struct Sent {
    pub record: InvitationRecord,
    pub message: QueuedInvitation,
}

/// The school of the actor, with its logo on the same origin as the invitation.
pub fn school_identity(actor: &Actor, origin: &str) -> SchoolIdentity {
    let school = &actor.school;
    SchoolIdentity {
        name_ar: school.name_ar.clone(),
        name_latin: school.name_latin.clone(),
        palette_id: school.palette_id.clone(),
        logo_url: school
            .logo_object_key
            .as_ref()
            .map(|key| format!("{}/logos/{key}", origin.trim_end_matches('/'))),
        contact_phone: school.contact_phone.clone(),
        contact_email: school.contact_email.clone(),
        contact_address: school.contact_address.clone(),
    }
}

/// The email of an invitation: who it greets, the school's identity and the one link.
fn message(
    actor: &Actor,
    origin: &crate::school_host::WebOrigin,
    invitation_id: Uuid,
    to: String,
    recipient_name: String,
    role: Role,
    token: &Token,
    now_ms: u64,
) -> QueuedInvitation {
    let school_install = matches!(origin.zone(), Some((_, true)));
    let origin = origin.for_school(&actor.school.slug);
    QueuedInvitation {
        school_id: actor.school_id,
        invitation_id,
        to,
        content: InvitationContent {
            recipient_name,
            school: school_identity(actor, &origin),
            role: role.as_str().to_string(),
            school_install,
            link: format!("{}/i/{}", origin.trim_end_matches('/'), token.encode()),
            expires_in_days: INVITATION_VALIDITY_DAYS,
            lang: actor.school.default_language.clone(),
            digits: actor.school.digit_system.clone(),
        },
        not_before_ms: now_ms,
    }
}

async fn message_for(
    req: &Request<'_>,
    record: &InvitationRecord,
    token: &Token,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> Result<QueuedInvitation, InviteError> {
    let person = db::persons::get_person(&req.tx, record.person_id)
        .await?
        .ok_or(InviteError::NotFound)?;
    let name = display_name(person.name_ar.as_deref(), person.name_latin.as_deref());
    Ok(message(&req.actor, origin, record.invitation_id, record.email.clone(), name, record.role, token, now_ms))
}

fn now_utc(now_ms: u64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(i64::try_from(now_ms).unwrap_or(0)).unwrap_or_default()
}

/// Creates an invitation for a person of the actor's school: the pending membership with its window,
/// the initial grants, the invitation and the audit events, all in the request's transaction.
/// Returns the message to [`dispatch`] after the commit.
pub async fn invite(
    req: &Request<'_>,
    input: &InviteInput,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> Result<Sent, InviteError> {
    check_grants(input)?;
    let token = Token::generate();
    let record = db::invitations::create(
        req,
        &NewInvitation {
            invitation_id: uuid_v7(now_ms),
            membership_id: uuid_v7(now_ms),
            person_id: input.person_id,
            role: input.role,
            token_hash: token.hash(),
            expires_at: invitation_expires_at(now_utc(now_ms)),
            starts_on: input.starts_on,
            ends_on: input.ends_on,
            grants: &input.grants,
        },
    )
    .await?;
    let message = message_for(req, &record, &token, origin, now_ms).await?;
    crate::obs::biz(crate::obs::BizEvent::InvitationSent, None, 1);
    Ok(Sent { record, message })
}

/// Refuses a permission the access policy would never honour for the role (057 FR-016).
fn check_grants(input: &InviteInput) -> Result<(), InviteError> {
    if input.grants.iter().all(|p| p.applies_to(input.role)) { Ok(()) } else { Err(InviteError::PermissionNotApplicable) }
}

/// How [`invite_or_resend`] ended.
pub enum Invited {
    /// A new invitation, or a new link for an expired one, to [`dispatch`] after the commit.
    Sent(Box<Sent>),
    /// One is already waiting: nothing changed.
    Already(Box<InvitationRecord>),
}

/// The one way to invite a person who may have been invited before (057 data-model
/// `Invite.on_sent`, `Invite.on_expired`). A pending invitation is left alone. An expired one is
/// sent again, or replaced when the caller asks for grants or dates the old membership lacks.
pub async fn invite_or_resend(
    req: &Request<'_>,
    input: &InviteInput,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> Result<Invited, InviteError> {
    check_grants(input)?;
    let sent = match db::invitations::open_invitation(&req.tx, input.person_id, input.role).await? {
        Some((id, false, _)) => {
            let record = db::invitations::get(&req.tx, id).await?.ok_or(InviteError::NotFound)?;
            return Ok(Invited::Already(Box::new(record)));
        }
        Some((id, true, pending)) => {
            let plain = input.grants.is_empty() && input.starts_on.is_none() && input.ends_on.is_none();
            if plain || !pending {
                resend(req, id, origin, now_ms).await?
            } else {
                db::invitations::revoke(req, id, "replaced by a new invitation").await?;
                invite(req, input, origin, now_ms).await?
            }
        }
        None => invite(req, input, origin, now_ms).await?,
    };
    Ok(Invited::Sent(Box::new(sent)))
}

/// Sends a new link for an invitation; the old link stops working. Returns the message to
/// [`dispatch`] after the commit.
pub async fn resend(
    req: &Request<'_>,
    invitation_id: Uuid,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> Result<Sent, InviteError> {
    let token = Token::generate();
    let record = db::invitations::resend(
        req,
        invitation_id,
        uuid_v7(now_ms),
        token.hash(),
        invitation_expires_at(now_utc(now_ms)),
    )
    .await?;
    let message = message_for(req, &record, &token, origin, now_ms).await?;
    crate::obs::biz(crate::obs::BizEvent::InvitationSent, None, 1);
    Ok(Sent { record, message })
}

/// Queues the email of a committed invitation within the daily quota. The record comes back as the
/// office should see it: `queued` when the quota held the email until tomorrow.
pub async fn dispatch(
    db: &Db,
    request_conn: Lease,
    sender: &InvitationSender,
    mut sent: Sent,
    now_ms: u64,
) -> Result<InvitationRecord, JobError> {
    drop(request_conn);
    if let Submitted::Held { until_ms } = submit_invitation(db, sender, sent.message, now_ms).await? {
        sent.record.state = InvitationState::Queued;
        sent.record.queued_until = DateTime::from_timestamp_millis(i64::try_from(until_ms).unwrap_or(0));
    }
    Ok(sent.record)
}

/// The most people one bulk request invites (057 research R3); the client asks again for the rest.
pub const INVITE_CHUNK: usize = 50;
/// The most people or pupils one bulk request may name.
pub const INVITE_MAX: usize = 1000;

/// What a bulk invitation will do or did (057 data-model `Bulk.counts`; openapi `InviteManyResult`).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct InviteCounts {
    /// Emails that go out today, and those held until tomorrow.
    pub invited: usize,
    pub queued: usize,
    pub no_email: usize,
    pub already_sent: usize,
    pub has_account: usize,
    /// Of the invited and the queued: a link of theirs is not verified. They may sign in, as after a single
    /// invitation, and get no notices about that pupil before it is (002 FR-020).
    pub unverified: usize,
    pub remaining: Vec<Uuid>,
}

/// The sorted people of a bulk invitation, before the day's allowance is known.
pub struct InvitePlan {
    /// The guardians to invite, in the order named, and whether a link of theirs is unverified.
    pub eligible: Vec<(Uuid, bool)>,
    pub counts: InviteCounts,
}

impl InvitePlan {
    /// The summary to confirm (FR-010): nothing is written.
    pub fn summary(&self, room: usize) -> InviteCounts {
        let invited = self.eligible.len().min(room);
        InviteCounts {
            invited,
            queued: self.eligible.len() - invited,
            unverified: self.eligible.iter().filter(|(_, unverified)| *unverified).count(),
            ..self.counts.clone()
        }
    }
}

/// The current guardians of `students`, as people, in the order of the students.
pub async fn guardians_of(req: &Request<'_>, students: &[Uuid]) -> db::Result<Vec<Uuid>> {
    let mut families = db::invitations::family_states(&req.tx, students, req.actor.school.today).await?;
    Ok(students.iter().filter_map(|s| families.remove(s)).flatten().map(|g| g.person_id).collect())
}

/// Sorts `people` for a bulk invitation of guardians: whom it invites and why the others are skipped.
/// Another school's people and people who are not guardians are not counted at all (FR-012, FR-019).
pub async fn plan_invitations(req: &Request<'_>, people: &[Uuid]) -> db::Result<InvitePlan> {
    let guardians = db::invitations::guardians_among(&req.tx, people, req.actor.school.today).await?;
    let states = db::invitations::account_states(&req.tx, people).await?;
    let mut plan = InvitePlan { eligible: Vec::new(), counts: InviteCounts::default() };
    let mut seen = std::collections::HashSet::new();
    for id in people.iter().filter(|id| seen.insert(**id)) {
        let (Some(unverified), Some(state)) = (guardians.get(id), states.get(id)) else { continue };
        match state {
            s if s.has_account => plan.counts.has_account += 1,
            s if s.pending.is_some() => plan.counts.already_sent += 1,
            s if !s.has_email => plan.counts.no_email += 1,
            _ => plan.eligible.push((*id, *unverified)),
        }
    }
    Ok(plan)
}

/// Invites the first [`INVITE_CHUNK`] of the plan as guardians, with the role's defaults only (FR-008), in the
/// request's transaction. After its commit the messages go to [`dispatch_many`].
pub async fn invite_many(
    req: &Request<'_>,
    plan: InvitePlan,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> db::Result<(InviteCounts, Vec<QueuedInvitation>)> {
    let InvitePlan { mut eligible, mut counts } = plan;
    let rest = eligible.split_off(eligible.len().min(INVITE_CHUNK));
    let mut tokens = std::collections::HashMap::new();
    let people: Vec<db::invitations::ManyInvitation> = eligible
        .iter()
        .map(|(person_id, _)| {
            let (token, invitation_id) = (Token::generate(), uuid_v7(now_ms));
            let token_hash = token.hash();
            tokens.insert(invitation_id, token);
            db::invitations::ManyInvitation { person_id: *person_id, invitation_id, membership_id: uuid_v7(now_ms), token_hash }
        })
        .collect();
    let created = if people.is_empty() {
        Vec::new()
    } else {
        db::invitations::create_many(req, Role::Guardian, &people, invitation_expires_at(now_utc(now_ms))).await?
    };
    counts.invited = created.len();
    if counts.invited > 0 {
        crate::obs::biz(crate::obs::BizEvent::InvitationSent, Some(crate::obs::BizMode::Group), counts.invited as u64);
    }
    // Someone else invited them since the plan was read.
    counts.already_sent += people.len() - created.len();
    counts.unverified = eligible.iter().filter(|(_, unverified)| *unverified).count().min(created.len());
    counts.remaining = rest.into_iter().map(|(id, _)| id).collect();
    let messages = created
        .into_iter()
        .filter_map(|c| {
            let token = tokens.get(&c.invitation_id)?;
            let name = display_name(c.name_ar.as_deref(), c.name_latin.as_deref());
            Some(message(&req.actor, origin, c.invitation_id, c.email, name, Role::Guardian, token, now_ms))
        })
        .collect();
    Ok((counts, messages))
}

/// Queues the emails of a committed [`invite_many`] and moves what today's allowance does not take from
/// `invited` to `queued` (FR-011).
pub async fn dispatch_many(
    db: &Db,
    request_conn: Lease,
    sender: &InvitationSender,
    school_id: Uuid,
    mut counts: InviteCounts,
    messages: Vec<QueuedInvitation>,
    now_ms: u64,
) -> Result<InviteCounts, JobError> {
    drop(request_conn);
    if !messages.is_empty() {
        counts.queued = submit_invitations(db, sender, school_id, messages, now_ms).await?;
        counts.invited -= counts.queued;
    }
    Ok(counts)
}

/// The message key of a refusal to create, revoke or resend an invitation, for the field it
/// belongs to (`""` for the form as a whole).
pub fn invite_error_message(error: &InviteError) -> Option<(&'static str, &'static str)> {
    match error {
        InviteError::NoEmail => Some(("person_id", "invite-no-email")),
        InviteError::MembershipExists => Some(("role", "validation-role-exists")),
        InviteError::InvalidWindow => Some(("ends_on", "validation-window-invalid")),
        InviteError::NotFound => Some(("person_id", "not-found-title")),
        InviteError::NotOpen => Some(("", "problem-invitation-unavailable")),
        InviteError::PermissionNotApplicable => Some(("grants", "validation-choice-invalid")),
        InviteError::Db(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_needs_a_name_and_a_plausible_email() {
        let ok = validate_person(&PersonInput {
            name_ar: Some(" هالة ".into()),
            name_latin: None,
            email: Some(" Hala@Example.TEST ".into()),
        })
        .unwrap();
        assert_eq!(ok.name_ar.as_deref(), Some("هالة"));
        assert_eq!(ok.email.as_deref(), Some("hala@example.test"));

        let none = validate_person(&PersonInput::default()).unwrap_err();
        assert_eq!(none.get("name_ar"), Some(&"validation-name-required"));
        let bad = validate_person(&PersonInput {
            name_latin: Some("Hala".into()),
            email: Some("not an email".into()),
            ..PersonInput::default()
        })
        .unwrap_err();
        assert_eq!(bad.get("email"), Some(&"validation-email-invalid"));
        assert!(!bad.contains_key("name_ar"));
        // No email is allowed: the person just cannot be invited yet.
        assert!(validate_person(&PersonInput { name_latin: Some("Hala".into()), ..PersonInput::default() }).is_ok());
    }
}

/// Scope a client retry key to the operation, school, and acting membership.
pub(crate) fn scoped_submission_id(actor: &Actor, purpose: &[u8], submission: Uuid) -> Uuid {
    // A client-supplied key must not address a primary key in another tenant or membership.
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(purpose);
    hash.update(actor.school_id.as_bytes());
    hash.update(actor.membership_id.as_bytes());
    hash.update(submission.as_bytes());
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&hash.finalize()[..16]);
    uuid::Builder::from_custom_bytes(bytes).into_uuid()
}


/// Dispatch committed invitations using the same quota and delivery path as standalone invitations.
pub(crate) async fn dispatch_created(
    db: &Db,
    sender: &InvitationSender,
    invitations: Vec<Sent>,
    now_ms: u64,
) -> Option<&'static str> {
    let mut status = None;
    for invitation in invitations {
        let next = match submit_invitation(db, sender, invitation.message, now_ms).await {
            Ok(Submitted::Held { .. }) => "held",
            Ok(_) => "submitted",
            Err(_) => "unconfirmed",
        };
        status = match (status, next) {
            (Some("unconfirmed"), _) | (_, "unconfirmed") => Some("unconfirmed"),
            (Some("held"), _) | (_, "held") => Some("held"),
            _ => Some("submitted"),
        };
    }
    status
}
