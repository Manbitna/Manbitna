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
use crate::context::Actor;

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
                      WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = $1 AND g.merged_into IS NULL",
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
                      WHERE p.school_id = (SELECT app.current_school_id()) AND p.id = $1 AND p.archived_at IS NULL \
                        AND g.merged_into IS NULL",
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
    /// The names of current linked pupils, at most three: how the office recognises the person.
    pub children: Vec<String>,
    /// Which submitted guardian typed the number, from 0.
    pub section: usize,
}

/// SQL: the names of at most three pupils currently linked to the guardian `g`, on the date parameter
/// `on`. Never a number (FR-025).
pub(crate) fn children_names(g: &str, on: &str) -> String {
    format!(
        "ARRAY(SELECT coalesce(cp.name_ar, cp.name_latin) FROM public.guardian_links cl \
                 JOIN public.students cs ON cs.school_id = cl.school_id AND cs.id = cl.student_id \
                 JOIN public.persons cp ON cp.school_id = cs.school_id AND cp.id = cs.person_id \
                WHERE cl.school_id = {g}.school_id AND cl.guardian_id = {g}.id \
                  AND cl.starts_on <= {on} AND (cl.ends_on IS NULL OR {on} < cl.ends_on) \
                ORDER BY cp.name_search, cs.id LIMIT 3)"
    )
}

