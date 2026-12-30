//! Student and family records, the part web and API share (feature 002, user story 1: T038 to
//! T042; FR-001, FR-003, FR-005, FR-006).
//!
//! Both surfaces read their request into the same inputs ([`EnrolInput`], [`GuardianInput`],
//! [`CorrectionInput`]) and call the same functions, so they apply the same validation, the same
//! `db` calls (which write the audit trail in the transaction) and the same refusals. The pages and
//! the JSON endpoints only read the request and shape the answer, like feature 001's `people`.
//!
//! The access policy is `domain::can_with` over the request's actor and the family relationships
//! ([`crate::Relationships`]); the number step of an enrolment needs `contact_visibility`
//! (`Action::ChangeContactNumber`), so someone who cannot see numbers cannot type or confirm one.

use axum::http::StatusCode;
use chrono::NaiveDate;
use db::context::Request;
use db::guardians::{DeskVerification, GuardianSource, LinkSettings};
use db::relationships::GuardianLinkView;
use db::students::{Confirmations, Findings, Record, StudentBrief};
use domain::students::{
    self, ContactLanguage, DateOfBirthError, Relationship, Sex, StatusError, StudentStatus, VerificationDocument,
};
use domain::{Action, Decision, Resource, Role};
use uuid::Uuid;

use crate::Relationships;
use crate::code::normalise_email;
use crate::http::uuid_v7;
use crate::page::{member, may};

/// How many guardian sections the enrolment form has. The API takes any number.
pub const GUARDIAN_SLOTS: usize = 3;

/// Message key per field path: what is wrong with a submitted form. The path is `name_ar`,
/// `date_of_birth`, ... or `guardians.0.phone` for the first guardian section.
pub type Errors = Vec<(String, &'static str)>;

/// The path of a field of guardian section `i`.
pub fn guardian_path(i: usize, field: &str) -> String {
    format!("guardians.{i}.{field}")
}

// ---------------------------------------------------------------------------------------------
// Problems the contract names (`code`), with their status and the message of their title

/// A refusal with a stable `code` (contracts/openapi.yaml "Problem"; research R14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    GuardianRequired,
    PossibleDuplicate,
    PhoneInUse,
    PhoneInvalid,
    SchoolNumberTaken,
    InvalidStatusTransition,
    StatusDateInvalid,
    EffectiveDatePast,
    LinkOverlap,
    SelfLinkInvalid,
    // The import (US3).
    ImportOpenExists,
    ImportTooLarge,
    ImportUnresolved,
    ImportInvalidState,
    /// Ending the last current guardian of an enrolled minor (409; confirm `leave_without_guardian`).
    LastGuardian,
    /// Nobody would pay (409; name `new_payer_id` or confirm `leave_without_payer`; 002 FR-028).
    NoPayerLeft,
    /// Merging needs to know whether the duplicate's flags pass on (409; `unite_flags`; FR-026).
    MergeFlagsDiffer,
    /// The guardian was merged into another (409).
    GuardianMerged,
    /// Every period of the link has ended (409).
    LinkEnded,
    /// A change that changes nothing (422).
    NothingToChange,
    /// The email belongs to another person of the school (409).
    EmailInUse,
    /// The pair of students was reviewed already (409).
    DuplicateReviewed,
}

