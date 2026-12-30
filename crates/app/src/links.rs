//! Keeping family relationships correct over time, the part web and API share (feature 002, user
//! story 4: T094 to T101; FR-007, FR-008, FR-019).
//!
//! Both surfaces read their request into the inputs below and call the same functions, so they apply
//! the same validation, the same `db` calls (which write the audit trail in the transaction) and the
//! same refusals: changing, ending and reordering a guardian's link from a date, changing a
//! guardian's registered number, the desk verification and the correction of a guardian.
//!
//! Access: changing a link needs `WriteStudents`; changing or stamping a number needs
//! `contact_visibility` (`ChangeContactNumber`); stamping identity and links needs only the desk role
//! (`VerifyDeskIdentity`); the guardian record is for `SearchGuardians` (director and administrator).

use chrono::NaiveDate;
use db::context::Request;
use db::links::{MergeChild, MergeError, PayerChoice};
use db::guardians::{DeskCheck, DeskVerification, GuardianChanges, GuardianRow, NumberRow, PhoneMatch};
use db::numbers::RevealedNumber;
use db::relationships::{GuardianChildLink, ScheduledLinkChange};
use domain::Action;
use domain::students::{ContactLanguage, LinkError, Relationship, VerificationDocument};
use uuid::Uuid;

use crate::code::normalise_email;
use crate::http::uuid_v7;
use crate::page::may;
use crate::students::{Code, Errors, parse_date, today};

fn blank(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|t| !t.is_empty())
}

// ---------------------------------------------------------------------------------------------
// Change, end and reorder a link

/// A change of a link as submitted. Text is as typed; a blank value keeps what is in force.
#[derive(Clone, Debug, Default)]
pub struct ChangeInput {
    /// A relationship value, or empty to keep it.
    pub relationship: String,
    pub priority: Option<i16>,
    pub receives_attendance: Option<bool>,
    pub can_see_charges: Option<bool>,
    pub is_payer: Option<bool>,
    /// `YYYY-MM-DD`; today or later.
    pub effective_on: String,
    pub reason: String,
    /// Who pays when this takes the flag from the only payer (FR-028).
    pub payer: PayerChoice,
}

/// The answer to "who pays now?": a guardian, nobody on purpose, or not asked yet.
pub fn payer_choice(new_payer: Option<Uuid>, nobody: bool) -> PayerChoice {
    match new_payer {
        Some(id) => PayerChoice::Guardian(id),
        None if nobody => PayerChoice::Nobody,
        None => PayerChoice::Ask,
    }
}

/// How [`change_link`] ended. Nothing was written unless `Changed`.
#[derive(Debug)]
pub enum ChangeOutcome {
    Changed { change: db::links::Changed },
    /// Field messages (422).
    Invalid(Errors),
    /// No such student or link in this school (404).
    NotFound,
    /// A refusal with a code (422 or 409).
    Problem(Code),
}

/// The problem a refused link rule answers.
fn link_error(e: LinkError) -> Code {
    match e {
        LinkError::EffectiveDateInPast => Code::EffectiveDatePast,
        LinkError::NotOpen => Code::LinkEnded,
        LinkError::SelfLinkInvalid => Code::SelfLinkInvalid,
        LinkError::StartsInTheFuture | LinkError::PastStartNotFirst => Code::EffectiveDatePast,
    }
}

