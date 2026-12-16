//! Students (feature 002; data-model.md Student): enrolment with guardians in one statement, the
//! duplicate and shared-phone pre-checks, the record query, identity corrections and the
//! "search before you add" lookup.
//!
//! The rules live in `domain::students`; this module runs them against the database inside the
//! request's transaction and writes the audit trail with the change. Nothing is hard-deleted: a
//! mistake is a new row, and the history of status and links stays (constitution IV).
//!
//! **Enrolment** ([`enrol`]) first looks (a student of the same date of birth and a similar name,
//! a number already registered to another guardian, a school ID already taken) and answers
//! [`EnrolError::Conflict`] before anything is written; the caller resubmits with the matching
//! [`Confirmations`]. The inserts are then one `WITH` statement: persons, student, guardians,
//! numbers, links, the first status row and the reviewed duplicate pairs, so the enrolment commits
//! or rolls back as one.
//!
//! No phone number is ever read here. The numbers written are those the caller was allowed to type
//! (`contact_visibility`); they are audited as their last four digits.

use chrono::{DateTime, NaiveDate, Utc};
use domain::students::{self, ContactLanguage, Sex, StudentStatus};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, actions, audit, audit_many, redact_number, validate_many};
use crate::context::Actor;
use crate::guardians::{
    DeskVerification, GuardianSource, LinkSettings, PhoneMatch, Resolved, like_pattern,
};
use crate::{Error, Result};

/// The reason written on the first status row and on the links of an enrolment.
pub const REASON_ENROLMENT: &str = "enrolment";
/// The fixed reason of a pair confirmed as two people at enrolment (shown localised).
pub const REASON_CONFIRMED_DISTINCT_AT_ENROLMENT: &str = "confirmed_distinct_at_enrolment";

/// The school-local date of the request: the date every "today" of a rule is computed from.
pub async fn school_today(tx: &impl GenericClient, timezone: &str) -> Result<NaiveDate> {
    let rows = tx
        .query_typed(
            "SELECT (now() AT TIME ZONE $1)::date",
            &[(&timezone, Type::TEXT)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

// ---------------------------------------------------------------------------------------------
// Duplicates (research R7)

/// Another student that may be the same person: the same date of birth and the same name key, or
/// a similar one (`similarity >= 0.6`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentMatch {
    pub student_id: Uuid,
    pub person_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub status: StudentStatus,
    pub date_of_birth: NaiveDate,
    /// `name_dob` (the same name) or `similar_name_dob`.
    pub basis: &'static str,
}

/// The students of the school with `date_of_birth` and a name equal or similar to `key`
/// (`domain::students::duplicate_name_key`). The date of birth narrows the set to a handful, so no
/// index on the name is needed. Pairs already reviewed with `except` are left out.
pub async fn find_duplicates(
    tx: &impl GenericClient,
    key: &str,
    date_of_birth: NaiveDate,
    except: Option<Uuid>,
) -> Result<Vec<StudentMatch>> {
    let rows = tx
        .query_typed(
            "SELECT s.id, s.school_number, p.name_ar, p.name_latin, s.status::text, s.date_of_birth, p.name_search = $1, s.person_id \
               FROM public.students s \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.date_of_birth = $2 \
                AND ($3::uuid IS NULL OR s.id <> $3) \
                AND (p.name_search = $1 OR similarity(p.name_search, $1) >= 0.6) \
                AND ($3::uuid IS NULL OR NOT EXISTS ( \
                        SELECT 1 FROM public.duplicate_candidates d \
                         WHERE d.school_id = s.school_id \
                           AND d.student_a_id = least(s.id, $3) AND d.student_b_id = greatest(s.id, $3))) \
              ORDER BY (p.name_search = $1) DESC, s.school_number, s.id \
              LIMIT 20",
            &[(&key, Type::TEXT), (&date_of_birth, Type::DATE), (&except, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let status: String = r.try_get(4)?;
            let exact: bool = r.try_get(6)?;
            Ok(StudentMatch {
                student_id: r.try_get(0)?,
                person_id: r.try_get(7)?,
                school_number: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                status: StudentStatus::parse(&status)
                    .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
                date_of_birth: r.try_get(5)?,
                basis: if exact {
                    "name_dob"
                } else {
                    "similar_name_dob"
                },
            })
        })
        .collect()
}

/// A student as "search before you add" lists them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentBrief {
    pub student_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub status: StudentStatus,
    /// The words of the status and of "re-enrol" agree with it (FR-002).
    pub sex: Sex,
    pub date_of_birth: NaiveDate,
}

/// Students (archived ones included, so a returning student is found) whose name contains `q`
/// after normalising both with `crates/arabic`, or whose school ID is `q`. At most `limit`.
pub async fn search_brief(
    tx: &impl GenericClient,
    q: &str,
    limit: i64,
) -> Result<Vec<StudentBrief>> {
    let key = arabic::normalise(q);
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = like_pattern(&key);
    let rows = tx
        .query_typed(
            "SELECT s.id, s.school_number, p.name_ar, p.name_latin, s.status::text, s.date_of_birth, s.sex::text \
               FROM public.students s \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) \
                AND (p.name_search LIKE $1 OR s.school_number = $2) \
              ORDER BY (s.status IN ('withdrawn', 'graduated')), p.name_search, s.id \
              LIMIT $3",
            &[(&pattern, Type::TEXT), (&key, Type::TEXT), (&limit, Type::INT8)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let status: String = r.try_get(4)?;
            let sex: String = r.try_get(6)?;
            Ok(StudentBrief {
                student_id: r.try_get(0)?,
                school_number: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                status: StudentStatus::parse(&status)
                    .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
                sex: Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))?,
                date_of_birth: r.try_get(5)?,
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Enrolment

/// What the caller confirmed after a conflict (`Confirmations`).
#[derive(Clone, Debug, Default)]
pub struct Confirmations {
    /// Existing students the office confirms are different people.
    pub distinct_from: Vec<Uuid>,
    /// The form's single box: every match found now is a different person.
    pub all_distinct: bool,
    /// The office accepts a number that is also registered to another guardian.
    pub shared_phone: bool,
}

/// The advisory findings of an enrolment that the caller has not confirmed (`needs` and
/// `matches` of the 409).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings {
    pub duplicates: Vec<StudentMatch>,
    pub phones: Vec<PhoneMatch>,
}

impl Confirmations {
    /// Whether the office confirmed that the student `id` is a different person.
    pub fn is_distinct(&self, id: Uuid) -> bool {
        self.all_distinct || self.distinct_from.contains(&id)
    }
}

impl Findings {
    pub fn is_empty(&self) -> bool {
        self.duplicates.is_empty() && self.phones.is_empty()
    }

    /// The `confirmations` fields the client must set.
    pub fn needs(&self) -> Vec<&'static str> {
        let mut needs = Vec::new();
        if !self.duplicates.is_empty() {
            needs.push("distinct_from");
        }
        if !self.phones.is_empty() {
            needs.push("shared_phone");
        }
        needs
    }
}

/// The student to create.
#[derive(Clone, Debug)]
pub struct NewStudent<'a> {
    pub name_ar: Option<&'a str>,
    pub name_latin: Option<&'a str>,
    /// Checked and digit-folded (`domain::students::check_school_number`); `None` generates one.
    pub school_number: Option<&'a str>,
    pub sex: Sex,
    pub date_of_birth: NaiveDate,
    pub adult_learner: bool,
    /// `applicant` or `enrolled`.
    pub status: StudentStatus,
    /// The date of the first status row (not in the future).
    pub enrolled_on: NaiveDate,
}

/// A guardian to create or link at enrolment.
#[derive(Clone, Debug)]
pub struct NewGuardian<'a> {
    pub source: GuardianSource<'a>,
    pub link: LinkSettings,
    pub starts_on: NaiveDate,
    /// Verified at the desk: stamps the guardian's identity and the link, and the number when one
    /// is registered with it.
    pub verification: Option<DeskVerification>,
}

/// One link written by [`enrol`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrolledLink {
    pub link_id: Uuid,
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub new_guardian: bool,
}

/// What [`enrol`] wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enrolled {
    pub student_id: Uuid,
    pub person_id: Uuid,
    pub school_number: String,
    pub links: Vec<EnrolledLink>,
    /// Advisory codes for `StudentDetail.warnings`: `email_in_use`, `phone_unchanged`.
    pub warnings: Vec<&'static str>,
}

/// Why an enrolment wrote nothing.
#[derive(Debug)]
pub enum EnrolError {
    /// Advisory findings that need a confirmation (409).
    Conflict(Findings),
    /// The school ID is used by another student (`school_number_taken`).
    SchoolNumberTaken,
    /// An enrolled minor needs a guardian (`guardian_required`).
    GuardianRequired,
    /// A guardian or person that does not exist in this school.
    NoSuchGuardian,
    NoSuchPerson,
    /// The same guardian twice in one enrolment.
    GuardianTwice,
    Db(Error),
}

impl From<Error> for EnrolError {
    fn from(e: Error) -> Self {
        EnrolError::Db(e)
    }
}

impl From<tokio_postgres::Error> for EnrolError {
    fn from(e: tokio_postgres::Error) -> Self {
        EnrolError::Db(Error::Postgres(e))
    }
}

/// Whether a database error is the school-ID unique constraint (two enrolments racing).
pub fn is_school_number_conflict(e: &tokio_postgres::Error) -> bool {
    e.as_db_error().is_some_and(|d| {
        d.code() == &tokio_postgres::error::SqlState::UNIQUE_VIOLATION
            && d.constraint().is_some_and(|c| c.contains("school_number"))
    })
}

fn opt_doc(v: &Option<DeskVerification>) -> Option<String> {
    v.as_ref().map(|d| d.document.as_str().to_string())
}