impl Code {
    pub fn as_str(self) -> &'static str {
        match self {
            Code::GuardianRequired => "guardian_required",
            Code::PossibleDuplicate => "possible_duplicate",
            Code::PhoneInUse => "phone_in_use",
            Code::PhoneInvalid => "phone_invalid",
            Code::SchoolNumberTaken => "school_number_taken",
            Code::InvalidStatusTransition => "invalid_status_transition",
            Code::StatusDateInvalid => "status_date_invalid",
            Code::EffectiveDatePast => "effective_date_in_past",
            Code::LinkOverlap => "link_overlap",
            Code::SelfLinkInvalid => "self_link_invalid",
            Code::ImportOpenExists => "import_open_exists",
            Code::ImportTooLarge => "import_too_large",
            Code::ImportUnresolved => "import_unresolved",
            Code::ImportInvalidState => "import_invalid_state",
            Code::LastGuardian => "last_guardian",
            Code::NoPayerLeft => "no_payer_left",
            Code::MergeFlagsDiffer => "merge_flags_differ",
            Code::GuardianMerged => "guardian_merged",
            Code::LinkEnded => "link_ended",
            Code::NothingToChange => "nothing_to_change",
            Code::EmailInUse => "email_in_use",
            Code::DuplicateReviewed => "duplicate_already_reviewed",
        }
    }

    /// `409` for what needs a confirmation or collides with another period, `422` for what the
    /// person must correct.
    pub fn status(self) -> StatusCode {
        match self {
            Code::PossibleDuplicate
            | Code::PhoneInUse
            | Code::LinkOverlap
            | Code::ImportOpenExists
            | Code::ImportUnresolved
            | Code::ImportInvalidState
            | Code::LastGuardian
            | Code::NoPayerLeft
            | Code::MergeFlagsDiffer
            | Code::GuardianMerged
            | Code::LinkEnded
            | Code::EmailInUse
            | Code::DuplicateReviewed => StatusCode::CONFLICT,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        }
    }

    /// Fluent message of the title.
    pub fn title_key(self) -> &'static str {
        match self {
            Code::GuardianRequired => "problem-guardian-required",
            Code::PossibleDuplicate => "problem-possible-duplicate",
            Code::PhoneInUse => "problem-phone-in-use",
            Code::PhoneInvalid => "problem-phone-invalid",
            Code::SchoolNumberTaken => "problem-school-number-taken",
            Code::InvalidStatusTransition => "problem-invalid-status-transition",
            Code::StatusDateInvalid => "problem-status-date-invalid",
            Code::EffectiveDatePast => "problem-effective-date-in-past",
            Code::LinkOverlap => "problem-link-overlap",
            Code::SelfLinkInvalid => "problem-self-link-invalid",
            Code::ImportOpenExists => "problem-import-open-exists",
            Code::ImportTooLarge => "problem-import-too-large",
            Code::ImportUnresolved => "problem-import-unresolved",
            Code::ImportInvalidState => "problem-import-invalid-state",
            Code::LastGuardian => "problem-last-guardian",
            Code::NoPayerLeft => "problem-no-payer-left",
            Code::MergeFlagsDiffer => "problem-merge-flags-differ",
            Code::GuardianMerged => "problem-guardian-merged",
            Code::LinkEnded => "problem-link-ended",
            Code::NothingToChange => "problem-nothing-to-change",
            Code::EmailInUse => "problem-email-in-use",
            Code::DuplicateReviewed => "problem-duplicate-reviewed",
        }
    }

    /// The code that answers an advisory finding: duplicates first, else the shared number.
    pub fn of_findings(findings: &Findings) -> Code {
        if findings.duplicates.is_empty() { Code::PhoneInUse } else { Code::PossibleDuplicate }
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// One guardian as submitted: a guardian or a person to reuse, or a new person's details, with the
/// link's settings. Text is as typed.
#[derive(Clone, Debug, Default)]
pub struct GuardianInput {
    pub guardian_id: Option<Uuid>,
    pub person_id: Option<Uuid>,
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
    pub send_invitation: bool,
    pub phone: String,
    /// `ar`, `fr` or `en`; empty means Arabic.
    pub language: String,
    pub relationship: String,
    pub priority: Option<i16>,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
    /// The kind of document seen at the desk; empty means not verified.
    pub verification: String,
    /// A date, when the link began before today (an enrolment recorded late).
    pub starts_on: String,
}

impl GuardianInput {
    /// A section left empty (the form has a few spare ones).
    pub fn is_blank(&self) -> bool {
        !self.send_invitation
            && self.guardian_id.is_none()
            && self.person_id.is_none()
            && [&self.name_ar, &self.name_latin, &self.email, &self.phone].iter().all(|v| v.trim().is_empty())
    }

    fn has_number(&self) -> bool {
        !self.phone.trim().is_empty()
    }
}

/// A new student as submitted.
#[derive(Clone, Debug, Default)]
pub struct EnrolInput {
    pub name_ar: String,
    pub name_latin: String,
    pub sex: String,
    pub date_of_birth: String,
    pub school_number: String,
    pub adult_learner: bool,
    /// `applicant` or `enrolled`; empty means enrolled.
    pub status: String,
    pub enrolled_on: String,
    /// The group to start in, from today (FR-024).
    pub group: crate::groups::GroupPick,
    pub guardians: Vec<GuardianInput>,
    pub distinct_from: Vec<Uuid>,
    /// The web form's single box: the matches found now are different people.
    pub all_distinct: bool,
    pub shared_phone: bool,
}

impl EnrolInput {
    fn confirmations(&self) -> Confirmations {
        Confirmations { distinct_from: self.distinct_from.clone(), all_distinct: self.all_distinct, shared_phone: self.shared_phone }
    }
}

/// `YYYY-MM-DD`, with Arabic-Indic digits accepted.
pub fn parse_date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&arabic::digits::fold_digits(text.trim()), "%Y-%m-%d").ok()
}

fn blank_to_none(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|t| !t.is_empty())
}

/// The school-local date of the request, read once by `app.begin_request`.
pub async fn today(req: &Request<'_>) -> db::Result<NaiveDate> {
    Ok(req.actor.school.today)
}

/// A guardian section checked and turned into what `db` takes. `Err` carries field messages.
struct ValidGuardian {
    source: OwnedSource,
    link: LinkSettings,
    starts_on: Option<NaiveDate>,
    verification: Option<DeskVerification>,
}

/// [`GuardianSource`] that owns its strings (the checked input lives in this module's stack frame).
enum OwnedSource {
    Existing(Uuid),
    Person { person_id: Uuid, language: ContactLanguage, phone: Option<String> },
    New { name_ar: Option<String>, name_latin: Option<String>, email: Option<String>, language: ContactLanguage, phone: Option<String> },
}

impl OwnedSource {
    fn borrow(&self) -> GuardianSource<'_> {
        match self {
            OwnedSource::Existing(id) => GuardianSource::Existing { guardian_id: *id },
            OwnedSource::Person { person_id, language, phone } => {
                GuardianSource::Person { person_id: *person_id, contact_language: *language, phone_e164: phone.as_deref() }
            }
            OwnedSource::New { name_ar, name_latin, email, language, phone } => GuardianSource::New {
                name_ar: name_ar.as_deref(),
                name_latin: name_latin.as_deref(),
                email: email.as_deref(),
                contact_language: *language,
                phone_e164: phone.as_deref(),
            },
        }
    }
}