/// Changes a guardian's link to a student from a date (FR-007), in the request's transaction. The
/// caller has checked `WriteStudents`.
pub async fn change_link(req: &Request<'_>, student_id: Uuid, guardian_id: Uuid, input: &ChangeInput, now_ms: u64) -> db::Result<ChangeOutcome> {
    let today = today(req).await?;
    let mut errors = Errors::new();
    let relationship = match blank(&input.relationship) {
        None => None,
        Some(text) => match Relationship::parse(text) {
            Some(r) if r.is_for_a_guardian() => Some(r),
            _ => {
                errors.push(("relationship".into(), "validation-choice-invalid"));
                None
            }
        },
    };
    let effective_on = match parse_date(&input.effective_on) {
        Some(d) => Some(d),
        None => {
            errors.push(("effective_on".into(), if input.effective_on.trim().is_empty() { "validation-required" } else { "validation-date-invalid" }));
            None
        }
    };
    if input.reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    if input.priority.is_some_and(|p| p < 1) {
        errors.push(("priority".into(), "validation-choice-invalid"));
    }
    let Some(effective_on) = effective_on else { return Ok(ChangeOutcome::Invalid(errors)) };
    if !errors.is_empty() {
        return Ok(ChangeOutcome::Invalid(errors));
    }
    let change = db::links::ChangeLink {
        student_id,
        guardian_id,
        effective_on,
        reason: &input.reason,
        edit: db::links::LinkEdit {
            relationship,
            priority: input.priority,
            receives_attendance: input.receives_attendance,
            can_see_charges: input.can_see_charges,
            is_payer: input.is_payer,
        },
        payer: input.payer,
        today,
    };
    let mut new_id = || uuid_v7(now_ms);
    match db::links::change_from(&req.tx, &req.actor, req.request_id, &change, &mut new_id).await {
        Ok(changed) => Ok(ChangeOutcome::Changed { change: changed }),
        Err(e) => Ok(refuse_change(e)?),
    }
}

fn refuse_change(e: db::links::LinkOpError) -> db::Result<ChangeOutcome> {
    use db::links::LinkOpError as E;
    Ok(match e {
        E::StudentNotFound | E::LinkNotFound => ChangeOutcome::NotFound,
        E::NotOpen => ChangeOutcome::Problem(Code::LinkEnded),
        E::Date(d) => ChangeOutcome::Problem(link_error(d)),
        E::ReasonRequired => ChangeOutcome::Invalid(vec![("reason".into(), "validation-reason-required")]),
        E::NothingToChange => ChangeOutcome::Problem(Code::NothingToChange),
        E::PriorityNeedsToday => ChangeOutcome::Invalid(vec![("priority".into(), "links-priority-today")]),
        E::NoPayerLeft => ChangeOutcome::Problem(Code::NoPayerLeft),
        E::PayerInvalid => ChangeOutcome::Invalid(vec![("new_payer_id".into(), "validation-choice-invalid")]),
        E::LastGuardian | E::OrderMismatch => ChangeOutcome::Invalid(vec![("effective_on".into(), "validation-choice-invalid")]),
        E::Db(e) => return Err(e),
    })
}

/// How [`end_link`] ended. Nothing was written unless `Ended`.
#[derive(Debug)]
pub enum EndOutcome {
    Ended(db::links::Ended),
    Invalid(Errors),
    NotFound,
    Problem(Code),
    /// The last current guardian of an enrolled minor: confirm `leave_without_guardian` (409).
    LastGuardian,
}