/// The guardians whose **current** number is `e164` (a shared family number is allowed, but it is
/// a confirmed action, research R3). `except_person` leaves out the person who is being given the
/// number. Returns names, never numbers; the caller runs it only for someone who is entering a
/// number (`contact_visibility`).
pub async fn phone_matches(tx: &impl GenericClient, e164: &str, except_person: Option<Uuid>, on: chrono::NaiveDate) -> Result<Vec<PhoneMatch>> {
    let children = children_names("g", "$3");
    let rows = tx
        .query_typed(
            &format!("SELECT g.id, g.person_id, p.name_ar, p.name_latin, g.identity_verified_at IS NOT NULL, {children} \
               FROM public.contact_numbers n \
               JOIN public.guardians g ON g.school_id = n.school_id AND g.person_id = n.person_id \
               JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
              WHERE n.school_id = (SELECT app.current_school_id()) AND n.number_e164 = $1 AND n.ends_on IS NULL \
                AND ($2::uuid IS NULL OR n.person_id <> $2) AND g.merged_into IS NULL \
              ORDER BY p.name_search, g.id \
              LIMIT 10"),
            &[(&e164, Type::TEXT), (&except_person, Type::UUID), (&on, Type::DATE)],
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
                children: r.try_get(5)?,
                section: 0,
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
    /// The names of at most three of them.
    pub children_names: Vec<String>,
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
    let children = children_names("g", "$2");
    let rows = tx
        .query_typed(
            &format!("SELECT p.id, g.id, p.name_ar, p.name_latin, \
                    coalesce((SELECT array_agg(DISTINCT m.role::text) FROM public.memberships m \
                               WHERE m.school_id = p.school_id AND m.person_id = p.id AND m.status <> 'ended'), \
                             ARRAY[]::text[]), \
                    (SELECT count(*) FROM public.guardian_links l \
                      WHERE l.school_id = p.school_id AND l.guardian_id = g.id \
                        AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)), {children} \
               FROM public.persons p \
               LEFT JOIN public.guardians g ON g.school_id = p.school_id AND g.person_id = p.id \
              WHERE p.school_id = (SELECT app.current_school_id()) AND p.archived_at IS NULL \
                AND p.name_search LIKE $1 AND g.merged_into IS NULL \
                AND (g.id IS NOT NULL OR NOT EXISTS ( \
                        SELECT 1 FROM public.students s WHERE s.school_id = p.school_id AND s.person_id = p.id)) \
              ORDER BY (g.id IS NULL), p.name_search, p.id \
              LIMIT $3"),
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
                children_names: r.try_get(6)?,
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

// ---------------------------------------------------------------------------------------------
// The guardian record, desk verification and correction (user story 4)

/// A guardian as the office's record shows them, without the children (those are
/// `relationships::guardian_links_of`). The email is read only for a caller who may see contact
/// data: the caller narrows it.
#[derive(Clone, Debug)]
pub struct GuardianRow {
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub email: Option<String>,
    pub contact_language: ContactLanguage,
    pub identity: Option<crate::relationships::DeskStamp>,
    /// The guardian's own sign-in: the membership with the role `guardian`, if any.
    pub account: Option<crate::students::AccountState>,
    /// The guardian this duplicate was merged into (FR-026), with their names.
    pub merged_into: Option<(Uuid, Option<String>, Option<String>)>,
}

/// The guardian row with the person's names, `None` for an unknown id and another school's.
pub async fn get(tx: &impl GenericClient, guardian_id: Uuid) -> Result<Option<GuardianRow>> {
    let rows = tx
        .query_typed(
            "SELECT g.id, g.person_id, p.name_ar, p.name_latin, p.email::text, g.contact_language::text, \
                    g.identity_verified_at, g.identity_verification_document::text, vp.name_ar, vp.name_latin, m.id, m.status::text, \
                    k.id, kp.name_ar, kp.name_latin \
               FROM public.guardians g \
               JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
               LEFT JOIN public.memberships vm ON vm.school_id = g.school_id AND vm.id = g.identity_verified_by \
               LEFT JOIN public.persons vp ON vp.school_id = vm.school_id AND vp.id = vm.person_id \
               LEFT JOIN public.guardians k ON k.school_id = g.school_id AND k.id = g.merged_into \
               LEFT JOIN public.persons kp ON kp.school_id = k.school_id AND kp.id = k.person_id \
               LEFT JOIN LATERAL ( \
                    SELECT m.id, m.status FROM public.memberships m \
                     WHERE m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' \
                     ORDER BY (m.status = 'ended'), m.created_at DESC LIMIT 1) m ON true \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.id = $1",
            &[(&guardian_id, Type::UUID)],
        )
        .await?;
    let Some(r) = rows.first() else { return Ok(None) };
    let language: String = r.try_get(5)?;
    let at: Option<chrono::DateTime<chrono::Utc>> = r.try_get(6)?;
    let document: Option<String> = r.try_get(7)?;
    let membership: Option<Uuid> = r.try_get(10)?;
    Ok(Some(GuardianRow {
        guardian_id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        name_ar: r.try_get(2)?,
        name_latin: r.try_get(3)?,
        email: r.try_get(4)?,
        contact_language: ContactLanguage::parse(&language).unwrap_or(ContactLanguage::Ar),
        identity: match (at, document) {
            (Some(verified_at), Some(document)) => Some(crate::relationships::DeskStamp {
                verified_at,
                document,
                verified_by_name_ar: r.try_get(8)?,
                verified_by_name_latin: r.try_get(9)?,
            }),
            _ => None,
        },
        account: match membership {
            Some(membership_id) => Some(crate::students::AccountState { membership_id, status: r.try_get(11)? }),
            None => None,
        },
        merged_into: match r.try_get::<_, Option<Uuid>>(12)? {
            Some(id) => Some((id, r.try_get(13)?, r.try_get(14)?)),
            None => None,
        },
    }))
}

/// A row of a person's number history. The digits never leave the database: only the last four.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberRow {
    /// `…1234`.
    pub masked: String,
    pub starts_on: chrono::NaiveDate,
    pub ends_on: Option<chrono::NaiveDate>,
    pub ended_reason: Option<String>,
    pub verified: bool,
}

/// Every number a person has had, newest first, masked to the last four digits. The caller shows it
/// only to a holder of `contact_visibility`.
pub async fn number_history(tx: &impl GenericClient, person_id: Uuid) -> Result<Vec<NumberRow>> {
    let rows = tx
        .query_typed(
            "SELECT '…' || right(number_e164, 4), starts_on, ends_on, ended_reason, verified_at IS NOT NULL \
               FROM public.contact_numbers \
              WHERE school_id = (SELECT app.current_school_id()) AND person_id = $1 \
              ORDER BY starts_on DESC, ends_on DESC NULLS FIRST, created_at DESC, id DESC",
            &[(&person_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(NumberRow { masked: r.try_get(0)?, starts_on: r.try_get(1)?, ends_on: r.try_get(2)?, ended_reason: r.try_get(3)?, verified: r.try_get(4)? })
        })
        .collect()
}

/// One desk check: the guardian's identity, the chosen links and, when asked, the current number,
/// with the same actor, time and kind of document.
#[derive(Clone, Debug)]
pub struct DeskCheck<'a> {
    pub guardian_id: Uuid,
    pub document: VerificationDocument,
    /// The students whose links to stamp; `None` stamps every current link of the guardian.
    pub student_ids: Option<&'a [Uuid]>,
    /// Stamp the current number. The caller passes true only for a holder of `contact_visibility`.
    pub verify_number: bool,
    pub today: chrono::NaiveDate,
}

/// What a desk check stamped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verified {
    pub links: usize,
    pub number: bool,
}

/// Stamps a desk verification in one statement and audits it (`guardian.verified`, the document kind
/// in `changes`, never the document's number). `None` when the guardian is not in this school.
pub async fn verify(tx: &impl GenericClient, actor: &Actor, request_id: Uuid, check: &DeskCheck<'_>) -> Result<Option<Verified>> {
    let doc = check.document.as_str();
    let students: Option<Vec<Uuid>> = check.student_ids.map(<[Uuid]>::to_vec);
    let rows = tx
        .query_typed(
            "WITH g AS ( \
                UPDATE public.guardians SET identity_verified_at = now(), identity_verified_by = $3, \
                       identity_verification_document = $2::text::verification_document \
                 WHERE school_id = (SELECT app.current_school_id()) AND id = $1 RETURNING id, person_id), \
              l AS ( \
                UPDATE public.guardian_links l SET verified_at = now(), verified_by = $3, verification_document = $2::text::verification_document \
                  FROM g WHERE l.guardian_id = g.id AND l.starts_on <= $5 AND (l.ends_on IS NULL OR $5 < l.ends_on) \
                   AND ($4::uuid[] IS NULL OR l.student_id = ANY ($4)) RETURNING l.id), \
              n AS ( \
                UPDATE public.contact_numbers n SET verified_at = now(), verified_by = $3, verification_document = $2::text::verification_document \
                  FROM g WHERE $6 AND n.person_id = g.person_id AND n.ends_on IS NULL RETURNING n.id) \
             SELECT (SELECT count(*) FROM g), (SELECT count(*) FROM l), (SELECT count(*) FROM n)",
            &[
                (&check.guardian_id, Type::UUID),
                (&doc, Type::TEXT),
                (&actor.membership_id, Type::UUID),
                (&students, Type::UUID_ARRAY),
                (&check.today, Type::DATE),
                (&check.verify_number, Type::BOOL),
            ],
        )
        .await?;
    let row = rows.first().ok_or_else(|| crate::Error::Data("the desk check returned no row".into()))?;
    let found: i64 = row.try_get(0)?;
    if found == 0 {
        return Ok(None);
    }
    let links = usize::try_from(row.try_get::<_, i64>(1)?).unwrap_or(0);
    let number = row.try_get::<_, i64>(2)? > 0;
    crate::audit::audit(
        tx,
        actor,
        request_id,
        &crate::audit::AuditEvent::new(crate::audit::actions::GUARDIAN_VERIFIED, "guardian", check.guardian_id)
            .change("document", serde_json::Value::Null, serde_json::json!(doc))
            .change("links", serde_json::Value::Null, serde_json::json!(links))
            .change("number_verified", serde_json::Value::Null, serde_json::json!(number)),
    )
    .await?;
    Ok(Some(Verified { links, number }))
}

/// What a guardian correction changes. `None` leaves a field as it is.
#[derive(Clone, Debug, Default)]
pub struct GuardianChanges {
    pub name_ar: Option<Option<String>>,
    pub name_latin: Option<Option<String>>,
    /// `Some(None)` removes the address. Needs `contact_visibility`: the caller checks.
    pub email: Option<Option<String>>,
    pub contact_language: Option<ContactLanguage>,
}

/// Why a correction wrote nothing.
#[derive(Debug)]
pub enum UpdateGuardianError {
    NotFound,
    /// Neither an Arabic nor a Latin name is left.
    NameMissing,
    /// Another person of the school already has this address (`email_in_use`).
    EmailInUse,
    Db(crate::Error),
}

impl From<crate::Error> for UpdateGuardianError {
    fn from(e: crate::Error) -> Self {
        UpdateGuardianError::Db(e)
    }
}

impl From<tokio_postgres::Error> for UpdateGuardianError {
    fn from(e: tokio_postgres::Error) -> Self {
        UpdateGuardianError::Db(crate::Error::Postgres(e))
    }
}

/// Corrects a guardian's name, language and email, audited as `guardian.updated`. The audit trail
/// holds the email only as `…@domain`. Returns the fields that changed (none: nothing was written).
pub async fn update(
    tx: &impl GenericClient,
    actor: &Actor,
    request_id: Uuid,
    guardian_id: Uuid,
    changes: &GuardianChanges,
) -> std::result::Result<Vec<&'static str>, UpdateGuardianError> {
    let Some(current) = get(tx, guardian_id).await? else { return Err(UpdateGuardianError::NotFound) };
    let mut event = crate::audit::AuditEvent::new(crate::audit::actions::GUARDIAN_UPDATED, "guardian", guardian_id);
    let mut changed: Vec<&'static str> = Vec::new();

    let ar = changes.name_ar.clone().unwrap_or_else(|| current.name_ar.clone());
    let latin = changes.name_latin.clone().unwrap_or_else(|| current.name_latin.clone());
    let (ar, latin) = domain::students::check_name(ar.as_deref(), latin.as_deref()).map_err(|_| UpdateGuardianError::NameMissing)?;
    if ar != current.name_ar {
        changed.push("name_ar");
        event = event.change("name_ar", serde_json::json!(current.name_ar), serde_json::json!(ar));
    }
    if latin != current.name_latin {
        changed.push("name_latin");
        event = event.change("name_latin", serde_json::json!(current.name_latin), serde_json::json!(latin));
    }
    if let Some(language) = changes.contact_language.filter(|l| *l != current.contact_language) {
        changed.push("contact_language");
        event = event.change("contact_language", serde_json::json!(current.contact_language.as_str()), serde_json::json!(language.as_str()));
    }
    let new_email = changes.email.as_ref().map(|e| e.as_deref().map(str::trim).filter(|e| !e.is_empty()));
    let email_changed = new_email.is_some_and(|e| e != current.email.as_deref());
    if email_changed {
        changed.push("email");
        let old = current.email.as_deref().map(crate::audit::redact_email);
        let new = new_email.flatten().map(crate::audit::redact_email);
        event = event.change("email", serde_json::json!(old), serde_json::json!(new));
    }
    if changed.is_empty() {
        return Ok(changed);
    }
    if changed.contains(&"name_ar") || changed.contains(&"name_latin") {
        crate::persons::update_person_names(tx, current.person_id, ar.as_deref(), latin.as_deref()).await?;
    }
    if email_changed {
        match crate::persons::set_person_email(tx, current.person_id, new_email.flatten()).await? {
            crate::persons::EmailChange::Taken => return Err(UpdateGuardianError::EmailInUse),
            crate::persons::EmailChange::NoSuchPerson => return Err(UpdateGuardianError::NotFound),
            crate::persons::EmailChange::Changed { .. } => {}
        }
    }
    if let Some(language) = changes.contact_language.filter(|l| *l != current.contact_language) {
        tx.execute_typed(
            "UPDATE public.guardians SET contact_language = $2::text::contact_language WHERE id = $1",
            &[(&guardian_id, Type::UUID), (&language.as_str(), Type::TEXT)],
        )
        .await?;
    }
    crate::audit::audit(tx, actor, request_id, &event).await?;
    Ok(changed)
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