fn check_guardian(input: &GuardianInput, i: usize, region: &str, today: NaiveDate, errors: &mut Errors) -> Option<ValidGuardian> {
    let before = errors.len();
    let relationship = match Relationship::parse(input.relationship.trim()) {
        Some(r) if r.is_for_a_guardian() => Some(r),
        _ => {
            errors.push((guardian_path(i, "relationship"), "validation-required"));
            None
        }
    };
    let language = match blank_to_none(&input.language) {
        None => ContactLanguage::Ar,
        Some(l) => ContactLanguage::parse(l).unwrap_or_else(|| {
            errors.push((guardian_path(i, "language"), "validation-required"));
            ContactLanguage::Ar
        }),
    };
    let phone = match blank_to_none(&input.phone) {
        None => None,
        Some(typed) => match domain::phone::normalise(typed, region) {
            Ok(e164) => Some(e164),
            Err(_) => {
                errors.push((guardian_path(i, "phone"), "problem-phone-invalid"));
                None
            }
        },
    };
    let verification = match blank_to_none(&input.verification) {
        None => None,
        Some(kind) => match VerificationDocument::parse(kind) {
            Some(document) => Some(DeskVerification { document }),
            None => {
                errors.push((guardian_path(i, "verification"), "validation-required"));
                None
            }
        },
    };
    let starts_on = match blank_to_none(&input.starts_on) {
        None => None,
        Some(text) => match parse_date(text) {
            Some(d) if d <= today => Some(d),
            _ => {
                errors.push((guardian_path(i, "starts_on"), "validation-date-invalid"));
                None
            }
        },
    };
    let source = if let Some(id) = input.guardian_id {
        OwnedSource::Existing(id)
    } else if let Some(person_id) = input.person_id {
        OwnedSource::Person { person_id, language, phone }
    } else {
        if students::check_name(Some(&input.name_ar), Some(&input.name_latin)).is_err() {
            errors.push((guardian_path(i, "name_ar"), "validation-name-required"));
        }
        let email = match blank_to_none(&input.email) {
            None => None,
            Some(raw) => match normalise_email(raw) {
                Some(e) => Some(e),
                None => {
                    errors.push((guardian_path(i, "email"), "validation-email-invalid"));
                    None
                }
            },
        };
        OwnedSource::New {
            name_ar: blank_to_none(&input.name_ar).map(str::to_string),
            name_latin: blank_to_none(&input.name_latin).map(str::to_string),
            email,
            language,
            phone,
        }
    };
    if errors.len() > before {
        return None;
    }
    Some(ValidGuardian {
        source,
        link: LinkSettings {
            relationship: relationship?,
            priority: input.priority,
            receives_attendance: input.receives_attendance,
            can_see_charges: input.can_see_charges,
            is_payer: input.is_payer,
        },
        starts_on,
        verification,
    })
}

// ---------------------------------------------------------------------------------------------
// Enrolment