/// Ends a guardian's link to a student from a date (US4-1), in the request's transaction. The
/// caller has checked `WriteStudents`. `payer` answers who pays when this was the only payer.
#[allow(clippy::too_many_arguments)]
pub async fn end_link(
    req: &Request<'_>,
    student_id: Uuid,
    guardian_id: Uuid,
    ends_on: &str,
    reason: &str,
    leave_without_guardian: bool,
    payer: PayerChoice,
    now_ms: u64,
) -> db::Result<EndOutcome> {
    let today = today(req).await?;
    let mut errors = Errors::new();
    let ends_on = match parse_date(ends_on) {
        Some(d) => Some(d),
        None => {
            errors.push(("ends_on".into(), if ends_on.trim().is_empty() { "validation-required" } else { "validation-date-invalid" }));
            None
        }
    };
    if reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    let Some(ends_on) = ends_on.filter(|_| errors.is_empty()) else { return Ok(EndOutcome::Invalid(errors)) };
    let end = db::links::EndLink { student_id, guardian_id, ends_on, reason, leave_without_guardian, payer, today };
    let mut new_id = || uuid_v7(now_ms);
    use db::links::LinkOpError as E;
    match db::links::end_at(&req.tx, &req.actor, req.request_id, &end, &mut new_id).await {
        Ok(ended) => Ok(EndOutcome::Ended(ended)),
        Err(E::StudentNotFound | E::LinkNotFound) => Ok(EndOutcome::NotFound),
        Err(E::NotOpen) => Ok(EndOutcome::Problem(Code::LinkEnded)),
        Err(E::Date(d)) => Ok(EndOutcome::Problem(link_error(d))),
        Err(E::ReasonRequired) => Ok(EndOutcome::Invalid(vec![("reason".into(), "validation-reason-required")])),
        Err(E::LastGuardian) => Ok(EndOutcome::LastGuardian),
        Err(E::NoPayerLeft) => Ok(EndOutcome::Problem(Code::NoPayerLeft)),
        Err(E::PayerInvalid) => Ok(EndOutcome::Invalid(vec![("new_payer_id".into(), "validation-choice-invalid")])),
        Err(E::NothingToChange | E::PriorityNeedsToday | E::OrderMismatch) => Ok(EndOutcome::Invalid(vec![("ends_on".into(), "validation-choice-invalid")])),
        Err(E::Db(e)) => Err(e),
    }
}

/// How [`reorder_links`] ended.
#[derive(Debug)]
pub enum ReorderOutcome {
    Reordered { moved: usize },
    Invalid(Errors),
    NotFound,
}

/// Sets the contact-priority order (US1-4): `guardian_ids` lists every current guardian, the first
/// to be called first. The caller has checked `WriteStudents`.
pub async fn reorder_links(
    req: &Request<'_>,
    student_id: Uuid,
    guardian_ids: &[Uuid],
    now_ms: u64,
) -> db::Result<ReorderOutcome> {
    reorder_links_guarded(
        req,
        student_id,
        guardian_ids,
        None,
        db::links::REASON_REORDER,
        now_ms,
    )
    .await
}

pub async fn reorder_links_guarded(
    req: &Request<'_>,
    student_id: Uuid,
    guardian_ids: &[Uuid],
    expected: Option<&[Uuid]>,
    reason: &str,
    now_ms: u64,
) -> db::Result<ReorderOutcome> {
    let today = today(req).await?;
    let mut new_id = || uuid_v7(now_ms);
    use db::links::LinkOpError as E;
    match db::links::reorder_guarded(
        &req.tx,
        &req.actor,
        req.request_id,
        student_id,
        guardian_ids,
        expected,
        reason,
        today,
        &mut new_id,
    )
    .await
    {
        Ok(r) => Ok(ReorderOutcome::Reordered { moved: r.moved }),
        Err(E::StudentNotFound | E::LinkNotFound) => Ok(ReorderOutcome::NotFound),
        Err(E::OrderMismatch) => Ok(ReorderOutcome::Invalid(vec![(
            "guardian_ids".into(),
            "links-order-mismatch",
        )])),
        Err(E::Db(e)) => Err(e),
        Err(_) => Ok(ReorderOutcome::Invalid(vec![(
            "guardian_ids".into(),
            "validation-choice-invalid",
        )])),
    }
}

// ---------------------------------------------------------------------------------------------
// A guardian's number

/// How [`change_number`] ended. Nothing was written unless `Changed` or `Unchanged`.
#[derive(Debug)]
pub enum NumberOutcome {
    /// The old number is in the history and the new one is unverified.
    Changed,
    /// The guardian already has exactly this number: nothing was written.
    Unchanged,
    Invalid(Errors),
    /// Without `contact_visibility` (403).
    Forbidden,
    NotFound,
    /// Another guardian has the number: confirm `shared_phone` (409).
    Conflict(Vec<PhoneMatch>),
}

