//! Guardians (feature 002; data-model.md Guardian): the people who can be linked to a student,
//! and the guardian rows themselves.
//!
//! A guardian is a row of `guardians` pointing at one `persons` row (research R1), so a teacher who
//! is also a parent is one person with two roles. This module resolves "who is the guardian" for
//! the enrolment and add-guardian operations ([`GuardianSource`], [`resolve`]), lists the people
//! the office can pick from ([`candidates`]) and writes the desk verification of identity.
//!
//! Numbers are never read here: a number leaves the database through `numbers::reveal_number`
//! (`app.reveal_contact_number`) only, and the shared-phone pre-check ([`phone_matches`]) is run
//! only for a caller who is entering a number, which needs `contact_visibility`.

use domain::students::{ContactLanguage, Relationship, VerificationDocument};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// Who the guardian of a new link is.
#[derive(Clone, Debug)]
pub enum GuardianSource<'a> {
    /// A guardian row that already exists (a sibling is already enrolled).
    Existing { guardian_id: Uuid },
    /// A person of the school who is not (yet) a guardian, for example a teacher who is a parent.
    /// When the person already has a guardian row, that row is reused.
    Person {
        person_id: Uuid,
        contact_language: ContactLanguage,
        phone_e164: Option<&'a str>,
    },
    /// Someone new: a person and a guardian row are created.
    New {
        name_ar: Option<&'a str>,
        name_latin: Option<&'a str>,
        email: Option<&'a str>,
        contact_language: ContactLanguage,
        phone_e164: Option<&'a str>,
    },
}

/// The settings of the link a guardian gets (`LinkSettings`).
#[derive(Clone, Copy, Debug)]
pub struct LinkSettings {
    pub relationship: Relationship,
    /// 1 is called first. `None` appends; the server numbers the current links 1..n.
    pub priority: Option<i16>,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
}

/// The desk verification: who saw which kind of document. Never the document number.
#[derive(Clone, Copy, Debug)]
pub struct DeskVerification {
    pub document: VerificationDocument,
}

/// A guardian source after the database was asked about it.
#[derive(Clone, Debug)]
pub struct Resolved {
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    /// A guardian row has to be inserted.
    pub new_guardian: bool,
    /// A person row has to be inserted.
    pub new_person: bool,
    pub contact_language: ContactLanguage,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// The email to store; `None` for an existing person and for an address another person owns.
    pub email: Option<String>,
    /// The address was dropped because another person of the school has it (`email_in_use`).
    pub email_dropped: bool,
    /// E.164, for a guardian that is created or reused with a number to register.
    pub phone_e164: Option<String>,
}

/// Why a guardian could not be resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// No such guardian in this school.
    NoSuchGuardian,
    /// No such (or an archived) person in this school.
    NoSuchPerson,
}