/// How [`enrol`] ended. Nothing was written unless `Created`.
#[derive(Debug)]
pub enum EnrolOutcome {
    Created { enrolled: db::students::Enrolled, warnings: Vec<&'static str> },
    /// Field messages (422).
    Invalid(Errors),
    /// A number typed by someone who may not see numbers (403).
    Forbidden,
    /// A refusal with a code (422).
    Problem(Code),
    /// Advisory findings that need a confirmation (409).
    Conflict(Findings),
    /// The chosen group is full and no override reason came with it (409). The student was written in
    /// this transaction: the caller drops it.
    GroupFull(domain::groups::CapacityExceeded),
}

/// Enrols a student with their guardians (US1): checks the input, runs the rules and the one
/// `db` enrolment, audited in the same transaction. The caller has checked `WriteStudents`.
pub async fn enrol(req: &Request<'_>, input: &EnrolInput, now_ms: u64, student_id: Option<Uuid>) -> db::Result<EnrolOutcome> {
    let actor = &req.actor;
    let today = today(req).await?;
    let region = actor.school.phone_region.as_str();
    let mut errors = Errors::new();

    let names = students::check_name(Some(&input.name_ar), Some(&input.name_latin));
    if names.is_err() {
        errors.push(("name_ar".into(), "validation-name-required"));
    }
    let sex = Sex::parse(input.sex.trim());
    if sex.is_none() {
        errors.push(("sex".into(), "validation-required"));
    }
    let adult = input.adult_learner;
    let dob = match parse_date(&input.date_of_birth) {
        None => {
            errors.push(("date_of_birth".into(), if input.date_of_birth.trim().is_empty() { "validation-required" } else { "validation-date-invalid" }));
            None
        }
        Some(d) => match students::check_date_of_birth(d, today, adult) {
            Ok(_) => Some(d),
            Err(DateOfBirthError::OutOfRange) => {
                errors.push(("date_of_birth".into(), "students-validation-dob"));
                None
            }
        },
    };
    let school_number = match students::check_school_number(Some(&input.school_number)) {
        Ok(n) => n,
        Err(_) => {
            errors.push(("school_number".into(), "students-validation-number"));
            None
        }
    };
    let status = match blank_to_none(&input.status).map(StudentStatus::parse) {
        None => Some(StudentStatus::Enrolled),
        Some(Some(s @ (StudentStatus::Applicant | StudentStatus::Enrolled))) => Some(s),
        Some(_) => {
            errors.push(("status".into(), "validation-required"));
            None
        }
    };
    let enrolled_on = match blank_to_none(&input.enrolled_on) {
        None => Some(today),
        Some(text) => match parse_date(text) {
            Some(d) if d <= today => Some(d),
            _ => {
                errors.push(("enrolled_on".into(), "validation-date-invalid"));
                None
            }
        },
    };
    let mut slots: Vec<ValidGuardian> = Vec::new();
    let mut wants_a_number = false;
    for (i, g) in input.guardians.iter().enumerate().filter(|(_, g)| !g.is_blank()) {
        wants_a_number |= g.has_number();
        if let Some(valid) = check_guardian(g, i, region, today, &mut errors) {
            slots.push(valid);
        }
    }
    // Someone who cannot see numbers must not type one: refused before anything is written.
    if wants_a_number && !may(actor, Action::ChangeContactNumber) {
        return Ok(EnrolOutcome::Forbidden);
    }
    if !errors.is_empty() {
        return Ok(EnrolOutcome::Invalid(errors));
    }
    let (Ok((name_ar, name_latin)), Some(sex), Some(date_of_birth), Some(status), Some(enrolled_on)) = (names, sex, dob, status, enrolled_on) else {
        return Ok(EnrolOutcome::Invalid(errors));
    };

    let new_student = db::students::NewStudent {
        name_ar: name_ar.as_deref(),
        name_latin: name_latin.as_deref(),
        school_number: school_number.as_deref(),
        sex,
        date_of_birth,
        adult_learner: adult,
        status,
        enrolled_on,
    };
    let guardians: Vec<db::students::NewGuardian<'_>> = slots
        .iter()
        .map(|g| db::students::NewGuardian {
            source: g.source.borrow(),
            link: g.link,
            starts_on: g.starts_on.unwrap_or(enrolled_on),
            verification: g.verification,
        })
        .collect();
    let mut new_id = || uuid_v7(now_ms);
    match db::students::enrol_with_id(&req.tx, actor, req.request_id, &new_student, &guardians, &input.confirmations(), &mut new_id, student_id).await {
        Ok(enrolled) => {
            match crate::groups::place_pick(req, now_ms, enrolled.student_id, &input.group).await? {
                Ok(()) => {}
                Err(crate::groups::PickRefused::Invalid(errors)) => return Ok(EnrolOutcome::Invalid(errors)),
                Err(crate::groups::PickRefused::Full(c)) => return Ok(EnrolOutcome::GroupFull(c)),
            }
            let mut warnings: Vec<&'static str> = enrolled.warnings.clone();
            if students::check_date_of_birth(date_of_birth, today, adult) == Ok(Some(students::DateOfBirthWarning::Implausible)) {
                warnings.push("dob_implausible");
            }
            crate::obs::biz(crate::obs::BizEvent::StudentEnrolled, None, 1);
            Ok(EnrolOutcome::Created { enrolled, warnings })
        }
        Err(db::students::EnrolError::Conflict(mut findings)) => {
            // The database counts the sections that were filled in; the form names its own.
            let filled: Vec<usize> = input.guardians.iter().enumerate().filter(|(_, g)| !g.is_blank()).map(|(i, _)| i).collect();
            for m in &mut findings.phones {
                m.section = filled.get(m.section).copied().unwrap_or(m.section);
            }
            Ok(EnrolOutcome::Conflict(findings))
        }
        Err(db::students::EnrolError::SchoolNumberTaken) => Ok(EnrolOutcome::Problem(Code::SchoolNumberTaken)),
        Err(db::students::EnrolError::GuardianRequired) => Ok(EnrolOutcome::Problem(Code::GuardianRequired)),
        Err(db::students::EnrolError::NoSuchGuardian | db::students::EnrolError::NoSuchPerson | db::students::EnrolError::GuardianTwice) => {
            Ok(EnrolOutcome::Invalid(vec![(guardian_path(0, "name_ar"), "validation-required")]))
        }
        Err(db::students::EnrolError::Db(e)) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Adding a guardian to a student (US1-2)

/// How [`add_guardian`] ended.
#[derive(Debug)]
pub enum AddOutcome {
    Added(db::links::Added),
    Invalid(Errors),
    Forbidden,
    NotFound,
    Problem(Code),
    Conflict(Findings),
}

/// Links a guardian (existing, a person to reuse, or new) to an existing student.
pub async fn add_guardian(
    req: &Request<'_>,
    student_id: Uuid,
    input: &GuardianInput,
    shared_phone: bool,
    now_ms: u64,
) -> db::Result<AddOutcome> {
    let actor = &req.actor;
    let today = today(req).await?;
    let mut errors = Errors::new();
    if input.has_number() && !may(actor, Action::ChangeContactNumber) {
        return Ok(AddOutcome::Forbidden);
    }
    let Some(valid) = check_guardian(input, 0, actor.school.phone_region.as_str(), today, &mut errors) else {
        return Ok(AddOutcome::Invalid(errors));
    };
    let add = db::links::AddLink {
        student_id,
        source: valid.source.borrow(),
        link: valid.link,
        starts_on: valid.starts_on,
        verification: valid.verification,
        today,
    };
    let confirmations = Confirmations { shared_phone, ..Confirmations::default() };
    let mut new_id = || uuid_v7(now_ms);
    match db::links::add(&req.tx, actor, req.request_id, &add, &confirmations, &mut new_id).await {
        Ok(added) => Ok(AddOutcome::Added(added)),
        Err(db::links::AddError::StudentNotFound) => Ok(AddOutcome::NotFound),
        Err(db::links::AddError::NoSuchGuardian | db::links::AddError::NoSuchPerson) => {
            Ok(AddOutcome::Invalid(vec![(guardian_path(0, "name_ar"), "validation-required")]))
        }
        Err(db::links::AddError::Overlap) => Ok(AddOutcome::Problem(Code::LinkOverlap)),
        Err(db::links::AddError::Date(_)) => Ok(AddOutcome::Invalid(vec![(guardian_path(0, "starts_on"), "validation-date-invalid")])),
        Err(db::links::AddError::SelfLinkInvalid) => Ok(AddOutcome::Problem(Code::SelfLinkInvalid)),
        Err(db::links::AddError::Conflict(findings)) => Ok(AddOutcome::Conflict(findings)),
        Err(db::links::AddError::Db(e)) => Err(e),
    }
}

// ---------------------------------------------------------------------------------------------
// Corrections (T040)

/// A correction as submitted: only the fields present are changed.
#[derive(Clone, Debug, Default)]
pub struct CorrectionInput {
    pub name_ar: Option<String>,
    /// `Some("")` clears the Latin name.
    pub name_latin: Option<String>,
    pub sex: Option<String>,
    pub date_of_birth: Option<String>,
    pub school_number: Option<String>,
    pub adult_learner: Option<bool>,
    pub reason: String,
}

/// How [`correct`] ended.
#[derive(Debug)]
pub enum CorrectOutcome {
    Saved { changed: Vec<&'static str>, warnings: Vec<&'static str> },
    Invalid(Errors),
    NotFound,
    Problem(Code),
}

/// Corrects the identity fields of a student (audited; a reason is required when a field other
/// than a name changes).
pub async fn correct(req: &Request<'_>, student_id: Uuid, input: &CorrectionInput, now_ms: u64) -> db::Result<CorrectOutcome> {
    let today = today(req).await?;
    let mut errors = Errors::new();
    let mut changes = db::students::Changes::default();
    if let Some(v) = &input.name_ar {
        changes.name_ar = Some(blank_to_none(v).map(str::to_string));
    }
    if let Some(v) = &input.name_latin {
        changes.name_latin = Some(blank_to_none(v).map(str::to_string));
    }
    if let Some(v) = &input.sex {
        match Sex::parse(v.trim()) {
            Some(s) => changes.sex = Some(s),
            None => errors.push(("sex".into(), "validation-required")),
        }
    }
    let mut warnings = Vec::new();
    if let Some(v) = &input.date_of_birth {
        match parse_date(v) {
            None => errors.push(("date_of_birth".into(), "validation-date-invalid")),
            Some(d) => {
                let adult = match input.adult_learner {
                    Some(a) => a,
                    None => db::students::get(&req.tx, student_id).await?.is_some_and(|r| r.adult_learner),
                };
                match students::check_date_of_birth(d, today, adult) {
                    Ok(w) => {
                        changes.date_of_birth = Some(d);
                        if w.is_some() {
                            warnings.push("dob_implausible");
                        }
                    }
                    Err(DateOfBirthError::OutOfRange) => errors.push(("date_of_birth".into(), "students-validation-dob")),
                }
            }
        }
    }
    if let Some(v) = &input.school_number {
        match students::check_school_number(Some(v)) {
            Ok(Some(n)) => changes.school_number = Some(n),
            Ok(None) => {}
            Err(_) => errors.push(("school_number".into(), "students-validation-number")),
        }
    }
    changes.adult_learner = input.adult_learner;
    if !errors.is_empty() {
        return Ok(CorrectOutcome::Invalid(errors));
    }
    let mut new_id = || uuid_v7(now_ms);
    match db::students::update(&req.tx, &req.actor, req.request_id, student_id, &changes, Some(&input.reason), &mut new_id).await {
        Ok(updated) => Ok(CorrectOutcome::Saved { changed: updated.changed, warnings }),
        Err(db::students::UpdateError::NotFound) => Ok(CorrectOutcome::NotFound),
        Err(db::students::UpdateError::NameMissing) => Ok(CorrectOutcome::Invalid(vec![("name_ar".into(), "validation-name-required")])),
        Err(db::students::UpdateError::SchoolNumberTaken) => Ok(CorrectOutcome::Problem(Code::SchoolNumberTaken)),
        Err(db::students::UpdateError::ReasonRequired) => Ok(CorrectOutcome::Invalid(vec![("reason".into(), "validation-reason-required")])),
        Err(db::students::UpdateError::Db(e)) => Err(e),
    }
}

/// The problem a refused status rule answers.
pub fn status_code(error: StatusError) -> Code {
    match error {
        StatusError::InvalidTransition => Code::InvalidStatusTransition,
        StatusError::DateInvalid => Code::StatusDateInvalid,
        StatusError::GuardianRequired => Code::GuardianRequired,
    }
}

// ---------------------------------------------------------------------------------------------
// Reading a record: what the caller may see

/// What the caller may see of one student, from the access matrix (data-model.md "Access rules").
#[derive(Clone, Copy, Debug)]
pub struct Perms {
    /// Enrol, edit, add links: director and administrator.
    pub write: bool,
    /// Date of birth and sex.
    pub birth_sex: bool,
    /// Guardian names, relationships and priority.
    pub guardian_names: bool,
    /// The three link flags (a finance officer sees the payer and charge flags only).
    pub flags: bool,
    /// Numbers, emails and the verified state: `contact_visibility` (and reach).
    pub contact: bool,
    pub change_number: bool,
    pub role: Role,
}

/// A student record with what the caller may see.
pub struct Loaded {
    pub record: Record,
    pub guardians: Vec<GuardianLinkView>,
    pub scheduled: Vec<db::relationships::ScheduledLinkChange>,
    pub perms: Perms,
    pub today: NaiveDate,
}

/// Why a record is not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// Unknown id, or another school's (404).
    NotFound,
    /// A same-school id outside the caller's reach (403, with no record data).
    Forbidden,
}

/// Reach fact read once inside `db::students::get_bundle` so `domain::can_with` evaluates every
/// field tier without extra database round trips.
struct ReachSnapshot {
    person_id: Uuid,
    student_id: Uuid,
    in_reach: bool,
}

impl domain::RelationshipProvider for ReachSnapshot {
    async fn teacher_reaches_student(&self, person_id: Uuid, student_id: Uuid, _on: NaiveDate) -> bool {
        self.in_reach && person_id == self.person_id && student_id == self.student_id
    }
}

/// Loads a student for the caller: 404 for an unknown or another school's id, 403 outside reach,
/// and the fields the matrix allows. Reads only (no audit event, research R6).
pub async fn load(req: &Request<'_>, student_id: Uuid) -> db::Result<Result<Loaded, LoadError>> {
    let actor = &req.actor;
    // Families and students reach their own records through their own pages (the child profile and
    // "my record"), not through the office record.
    if matches!(actor.role, Role::Guardian | Role::Student) {
        return Ok(Err(LoadError::Forbidden));
    }
    let today = today(req).await?;
    let write = may(actor, Action::WriteStudents);
    let Some(bundle) = db::students::get_bundle(
        &req.tx,
        student_id,
        today,
        true,
        write,
        actor.role == Role::Teacher,
    )
    .await?
    else {
        return Ok(Err(LoadError::NotFound));
    };
    let provider = ReachSnapshot { person_id: actor.person_id, student_id, in_reach: bundle.teacher_in_reach };
    let subject = domain::Actor::Member(member(actor));
    let resource = Resource::Student { school_id: actor.school_id, student_id };
    let can = |action: Action| {
        let provider = &provider;
        let subject = &subject;
        let resource = &resource;
        async move { crate::obs::decided(action, domain::can_with(subject, action, resource, provider, today).await) == Decision::Allow }
    };
    if !can(Action::ViewStudentIdentity).await {
        return Ok(Err(LoadError::Forbidden));
    }
    let perms = Perms {
        write,
        birth_sex: can(Action::ViewStudentBirthSex).await,
        guardian_names: can(Action::ViewGuardianNames).await,
        flags: can(Action::ViewLinkFlags).await,
        contact: can(Action::ViewGuardianContact).await,
        change_number: may(actor, Action::ChangeContactNumber),
        role: actor.role,
    };
    let mut guardians = if perms.guardian_names { bundle.guardians } else { Vec::new() };
    // A finance officer sees the payers only; nobody sees contact data without the policy's yes.
    if actor.role == Role::FinanceOfficer {
        guardians.retain(|g| g.is_payer);
    }
    if !perms.contact {
        for g in &mut guardians {
            g.contact = None;
        }
    }
    let scheduled = if perms.flags && perms.write { bundle.scheduled } else { Vec::new() };
    Ok(Ok(Loaded { record: bundle.record, guardians, scheduled, perms, today }))
}

/// The relationships of a staff request: the family side of 002 and a teacher's reach through
/// feature 003's `app.student_ids_in_reach`, read in the database on every request (constitution
/// III), never remembered. A teacher reaches a student only when the function lists them for the
/// request's own teacher membership.
pub struct ReachProvider<'a, C: db::tokio_postgres::GenericClient> {
    family: Relationships<'a, C>,
    tx: &'a C,
}

impl<'a, C: db::tokio_postgres::GenericClient> ReachProvider<'a, C> {
    pub fn new(tx: &'a C) -> Self {
        ReachProvider { family: Relationships::new(tx), tx }
    }
}

impl<C: db::tokio_postgres::GenericClient> domain::RelationshipProvider for ReachProvider<'_, C> {
    async fn guardian_can_view_child(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        self.family.guardian_can_view_child(person_id, student_id, on).await
    }
    async fn guardian_can_see_charges(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        self.family.guardian_can_see_charges(person_id, student_id, on).await
    }
    async fn guardian_receives_attendance(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        self.family.guardian_receives_attendance(person_id, student_id, on).await
    }
    async fn student_owns_record(&self, person_id: Uuid, student_id: Uuid) -> bool {
        self.family.student_owns_record(person_id, student_id).await
    }
    async fn teacher_reaches_student(&self, person_id: Uuid, student_id: Uuid, on: NaiveDate) -> bool {
        // The person must be the request's own: a membership never reaches for someone else.
        let rows = self
            .tx
            .query_typed(
                "SELECT EXISTS (SELECT 1 FROM app.student_ids_in_reach((SELECT app.current_membership_id()), $3) r WHERE r = $2) \
                        AND $1 = (SELECT app.current_person_id())",
                &[(&person_id, db::tokio_postgres::types::Type::UUID), (&student_id, db::tokio_postgres::types::Type::UUID), (&on, db::tokio_postgres::types::Type::DATE)],
            )
            .await;
        rows.ok().and_then(|r| r.first().map(|row| row.get::<_, bool>(0))).unwrap_or(false)
    }
}