/// Changes a guardian's registered number (US4-3, FR-007, FR-008): the old row stays in the history
/// and the new one starts unverified. Needs `contact_visibility`.
pub async fn change_number(req: &Request<'_>, guardian_id: Uuid, phone: &str, reason: &str, shared_phone: bool, now_ms: u64) -> db::Result<NumberOutcome> {
    if !may(&req.actor, Action::ChangeContactNumber) {
        return Ok(NumberOutcome::Forbidden);
    }
    let today = today(req).await?;
    let mut errors = Errors::new();
    let number = match domain::phone::normalise(phone.trim(), req.actor.school.phone_region.as_str()) {
        Ok(n) => Some(n),
        Err(_) => {
            errors.push(("phone".into(), "problem-phone-invalid"));
            None
        }
    };
    if reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    let Some(number) = number.filter(|_| errors.is_empty()) else { return Ok(NumberOutcome::Invalid(errors)) };
    let Some(guardian) = db::guardians::get(&req.tx, guardian_id).await? else { return Ok(NumberOutcome::NotFound) };
    if !shared_phone {
        let matches = db::guardians::phone_matches(&req.tx, &number, Some(guardian.person_id), today).await?;
        if !matches.is_empty() {
            return Ok(NumberOutcome::Conflict(matches));
        }
    }
    let id = uuid_v7(now_ms);
    let outcome = db::numbers::change_number(
        &req.tx,
        &req.actor,
        req.request_id,
        &db::numbers::NumberChange { id, person_id: guardian.person_id, number_e164: &number, today, reason: Some(reason) },
    )
    .await?;
    Ok(match outcome {
        db::numbers::NumberOutcome::Unchanged { .. } => NumberOutcome::Unchanged,
        _ => NumberOutcome::Changed,
    })
}

// ---------------------------------------------------------------------------------------------
// Desk verification

/// A desk check as submitted.
#[derive(Clone, Debug, Default)]
pub struct VerifyInput {
    /// `id_card` or `family_booklet`.
    pub document: String,
    /// The number tick. `None` means "if the caller may": true with `contact_visibility`, false without.
    pub verify_number: Option<bool>,
    /// The links to stamp; `None` stamps every current link of the guardian.
    pub student_ids: Option<Vec<Uuid>>,
}

/// How [`verify`] ended.
#[derive(Debug)]
pub enum VerifyOutcome {
    Verified(db::guardians::Verified),
    Invalid(Errors),
    /// The number tick without `contact_visibility` (403).
    Forbidden,
    NotFound,
}

/// Records the desk verification (FR-008): who, when and which kind of document, never its number.
/// The guardian's identity and the chosen links are always stamped; the number only for a holder of
/// `contact_visibility`. The caller has checked `VerifyDeskIdentity`.
pub async fn verify(req: &Request<'_>, guardian_id: Uuid, input: &VerifyInput) -> db::Result<VerifyOutcome> {
    let Some(document) = VerificationDocument::parse(input.document.trim()) else {
        return Ok(VerifyOutcome::Invalid(vec![("document".into(), "validation-required")]));
    };
    let may_number = may(&req.actor, Action::ChangeContactNumber);
    if input.verify_number == Some(true) && !may_number {
        return Ok(VerifyOutcome::Forbidden);
    }
    let verify_number = input.verify_number.unwrap_or(may_number) && may_number;
    let today = today(req).await?;
    let check = DeskCheck { guardian_id, document, student_ids: input.student_ids.as_deref(), verify_number, today };
    match db::guardians::verify(&req.tx, &req.actor, req.request_id, &check).await? {
        Some(v) => Ok(VerifyOutcome::Verified(v)),
        None => Ok(VerifyOutcome::NotFound),
    }
}

// ---------------------------------------------------------------------------------------------
// Merge a duplicate guardian (FR-026)

/// What the office reviews before merging: the children whose link moves and what else is concerned.
pub struct MergeReview {
    pub duplicate: GuardianRow,
    pub keep: GuardianRow,
    pub children: Vec<MergeChild>,
    /// The duplicate can sign in today: they lose access, and the kept guardian has to be invited.
    pub duplicate_has_account: bool,
    /// A pending invitation of the duplicate will be revoked.
    pub pending_invitation: bool,
    /// What is still owed on the duplicate, where it stays; 0 for a caller without `tuition`.
    pub outstanding: i64,
}