/// Creates a student with their guardians, in the request's transaction.
///
/// Order of events: the rules that need no query (guardian required), then the queries that can
/// refuse (school ID, duplicates, shared numbers), then the one `WITH` statement, then the audit.
/// An adult learner gets their own guardian row and a `self` link first (research R12), payer,
/// receiving attendance and priority 1.
pub async fn enrol(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    student: &NewStudent<'_>,
    guardians: &[NewGuardian<'_>],
    confirmations: &Confirmations,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Enrolled, EnrolError> {
    let school_id = actor.school_id;
    let actor_membership = actor.membership_id;
    let adult = student.adult_learner;
    if students::guardian_required(student.status, adult, guardians.len()) {
        return Err(EnrolError::GuardianRequired);
    }

    // Collect every lookup input so school ID, duplicates, existing guardians/persons, emails and
    // shared phones are checked in one precheck statement (plan.md Performance Goals: enrol = 6).
    let key = students::duplicate_name_key(student.name_ar, student.name_latin);
    let mut existing_guardian_ids: Vec<Uuid> = Vec::new();
    let mut existing_person_ids: Vec<Uuid> = Vec::new();
    let mut new_emails: Vec<String> = Vec::new();
    let mut candidate_phones: Vec<String> = Vec::new();
    for slot in guardians {
        match &slot.source {
            GuardianSource::Existing { guardian_id } => existing_guardian_ids.push(*guardian_id),
            GuardianSource::Person {
                person_id,
                phone_e164,
                ..
            } => {
                existing_person_ids.push(*person_id);
                if let Some(p) = phone_e164 {
                    candidate_phones.push((*p).to_string());
                }
            }
            GuardianSource::New {
                email, phone_e164, ..
            } => {
                if let Some(e) = email.map(str::trim).filter(|v| !v.is_empty()) {
                    new_emails.push(e.to_lowercase());
                }
                if let Some(p) = phone_e164 {
                    candidate_phones.push((*p).to_string());
                }
            }
        }
    }

    let pre = tx
        .query_typed(
            "SELECT \
                ($1::text IS NOT NULL AND EXISTS ( \
                    SELECT 1 FROM public.students WHERE school_id = (SELECT app.current_school_id()) AND school_number = $1)), \
                coalesce(( \
                    SELECT jsonb_agg(jsonb_build_object( \
                        'student_id', s.id, 'person_id', s.person_id, 'school_number', s.school_number, \
                        'name_ar', p.name_ar, 'name_latin', p.name_latin, 'status', s.status::text, \
                        'date_of_birth', s.date_of_birth, 'exact', (p.name_search = $2) \
                    ) ORDER BY (p.name_search = $2) DESC, s.school_number, s.id) \
                    FROM ( \
                        SELECT s.id, s.person_id, s.school_number, p.name_ar, p.name_latin, s.status, s.date_of_birth, p.name_search \
                          FROM public.students s \
                          JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
                         WHERE s.school_id = (SELECT app.current_school_id()) AND s.date_of_birth = $3 \
                           AND (p.name_search = $2 OR similarity(p.name_search, $2) >= 0.6) \
                         ORDER BY (p.name_search = $2) DESC, s.school_number, s.id \
                         LIMIT 20 \
                    ) s JOIN public.persons p ON p.id = s.person_id \
                ), '[]'::jsonb), \
                coalesce(( \
                    SELECT jsonb_agg(jsonb_build_object( \
                        'guardian_id', g.id, 'person_id', g.person_id, 'lang', g.contact_language::text, \
                        'name_ar', p.name_ar, 'name_latin', p.name_latin \
                    )) \
                    FROM public.guardians g \
                    JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                    WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = ANY($4::uuid[]) \
                ), '[]'::jsonb), \
                coalesce(( \
                    SELECT jsonb_agg(jsonb_build_object( \
                        'person_id', p.id, 'name_ar', p.name_ar, 'name_latin', p.name_latin, \
                        'guardian_id', g.id, 'lang', g.contact_language::text, \
                        'has_number', EXISTS ( \
                            SELECT 1 FROM public.contact_numbers n \
                             WHERE n.school_id = p.school_id AND n.person_id = p.id AND n.ends_on IS NULL) \
                    )) \
                    FROM public.persons p \
                    LEFT JOIN public.guardians g ON g.school_id = p.school_id AND g.person_id = p.id \
                    WHERE p.school_id = (SELECT app.current_school_id()) AND p.id = ANY($5::uuid[]) AND p.archived_at IS NULL \
                ), '[]'::jsonb), \
                coalesce(( \
                    SELECT array_agg(lower(p.email::text)) \
                    FROM public.persons p \
                    WHERE p.school_id = (SELECT app.current_school_id()) AND lower(p.email::text) = ANY($6::text[]) \
                ), ARRAY[]::text[]), \
                CASE WHEN $8 THEN '[]'::jsonb ELSE coalesce(( \
                    SELECT jsonb_agg(jsonb_build_object( \
                        'number_e164', n.number_e164, 'guardian_id', g.id, 'person_id', g.person_id, \
                        'name_ar', p.name_ar, 'name_latin', p.name_latin, 'identity_verified', (g.identity_verified_at IS NOT NULL) \
                    ) ORDER BY p.name_search, g.id) \
                    FROM public.contact_numbers n \
                    JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id \
                    JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                    WHERE n.school_id = (SELECT app.current_school_id()) AND n.number_e164 = ANY($7::text[]) AND n.ends_on IS NULL \
                ), '[]'::jsonb) END",
            &[
                (&student.school_number, Type::TEXT),
                (&key, Type::TEXT),
                (&student.date_of_birth, Type::DATE),
                (&existing_guardian_ids, Type::UUID_ARRAY),
                (&existing_person_ids, Type::UUID_ARRAY),
                (&new_emails, Type::TEXT_ARRAY),
                (&candidate_phones, Type::TEXT_ARRAY),
                (&confirmations.shared_phone, Type::BOOL),
            ],
        )
        .await?;
    let pre = &pre[0];
    if pre.try_get::<_, bool>(0)? {
        return Err(EnrolError::SchoolNumberTaken);
    }

    let existing_guardians_val: Value = pre.try_get(2)?;
    let existing_people_val: Value = pre.try_get(3)?;
    let mut taken_emails: Vec<String> = pre.try_get(4)?;
    let phone_matches_val: Value = pre.try_get(5)?;

    let mut warnings: Vec<&'static str> = Vec::new();
    let mut resolved: Vec<Resolved> = Vec::with_capacity(guardians.len());
    let mut person_has_number: Vec<bool> = Vec::with_capacity(guardians.len());
    for slot in guardians {
        match &slot.source {
            GuardianSource::Existing { guardian_id } => {
                let Some(item) = existing_guardians_val.as_array().and_then(|arr| {
                    arr.iter()
                        .find(|v| opt_uuid(v, "guardian_id") == Some(*guardian_id))
                }) else {
                    return Err(EnrolError::NoSuchGuardian);
                };
                if resolved.iter().any(|x| x.guardian_id == *guardian_id) {
                    return Err(EnrolError::GuardianTwice);
                }
                resolved.push(Resolved {
                    guardian_id: *guardian_id,
                    person_id: req_uuid(item, "person_id")?,
                    new_guardian: false,
                    new_person: false,
                    contact_language: opt_str(item, "lang")
                        .as_deref()
                        .and_then(ContactLanguage::parse)
                        .unwrap_or(ContactLanguage::Ar),
                    name_ar: opt_str(item, "name_ar"),
                    name_latin: opt_str(item, "name_latin"),
                    email: None,
                    email_dropped: false,
                    phone_e164: None,
                });
                person_has_number.push(false);
            }
            GuardianSource::Person {
                person_id,
                contact_language,
                phone_e164,
            } => {
                let Some(item) = existing_people_val.as_array().and_then(|arr| {
                    arr.iter()
                        .find(|v| opt_uuid(v, "person_id") == Some(*person_id))
                }) else {
                    return Err(EnrolError::NoSuchPerson);
                };
                let existing_g = opt_uuid(item, "guardian_id");
                let guardian_id = existing_g.unwrap_or_else(&mut *new_id);
                if resolved.iter().any(|x| x.guardian_id == guardian_id) {
                    return Err(EnrolError::GuardianTwice);
                }
                let language = opt_str(item, "lang")
                    .as_deref()
                    .and_then(ContactLanguage::parse)
                    .unwrap_or(*contact_language);
                resolved.push(Resolved {
                    guardian_id,
                    person_id: *person_id,
                    new_guardian: existing_g.is_none(),
                    new_person: false,
                    contact_language: language,
                    name_ar: opt_str(item, "name_ar"),
                    name_latin: opt_str(item, "name_latin"),
                    email: None,
                    email_dropped: false,
                    phone_e164: phone_e164.map(str::to_string),
                });
                person_has_number.push(
                    item.get("has_number")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                );
            }
            GuardianSource::New {
                name_ar,
                name_latin,
                email,
                contact_language,
                phone_e164,
            } => {
                let mut email_val = email
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_lowercase);
                let mut dropped = false;
                if let Some(addr) = &email_val {
                    if taken_emails.contains(addr) {
                        email_val = None;
                        dropped = true;
                    } else {
                        taken_emails.push(addr.clone());
                    }
                }
                if dropped && !warnings.contains(&"email_in_use") {
                    warnings.push("email_in_use");
                }
                resolved.push(Resolved {
                    guardian_id: new_id(),
                    person_id: new_id(),
                    new_guardian: true,
                    new_person: true,
                    contact_language: *contact_language,
                    name_ar: name_ar
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string),
                    name_latin: name_latin
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                        .map(str::to_string),
                    email: email_val,
                    email_dropped: dropped,
                    phone_e164: phone_e164.map(str::to_string),
                });
                person_has_number.push(false);
            }
        }
    }

    let dup_val: Value = pre.try_get(1)?;
    let mut matched_all: Vec<StudentMatch> = Vec::new();
    for item in dup_val.as_array().into_iter().flatten() {
        let status_s = opt_str(item, "status").unwrap_or_default();
        matched_all.push(StudentMatch {
            student_id: req_uuid(item, "student_id")?,
            person_id: req_uuid(item, "person_id")?,
            school_number: opt_str(item, "school_number").unwrap_or_default(),
            name_ar: opt_str(item, "name_ar"),
            name_latin: opt_str(item, "name_latin"),
            status: StudentStatus::parse(&status_s)
                .ok_or_else(|| Error::Data(format!("unknown status `{status_s}`")))?,
            date_of_birth: req_date(item, "date_of_birth")?,
            basis: if item.get("exact").and_then(Value::as_bool) == Some(true) {
                "name_dob"
            } else {
                "similar_name_dob"
            },
        });
    }
    let mut findings = Findings {
        duplicates: matched_all.clone(),
        ..Findings::default()
    };
    findings
        .duplicates
        .retain(|m| !confirmations.is_distinct(m.student_id));

    let mut numbers: Vec<(Uuid, Uuid, String, Option<String>)> = Vec::new(); // id, person, number, document
    for ((slot, r), has_current) in guardians.iter().zip(&resolved).zip(person_has_number) {
        let Some(number) = r.phone_e164.as_deref() else {
            continue;
        };
        if !r.new_person && has_current {
            if !warnings.contains(&"phone_unchanged") {
                warnings.push("phone_unchanged");
            }
            continue;
        }
        if !confirmations.shared_phone {
            for item in phone_matches_val.as_array().into_iter().flatten() {
                if opt_str(item, "number_e164").as_deref() != Some(number) {
                    continue;
                }
                let gid = req_uuid(item, "guardian_id")?;
                let pid = req_uuid(item, "person_id")?;
                if pid == r.person_id || findings.phones.iter().any(|p| p.guardian_id == gid) {
                    continue;
                }
                findings.phones.push(PhoneMatch {
                    guardian_id: gid,
                    person_id: pid,
                    identity_verified: item
                        .get("identity_verified")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    name_ar: opt_str(item, "name_ar"),
                    name_latin: opt_str(item, "name_latin"),
                });
            }
        }
        numbers.push((
            new_id(),
            r.person_id,
            number.to_string(),
            opt_doc(&slot.verification),
        ));
    }
    if !findings.is_empty() {
        return Err(EnrolError::Conflict(findings));
    }

    let student_id = new_id();
    let student_person = new_id();

    // Persons: the student, then the guardians that are new people.
    let mut p_ids = vec![student_person];
    let mut p_ar = vec![student.name_ar.map(str::to_string)];
    let mut p_latin = vec![student.name_latin.map(str::to_string)];
    let mut p_search = vec![key.clone()];
    let mut p_email: Vec<Option<String>> = vec![None];
    // Guardians: the new guardian rows.
    let mut g_ids: Vec<Uuid> = Vec::new();
    let mut g_people: Vec<Uuid> = Vec::new();
    let mut g_lang: Vec<String> = Vec::new();
    let mut g_doc: Vec<Option<String>> = Vec::new();
    // Links: the adult learner's own first.
    let mut l_ids: Vec<Uuid> = Vec::new();
    let mut l_guardians: Vec<Uuid> = Vec::new();
    let mut l_rel: Vec<String> = Vec::new();
    let mut l_prio: Vec<i16> = Vec::new();
    let mut l_att: Vec<bool> = Vec::new();
    let mut l_charges: Vec<bool> = Vec::new();
    let mut l_payer: Vec<bool> = Vec::new();
    let mut l_starts: Vec<NaiveDate> = Vec::new();
    let mut l_doc: Vec<Option<String>> = Vec::new();

    let mut links_out: Vec<EnrolledLink> = Vec::new();
    // The order of the links: by the priority asked for (then the order given), the learner's own first.
    let mut order: Vec<usize> = (0..guardians.len()).collect();
    order.sort_by_key(|i| (guardians[*i].link.priority.unwrap_or(i16::MAX), *i));

    if adult {
        let own_guardian = new_id();
        g_ids.push(own_guardian);
        g_people.push(student_person);
        g_lang.push(ContactLanguage::Ar.as_str().to_string());
        g_doc.push(None);
        let link_id = new_id();
        l_ids.push(link_id);
        l_guardians.push(own_guardian);
        l_rel.push("self".to_string());
        l_prio.push(1);
        l_att.push(true);
        l_charges.push(true);
        l_payer.push(true);
        l_starts.push(student.enrolled_on);
        l_doc.push(None);
        links_out.push(EnrolledLink {
            link_id,
            guardian_id: own_guardian,
            person_id: student_person,
            new_guardian: true,
        });
    }
    for i in order {
        let slot = &guardians[i];
        let r = &resolved[i];
        if r.new_person {
            p_ids.push(r.person_id);
            p_ar.push(r.name_ar.clone());
            p_latin.push(r.name_latin.clone());
            p_search.push(crate::persons::name_search(
                r.name_ar.as_deref(),
                r.name_latin.as_deref(),
            ));
            p_email.push(r.email.clone());
        }
        if r.new_guardian {
            g_ids.push(r.guardian_id);
            g_people.push(r.person_id);
            g_lang.push(r.contact_language.as_str().to_string());
            g_doc.push(opt_doc(&slot.verification));
        }
        let link_id = new_id();
        l_ids.push(link_id);
        l_guardians.push(r.guardian_id);
        l_rel.push(slot.link.relationship.as_str().to_string());
        l_prio.push(i16::try_from(l_ids.len()).unwrap_or(i16::MAX));
        l_att.push(slot.link.receives_attendance);
        l_charges.push(slot.link.can_see_charges);
        l_payer.push(slot.link.is_payer);
        l_starts.push(slot.starts_on);
        l_doc.push(opt_doc(&slot.verification));
        links_out.push(EnrolledLink {
            link_id,
            guardian_id: r.guardian_id,
            person_id: r.person_id,
            new_guardian: r.new_guardian,
        });
    }
    // Guardians that already existed and are verified now: stamp their identity once, below.
    let stamp_existing: Vec<(Uuid, String)> = guardians
        .iter()
        .zip(&resolved)
        .filter(|(_, r)| !r.new_guardian)
        .filter_map(|(slot, r)| {
            slot.verification
                .map(|v| (r.guardian_id, v.document.as_str().to_string()))
        })
        .collect();

    // The reviewed pairs: one `distinct` row per confirmed match.
    let mut d_ids: Vec<Uuid> = Vec::new();
    let mut d_a: Vec<Uuid> = Vec::new();
    let mut d_b: Vec<Uuid> = Vec::new();
    let mut d_basis: Vec<String> = Vec::new();
    for m in &matched_all {
        if confirmations.is_distinct(m.student_id) {
            let (a, b) = students::ordered_pair(student_id, m.student_id);
            d_ids.push(new_id());
            d_a.push(a);
            d_b.push(b);
            d_basis.push(m.basis.to_string());
        }
    }

    let n_ids: Vec<Uuid> = numbers.iter().map(|n| n.0).collect();
    let n_people: Vec<Uuid> = numbers.iter().map(|n| n.1).collect();
    let n_numbers: Vec<String> = numbers.iter().map(|n| n.2.clone()).collect();
    let n_docs: Vec<Option<String>> = numbers.iter().map(|n| n.3.clone()).collect();
    let status_row = new_id();
    let sex = student.sex.as_str();
    let status = student.status.as_str();

    // Prepare and validate all audit events before running the single insert+audit CTE.
    let mut events: Vec<AuditEvent> = Vec::new();
    events.push(
        AuditEvent::new(actions::STUDENT_CREATED, "student", student_id)
            .change(
                "school_number",
                Value::Null,
                json!(student.school_number.unwrap_or("")),
            )
            .change("status", Value::Null, json!(status))
            .change("adult_learner", Value::Null, json!(adult)),
    );
    for (i, g) in g_ids.iter().enumerate() {
        let is_own = adult && i == 0;
        let r = resolved.iter().find(|r| r.guardian_id == *g);
        let mut e = AuditEvent::new(actions::GUARDIAN_CREATED, "guardian", *g)
            .change("contact_language", Value::Null, json!(g_lang[i]))
            .change("student_id", Value::Null, json!(student_id.to_string()));
        if let Some(r) = r {
            e = e.change("has_email", Value::Null, json!(r.email.is_some()));
        } else if is_own {
            e = e.change("self", Value::Null, json!(true));
        }
        events.push(e);
        if g_doc[i].is_some() {
            events.push(
                AuditEvent::new(actions::GUARDIAN_VERIFIED, "guardian", *g).change(
                    "document",
                    Value::Null,
                    json!(g_doc[i]),
                ),
            );
        }
    }
    for (i, l) in l_ids.iter().enumerate() {
        events.push(
            AuditEvent::new(actions::GUARDIAN_LINK_CREATED, "guardian_link", *l)
                .change("student_id", Value::Null, json!(student_id.to_string()))
                .change(
                    "guardian_id",
                    Value::Null,
                    json!(l_guardians[i].to_string()),
                )
                .change("relationship", Value::Null, json!(l_rel[i]))
                .change("priority", Value::Null, json!(l_prio[i]))
                .change("receives_attendance", Value::Null, json!(l_att[i]))
                .change("can_see_charges", Value::Null, json!(l_charges[i]))
                .change("is_payer", Value::Null, json!(l_payer[i]))
                .change("starts_on", Value::Null, json!(l_starts[i].to_string())),
        );
    }
    for (i, n) in n_ids.iter().enumerate() {
        events.push(
            AuditEvent::new(actions::CONTACT_NUMBER_ADDED, "contact_number", *n).change(
                "number",
                Value::Null,
                json!(redact_number(&n_numbers[i])),
            ),
        );
    }
    for (i, d) in d_ids.iter().enumerate() {
        events.push(
            AuditEvent::new(actions::DUPLICATE_RESOLVED, "duplicate_candidate", *d)
                .reason(REASON_CONFIRMED_DISTINCT_AT_ENROLMENT)
                .change("status", Value::Null, json!("distinct"))
                .change("student_a_id", Value::Null, json!(d_a[i].to_string()))
                .change("student_b_id", Value::Null, json!(d_b[i].to_string())),
        );
    }
    validate_many(&events)?;

    let se_ids: Vec<Uuid> = stamp_existing.iter().map(|(id, _)| *id).collect();
    let se_docs: Vec<&str> = stamp_existing.iter().map(|(_, doc)| doc.as_str()).collect();
    let a_actions: Vec<&str> = events.iter().map(|e| e.action.as_str()).collect();
    let a_types: Vec<&str> = events.iter().map(|e| e.entity_type.as_str()).collect();
    let a_ids: Vec<Uuid> = events.iter().map(|e| e.entity_id).collect();
    let a_reasons: Vec<Option<&str>> = events.iter().map(|e| e.reason.as_deref()).collect();
    let a_changes: Vec<&Value> = events.iter().map(|e| &e.changes).collect();

    let inserted = tx
        .query_typed(
            "WITH \
             school_no AS ( \
               SELECT coalesce($9::text, app.next_school_number($1)) AS n), \
             persons_in AS ( \
               INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, email) \
               SELECT p.id, $1, p.name_ar, p.name_latin, p.name_search, p.email::citext \
                 FROM unnest($2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[]) AS p(id, name_ar, name_latin, name_search, email) \
               RETURNING id), \
             student_in AS ( \
               INSERT INTO public.students (id, school_id, person_id, school_number, sex, date_of_birth, adult_learner, status, status_since, created_by) \
               SELECT $7, $1, $8, (SELECT n FROM school_no), $10::text::sex_kind, $11, $12, $13::text::student_status, $14, $15 \
               RETURNING id), \
             guardians_in AS ( \
               INSERT INTO public.guardians (id, school_id, person_id, contact_language, identity_verified_at, identity_verified_by, \
                                             identity_verification_document, created_by) \
               SELECT g.id, $1, g.person_id, g.lang::text::contact_language, \
                      CASE WHEN g.doc IS NULL THEN NULL ELSE now() END, CASE WHEN g.doc IS NULL THEN NULL ELSE $15 END, \
                      g.doc::text::verification_document, $15 \
                 FROM unnest($16::uuid[], $17::uuid[], $18::text[], $19::text[]) AS g(id, person_id, lang, doc) \
               RETURNING id), \
             stamped_existing AS ( \
               UPDATE public.guardians g \
                  SET identity_verified_at = now(), identity_verified_by = $15, \
                      identity_verification_document = s.doc::text::verification_document \
                 FROM unnest($40::uuid[], $41::text[]) AS s(id, doc) \
                WHERE g.id = s.id AND g.identity_verified_at IS NULL \
                RETURNING g.id, s.doc), \
             numbers_in AS ( \
               INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, verified_at, verified_by, \
                                                   verification_document, created_by) \
               SELECT n.id, $1, n.person_id, n.number, $14, CASE WHEN n.doc IS NULL THEN NULL ELSE now() END, \
                      CASE WHEN n.doc IS NULL THEN NULL ELSE $15 END, n.doc::text::verification_document, $15 \
                 FROM unnest($20::uuid[], $21::uuid[], $22::text[], $23::text[]) AS n(id, person_id, number, doc) \
               RETURNING id), \
             links_in AS ( \
               INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                                                  can_see_charges, is_payer, starts_on, reason, verified_at, verified_by, \
                                                  verification_document, created_by) \
               SELECT l.id, $1, l.guardian_id, $7, l.relationship::text::guardian_relationship, l.priority, l.att, l.charges, l.payer, \
                      l.starts_on, $24, CASE WHEN l.doc IS NULL THEN NULL ELSE now() END, CASE WHEN l.doc IS NULL THEN NULL ELSE $15 END, \
                      l.doc::text::verification_document, $15 \
                 FROM unnest($25::uuid[], $26::uuid[], $27::text[], $28::int2[], $29::bool[], $30::bool[], $31::bool[], $32::date[], $33::text[]) \
                      AS l(id, guardian_id, relationship, priority, att, charges, payer, starts_on, doc) \
               RETURNING id), \
             status_in AS ( \
               INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by) \
               VALUES ($34, $1, $7, NULL, $13::text::student_status, $14, $24, $15) \
               RETURNING id), \
             pairs_in AS ( \
               INSERT INTO public.duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
               SELECT d.id, $1, d.a, d.b, d.basis, 'enrolment', 'distinct', $35, $15 \
                 FROM unnest($36::uuid[], $37::uuid[], $38::uuid[], $39::text[]) AS d(id, a, b, basis) \
               RETURNING id), \
             audit_in AS ( \
               INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                                                action, entity_type, entity_id, reason, changes, request_id) \
               SELECT $1, 'user'::actor_kind, $42, $15, e.action, e.entity_type, e.entity_id, e.reason, \
                      CASE WHEN e.action = 'student.created' \
                           THEN jsonb_set(e.changes, '{school_number}', jsonb_build_array(NULL, to_jsonb((SELECT n FROM school_no)))) \
                           ELSE e.changes END, \
                      $43 \
                 FROM unnest($44::text[], $45::text[], $46::uuid[], $47::text[], $48::jsonb[]) \
                      AS e(action, entity_type, entity_id, reason, changes) \
               UNION ALL \
               SELECT $1, 'user'::actor_kind, $42, $15, 'guardian.verified', 'guardian', se.id, NULL, \
                      jsonb_build_object('document', jsonb_build_array(NULL, to_jsonb(se.doc))), $43 \
                 FROM stamped_existing se \
               RETURNING id) \
             SELECT (SELECT n FROM school_no), (SELECT count(*) FROM persons_in), (SELECT count(*) FROM student_in), \
                    (SELECT count(*) FROM guardians_in), (SELECT count(*) FROM numbers_in), (SELECT count(*) FROM links_in), \
                    (SELECT count(*) FROM status_in), (SELECT count(*) FROM pairs_in), (SELECT count(*) FROM audit_in)",
            &[
                (&school_id, Type::UUID),
                (&p_ids, Type::UUID_ARRAY),
                (&p_ar, Type::TEXT_ARRAY),
                (&p_latin, Type::TEXT_ARRAY),
                (&p_search, Type::TEXT_ARRAY),
                (&p_email, Type::TEXT_ARRAY),
                (&student_id, Type::UUID),
                (&student_person, Type::UUID),
                (&student.school_number, Type::TEXT),
                (&sex, Type::TEXT),
                (&student.date_of_birth, Type::DATE),
                (&adult, Type::BOOL),
                (&status, Type::TEXT),
                (&student.enrolled_on, Type::DATE),
                (&actor_membership, Type::UUID),
                (&g_ids, Type::UUID_ARRAY),
                (&g_people, Type::UUID_ARRAY),
                (&g_lang, Type::TEXT_ARRAY),
                (&g_doc, Type::TEXT_ARRAY),
                (&n_ids, Type::UUID_ARRAY),
                (&n_people, Type::UUID_ARRAY),
                (&n_numbers, Type::TEXT_ARRAY),
                (&n_docs, Type::TEXT_ARRAY),
                (&REASON_ENROLMENT, Type::TEXT),
                (&l_ids, Type::UUID_ARRAY),
                (&l_guardians, Type::UUID_ARRAY),
                (&l_rel, Type::TEXT_ARRAY),
                (&l_prio, Type::INT2_ARRAY),
                (&l_att, Type::BOOL_ARRAY),
                (&l_charges, Type::BOOL_ARRAY),
                (&l_payer, Type::BOOL_ARRAY),
                (&l_starts, Type::DATE_ARRAY),
                (&l_doc, Type::TEXT_ARRAY),
                (&status_row, Type::UUID),
                (&REASON_CONFIRMED_DISTINCT_AT_ENROLMENT, Type::TEXT),
                (&d_ids, Type::UUID_ARRAY),
                (&d_a, Type::UUID_ARRAY),
                (&d_b, Type::UUID_ARRAY),
                (&d_basis, Type::TEXT_ARRAY),
                (&se_ids, Type::UUID_ARRAY),
                (&se_docs, Type::TEXT_ARRAY),
                (&actor.account_id, Type::UUID),
                (&request_id, Type::UUID),
                (&a_actions, Type::TEXT_ARRAY),
                (&a_types, Type::TEXT_ARRAY),
                (&a_ids, Type::UUID_ARRAY),
                (&a_reasons, Type::TEXT_ARRAY),
                (&a_changes, Type::JSONB_ARRAY),
            ],
        )
        .await;
    if let Err(e) = &inserted
        && is_school_number_conflict(e)
    {
        return Err(EnrolError::SchoolNumberTaken);
    }
    let rows = inserted?;
    let school_number: String = rows[0].try_get(0)?;

    Ok(Enrolled {
        student_id,
        person_id: student_person,
        school_number,
        links: links_out,
        warnings,
    })
}