// ---------------------------------------------------------------------------------------------
// The directory (US2: find a student and reach the right guardian)

/// What a directory request asks for.
#[derive(Clone, Debug, Default)]
pub struct DirectoryQuery {
    pub q: String,
    /// Empty: the current students (applicants and enrolled).
    pub statuses: Vec<StudentStatus>,
    pub attention: Option<db::search::Attention>,
    pub cursor: Option<db::search::Cursor>,
    pub limit: Option<i64>,
}

/// What the caller's role may see of each row, from the access matrix.
#[derive(Clone, Copy, Debug)]
pub struct DirectoryView {
    pub role: Role,
    /// Director and administrator: the attention flags and the work lists.
    pub office: bool,
    /// Date of birth and sex: the office only.
    pub birth_sex: bool,
    /// Guardian names on the rows.
    pub guardians: bool,
    /// Numbers can be searched and the call action offered: `contact_visibility`.
    pub contact: bool,
}

/// One page of the directory for the caller.
pub struct DirectoryPage {
    pub hits: Vec<db::search::StudentHit>,
    pub next: Option<db::search::Cursor>,
    pub view: DirectoryView,
}

/// Searches and lists students for the caller (FR-009, FR-010). `None` when the role has no
/// directory (a guardian or a student, or a finance officer without `tuition`): the caller answers
/// 403. A teacher is restricted to `app.student_ids_in_reach` inside the statement; a hit never
/// carries a number.
pub async fn directory(req: &Request<'_>, query: &DirectoryQuery) -> db::Result<Option<DirectoryPage>> {
    directory_narrowed(req, query, db::search::Narrow::default()).await
}