/// Reads the review. `None` when either is not a guardian of this school, is merged already, or both
/// are the same. The caller has checked `WriteStudents`.
pub async fn merge_review(req: &Request<'_>, duplicate_id: Uuid, keep_id: Uuid) -> db::Result<Option<MergeReview>> {
    let (Some(duplicate), Some(keep)) = (db::guardians::get(&req.tx, duplicate_id).await?, db::guardians::get(&req.tx, keep_id).await?) else { return Ok(None) };
    if duplicate_id == keep_id || duplicate.merged_into.is_some() || keep.merged_into.is_some() {
        return Ok(None);
    }
    let children = db::links::merge_children(&req.tx, duplicate_id, keep_id, today(req).await?).await?;
    let accounts = db::invitations::account_states(&req.tx, &[duplicate.person_id]).await?;
    let account = accounts.get(&duplicate.person_id);
    let outstanding = if may(&req.actor, Action::ViewTuition) {
        let filter = db::tuition::reads::BalanceFilter { payer: Some(duplicate_id), ..Default::default() };
        let charges = db::tuition::reads::balances(&req.tx, today(req).await?, filter).await.map_err(|e| match e {
            db::tuition::TuitionError::Db(e) => e,
            other => db::Error::Data(other.to_string()),
        })?;
        charges.iter().map(|b| b.outstanding.max(0)).sum()
    } else {
        0
    };
    Ok(Some(MergeReview {
        children,
        duplicate_has_account: account.is_some_and(|a| a.has_account),
        pending_invitation: account.is_some_and(|a| a.pending.is_some()),
        outstanding,
        duplicate,
        keep,
    }))
}

/// A merge as submitted.
#[derive(Clone, Debug, Default)]
pub struct MergeInput {
    pub into: Option<Uuid>,
    pub reason: String,
    pub unite_flags: Option<bool>,
    /// `id_card` or `family_booklet` when a document was checked now; empty otherwise.
    pub verification: String,
}

/// How [`merge_guardian`] ended. Nothing was written unless `Merged`.
#[derive(Debug)]
pub enum MergeOutcome {
    Merged { into: Uuid, links: usize },
    Invalid(Errors),
    NotFound,
    Problem(Code),
}

/// Merges a duplicate guardian into another (FR-026). The caller has checked `WriteStudents`.
pub async fn merge_guardian(req: &Request<'_>, duplicate_id: Uuid, input: &MergeInput) -> db::Result<MergeOutcome> {
    let mut errors = Errors::new();
    if input.reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    let verification = blank(&input.verification).map(VerificationDocument::parse);
    if verification == Some(None) {
        errors.push(("verification_document".into(), "validation-choice-invalid"));
    }
    if input.into.is_none() {
        errors.push(("into_guardian_id".into(), "validation-required"));
    }
    let Some(keep_id) = input.into.filter(|_| errors.is_empty()) else { return Ok(MergeOutcome::Invalid(errors)) };
    let merge = db::links::Merge {
        duplicate_id,
        keep_id,
        reason: &input.reason,
        unite_flags: input.unite_flags,
        verification: verification.flatten().map(|document| DeskVerification { document }),
        today: today(req).await?,
    };
    Ok(match db::links::merge(req, &merge).await {
        Ok(links) => MergeOutcome::Merged { into: keep_id, links },
        Err(MergeError::NotFound) => MergeOutcome::NotFound,
        Err(MergeError::KeepInvalid) => MergeOutcome::Invalid(vec![("into_guardian_id".into(), "validation-choice-invalid")]),
        Err(MergeError::AlreadyMerged) => MergeOutcome::Problem(Code::GuardianMerged),
        Err(MergeError::ReasonRequired) => MergeOutcome::Invalid(vec![("reason".into(), "validation-reason-required")]),
        Err(MergeError::SelfLink) => MergeOutcome::Problem(Code::SelfLinkInvalid),
        Err(MergeError::FlagsDiffer) => MergeOutcome::Problem(Code::MergeFlagsDiffer),
        Err(MergeError::Db(e)) => return Err(e),
    })
}