// ---------------------------------------------------------------------------------------------
// The record

/// The account state of a student's own sign-in (`AccountState`): the student's membership, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountState {
    pub membership_id: Uuid,
    /// `invited`, `active` or `ended`.
    pub status: String,
}

/// A student as the record shows them. The fields a role may not see (date of birth, sex) are
/// narrowed by the caller with `domain::policy`.
#[derive(Clone, Debug)]
pub struct Record {
    pub student_id: Uuid,
    pub person_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub sex: Sex,
    pub date_of_birth: NaiveDate,
    pub adult_learner: bool,
    pub status: StudentStatus,
    pub status_since: NaiveDate,
    pub created_at: DateTime<Utc>,
    pub account: Option<AccountState>,
    pub photo: Option<(Uuid, bool)>,
}

/// The student record with its current guardians, scheduled link changes and (for a teacher)
/// reach flag, loaded in one statement so `GET /students/{id}` stays within its statement budget.
#[derive(Clone, Debug)]
pub struct RecordBundle {
    pub record: Record,
    pub guardians: Vec<crate::relationships::GuardianLinkView>,
    pub scheduled: Vec<crate::relationships::ScheduledLinkChange>,
    pub teacher_in_reach: bool,
}

fn opt_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn req_uuid(v: &Value, key: &str) -> Result<Uuid> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| Error::Data(format!("missing uuid `{key}`")))
}