/// The views of the students list (046 lists.md), the first one the default. «يحتاج متابعة» is the
/// office's alone.
pub fn directory_views(role: Role) -> &'static [&'static str] {
    if role.is_office() { &["enrolled", "attention", "applicant", "archived"] } else { &["enrolled", "applicant", "archived"] }
}

/// The statuses a view lists.
pub fn view_statuses(view: &str) -> Vec<StudentStatus> {
    match view {
        "applicant" => vec![StudentStatus::Applicant],
        "archived" => vec![StudentStatus::Withdrawn, StudentStatus::Graduated],
        _ => vec![StudentStatus::Enrolled],
    }
}

/// The count of one view.
pub fn view_count(counts: &db::search::StudentCounts, view: &str) -> i64 {
    match view {
        "attention" => counts.attention,
        "applicant" => counts.applicant,
        "archived" => counts.archived,
        _ => counts.enrolled,
    }
}

/// The students the caller lists: a teacher's reach, or the whole school.
pub fn directory_scope(actor: &db::context::Actor) -> db::search::Scope {
    if actor.role == Role::Teacher { db::search::Scope::Reach { membership_id: actor.membership_id } } else { db::search::Scope::School }
}

/// The search of `query` for this caller, and the narrowing the role allows: what needs doing about
/// guardians is the office's alone.
fn search_of<'a>(actor: &db::context::Actor, query: &'a DirectoryQuery, mut narrow: db::search::Narrow<'a>, on: chrono::NaiveDate) -> (db::search::StudentSearch<'a>, db::search::Narrow<'a>) {
    let office = matches!(actor.role, Role::Director | Role::Administrator);
    if !office {
        narrow.guardian = None;
        narrow.flagged = false;
    }
    let search = db::search::StudentSearch {
        q: &query.q,
        statuses: &query.statuses,
        attention: if office { query.attention } else { None },
        cursor: query.cursor.as_ref(),
        limit: db::search::page_size(query.limit),
        today: on,
        scope: directory_scope(actor),
        through_guardians: actor.role != Role::FinanceOfficer,
    };
    (search, narrow)
}