// ---------------------------------------------------------------------------------------------
// The guardian record

/// A guardian with what the caller may see (US4; web-routes.md "Guardians").
pub struct GuardianLoaded {
    pub row: GuardianRow,
    /// Current links, archived students included.
    pub children: Vec<GuardianChildLink>,
    pub scheduled: Vec<ScheduledLinkChange>,
    /// The current number, only for a holder of `contact_visibility`.
    pub number: Option<RevealedNumber>,
    /// Past and present numbers, masked, only for a holder of `contact_visibility`.
    pub number_history: Vec<NumberRow>,
    /// Other guardians sharing the current number (names only), only with the grant.
    pub shared_with: Vec<PhoneMatch>,
    pub contact: bool,
    pub write: bool,
    pub today: NaiveDate,
}

/// Loads a guardian for the office: `None` for an unknown id and another school's (404). The caller
/// has checked `SearchGuardians`. The email and every number come only with `contact_visibility`.
pub async fn load_guardian(req: &Request<'_>, guardian_id: Uuid) -> db::Result<Option<GuardianLoaded>> {
    let on = today(req).await?;
    let Some(mut row) = db::guardians::get(&req.tx, guardian_id).await? else { return Ok(None) };
    let contact = req.actor.has_permission(domain::Permission::ContactVisibility);
    let children = db::relationships::guardian_links_of(&req.tx, guardian_id, on).await?;
    let scheduled = db::relationships::scheduled_changes(&req.tx, None, Some(guardian_id), on).await?;
    let (number, number_history, shared_with) = if contact {
        let number = db::numbers::reveal_number(&req.tx, row.person_id, on).await?;
        let history = db::guardians::number_history(&req.tx, row.person_id).await?;
        let shared = match &number {
            Some(n) => db::guardians::phone_matches(&req.tx, &n.number_e164, Some(row.person_id), on).await?,
            None => Vec::new(),
        };
        (number, history, shared)
    } else {
        row.email = None;
        (None, Vec::new(), Vec::new())
    };
    Ok(Some(GuardianLoaded { row, children, scheduled, number, number_history, shared_with, contact, write: may(&req.actor, Action::WriteStudents), today: on }))
}

/// A guardian correction as submitted: only the fields present are changed.
#[derive(Clone, Debug, Default)]
pub struct GuardianInput {
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub email: Option<String>,
    pub contact_language: Option<String>,
}