fn opt_uuid(v: &Value, key: &str) -> Option<Uuid> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
}

fn req_date(v: &Value, key: &str) -> Result<NaiveDate> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .ok_or_else(|| Error::Data(format!("missing date `{key}`")))
}

fn opt_date(v: &Value, key: &str) -> Option<NaiveDate> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

fn opt_ts(v: &Value, key: &str) -> Option<DateTime<Utc>> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Utc))
}

fn stamp_from_json(
    v: &Value,
    at: &str,
    doc: &str,
    ar: &str,
    lat: &str,
) -> Option<crate::relationships::DeskStamp> {
    Some(crate::relationships::DeskStamp {
        verified_at: opt_ts(v, at)?,
        document: opt_str(v, doc)?,
        verified_by_name_ar: opt_str(v, ar),
        verified_by_name_latin: opt_str(v, lat),
    })
}

/// Loads a student's record, current guardians (with `app.reveal_contact_number` for holders of
/// `contact_visibility`), scheduled link changes and teacher reach in one SQL statement.
pub async fn get_bundle(
    tx: &impl GenericClient,
    student_id: Uuid,
    on: NaiveDate,
    include_guardians: bool,
    include_scheduled: bool,
    check_reach: bool,
) -> Result<Option<RecordBundle>> {
    use crate::profile_photos::STUDENT_MEDIA_JOIN;
    let rows = tx
        .query_typed(
            &format!("SELECT s.id, s.person_id, s.school_number, p.name_ar, p.name_latin, s.sex::text, s.date_of_birth, \
                    s.adult_learner, s.status::text, s.status_since, s.created_at, m.id, m.status::text, \
                    CASE WHEN $3 THEN coalesce(( \
                        SELECT jsonb_agg(jsonb_build_object( \
                            'link_id', l.id, 'guardian_id', g.id, 'person_id', g.person_id, \
                            'name_ar', gp.name_ar, 'name_latin', gp.name_latin, 'relationship', l.relationship::text, \
                            'priority', l.priority, 'receives_attendance', l.receives_attendance, \
                            'can_see_charges', l.can_see_charges, 'is_payer', l.is_payer, 'starts_on', l.starts_on, \
                            'may_contact', c.may_contact, 'email', gp.email::text, 'language', g.contact_language::text, \
                            'number_id', n.contact_number_id, 'number_e164', n.number_e164, 'number_verified_at', n.verified_at, \
                            'link_verified_at', l.verified_at, 'link_doc', l.verification_document::text, \
                            'link_v_ar', lv.name_ar, 'link_v_lat', lv.name_latin, \
                            'id_verified_at', g.identity_verified_at, 'id_doc', g.identity_verification_document::text, \
                            'id_v_ar', gv.name_ar, 'id_v_lat', gv.name_latin \
                        ) ORDER BY l.priority, l.starts_on, l.id) \
                        FROM public.guardian_links l \
                        JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                        JOIN public.persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id \
                        CROSS JOIN LATERAL (SELECT \
                            (SELECT app.current_actor_kind()) = 'user' \
                            AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
                            AND 'contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])) \
                            AS may_contact) c \
                        LEFT JOIN LATERAL app.reveal_contact_number(g.person_id, $2) n ON true \
                        LEFT JOIN LATERAL (SELECT vp.name_ar, vp.name_latin FROM public.memberships vm \
                            JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
                            WHERE vm.school_id = l.school_id AND vm.id = l.verified_by) lv ON true \
                        LEFT JOIN LATERAL (SELECT vp.name_ar, vp.name_latin FROM public.memberships vm \
                            JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
                            WHERE vm.school_id = g.school_id AND vm.id = g.identity_verified_by) gv ON true \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id \
                          AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
                    ), '[]'::jsonb) ELSE '[]'::jsonb END, \
                    CASE WHEN $4 THEN coalesce(( \
                        SELECT jsonb_agg(jsonb_build_object( \
                            'guardian_id', l.guardian_id, 'student_id', l.student_id, \
                            'pending_starts_on', px.starts_on, 'pending_rel', px.relationship::text, \
                            'pending_prio', px.priority, 'pending_att', px.receives_attendance, \
                            'pending_charges', px.can_see_charges, 'pending_payer', px.is_payer, \
                            'cur_rel', l.relationship::text, 'cur_prio', l.priority, \
                            'cur_att', l.receives_attendance, 'cur_charges', l.can_see_charges, \
                            'cur_payer', l.is_payer, 'cur_ends_on', l.ends_on \
                        ) ORDER BY l.student_id, l.guardian_id) \
                        FROM public.guardian_links l \
                        LEFT JOIN LATERAL ( \
                            SELECT x.* FROM public.guardian_links x \
                            WHERE x.school_id = l.school_id AND x.guardian_id = l.guardian_id AND x.student_id = l.student_id \
                              AND x.starts_on > $2 AND (x.ends_on IS NULL OR x.ends_on > x.starts_on) \
                            ORDER BY x.starts_on, x.id LIMIT 1) px ON true \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id \
                          AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
                          AND (px.id IS NOT NULL OR l.ends_on IS NOT NULL) \
                    ), '[]'::jsonb) ELSE '[]'::jsonb END, \
                    ($5 AND EXISTS (SELECT 1 FROM app.student_ids_in_reach((SELECT app.current_membership_id()), $2) r WHERE r = s.id)), \
                    photo.revision, photo.sample \
               FROM public.students s \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
               LEFT JOIN LATERAL ( \
                    SELECT m.id, m.status FROM public.memberships m \
                     WHERE m.school_id = s.school_id AND m.person_id = s.person_id AND m.role = 'student' \
                     ORDER BY (m.status = 'ended'), m.created_at DESC LIMIT 1) m ON true \
               {STUDENT_MEDIA_JOIN} \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1"),
            &[
                (&student_id, Type::UUID),
                (&on, Type::DATE),
                (&include_guardians, Type::BOOL),
                (&include_scheduled, Type::BOOL),
                (&check_reach, Type::BOOL),
            ],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let sex: String = r.try_get(5)?;
    let status: String = r.try_get(8)?;
    let membership: Option<Uuid> = r.try_get(11)?;
    let record = Record {
        student_id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        school_number: r.try_get(2)?,
        name_ar: r.try_get(3)?,
        name_latin: r.try_get(4)?,
        sex: Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))?,
        date_of_birth: r.try_get(6)?,
        adult_learner: r.try_get(7)?,
        status: StudentStatus::parse(&status)
            .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
        status_since: r.try_get(9)?,
        created_at: r.try_get(10)?,
        account: match membership {
            Some(membership_id) => Some(AccountState {
                membership_id,
                status: r.try_get(12)?,
            }),
            None => None,
        },
        photo: crate::profile_photos::media_columns(r, 16, 17)?,
    };
    let guardians_val: Value = r.try_get(13)?;
    let mut guardians = Vec::new();
    for item in guardians_val.as_array().into_iter().flatten() {
        let may_contact = item.get("may_contact").and_then(Value::as_bool) == Some(true);
        let contact = if may_contact {
            let number = opt_uuid(item, "number_id").map(|contact_number_id| {
                crate::numbers::RevealedNumber {
                    contact_number_id,
                    number_e164: opt_str(item, "number_e164").unwrap_or_default(),
                    verified_at: opt_ts(item, "number_verified_at"),
                }
            });
            Some(crate::relationships::GuardianContact {
                number,
                email: opt_str(item, "email"),
                language: opt_str(item, "language").unwrap_or_else(|| "ar".into()),
            })
        } else {
            None
        };
        guardians.push(crate::relationships::GuardianLinkView {
            link_id: req_uuid(item, "link_id")?,
            guardian_id: req_uuid(item, "guardian_id")?,
            person_id: req_uuid(item, "person_id")?,
            name_ar: opt_str(item, "name_ar"),
            name_latin: opt_str(item, "name_latin"),
            relationship: opt_str(item, "relationship").unwrap_or_default(),
            priority: item.get("priority").and_then(Value::as_i64).unwrap_or(1) as i16,
            receives_attendance: item
                .get("receives_attendance")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            can_see_charges: item
                .get("can_see_charges")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            is_payer: item
                .get("is_payer")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            starts_on: req_date(item, "starts_on")?,
            link_verification: stamp_from_json(
                item,
                "link_verified_at",
                "link_doc",
                "link_v_ar",
                "link_v_lat",
            ),
            identity_verification: stamp_from_json(
                item,
                "id_verified_at",
                "id_doc",
                "id_v_ar",
                "id_v_lat",
            ),
            contact,
        });
    }
    let scheduled_val: Value = r.try_get(14)?;
    let mut scheduled = Vec::new();
    for item in scheduled_val.as_array().into_iter().flatten() {
        let guardian_id = req_uuid(item, "guardian_id")?;
        let sid = req_uuid(item, "student_id")?;
        if let Some(effective_on) = opt_date(item, "pending_starts_on") {
            let cur_rel = opt_str(item, "cur_rel").unwrap_or_default();
            let pending_rel = opt_str(item, "pending_rel").filter(|v| *v != cur_rel);
            let cur_prio = item.get("cur_prio").and_then(Value::as_i64).unwrap_or(1) as i16;
            let pending_prio = item
                .get("pending_prio")
                .and_then(Value::as_i64)
                .map(|v| v as i16)
                .filter(|v| *v != cur_prio);
            let cur_att = item
                .get("cur_att")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let pending_att = item
                .get("pending_att")
                .and_then(Value::as_bool)
                .filter(|v| *v != cur_att);
            let cur_charges = item
                .get("cur_charges")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let pending_charges = item
                .get("pending_charges")
                .and_then(Value::as_bool)
                .filter(|v| *v != cur_charges);
            let cur_payer = item
                .get("cur_payer")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let pending_payer = item
                .get("pending_payer")
                .and_then(Value::as_bool)
                .filter(|v| *v != cur_payer);
            scheduled.push(crate::relationships::ScheduledLinkChange {
                guardian_id,
                student_id: sid,
                effective_on,
                ends: false,
                relationship: pending_rel,
                priority: pending_prio,
                receives_attendance: pending_att,
                can_see_charges: pending_charges,
                is_payer: pending_payer,
            });
        } else if let Some(effective_on) = opt_date(item, "cur_ends_on") {
            scheduled.push(crate::relationships::ScheduledLinkChange {
                guardian_id,
                student_id: sid,
                effective_on,
                ends: true,
                relationship: None,
                priority: None,
                receives_attendance: None,
                can_see_charges: None,
                is_payer: None,
            });
        }
    }
    let teacher_in_reach: bool = r.try_get(15)?;
    Ok(Some(RecordBundle {
        record,
        guardians,
        scheduled,
        teacher_in_reach,
    }))
}