/// The view counts and the size of the current result (046 FR-026). `None` as [`directory`].
pub async fn directory_counts(req: &Request<'_>, query: &DirectoryQuery, narrow: db::search::Narrow<'_>) -> db::Result<Option<db::search::StudentCounts>> {
    if !may(&req.actor, Action::ListStudents) {
        return Ok(None);
    }
    let on = today(req).await?;
    let (search, narrow) = search_of(&req.actor, query, narrow, on);
    Ok(Some(db::search::student_counts(&req.tx, &search, &narrow).await?))
}

/// [`directory`] with the data view's filters, selection and order.
pub async fn directory_narrowed(req: &Request<'_>, query: &DirectoryQuery, narrow: db::search::Narrow<'_>) -> db::Result<Option<DirectoryPage>> {
    let actor = &req.actor;
    if !may(actor, Action::ListStudents) {
        return Ok(None);
    }
    let office = matches!(actor.role, Role::Director | Role::Administrator);
    let finance = actor.role == Role::FinanceOfficer;
    let on = today(req).await?;
    let (search, narrow) = search_of(actor, query, narrow, on);
    let page = db::search::students_narrowed(&req.tx, &search, &narrow).await?;
    let mut hits = page.items;
    for hit in &mut hits {
        if finance {
            hit.primary = None;
            hit.via = None;
        }
        if !office {
            hit.attention.clear();
        }
    }
    let view = DirectoryView {
        role: actor.role,
        office,
        birth_sex: office,
        guardians: !finance,
        contact: actor.has_permission(domain::Permission::ContactVisibility),
    };
    Ok(Some(DirectoryPage { hits, next: page.next, view }))
}

/// One page of the guardian-first search.
pub struct GuardianPage {
    pub hits: Vec<db::search::GuardianHit>,
    pub next: Option<db::search::Cursor>,
    pub contact: bool,
}

/// Searches guardians (director and administrator). Numbers come with `contact_visibility` only.
pub async fn guardian_directory(req: &Request<'_>, q: &str, cursor: Option<&db::search::Cursor>, limit: Option<i64>) -> db::Result<Option<GuardianPage>> {
    if !may(&req.actor, Action::SearchGuardians) {
        return Ok(None);
    }
    let on = today(req).await?;
    let page = db::search::guardians(&req.tx, &db::search::GuardianSearch { q, cursor, limit: db::search::page_size(limit), today: on }).await?;
    Ok(Some(GuardianPage { hits: page.items, next: page.next, contact: req.actor.has_permission(domain::Permission::ContactVisibility) }))
}

/// The students on the enrolment queue of an office home (applicants and students needing
/// attention, at most twenty). Empty for any other role.
pub async fn enrolment_queue(req: &Request<'_>) -> db::Result<Vec<db::search::StudentHit>> {
    if !matches!(req.actor.role, Role::Director | Role::Administrator) {
        return Ok(Vec::new());
    }
    let on = today(req).await?;
    db::search::queue(&req.tx, on).await
}

/// The word of a student's status, in the gender of the student (FR-002).
pub fn status_word(tr: i18n::Translator, status: StudentStatus, sex: Sex) -> String {
    let gender = if sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };
    tr.t_args(&format!("student-status-{}", status.as_str()), &i18n::Args::new().gender(gender))
}