/// How [`update_guardian`] ended.
#[derive(Debug)]
pub enum GuardianUpdateOutcome {
    Saved(Vec<&'static str>),
    Invalid(Errors),
    /// An email without `contact_visibility` (403).
    Forbidden,
    NotFound,
    Problem(Code),
}

/// Corrects a guardian (name, language, email), audited. The email needs `contact_visibility`. The
/// caller has checked `WriteStudents`.
pub async fn update_guardian(req: &Request<'_>, guardian_id: Uuid, input: &GuardianInput) -> db::Result<GuardianUpdateOutcome> {
    let mut errors = Errors::new();
    let mut changes = GuardianChanges::default();
    if let Some(v) = &input.name_ar {
        changes.name_ar = Some(blank(v).map(str::to_string));
    }
    if let Some(v) = &input.name_latin {
        changes.name_latin = Some(blank(v).map(str::to_string));
    }
    if let Some(v) = &input.contact_language {
        match ContactLanguage::parse(v.trim()) {
            Some(l) => changes.contact_language = Some(l),
            None => errors.push(("language".into(), "validation-choice-invalid")),
        }
    }
    if let Some(v) = &input.email {
        if !may(&req.actor, Action::ChangeContactNumber) {
            return Ok(GuardianUpdateOutcome::Forbidden);
        }
        match blank(v) {
            None => changes.email = Some(None),
            Some(raw) => match normalise_email(raw) {
                Some(e) => changes.email = Some(Some(e)),
                None => errors.push(("email".into(), "validation-email-invalid")),
            },
        }
    }
    if !errors.is_empty() {
        return Ok(GuardianUpdateOutcome::Invalid(errors));
    }
    match db::guardians::update(&req.tx, &req.actor, req.request_id, guardian_id, &changes).await {
        Ok(changed) => Ok(GuardianUpdateOutcome::Saved(changed)),
        Err(db::guardians::UpdateGuardianError::NotFound) => Ok(GuardianUpdateOutcome::NotFound),
        Err(db::guardians::UpdateGuardianError::NameMissing) => Ok(GuardianUpdateOutcome::Invalid(vec![("name_ar".into(), "validation-name-required")])),
        Err(db::guardians::UpdateGuardianError::EmailInUse) => Ok(GuardianUpdateOutcome::Problem(Code::EmailInUse)),
        Err(db::guardians::UpdateGuardianError::Db(e)) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------------
// The effect line

/// What a scheduled change does, as the clause after the date ("الأم دافعة"): the relationship word
/// (agreeing with the student's sex) with each flag that changes. `tr` is the viewer's translator.
pub fn effect_clauses(tr: i18n::Translator, change: &ScheduledLinkChange, relationship_now: &str, sex: domain::students::Sex) -> Vec<String> {
    use i18n::{Args, Gender};
    let student_gender = if sex.is_female() { Gender::Female } else { Gender::Male };
    let word = |value: &str| Relationship::parse(value).map_or_else(|| tr.t("relationship-other"), |r| tr.t_args(r.message_key(), &Args::new().gender(student_gender)));
    // The relationship's own grammatical gender ("الأم دافعة", "الأب دافع"); `self` follows the student.
    let gender_of = |value: &str| match Relationship::parse(value) {
        Some(Relationship::Mother | Relationship::Grandmother | Relationship::Aunt) => Gender::Female,
        Some(Relationship::SelfLearner) => student_gender,
        _ => Gender::Male,
    };
    let now = change.relationship.as_deref().unwrap_or(relationship_now);
    let who = word(now);
    let with = |key: &str| tr.t_args(key, &Args::new().str("who", who.clone()).gender(gender_of(now)));
    let mut parts = Vec::new();
    if let Some(r) = &change.relationship {
        parts.push(tr.t_args("links-effect-relationship", &Args::new().str("who", word(r))));
    }
    if let Some(on) = change.is_payer {
        parts.push(with(if on { "links-effect-payer-on" } else { "links-effect-payer-off" }));
    }
    if let Some(on) = change.receives_attendance {
        parts.push(with(if on { "links-effect-attendance-on" } else { "links-effect-attendance-off" }));
    }
    if let Some(on) = change.can_see_charges {
        parts.push(with(if on { "links-effect-charges-on" } else { "links-effect-charges-off" }));
    }
    if let Some(p) = change.priority {
        parts.push(tr.t_args("links-effect-priority", &Args::new().str("who", who.clone()).num("priority", i64::from(p)).gender(gender_of(now))));
    }
    parts
}

/// The whole effect line: "من 1 سبتمبر: الأم دافعة", or "ينتهي الارتباط في …" for an end.
pub fn effect_line(
    tr: i18n::Translator,
    fmt: &crate::render::SchoolFormat,
    change: &ScheduledLinkChange,
    relationship_now: &str,
    sex: domain::students::Sex,
) -> String {
    let date = fmt.date(change.effective_on);
    if change.ends {
        return tr.t_args("links-effect-ends", &i18n::Args::new().str("date", date));
    }
    let clauses = effect_clauses(tr, change, relationship_now, sex).join("، ");
    tr.t_args("links-effect-from", &i18n::Args::new().str("date", date).str("effect", clauses))
}