fn blank(value: Option<&str>) -> Option<String> {
    value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// Looks up what a [`GuardianSource`] refers to, in the school of the request. `new_id` supplies
/// the UUIDv7 of every row to insert. `taken_emails` are the addresses already used by another
/// person, including those of earlier slots of the same request, so none is stored twice.
pub async fn resolve(
    tx: &impl GenericClient,
    source: &GuardianSource<'_>,
    taken_emails: &mut Vec<String>,
    new_id: &mut impl FnMut() -> Uuid,
) -> Result<std::result::Result<Resolved, ResolveError>> {
    match source {
        GuardianSource::Existing { guardian_id } => {
            let rows = tx
                .query_typed(
                    "SELECT g.id, g.person_id, g.contact_language::text, p.name_ar, p.name_latin \
                       FROM public.guardians g \
                       JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
                      WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = $1",
                    &[(guardian_id, Type::UUID)],
                )
                .await?;
            let Some(row) = rows.first() else { return Ok(Err(ResolveError::NoSuchGuardian)) };
            Ok(Ok(Resolved {
                guardian_id: row.try_get(0)?,
                person_id: row.try_get(1)?,
                new_guardian: false,
                new_person: false,
                contact_language: ContactLanguage::parse(&row.try_get::<_, String>(2)?).unwrap_or(ContactLanguage::Ar),
                name_ar: row.try_get(3)?,
                name_latin: row.try_get(4)?,
                email: None,
                email_dropped: false,
                phone_e164: None,
            }))
        }
        GuardianSource::Person { person_id, contact_language, phone_e164 } => {
            let rows = tx
                .query_typed(
                    "SELECT p.id, p.name_ar, p.name_latin, g.id, g.contact_language::text \
                       FROM public.persons p \
                       LEFT JOIN public.guardians g ON g.school_id = p.school_id AND g.person_id = p.id \
                      WHERE p.school_id = (SELECT app.current_school_id()) AND p.id = $1 AND p.archived_at IS NULL",
                    &[(person_id, Type::UUID)],
                )
                .await?;
            let Some(row) = rows.first() else { return Ok(Err(ResolveError::NoSuchPerson)) };
            let existing: Option<Uuid> = row.try_get(3)?;
            let language = match row.try_get::<_, Option<String>>(4)? {
                Some(l) => ContactLanguage::parse(&l).unwrap_or(*contact_language),
                None => *contact_language,
            };
            Ok(Ok(Resolved {
                guardian_id: existing.unwrap_or_else(&mut *new_id),
                person_id: *person_id,
                new_guardian: existing.is_none(),
                new_person: false,
                contact_language: language,
                name_ar: row.try_get(1)?,
                name_latin: row.try_get(2)?,
                email: None,
                email_dropped: false,
                phone_e164: phone_e164.map(str::to_string),
            }))
        }
        GuardianSource::New { name_ar, name_latin, email, contact_language, phone_e164 } => {
            let mut email = blank(*email).map(|e| e.to_lowercase());
            let mut dropped = false;
            if let Some(address) = &email {
                let in_use = taken_emails.contains(address) || email_exists(tx, address).await?;
                if in_use {
                    email = None;
                    dropped = true;
                } else {
                    taken_emails.push(address.clone());
                }
            }
            Ok(Ok(Resolved {
                guardian_id: new_id(),
                person_id: new_id(),
                new_guardian: true,
                new_person: true,
                contact_language: *contact_language,
                name_ar: blank(*name_ar),
                name_latin: blank(*name_latin),
                email,
                email_dropped: dropped,
                phone_e164: phone_e164.map(str::to_string),
            }))
        }
    }
}

/// Whether another person of the school already has this address (`UNIQUE (school_id, email)`).
pub async fn email_exists(tx: &impl GenericClient, email: &str) -> Result<bool> {
    let rows = tx
        .query_typed(
            "SELECT 1 FROM public.persons WHERE school_id = (SELECT app.current_school_id()) AND email = $1::text::citext",
            &[(&email, Type::TEXT)],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// A guardian that holds a registered number equal to the one being entered, by name only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneMatch {
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub identity_verified: bool,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
}

/// The guardians whose **current** number is `e164` (a shared family number is allowed, but it is
/// a confirmed action, research R3). `except_person` leaves out the person who is being given the
/// number. Returns names, never numbers; the caller runs it only for someone who is entering a
/// number (`contact_visibility`).
pub async fn phone_matches(tx: &impl GenericClient, e164: &str, except_person: Option<Uuid>) -> Result<Vec<PhoneMatch>> {
    let rows = tx
        .query_typed(
            "SELECT g.id, g.person_id, p.name_ar, p.name_latin, g.identity_verified_at IS NOT NULL \
               FROM public.contact_numbers n \
               JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id \
               JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
              WHERE n.school_id = (SELECT app.current_school_id()) AND n.number_e164 = $1 AND n.ends_on IS NULL \
                AND ($2::uuid IS NULL OR n.person_id <> $2) \
              ORDER BY p.name_search, g.id \
              LIMIT 10",
            &[(&e164, Type::TEXT), (&except_person, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(PhoneMatch {
                guardian_id: r.try_get(0)?,
                person_id: r.try_get(1)?,
                identity_verified: r.try_get(4)?,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
            })
        })
        .collect()
}

/// A person the office could make a student's guardian (`GuardianCandidate`): an existing guardian
/// or any other person of the school, such as a teacher. Names and roles only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub person_id: Uuid,
    pub guardian_id: Option<Uuid>,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// The roles the person holds in the school (an ended role is not listed).
    pub roles: Vec<String>,
    /// Current links of the guardian.
    pub children: i64,
}

/// Escapes `%`, `_` and `\` for a `LIKE` pattern.
pub fn like_pattern(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('%');
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// People matching `q` (normalised with `crates/arabic`, so diacritics and letter variants do not
/// matter), guardians first, at most `limit`. Students are not offered (an adult learner is their
/// own guardian through the `self` link), and an empty query offers nobody. `on` is the school-local
/// date for the count of current links.
pub async fn candidates(tx: &impl GenericClient, q: &str, on: chrono::NaiveDate, limit: i64) -> Result<Vec<Candidate>> {
    let key = arabic::normalise(q);
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = like_pattern(&key);
    let rows = tx
        .query_typed(
            "SELECT p.id, g.id, p.name_ar, p.name_latin, \
                    coalesce((SELECT array_agg(DISTINCT m.role::text) FROM public.memberships m \
                               WHERE m.school_id = p.school_id AND m.person_id = p.id AND m.status <> 'ended'), \
                             ARRAY[]::text[]), \
                    (SELECT count(*) FROM public.guardian_links l \
                      WHERE l.school_id = p.school_id AND l.guardian_id = g.id \
                        AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)) \
               FROM public.persons p \
               LEFT JOIN public.guardians g ON g.school_id = p.school_id AND g.person_id = p.id \
              WHERE p.school_id = (SELECT app.current_school_id()) AND p.archived_at IS NULL \
                AND p.name_search LIKE $1 \
                AND (g.id IS NOT NULL OR NOT EXISTS ( \
                        SELECT 1 FROM public.students s WHERE s.school_id = p.school_id AND s.person_id = p.id)) \
              ORDER BY (g.id IS NULL), p.name_search, p.id \
              LIMIT $3",
            &[(&pattern, Type::TEXT), (&on, Type::DATE), (&limit, Type::INT8)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let guardian_id: Option<Uuid> = r.try_get(1)?;
            Ok(Candidate {
                person_id: r.try_get(0)?,
                guardian_id,
                name_ar: r.try_get(2)?,
                name_latin: r.try_get(3)?,
                roles: r.try_get(4)?,
                children: r.try_get(5)?,
            })
        })
        .collect()
}

/// The names of an existing guardian (`guardian_id`) or of a person of the school (`person_id`),
/// for a form that keeps the choice as a hidden id. `None` when there is no such row here.
pub async fn names_of(
    tx: &impl GenericClient,
    guardian_id: Option<Uuid>,
    person_id: Option<Uuid>,
) -> Result<Option<(Option<String>, Option<String>)>> {
    let rows = tx
        .query_typed(
            "SELECT p.name_ar, p.name_latin FROM public.persons p \
              WHERE p.school_id = (SELECT app.current_school_id()) \
                AND (p.id = $2 OR p.id = (SELECT g.person_id FROM public.guardians g \
                                           WHERE g.school_id = p.school_id AND g.id = $1)) \
              LIMIT 1",
            &[(&guardian_id, Type::UUID), (&person_id, Type::UUID)],
        )
        .await?;
    match rows.first() {
        Some(r) => Ok(Some((r.try_get(0)?, r.try_get(1)?))),
        None => Ok(None),
    }
}

/// A guardian's identity stamp: who, when and which kind of document.
pub async fn stamp_identity(
    tx: &impl GenericClient,
    guardian_id: Uuid,
    membership_id: Uuid,
    document: VerificationDocument,
) -> Result<bool> {
    let doc = document.as_str();
    let done = tx
        .execute_typed(
            "UPDATE public.guardians SET identity_verified_at = now(), identity_verified_by = $2, \
                    identity_verification_document = $3::text::verification_document \
              WHERE id = $1",
            &[(&guardian_id, Type::UUID), (&membership_id, Type::UUID), (&doc, Type::TEXT)],
        )
        .await?;
    Ok(done == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_like_pattern_escapes_its_wildcards() {
        assert_eq!(like_pattern("amina"), "%amina%");
        assert_eq!(like_pattern("100%_x\\"), "%100\\%\\_x\\\\%");
    }
}