/// A student's name as the pages show it.
pub fn student_name(name_ar: Option<&str>, name_latin: Option<&str>) -> String {
    crate::page::display_name(name_ar, name_latin)
}

/// The brief of a hit of "search before you add".
pub fn brief_name(b: &StudentBrief) -> String {
    student_name(b.name_ar.as_deref(), b.name_latin.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guardian(name: &str) -> GuardianInput {
        GuardianInput { name_ar: name.into(), relationship: "mother".into(), receives_attendance: true, ..GuardianInput::default() }
    }

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn a_blank_section_is_skipped_and_a_named_one_is_not() {
        assert!(GuardianInput::default().is_blank());
        assert!(GuardianInput { relationship: "mother".into(), is_payer: true, ..GuardianInput::default() }.is_blank());
        assert!(!guardian("فاطمة").is_blank());
        assert!(!GuardianInput { guardian_id: Some(Uuid::nil()), ..GuardianInput::default() }.is_blank());
    }

    #[test]
    fn dates_accept_arabic_indic_digits() {
        assert_eq!(parse_date("٢٠١٥-٠٣-٠٢"), Some(day(2015, 3, 2)));
        assert_eq!(parse_date(" 2015-03-02 "), Some(day(2015, 3, 2)));
        assert_eq!(parse_date("02/03/2015"), None);
    }

    #[test]
    fn a_guardian_section_is_checked_field_by_field() {
        let today = day(2026, 11, 30);
        let mut errors = Errors::new();
        let ok = check_guardian(&guardian("فاطمة"), 0, "DZ", today, &mut errors);
        assert!(ok.is_some() && errors.is_empty());

        let bad = GuardianInput { relationship: "self".into(), phone: "12".into(), email: "x".into(), ..guardian("") };
        let mut errors = Errors::new();
        assert!(check_guardian(&bad, 1, "DZ", today, &mut errors).is_none());
        let paths: Vec<&str> = errors.iter().map(|(p, _)| p.as_str()).collect();
        assert!(paths.contains(&"guardians.1.relationship"), "{paths:?}");
        assert!(paths.contains(&"guardians.1.phone"));
        assert!(paths.contains(&"guardians.1.email"));
        assert!(paths.contains(&"guardians.1.name_ar"));

        // A phone is normalised to E.164 with the school's region, Arabic-Indic digits included.
        let typed = GuardianInput { phone: "٠٥٥٥ ١١ ٢٢ ٣٣".into(), ..guardian("فاطمة") };
        let mut errors = Errors::new();
        let valid = check_guardian(&typed, 0, "DZ", today, &mut errors).unwrap();
        match valid.source {
            OwnedSource::New { phone, .. } => assert_eq!(phone.as_deref(), Some("+213555112233")),
            _ => panic!("a new guardian"),
        }
    }

    #[test]
    fn the_codes_have_their_status_and_a_catalog_title() {
        let tr = i18n::Translator::new(i18n::Lang::Ar, arabic::DigitSystem::Latn);
        for code in [
            Code::GuardianRequired,
            Code::PossibleDuplicate,
            Code::PhoneInUse,
            Code::PhoneInvalid,
            Code::SchoolNumberTaken,
            Code::InvalidStatusTransition,
            Code::StatusDateInvalid,
            Code::EffectiveDatePast,
            Code::LinkOverlap,
            Code::SelfLinkInvalid,
            Code::LastGuardian,
            Code::NoPayerLeft,
            Code::MergeFlagsDiffer,
            Code::GuardianMerged,
            Code::LinkEnded,
            Code::NothingToChange,
            Code::EmailInUse,
            Code::DuplicateReviewed,
        ] {
            assert_ne!(tr.t(code.title_key()), code.title_key(), "{code:?}");
        }
        assert_eq!(Code::PossibleDuplicate.status(), StatusCode::CONFLICT);
        assert_eq!(Code::PhoneInUse.status(), StatusCode::CONFLICT);
        assert_eq!(Code::GuardianRequired.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(Code::SchoolNumberTaken.as_str(), "school_number_taken");
        assert_eq!(status_code(StatusError::GuardianRequired), Code::GuardianRequired);
    }
}

/// Prepare only explicitly requested guardian invitations in the enrollment transaction. The
/// database reports the source slot for each link even when sorted by contact priority.
pub(crate) async fn guardian_invitations(
    req: &Request<'_>,
    auth: &crate::auth::Auth,
    guardians: &[GuardianInput],
    enrolled: &db::students::Enrolled,
    origin: &crate::school_host::WebOrigin,
    now_ms: u64,
) -> Result<Vec<crate::people::Sent>, crate::http::Problem> {
    let slots: Vec<_> = guardians.iter().enumerate().filter(|(_, guardian)| !guardian.is_blank()).collect();
    let mut sent = Vec::new();
    for link in &enrolled.links {
        let Some((index, guardian)) = link.input_index.and_then(|index| slots.get(index)).copied() else {
            continue;
        };
        if !guardian.send_invitation {
            continue;
        }
        let input = crate::people::InviteInput {
            person_id: link.person_id, role: domain::Role::Guardian, grants: Vec::new(), starts_on: None, ends_on: None,
        };
        let invitation = crate::people::invite(req, &input, origin, now_ms).await.map_err(|error| {
            if let Some((_, key)) = crate::people::invite_error_message(&error) {
                let tr = crate::page::translator_for_actor(&req.actor);
                let mut problem = crate::http::Problem::new(crate::http::ProblemCode::ValidationFailed, auth.surface, tr);
                problem.errors.insert(guardian_path(index, "email"), tr.t(key));
                problem
            } else {
                auth.internal(error)
            }
        })?;
        sent.push(invitation);
    }
    Ok(sent)
}