/// The student row with the person's names. `None` for an unknown id and for another school's
/// (row-level security), which the caller answers 404.
pub async fn get(tx: &impl GenericClient, student_id: Uuid) -> Result<Option<Record>> {
    use crate::profile_photos::STUDENT_MEDIA_JOIN;
    let rows = tx
        .query_typed(
            &format!("SELECT s.id, s.person_id, s.school_number, p.name_ar, p.name_latin, s.sex::text, s.date_of_birth, \
                    s.adult_learner, s.status::text, s.status_since, s.created_at, m.id, m.status::text, photo.revision, photo.sample \
               FROM public.students s \
               JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
               LEFT JOIN LATERAL ( \
                    SELECT m.id, m.status FROM public.memberships m \
                     WHERE m.school_id = s.school_id AND m.person_id = s.person_id AND m.role = 'student' \
                     ORDER BY (m.status = 'ended'), m.created_at DESC LIMIT 1) m ON true \
               {STUDENT_MEDIA_JOIN} \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1"),
            &[(&student_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let sex: String = r.try_get(5)?;
    let status: String = r.try_get(8)?;
    let membership: Option<Uuid> = r.try_get(11)?;
    Ok(Some(Record {
        student_id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        school_number: r.try_get(2)?,
        name_ar: r.try_get(3)?,
        name_latin: r.try_get(4)?,
        sex: Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))?,
        date_of_birth: r.try_get(6)?,
        adult_learner: r.try_get(7)?,
        status: StudentStatus::parse(&status)
            .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
        status_since: r.try_get(9)?,
        created_at: r.try_get(10)?,
        account: match membership {
            Some(membership_id) => Some(AccountState {
                membership_id,
                status: r.try_get(12)?,
            }),
            None => None,
        },
        photo: crate::profile_photos::media_columns(r, 13, 14)?,
    }))
}

// ---------------------------------------------------------------------------------------------
// Corrections

/// The fields of a correction. `None` leaves a field as it is; for the names, `Some(None)` clears
/// the Latin name (the name rule is checked on the result).
#[derive(Clone, Debug, Default)]
pub struct Changes {
    pub name_ar: Option<Option<String>>,
    pub name_latin: Option<Option<String>>,
    pub sex: Option<Sex>,
    pub date_of_birth: Option<NaiveDate>,
    /// Checked and digit-folded; an empty value is not a change.
    pub school_number: Option<String>,
    pub adult_learner: Option<bool>,
}

/// Why a correction was refused.
#[derive(Debug)]
pub enum UpdateError {
    NotFound,
    /// The name rule fails on the result.
    NameMissing,
    SchoolNumberTaken,
    /// A field other than a name changes and no reason of at least 3 characters was given.
    ReasonRequired,
    Db(Error),
}

impl From<Error> for UpdateError {
    fn from(e: Error) -> Self {
        UpdateError::Db(e)
    }
}

impl From<tokio_postgres::Error> for UpdateError {
    fn from(e: tokio_postgres::Error) -> Self {
        UpdateError::Db(Error::Postgres(e))
    }
}

/// What a correction changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updated {
    /// The fields that actually changed (`name_ar`, `name_latin`, `sex`, `date_of_birth`, ...).
    pub changed: Vec<&'static str>,
}

/// Corrects the identity fields of a student, in the request's transaction, and audits it
/// (`student.updated`, with the reason; the reason is required when a field other than a name
/// changes). Names go through `persons` so `name_search` stays in step. Setting `adult_learner`
/// gives the learner their own guardian and `self` link when they have none (research R12).
pub async fn update(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    student_id: Uuid,
    changes: &Changes,
    reason: Option<&str>,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Updated, UpdateError> {
    // Locked, so two corrections of one student do not interleave.
    let rows = tx
        .query_typed(
            "SELECT 1 FROM public.students WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    if rows.is_empty() {
        return Err(UpdateError::NotFound);
    }
    let Some(current) = get(tx, student_id).await? else {
        return Err(UpdateError::NotFound);
    };

    let mut event = AuditEvent::new(actions::STUDENT_UPDATED, "student", student_id);
    let mut changed: Vec<&'static str> = Vec::new();

    let new_ar = changes
        .name_ar
        .clone()
        .unwrap_or_else(|| current.name_ar.clone());
    let new_latin = changes
        .name_latin
        .clone()
        .unwrap_or_else(|| current.name_latin.clone());
    let (new_ar, new_latin) = students::check_name(new_ar.as_deref(), new_latin.as_deref())
        .map_err(|_| UpdateError::NameMissing)?;
    if new_ar != current.name_ar {
        changed.push("name_ar");
        event = event.change("name_ar", json!(current.name_ar), json!(new_ar));
    }
    if new_latin != current.name_latin {
        changed.push("name_latin");
        event = event.change("name_latin", json!(current.name_latin), json!(new_latin));
    }
    if let Some(sex) = changes.sex.filter(|s| *s != current.sex) {
        changed.push("sex");
        event = event.change("sex", json!(current.sex.as_str()), json!(sex.as_str()));
    }
    if let Some(dob) = changes
        .date_of_birth
        .filter(|d| *d != current.date_of_birth)
    {
        changed.push("date_of_birth");
        event = event.change(
            "date_of_birth",
            json!(current.date_of_birth.to_string()),
            json!(dob.to_string()),
        );
    }
    if let Some(number) = changes
        .school_number
        .as_deref()
        .filter(|n| *n != current.school_number)
    {
        let taken = tx
            .query_typed(
                "SELECT 1 FROM public.students WHERE school_id = (SELECT app.current_school_id()) AND school_number = $1 AND id <> $2",
                &[(&number, Type::TEXT), (&student_id, Type::UUID)],
            )
            .await?;
        if !taken.is_empty() {
            return Err(UpdateError::SchoolNumberTaken);
        }
        changed.push("school_number");
        event = event.change("school_number", json!(current.school_number), json!(number));
    }
    let adult_change = changes
        .adult_learner
        .filter(|a| *a != current.adult_learner);
    if let Some(adult) = adult_change {
        changed.push("adult_learner");
        event = event.change("adult_learner", json!(current.adult_learner), json!(adult));
    }
    if changed.is_empty() {
        return Ok(Updated { changed });
    }

    let more_than_a_name = changed
        .iter()
        .any(|f| *f != "name_ar" && *f != "name_latin");
    let reason = reason.map(str::trim).filter(|r| !r.is_empty());
    if more_than_a_name && reason.is_none_or(|r| r.chars().count() < 3) {
        return Err(UpdateError::ReasonRequired);
    }
    if let Some(reason) = reason {
        event = event.reason(reason);
    }

    if changed.contains(&"name_ar") || changed.contains(&"name_latin") {
        crate::persons::update_person_names(
            tx,
            current.person_id,
            new_ar.as_deref(),
            new_latin.as_deref(),
        )
        .await?;
    }
    let sex = changes.sex.unwrap_or(current.sex).as_str();
    let dob = changes.date_of_birth.unwrap_or(current.date_of_birth);
    let number = changes
        .school_number
        .clone()
        .unwrap_or_else(|| current.school_number.clone());
    let adult = changes.adult_learner.unwrap_or(current.adult_learner);
    let done = tx
        .execute_typed(
            "UPDATE public.students SET sex = $2::text::sex_kind, date_of_birth = $3, school_number = $4, adult_learner = $5, \
                    updated_at = now() WHERE id = $1",
            &[(&student_id, Type::UUID), (&sex, Type::TEXT), (&dob, Type::DATE), (&number, Type::TEXT), (&adult, Type::BOOL)],
        )
        .await;
    match done {
        Ok(_) => {}
        Err(e) if is_school_number_conflict(&e) => return Err(UpdateError::SchoolNumberTaken),
        Err(e) => return Err(e.into()),
    }

    let mut events = vec![event];
    if adult_change == Some(true) {
        events.extend(ensure_self_link(tx, actor, student_id, current.person_id, new_id).await?);
    }
    audit_many(tx, actor, request_id, &events).await?;
    Ok(Updated { changed })
}

/// Gives an adult learner their own guardian row and a `self` link when they have none (research
/// R12). The link starts today as the first of the learner's current links, so the others follow.
async fn ensure_self_link(
    tx: &impl GenericClient,
    actor: &Actor,
    student_id: Uuid,
    person_id: Uuid,
    new_id: &mut impl FnMut() -> Uuid,
) -> Result<Vec<AuditEvent>> {
    let existing = tx
        .query_typed(
            "SELECT g.id, EXISTS (SELECT 1 FROM public.guardian_links l WHERE l.school_id = g.school_id AND l.guardian_id = g.id \
                                   AND l.student_id = $2 AND l.ends_on IS NULL) \
               FROM public.guardians g WHERE g.school_id = (SELECT app.current_school_id()) AND g.person_id = $1",
            &[(&person_id, Type::UUID), (&student_id, Type::UUID)],
        )
        .await?;
    let mut events = Vec::new();
    let guardian_id = match existing.first() {
        Some(row) => {
            if row.try_get::<_, bool>(1)? {
                return Ok(events);
            }
            row.try_get::<_, Uuid>(0)?
        }
        None => {
            let id = new_id();
            tx.execute_typed(
                "INSERT INTO public.guardians (id, school_id, person_id, created_by) VALUES ($1, $2, $3, $4)",
                &[(&id, Type::UUID), (&actor.school_id, Type::UUID), (&person_id, Type::UUID), (&actor.membership_id, Type::UUID)],
            )
            .await?;
            events.push(
                AuditEvent::new(actions::GUARDIAN_CREATED, "guardian", id).change(
                    "self",
                    Value::Null,
                    json!(true),
                ),
            );
            id
        }
    };
    let link_id = new_id();
    tx.execute_typed(
        "INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance, \
                can_see_charges, is_payer, starts_on, reason, created_by) \
         SELECT $1, $2, $3, $4, 'self', 1, true, true, true, (now() AT TIME ZONE sc.timezone)::date, 'adult_learner', $5 \
           FROM public.schools sc WHERE sc.id = $2",
        &[
            (&link_id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&guardian_id, Type::UUID),
            (&student_id, Type::UUID),
            (&actor.membership_id, Type::UUID),
        ],
    )
    .await?;
    events.push(
        AuditEvent::new(actions::GUARDIAN_LINK_CREATED, "guardian_link", link_id)
            .change("student_id", Value::Null, json!(student_id.to_string()))
            .change("guardian_id", Value::Null, json!(guardian_id.to_string()))
            .change("relationship", Value::Null, json!("self"))
            .change("priority", Value::Null, json!(1)),
    );
    Ok(events)
}

/// How many current links a student has on `on` (the guardian-required rule's input).
pub async fn current_guardian_count(
    tx: &impl GenericClient,
    student_id: Uuid,
    on: NaiveDate,
) -> Result<usize> {
    let rows = tx
        .query_typed(
            "SELECT count(*) FROM public.guardian_links l \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)",
            &[(&student_id, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    let n: i64 = rows[0].try_get(0)?;
    Ok(usize::try_from(n).unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Enrolment periods and history (user stories 4 and 5; FR-017 to FR-019)

/// One enrolment period of a student (the view `student_enrolment_periods`): from a change to
/// `enrolled` to the next change away from it. A returning student has one per stay, on one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnrolmentPeriod {
    pub started_on: NaiveDate,
    pub ended_on: Option<NaiveDate>,
    /// `withdrawn` or `graduated` once the period has ended.
    pub end_status: Option<StudentStatus>,
}

/// The enrolment periods of a student, newest first.
pub async fn enrolment_periods(
    tx: &impl GenericClient,
    student_id: Uuid,
) -> Result<Vec<EnrolmentPeriod>> {
    let rows = tx
        .query_typed(
            "SELECT started_on, ended_on, end_status::text FROM public.student_enrolment_periods \
              WHERE school_id = (SELECT app.current_school_id()) AND student_id = $1 ORDER BY started_on DESC, ended_on DESC NULLS FIRST",
            &[(&student_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let end: Option<String> = r.try_get(2)?;
            Ok(EnrolmentPeriod {
                started_on: r.try_get(0)?,
                ended_on: r.try_get(1)?,
                end_status: match end {
                    Some(text) => Some(
                        StudentStatus::parse(&text)
                            .ok_or_else(|| Error::Data(format!("unknown status `{text}`")))?,
                    ),
                    None => None,
                },
            })
        })
        .collect()
}

/// One event of a student's history (`HistoryEvent`), read from the rows themselves, not from the
/// audit trail: status changes, link periods and their ends, number changes and desk checks.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEvent {
    pub id: Uuid,
    /// `status`, `link`, `number` or `verification`.
    pub kind: String,
    pub occurred_at: DateTime<Utc>,
    pub effective_on: Option<NaiveDate>,
    pub actor_name_ar: Option<String>,
    pub actor_name_latin: Option<String>,
    /// The audit action the event corresponds to, e.g. `guardian_link.changed`.
    pub action: String,
    pub reason: Option<String>,
    /// Structured values. Phone numbers are masked to their last four digits; the link flags are
    /// present only when the caller is the office.
    pub details: serde_json::Value,
}

/// Where the next page of the history starts: the time and id of the last event, newest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryCursor {
    pub at: DateTime<Utc>,
    pub id: Uuid,
}

impl HistoryCursor {
    /// An opaque URL-safe text: `micros.id`.
    pub fn encode(&self) -> String {
        format!("{}.{}", self.at.timestamp_micros(), self.id.simple())
    }

    /// `None` for anything this module did not write.
    pub fn decode(text: &str) -> Option<HistoryCursor> {
        let (micros, id) = text.split_once('.')?;
        let at = DateTime::<Utc>::from_timestamp_micros(micros.parse().ok()?)?;
        Some(HistoryCursor {
            at,
            id: Uuid::parse_str(id).ok()?,
        })
    }
}

impl HistoryEvent {
    pub fn cursor(&self) -> HistoryCursor {
        HistoryCursor {
            at: self.occurred_at,
            id: self.id,
        }
    }
}

/// What the caller may see of the history: the office sees everything; a teacher sees the status
/// changes and, for each guardian link, the guardian, the relationship and the priority, and never
/// a flag, a number or a verification (FR-019, the access matrix).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryScope {
    Office,
    Teacher,
}

/// One page of the history, newest first.
#[derive(Clone, Debug, Default)]
pub struct HistoryPage {
    pub items: Vec<HistoryEvent>,
    pub next: Option<HistoryCursor>,
}

/// The history of a student: status changes, link periods (a period starting, and a link ending),
/// number changes and desk verifications, newest first, `limit` at a time after `cursor`.
pub async fn history(
    tx: &impl GenericClient,
    student_id: Uuid,
    scope: HistoryScope,
    cursor: Option<&HistoryCursor>,
    limit: i64,
) -> Result<HistoryPage> {
    let office = scope == HistoryScope::Office;
    let (cursor_at, cursor_id) = match cursor {
        Some(c) => (Some(c.at), Some(c.id)),
        None => (None, None),
    };
    let rows = tx
        .query_typed(
            "WITH linked AS ( \
                SELECT DISTINCT l.guardian_id FROM public.guardian_links l \
                 WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1), \
              ev AS ( \
                SELECT c.id, 'status'::text AS kind, c.created_at AS ts, c.effective_on AS eff, c.changed_by AS actor, \
                       CASE WHEN c.from_status IS NULL THEN 'student.created' ELSE 'student.status_changed' END AS action, \
                       c.reason AS reason, \
                       jsonb_build_object('from', c.from_status::text, 'to', c.to_status::text) AS details \
                  FROM public.student_status_changes c \
                 WHERE c.school_id = (SELECT app.current_school_id()) AND c.student_id = $1 \
                UNION ALL \
                SELECT l.id, 'link', l.created_at, l.starts_on, l.created_by, \
                       CASE WHEN l.reason IN ('enrolment', 'import', 'added', 'adult_learner') THEN 'guardian_link.created' \
                            WHEN l.reason = 'reorder' THEN 'guardian_link.reordered' ELSE 'guardian_link.changed' END, \
                       l.reason, \
                       jsonb_build_object('guardian_id', l.guardian_id, 'guardian_name_ar', p.name_ar, 'guardian_name_latin', p.name_latin, \
                                          'relationship', l.relationship::text, 'priority', l.priority) \
                       || CASE WHEN $2 THEN jsonb_build_object('receives_attendance', l.receives_attendance, \
                                          'can_see_charges', l.can_see_charges, 'is_payer', l.is_payer, 'ends_on', l.ends_on) \
                               ELSE '{}'::jsonb END \
                  FROM public.guardian_links l \
                  JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                  JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                 WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 \
                UNION ALL \
                SELECT md5(l.id::text || ':end')::uuid, 'link', \
                       coalesce((SELECT max(a.occurred_at) FROM public.audit_events a \
                                  WHERE a.school_id = l.school_id AND a.entity_type = 'guardian_link' AND a.entity_id = l.id \
                                    AND a.action = 'guardian_link.ended'), l.ends_on::timestamptz), \
                       l.ends_on, l.ended_by, 'guardian_link.ended', l.ended_reason, \
                       jsonb_build_object('guardian_id', l.guardian_id, 'guardian_name_ar', p.name_ar, 'guardian_name_latin', p.name_latin, \
                                          'relationship', l.relationship::text, 'priority', l.priority) \
                  FROM public.guardian_links l \
                  JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                  JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                 WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = $1 \
                   AND l.ends_on IS NOT NULL AND l.ends_on > l.starts_on \
                   AND NOT EXISTS (SELECT 1 FROM public.guardian_links n \
                                    WHERE n.school_id = l.school_id AND n.guardian_id = l.guardian_id AND n.student_id = l.student_id \
                                      AND n.id <> l.id AND n.starts_on = l.ends_on AND n.created_at >= l.created_at) \
                UNION ALL \
                SELECT n.id, 'number', n.created_at, n.starts_on, n.created_by, \
                       CASE WHEN EXISTS (SELECT 1 FROM public.contact_numbers o WHERE o.school_id = n.school_id AND o.person_id = n.person_id \
                                            AND o.id <> n.id AND (o.starts_on, o.created_at) < (n.starts_on, n.created_at)) \
                            THEN 'contact_number.changed' ELSE 'contact_number.added' END, \
                       (SELECT o.ended_reason FROM public.contact_numbers o WHERE o.school_id = n.school_id AND o.person_id = n.person_id \
                           AND o.id <> n.id AND o.ends_on = n.starts_on ORDER BY o.created_at DESC LIMIT 1), \
                       jsonb_build_object('guardian_id', g.id, 'guardian_name_ar', p.name_ar, 'guardian_name_latin', p.name_latin, \
                                          'number', '…' || right(n.number_e164, 4), 'verified', n.verified_at IS NOT NULL) \
                  FROM public.contact_numbers n \
                  JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id AND g.id IN (SELECT guardian_id FROM linked) \
                  JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                 WHERE n.school_id = (SELECT app.current_school_id()) AND $2 \
                UNION ALL \
                SELECT md5(v.guardian_id::text || ':' || v.ts::text || ':' || v.actor::text)::uuid, 'verification', v.ts, NULL::date, v.actor, \
                       'guardian.verified', NULL::text, \
                       jsonb_build_object('guardian_id', v.guardian_id, 'guardian_name_ar', p.name_ar, 'guardian_name_latin', p.name_latin, \
                                          'document', v.doc, 'covers', v.covers) \
                  FROM ( \
                    SELECT s.guardian_id, s.ts, s.actor, s.doc, jsonb_agg(DISTINCT s.subject ORDER BY s.subject) AS covers \
                      FROM ( \
                        SELECT g.id AS guardian_id, g.identity_verified_at AS ts, g.identity_verified_by AS actor, \
                               g.identity_verification_document::text AS doc, 'identity' AS subject \
                          FROM public.guardians g WHERE g.id IN (SELECT guardian_id FROM linked) AND g.identity_verified_at IS NOT NULL \
                        UNION ALL \
                        SELECT l.guardian_id, l.verified_at, l.verified_by, l.verification_document::text, 'relationship' \
                          FROM public.guardian_links l WHERE l.student_id = $1 AND l.verified_at IS NOT NULL \
                        UNION ALL \
                        SELECT g.id, n.verified_at, n.verified_by, n.verification_document::text, 'number' \
                          FROM public.contact_numbers n JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id \
                         WHERE g.id IN (SELECT guardian_id FROM linked) AND n.verified_at IS NOT NULL) s \
                     GROUP BY s.guardian_id, s.ts, s.actor, s.doc) v \
                  JOIN public.guardians g ON g.id = v.guardian_id \
                  JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                 WHERE $2) \
             SELECT ev.id, ev.kind, ev.ts, ev.eff, ap.name_ar, ap.name_latin, ev.action, ev.reason, ev.details \
               FROM ev \
               LEFT JOIN public.memberships am ON am.school_id = (SELECT app.current_school_id()) AND am.id = ev.actor \
               LEFT JOIN public.persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id \
              WHERE ($3::timestamptz IS NULL OR (ev.ts, ev.id) < ($3, $4)) \
              ORDER BY ev.ts DESC, ev.id DESC LIMIT $5",
            &[
                (&student_id, Type::UUID),
                (&office, Type::BOOL),
                (&cursor_at, Type::TIMESTAMPTZ),
                (&cursor_id, Type::UUID),
                (&(limit + 1), Type::INT8),
            ],
        )
        .await?;
    let mut items: Vec<HistoryEvent> = rows
        .iter()
        .map(|r| {
            Ok(HistoryEvent {
                id: r.try_get(0)?,
                kind: r.try_get(1)?,
                occurred_at: r.try_get(2)?,
                effective_on: r.try_get(3)?,
                actor_name_ar: r.try_get(4)?,
                actor_name_latin: r.try_get(5)?,
                action: r.try_get(6)?,
                reason: r.try_get(7)?,
                details: r.try_get(8)?,
            })
        })
        .collect::<Result<_>>()?;
    let next = if i64::try_from(items.len()).unwrap_or(i64::MAX) > limit {
        items.truncate(usize::try_from(limit).unwrap_or(0));
        items.last().map(HistoryEvent::cursor)
    } else {
        None
    };
    Ok(HistoryPage { items, next })
}

// ---------------------------------------------------------------------------------------------
// Duplicate review (user story 5; research R7)

/// One side of a possible duplicate, as the review page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateSide {
    pub student_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub status: StudentStatus,
    pub sex: Sex,
    pub date_of_birth: NaiveDate,
    /// The current guardians' names in priority order, with the relationship.
    pub guardians: Vec<(Option<String>, Option<String>, String)>,
}

/// A pair of students of one date of birth and a name equal or similar, not yet reviewed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicatePair {
    pub a: DuplicateSide,
    pub b: DuplicateSide,
    /// `name_dob` or `similar_name_dob`.
    pub basis: &'static str,
}

/// One page of unreviewed pairs and where the next starts (the ids of the last pair).
#[derive(Clone, Debug, Default)]
pub struct DuplicatePage {
    pub items: Vec<DuplicatePair>,
    pub next: Option<(Uuid, Uuid)>,
}

/// Computes the pairs not yet reviewed (`distinct` or `duplicate_archived` pairs are left out), in
/// the order of the ids, `limit` at a time after `after`. At least one of the two must be current
/// (an applicant or enrolled): two archived records are not work. Nothing is stored.
pub async fn duplicate_pairs(
    tx: &impl GenericClient,
    after: Option<(Uuid, Uuid)>,
    limit: i64,
    on: NaiveDate,
) -> Result<DuplicatePage> {
    let (after_a, after_b) = match after {
        Some((a, b)) => (Some(a), Some(b)),
        None => (None, None),
    };
    let rows = tx
        .query_typed(
            "SELECT a.id, b.id, pa.name_search = pb.name_search \
               FROM public.students a \
               JOIN public.students b ON b.school_id = a.school_id AND b.id > a.id AND b.date_of_birth = a.date_of_birth \
               JOIN public.persons pa ON pa.school_id = a.school_id AND pa.id = a.person_id \
               JOIN public.persons pb ON pb.school_id = b.school_id AND pb.id = b.person_id \
              WHERE a.school_id = (SELECT app.current_school_id()) \
                AND (pa.name_search = pb.name_search OR similarity(pa.name_search, pb.name_search) >= 0.6) \
                AND (a.status IN ('applicant', 'enrolled') OR b.status IN ('applicant', 'enrolled')) \
                AND NOT EXISTS (SELECT 1 FROM public.duplicate_candidates d \
                                 WHERE d.school_id = a.school_id AND d.student_a_id = a.id AND d.student_b_id = b.id) \
                AND ($1::uuid IS NULL OR (a.id, b.id) > ($1, $2)) \
              ORDER BY a.id, b.id LIMIT $3",
            &[(&after_a, Type::UUID), (&after_b, Type::UUID), (&(limit + 1), Type::INT8)],
        )
        .await?;
    let mut pairs: Vec<(Uuid, Uuid, bool)> = rows
        .iter()
        .map(|r| Ok((r.try_get(0)?, r.try_get(1)?, r.try_get(2)?)))
        .collect::<Result<_>>()?;
    let next = if i64::try_from(pairs.len()).unwrap_or(i64::MAX) > limit {
        pairs.truncate(usize::try_from(limit).unwrap_or(0));
        pairs.last().map(|(a, b, _)| (*a, *b))
    } else {
        None
    };
    let ids: Vec<Uuid> = pairs.iter().flat_map(|(a, b, _)| [*a, *b]).collect();
    let sides = sides_of(tx, &ids, on).await?;
    let take = |id: Uuid| {
        sides
            .iter()
            .find(|s| s.student_id == id)
            .cloned()
            .ok_or_else(|| Error::Data("a student of a pair vanished".into()))
    };
    let items = pairs
        .iter()
        .map(|(a, b, exact)| {
            Ok(DuplicatePair {
                a: take(*a)?,
                b: take(*b)?,
                basis: if *exact {
                    "name_dob"
                } else {
                    "similar_name_dob"
                },
            })
        })
        .collect::<Result<_>>()?;
    Ok(DuplicatePage { items, next })
}

async fn sides_of(
    tx: &impl GenericClient,
    ids: &[Uuid],
    on: NaiveDate,
) -> Result<Vec<DuplicateSide>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = tx
        .query_typed(
            "SELECT s.id, s.school_number, p.name_ar, p.name_latin, s.status::text, s.sex::text, s.date_of_birth \
               FROM public.students s JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = ANY ($1)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    let mut sides: Vec<DuplicateSide> = rows
        .iter()
        .map(|r| {
            let status: String = r.try_get(4)?;
            let sex: String = r.try_get(5)?;
            Ok(DuplicateSide {
                student_id: r.try_get(0)?,
                school_number: r.try_get(1)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                status: StudentStatus::parse(&status)
                    .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
                sex: Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))?,
                date_of_birth: r.try_get(6)?,
                guardians: Vec::new(),
            })
        })
        .collect::<Result<_>>()?;
    let guardians = tx
        .query_typed(
            "SELECT l.student_id, p.name_ar, p.name_latin, l.relationship::text \
               FROM public.guardian_links l \
               JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
               JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
              WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = ANY ($1) \
                AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on) \
              ORDER BY l.priority, l.starts_on, l.id",
            &[(&ids, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    for r in &guardians {
        let student: Uuid = r.try_get(0)?;
        if let Some(side) = sides.iter_mut().find(|s| s.student_id == student) {
            side.guardians
                .push((r.try_get(1)?, r.try_get(2)?, r.try_get(3)?));
        }
    }
    Ok(sides)
}

/// How a pair was reviewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// "ليسا الشخص نفسه".
    Distinct,
    /// "نسخة مكررة": the extra record, `archive`, is archived through a status change with the
    /// reason `duplicate`.
    DuplicateArchived { archive: Uuid },
}

/// Why a review wrote nothing.
#[derive(Debug)]
pub enum DuplicateError {
    /// A student of the pair is not in this school (404).
    NotFound,
    /// The same student twice, or `archive` is neither of the pair.
    NotAPair,
    /// The pair was reviewed already (409).
    AlreadyReviewed,
    ReasonRequired,
    /// Archiving the extra record was refused by the status rules.
    Status(crate::status::StatusFailure),
    Db(Error),
}

impl From<Error> for DuplicateError {
    fn from(e: Error) -> Self {
        DuplicateError::Db(e)
    }
}

impl From<tokio_postgres::Error> for DuplicateError {
    fn from(e: tokio_postgres::Error) -> Self {
        DuplicateError::Db(Error::Postgres(e))
    }
}

/// The reason a duplicate is archived with, in the student's status history.
pub const REASON_DUPLICATE: &str = "duplicate";

/// Records a review of a pair, in the request's transaction (research R7): `distinct` stores the
/// decision and stops the flag; `duplicate_archived` archives the extra record through a status
/// change with the reason `duplicate` (an already archived one is left as it is) and stores the
/// decision. There is no merge: nothing is rewritten. Audited as `duplicate.resolved`.
#[allow(clippy::too_many_arguments)]
pub async fn resolve_pair(
    tx: &impl GenericClient,
    enrolments: &impl domain::ports::EnrolmentPort,
    actor: &Actor,
    request_id: Uuid,
    student_a: Uuid,
    student_b: Uuid,
    resolution: Resolution,
    reason: &str,
    today: NaiveDate,
    new_id: &mut impl FnMut() -> Uuid,
) -> std::result::Result<Uuid, DuplicateError> {
    if student_a == student_b {
        return Err(DuplicateError::NotAPair);
    }
    let reason = reason.trim();
    if reason.chars().count() < 3 {
        return Err(DuplicateError::ReasonRequired);
    }
    let (a, b) = students::ordered_pair(student_a, student_b);
    if let Resolution::DuplicateArchived { archive } = resolution
        && archive != a
        && archive != b
    {
        return Err(DuplicateError::NotAPair);
    }
    let rows = tx
        .query_typed(
            "SELECT s.id, s.status::text, pa.name_search = pb.name_search, \
                    EXISTS (SELECT 1 FROM public.duplicate_candidates d WHERE d.school_id = s.school_id AND d.student_a_id = $1 AND d.student_b_id = $2) \
               FROM public.students s \
               JOIN public.persons pa ON pa.school_id = s.school_id AND pa.id = (SELECT person_id FROM public.students WHERE id = $1) \
               JOIN public.persons pb ON pb.school_id = s.school_id AND pb.id = (SELECT person_id FROM public.students WHERE id = $2) \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id IN ($1, $2) \
              FOR UPDATE OF s",
            &[(&a, Type::UUID), (&b, Type::UUID)],
        )
        .await?;
    if rows.len() != 2 {
        return Err(DuplicateError::NotFound);
    }
    if rows[0].try_get::<_, bool>(3)? {
        return Err(DuplicateError::AlreadyReviewed);
    }
    let exact: bool = rows[0].try_get(2)?;
    let basis = if exact {
        "name_dob"
    } else {
        "similar_name_dob"
    };

    let (status_text, archived_id) = match resolution {
        Resolution::Distinct => ("distinct", None),
        Resolution::DuplicateArchived { archive } => {
            let status: String = rows
                .iter()
                .find(|r| r.try_get::<_, Uuid>(0).is_ok_and(|id| id == archive))
                .ok_or(DuplicateError::NotFound)?
                .try_get(1)?;
            let current = StudentStatus::parse(&status)
                .ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?;
            if !current.is_archived() {
                crate::status::change_status(
                    tx,
                    enrolments,
                    actor,
                    request_id,
                    archive,
                    StudentStatus::Withdrawn,
                    today,
                    REASON_DUPLICATE,
                    today,
                    new_id(),
                )
                .await
                .map_err(DuplicateError::Status)?;
            }
            ("duplicate_archived", Some(archive))
        }
    };
    let id = new_id();
    tx.execute_typed(
        "INSERT INTO public.duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by) \
         VALUES ($1, $2, $3, $4, $5, 'scan', $6::text::duplicate_status, $7, $8)",
        &[
            (&id, Type::UUID),
            (&actor.school_id, Type::UUID),
            (&a, Type::UUID),
            (&b, Type::UUID),
            (&basis, Type::TEXT),
            (&status_text, Type::TEXT),
            (&reason, Type::TEXT),
            (&actor.membership_id, Type::UUID),
        ],
    )
    .await?;
    let mut event = AuditEvent::new(actions::DUPLICATE_RESOLVED, "duplicate_candidate", id)
        .reason(reason)
        .change("student_a_id", Value::Null, json!(a.to_string()))
        .change("student_b_id", Value::Null, json!(b.to_string()))
        .change("resolution", Value::Null, json!(status_text));
    if let Some(archived) = archived_id {
        event = event.change(
            "archived_student_id",
            Value::Null,
            json!(archived.to_string()),
        );
    }
    audit(tx, actor, request_id, &event).await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn findings_name_the_confirmations_they_need() {
        let mut f = Findings::default();
        assert!(f.is_empty());
        assert!(f.needs().is_empty());
        f.phones.push(PhoneMatch {
            guardian_id: Uuid::nil(),
            person_id: Uuid::nil(),
            identity_verified: false,
            name_ar: None,
            name_latin: None,
        });
        assert_eq!(f.needs(), ["shared_phone"]);
        f.duplicates.push(StudentMatch {
            student_id: Uuid::nil(),
            person_id: Uuid::nil(),
            school_number: "1".into(),
            name_ar: None,
            name_latin: None,
            status: StudentStatus::Enrolled,
            date_of_birth: NaiveDate::from_ymd_opt(2015, 3, 2).unwrap(),
            basis: "name_dob",
        });
        assert_eq!(f.needs(), ["distinct_from", "shared_phone"]);
    }

    #[test]
    fn an_unused_document_stays_none() {
        assert_eq!(opt_doc(&None), None);
        assert_eq!(
            opt_doc(&Some(DeskVerification {
                document: domain::students::VerificationDocument::FamilyBooklet
            })),
            Some("family_booklet".to_string())
        );
    }
}
