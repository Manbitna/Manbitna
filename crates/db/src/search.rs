//! Student, guardian and number search (feature 002 T055; research R5, R6): the directory queries
//! over `persons.name_search`, the school number and the registered number.
//!
//! - [`students`] is **one statement** that matches a student by their own name and school number,
//!   by a linked guardian's name and, only for a caller holding `contact_visibility`, by the last
//!   four or more digits of a guardian's number. Each hit says why it matched ([`MatchedVia`]).
//!   Names are compared after `arabic::normalise`, so a diacritic-free query finds the vowelled
//!   name and `أ/إ/آ/ا`, `ة/ه`, `ى/ي` do not matter.
//! - The order is: names that start with the query first, then the normalised name (`COLLATE "C"`),
//!   then the id. [`Cursor`] carries those three keys, so paging is stable.
//! - A teacher's results are restricted to `app.student_ids_in_reach` (feature 003) in the same
//!   statement; the school comes from the request context only.
//! - [`guardians`] is the guardian-first view of the same search (`GET /guardians`).
//! - [`queue`] lists the applicants and the students the office has work on (the enrolment queue of
//!   the administrator's and director's homes).
//! - The attention flags ([`Attention`]) are computed by the same statement.
//!
//! A student or guardian context gets nothing from any of these (they reach their own records
//! through their own pages); the check is in the statements, under the pages' own policy check.
//!
//! The permission to search numbers is read **inside the statement** from the unforgeable request
//! context (`app.current_permissions()`), never from a parameter, so a caller cannot ask for it.
//! No number is returned from here except through `app.reveal_contact_number`, which the guardian
//! search uses for the numbers it shows; the student search returns none.

use chrono::NaiveDate;
use domain::students::{Relationship, Sex, StudentStatus};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::guardians::like_pattern;
use crate::numbers::RevealedNumber;
use crate::{Error, Result};

/// The default page size; the largest a caller may ask for is [`MAX_PAGE_SIZE`].
pub const PAGE_SIZE: i64 = 25;
pub const MAX_PAGE_SIZE: i64 = 100;
/// The enrolment queue of a home shows at most this many students.
pub const QUEUE_SIZE: i64 = 20;

/// Why a student matched a query (`matched_via`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchedVia {
    /// The student's own name or school ID.
    Student,
    /// A linked guardian's name.
    GuardianName,
    /// The last digits of a linked guardian's number (only for `contact_visibility`).
    GuardianPhone,
}

impl MatchedVia {
    pub fn as_str(self) -> &'static str {
        match self {
            MatchedVia::Student => "student",
            MatchedVia::GuardianName => "guardian_name",
            MatchedVia::GuardianPhone => "guardian_phone",
        }
    }

    pub fn parse(text: &str) -> Option<MatchedVia> {
        match text {
            "student" => Some(MatchedVia::Student),
            "guardian_name" => Some(MatchedVia::GuardianName),
            "guardian_phone" => Some(MatchedVia::GuardianPhone),
            _ => None,
        }
    }
}

/// A reason a record needs office work (the five values of openapi `Attention`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    /// No current guardian link.
    NoGuardian,
    /// No current guardian has a registered number.
    NoPhone,
    /// A current guardian's number was never verified at the desk.
    UnverifiedPhone,
    /// A current link's relationship was never verified at the desk.
    UnverifiedLink,
    /// No current link is the payer's.
    NoPayer,
}

impl Attention {
    pub const ALL: [Attention; 5] =
        [Attention::NoGuardian, Attention::NoPhone, Attention::UnverifiedPhone, Attention::UnverifiedLink, Attention::NoPayer];

    pub fn as_str(self) -> &'static str {
        match self {
            Attention::NoGuardian => "no_guardian",
            Attention::NoPhone => "no_phone",
            Attention::UnverifiedPhone => "unverified_phone",
            Attention::UnverifiedLink => "unverified_link",
            Attention::NoPayer => "no_payer",
        }
    }

    pub fn parse(text: &str) -> Option<Attention> {
        Attention::ALL.into_iter().find(|a| a.as_str() == text)
    }

    /// The Fluent message of the filter's label.
    pub fn message_key(self) -> &'static str {
        match self {
            Attention::NoGuardian => "attention-no-guardian",
            Attention::NoPhone => "attention-no-phone",
            Attention::UnverifiedPhone => "attention-unverified-phone",
            Attention::UnverifiedLink => "attention-unverified-link",
            Attention::NoPayer => "attention-no-payer",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Cursor

/// Where the next page starts: the three sort keys of the last row (rank, normalised name, id).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub rank: i16,
    pub name: String,
    pub id: Uuid,
}

impl Cursor {
    /// An opaque URL-safe text: `rank.id.hex(name)`.
    pub fn encode(&self) -> String {
        let mut hex = String::with_capacity(self.name.len() * 2);
        for b in self.name.as_bytes() {
            hex.push_str(&format!("{b:02x}"));
        }
        format!("{}.{}.{hex}", self.rank, self.id.simple())
    }

    /// `None` for anything this module did not write.
    pub fn decode(text: &str) -> Option<Cursor> {
        let mut parts = text.splitn(3, '.');
        let rank: i16 = parts.next()?.parse().ok().filter(|r| (0..=1).contains(r))?;
        let id = Uuid::parse_str(parts.next()?).ok()?;
        let hex = parts.next()?;
        if hex.len() % 2 != 0 || !hex.is_ascii() {
            return None;
        }
        let bytes: Option<Vec<u8>> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok()).collect();
        Some(Cursor { rank, name: String::from_utf8(bytes?).ok()?, id })
    }
}

/// Clamps a requested page size to `1..=MAX_PAGE_SIZE`, defaulting to [`PAGE_SIZE`].
pub fn page_size(requested: Option<i64>) -> i64 {
    requested.map_or(PAGE_SIZE, |n| n.clamp(1, MAX_PAGE_SIZE))
}

// ---------------------------------------------------------------------------------------------
// The query text

/// A query turned into what the statements take.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    /// `%token%`, escaped, one per normalised word.
    pub any: Vec<String>,
    /// Whether the word contains a digit: it may then match a school ID.
    pub has_digit: Vec<bool>,
    /// The whole normalised query as a `key%` prefix pattern, for the ranking.
    pub prefix: String,
    /// The digits of a phone-like query (four or more digits, nothing but digits and phone
    /// punctuation), without the leading zeros of a domestic number.
    pub phone: Option<String>,
}

impl Terms {
    pub fn is_empty(&self) -> bool {
        self.any.is_empty()
    }
}

/// Splits a query for search (research R5): normalise, split into words, and recognise a number.
pub fn terms(q: &str) -> Terms {
    let key = arabic::normalise(q);
    if key.is_empty() {
        return Terms::default();
    }
    let words: Vec<&str> = key.split(' ').filter(|w| !w.is_empty()).collect();
    let phone_like = key.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '.' | '(' | ')' | '/'));
    let digits: String = key.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0').to_string();
    let phone = (phone_like && digits.len() >= 4).then_some(digits);
    let escape = |text: &str| {
        let mut p = like_pattern(text);
        // `like_pattern` wraps with `%` on both sides; the prefix pattern wants only the trailing one.
        p.remove(0);
        p
    };
    Terms {
        any: words.iter().map(|w| like_pattern(w)).collect(),
        has_digit: words.iter().map(|w| w.chars().any(|c| c.is_ascii_digit())).collect(),
        prefix: escape(&key),
        phone,
    }
}

// ---------------------------------------------------------------------------------------------
// Students

/// Which students the caller may look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// The whole school (office roles, and a finance officer with `tuition`).
    School,
    /// A teacher's students: those of `app.student_ids_in_reach(membership, today)`.
    Reach { membership_id: Uuid },
}

/// A student search.
#[derive(Clone, Debug)]
pub struct StudentSearch<'a> {
    pub q: &'a str,
    /// The statuses to list; empty means the current ones (`applicant` and `enrolled`): archived
    /// students are absent unless asked for.
    pub statuses: &'a [StudentStatus],
    pub attention: Option<Attention>,
    pub cursor: Option<&'a Cursor>,
    pub limit: i64,
    /// The school-local date: links, numbers and reach are read on it.
    pub today: NaiveDate,
    pub scope: Scope,
    /// Whether linked guardians' names (and, with `contact_visibility`, numbers) are searched.
    /// False for a role that may not see guardians of every student (a finance officer).
    pub through_guardians: bool,
}

/// A guardian as a hit names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardianBrief {
    pub guardian_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub relationship: Option<Relationship>,
}

/// One student of a result page. Never carries a number or an email.
#[derive(Clone, Debug)]
pub struct StudentHit {
    pub student_id: Uuid,
    pub person_id: Uuid,
    pub school_number: String,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub sex: Sex,
    pub status: StudentStatus,
    pub adult_learner: bool,
    /// The caller narrows it for their role (a teacher and a finance officer do not see it).
    pub date_of_birth: NaiveDate,
    /// `None` when the query was empty.
    pub matched_via: Option<MatchedVia>,
    /// The guardian the hit matched through, for `matched_via` other than `student`.
    pub via: Option<GuardianBrief>,
    /// The guardian with the first priority today.
    pub primary: Option<GuardianBrief>,
    pub attention: Vec<Attention>,
    /// 049: read with the row so the list costs no extra statement. Show it only with `ManageInsurance`.
    pub insured: bool,
}

/// A page of hits and where the next one starts.
#[derive(Clone, Debug)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<Cursor>,
}

/// The facts of a student's links that the attention flags and the queue read. Over the alias `s`,
/// with `$1` the date.
pub(crate) const ATTENTION: &str = "\
    CROSS JOIN LATERAL (SELECT \
        NOT EXISTS (SELECT 1 FROM public.guardian_links l \
                     WHERE l.school_id = s.school_id AND l.student_id = s.id \
                       AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on)) AS no_guardian, \
        NOT EXISTS (SELECT 1 FROM public.guardian_links l \
                      JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                      JOIN public.contact_numbers n ON n.school_id = g.school_id AND n.person_id = g.person_id \
                     WHERE l.school_id = s.school_id AND l.student_id = s.id \
                       AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                       AND n.starts_on <= $1 AND (n.ends_on IS NULL OR $1 < n.ends_on)) AS no_phone, \
        EXISTS (SELECT 1 FROM public.guardian_links l \
                  JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                  JOIN public.contact_numbers n ON n.school_id = g.school_id AND n.person_id = g.person_id \
                 WHERE l.school_id = s.school_id AND l.student_id = s.id \
                   AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                   AND n.starts_on <= $1 AND (n.ends_on IS NULL OR $1 < n.ends_on) \
                   AND n.verified_at IS NULL) AS unverified_phone, \
        EXISTS (SELECT 1 FROM public.guardian_links l \
                 WHERE l.school_id = s.school_id AND l.student_id = s.id \
                   AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                   AND l.verified_at IS NULL) AS unverified_link, \
        NOT EXISTS (SELECT 1 FROM public.guardian_links l \
                     WHERE l.school_id = s.school_id AND l.student_id = s.id AND l.is_payer \
                       AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on)) AS no_payer) a";

/// The primary guardian of the student today (the first priority), over `s`, with `$1` the date.
const PRIMARY: &str = "\
    LEFT JOIN LATERAL (SELECT g.id AS id, gp.name_ar AS name_ar, gp.name_latin AS name_latin, l.relationship::text AS relationship \
                         FROM public.guardian_links l \
                         JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                         JOIN public.persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id \
                        WHERE l.school_id = s.school_id AND l.student_id = s.id \
                          AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                        ORDER BY l.priority, l.starts_on, l.id LIMIT 1) pg ON true";

/// The columns every student statement returns, in the order [`hit_of`] reads them.
const COLUMNS: &str = "\
    s.id, s.person_id, s.school_number, p.name_ar, p.name_latin, s.sex::text, s.status::text, s.adult_learner, s.date_of_birth, \
    pg.id, pg.name_ar, pg.name_latin, pg.relationship, \
    a.no_guardian, a.no_phone, a.unverified_phone, a.unverified_link, a.no_payer";

fn brief(id: Option<Uuid>, name_ar: Option<String>, name_latin: Option<String>, relationship: Option<String>) -> Option<GuardianBrief> {
    Some(GuardianBrief { guardian_id: id?, name_ar, name_latin, relationship: relationship.as_deref().and_then(Relationship::parse) })
}

fn hit_of(r: &tokio_postgres::Row) -> Result<StudentHit> {
    let sex: String = r.try_get(5)?;
    let status: String = r.try_get(6)?;
    let flags: [bool; 5] = [r.try_get(13)?, r.try_get(14)?, r.try_get(15)?, r.try_get(16)?, r.try_get(17)?];
    Ok(StudentHit {
        student_id: r.try_get(0)?,
        person_id: r.try_get(1)?,
        school_number: r.try_get(2)?,
        name_ar: r.try_get(3)?,
        name_latin: r.try_get(4)?,
        sex: Sex::parse(&sex).ok_or_else(|| Error::Data(format!("unknown sex `{sex}`")))?,
        status: StudentStatus::parse(&status).ok_or_else(|| Error::Data(format!("unknown status `{status}`")))?,
        adult_learner: r.try_get(7)?,
        date_of_birth: r.try_get(8)?,
        matched_via: None,
        via: None,
        primary: brief(r.try_get(9)?, r.try_get(10)?, r.try_get(11)?, r.try_get(12)?),
        attention: Attention::ALL.iter().zip(flags).filter(|(_, on)| *on).map(|(a, _)| *a).collect(),
        insured: false,
    })
}

/// The statuses a search lists: the asked ones, or the current ones.
fn status_texts(statuses: &[StudentStatus]) -> Vec<&'static str> {
    if statuses.is_empty() {
        vec![StudentStatus::Applicant.as_str(), StudentStatus::Enrolled.as_str()]
    } else {
        statuses.iter().map(|s| s.as_str()).collect()
    }
}

/// The data view's narrowing of the student directory (046), on top of a [`StudentSearch`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Narrow<'a> {
    /// Students with an enrolment in this group today.
    pub group: Option<Uuid>,
    /// Students with no enrolment in any group today («بلا مجموعة», FR-024).
    pub ungrouped: bool,
    /// Students this import created (FR-031).
    pub import: Option<Uuid>,
    pub guardian: Option<GuardianFilter>,
    /// The view «يحتاج متابعة»: students with something missing about their guardians.
    pub flagged: bool,
    /// The selected rows of a print. An id out of the caller's reach matches nothing.
    pub ids: Option<&'a [Uuid]>,
    /// By name, last first; paged with `offset` instead of the cursor.
    pub descending: bool,
    pub offset: i64,
    /// The `insurance` filter (049); set only for a caller with `ManageInsurance`.
    pub insured: Option<bool>,
}

/// The `guardian` filter of the students list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardianFilter {
    None,
    Unverified,
}

impl GuardianFilter {
    pub const ALL: [GuardianFilter; 2] = [GuardianFilter::None, GuardianFilter::Unverified];

    pub const fn as_str(self) -> &'static str {
        match self {
            GuardianFilter::None => "none",
            GuardianFilter::Unverified => "unverified",
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.as_str() == word)
    }
}

/// The view counts of the students list, over everything the caller may list, and the size of the
/// current result.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StudentCounts {
    pub enrolled: i64,
    pub attention: i64,
    pub applicant: i64,
    pub archived: i64,
    pub total: i64,
}

/// Something is missing about the guardians (the attention view and its count).
const FLAGGED: &str = "(a.no_guardian OR a.no_phone OR a.unverified_phone OR a.unverified_link)";

/// The students the caller may list, with the search matched (`m`), shared by the rows and the
/// counts so that they cannot differ.
fn students_from() -> String {
    format!(
        "FROM public.students s \
           JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
          CROSS JOIN LATERAL (SELECT \
                (SELECT app.current_actor_kind()) = 'user' \
                AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
                AND 'contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])) AS may_contact) c \
          {ATTENTION} \
          {PRIMARY} \
          CROSS JOIN LATERAL (SELECT \
                NOT EXISTS (SELECT 1 FROM unnest($2::text[], $3::bool[]) t(pat, has_digit) \
                             WHERE NOT (p.name_search LIKE t.pat OR (t.has_digit AND lower(s.school_number) LIKE t.pat))) AS by_student, \
                NOT EXISTS (SELECT 1 FROM unnest($2::text[], $3::bool[]) t(pat, has_digit) \
                             WHERE NOT (p.name_search LIKE t.pat OR (t.has_digit AND lower(s.school_number) LIKE t.pat) \
                                OR EXISTS (SELECT 1 FROM public.guardian_links l \
                                             JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                                             JOIN public.persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id \
                                            WHERE l.school_id = s.school_id AND l.student_id = s.id \
                                              AND $13::bool \
                                              AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                                              AND gp.name_search LIKE t.pat))) AS by_any, \
                ($4::text IS NOT NULL AND $13::bool AND c.may_contact AND EXISTS ( \
                    SELECT 1 FROM public.guardian_links l \
                      JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                      JOIN public.contact_numbers n ON n.school_id = g.school_id AND n.person_id = g.person_id \
                     WHERE l.school_id = s.school_id AND l.student_id = s.id \
                       AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                       AND n.starts_on <= $1 AND (n.ends_on IS NULL OR $1 < n.ends_on) \
                       AND n.number_e164 LIKE '%' || $4::text)) AS by_phone) m"
    )
}

/// The caller's school, role and reach.
const IN_SCOPE: &str = "s.school_id = (SELECT app.current_school_id()) \
            AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
            AND ($7::uuid IS NULL OR s.id IN (SELECT app.student_ids_in_reach($7::uuid, $1)))";

/// The view, the search and the filters of the current result.
fn current_result() -> String {
    let insured = crate::insurance::insured_sql("s.school_id", "s.person_id");
    format!(
        "s.status::text = ANY ($6::text[]) \
            AND (cardinality($2::text[]) = 0 OR m.by_any OR m.by_phone) \
            AND ($8::text IS NULL OR CASE $8::text \
                    WHEN 'no_guardian' THEN a.no_guardian WHEN 'no_phone' THEN a.no_phone \
                    WHEN 'unverified_phone' THEN a.unverified_phone WHEN 'unverified_link' THEN a.unverified_link \
                    WHEN 'no_payer' THEN a.no_payer ELSE false END) \
            AND ($14::uuid IS NULL OR EXISTS (SELECT 1 FROM public.group_enrolments e \
                    WHERE e.school_id = s.school_id AND e.student_id = s.id AND e.group_id = $14 \
                      AND e.starts_on <= $1 AND (e.ends_on IS NULL OR $1 < e.ends_on))) \
            AND (NOT $20::bool OR NOT EXISTS (SELECT 1 FROM public.group_enrolments e \
                    WHERE e.school_id = s.school_id AND e.student_id = s.id \
                      AND e.starts_on <= $1 AND (e.ends_on IS NULL OR $1 < e.ends_on))) \
            AND ($21::uuid IS NULL OR EXISTS (SELECT 1 FROM public.import_rows r \
                    WHERE r.school_id = s.school_id AND r.batch_id = $21 AND r.student_id = s.id AND r.outcome = 'created')) \
            AND ($15::text IS NULL OR CASE $15::text WHEN 'none' THEN a.no_guardian ELSE a.unverified_link OR a.unverified_phone END) \
            AND ($16::uuid[] IS NULL OR s.id = ANY ($16::uuid[])) \
            AND (NOT $17::bool OR {FLAGGED}) \
            AND ($19::bool IS NULL OR {insured} = $19)"
    )
}

/// Runs one of the two student statements with their shared parameters.
async fn student_rows(tx: &impl GenericClient, sql: &str, search: &StudentSearch<'_>, narrow: &Narrow<'_>, limit: i64) -> Result<Vec<tokio_postgres::Row>> {
    let t = terms(search.q);
    let statuses = status_texts(search.statuses);
    let membership = match search.scope {
        Scope::School => None,
        Scope::Reach { membership_id } => Some(membership_id),
    };
    let attention = search.attention.map(Attention::as_str);
    let (c_rank, c_name, c_id): (Option<i16>, Option<&str>, Option<Uuid>) = match search.cursor {
        Some(c) if !narrow.descending => (Some(c.rank), Some(c.name.as_str()), Some(c.id)),
        _ => (None, None, None),
    };
    let guardian = narrow.guardian.map(GuardianFilter::as_str);
    Ok(tx
        .query_typed(
            sql,
            &[
                (&search.today, Type::DATE),
                (&t.any, Type::TEXT_ARRAY),
                (&t.has_digit, Type::BOOL_ARRAY),
                (&t.phone, Type::TEXT),
                (&t.prefix, Type::TEXT),
                (&statuses, Type::TEXT_ARRAY),
                (&membership, Type::UUID),
                (&attention, Type::TEXT),
                (&c_rank, Type::INT2),
                (&c_name, Type::TEXT),
                (&c_id, Type::UUID),
                (&limit, Type::INT8),
                (&search.through_guardians, Type::BOOL),
                (&narrow.group, Type::UUID),
                (&guardian, Type::TEXT),
                (&narrow.ids, Type::UUID_ARRAY),
                (&narrow.flagged, Type::BOOL),
                (&narrow.offset, Type::INT8),
                (&narrow.insured, Type::BOOL),
                (&narrow.ungrouped, Type::BOOL),
                (&narrow.import, Type::UUID),
            ],
        )
        .await?)
}

/// Searches the students of the caller's school (see the module text). One statement.
pub async fn students(tx: &impl GenericClient, search: &StudentSearch<'_>) -> Result<Page<StudentHit>> {
    students_narrowed(tx, search, &Narrow::default()).await
}

/// [`students`] with the data view's filters, selection and order.
pub async fn students_narrowed(tx: &impl GenericClient, search: &StudentSearch<'_>, narrow: &Narrow<'_>) -> Result<Page<StudentHit>> {
    let limit = search.limit.clamp(1, MAX_PAGE_SIZE) + 1;
    let order = if narrow.descending { "p.name_search COLLATE \"C\" DESC, s.id DESC" } else { "rank, p.name_search COLLATE \"C\", s.id" };
    let from = students_from();
    let result = current_result();
    let insured = crate::insurance::insured_sql("s.school_id", "s.person_id");
    let sql = format!(
        "SELECT {COLUMNS}, \
                CASE WHEN cardinality($2::text[]) = 0 THEN NULL \
                     WHEN m.by_student THEN 'student' WHEN m.by_any THEN 'guardian_name' ELSE 'guardian_phone' END, \
                v.id, v.name_ar, v.name_latin, v.relationship, \
                CASE WHEN p.name_search LIKE $5 OR lower(coalesce(p.name_latin, '')) LIKE $5 THEN 0 ELSE 1 END::int2 AS rank, \
                p.name_search, {insured} \
           {from} \
           LEFT JOIN LATERAL (SELECT g.id AS id, gp.name_ar AS name_ar, gp.name_latin AS name_latin, l.relationship::text AS relationship \
                                FROM public.guardian_links l \
                                JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                                JOIN public.persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id \
                               WHERE l.school_id = s.school_id AND l.student_id = s.id \
                                 AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on) \
                                 AND NOT m.by_student AND cardinality($2::text[]) > 0 \
                                 AND (EXISTS (SELECT 1 FROM unnest($2::text[]) t(pat) WHERE gp.name_search LIKE t.pat) \
                                      OR ($4::text IS NOT NULL AND c.may_contact AND EXISTS ( \
                                            SELECT 1 FROM public.contact_numbers n \
                                             WHERE n.school_id = g.school_id AND n.person_id = g.person_id \
                                               AND n.starts_on <= $1 AND (n.ends_on IS NULL OR $1 < n.ends_on) \
                                               AND n.number_e164 LIKE '%' || $4::text))) \
                               ORDER BY l.priority, l.starts_on, l.id LIMIT 1) v ON true \
          WHERE {IN_SCOPE} \
            AND {result} \
            AND ($9::int2 IS NULL OR ( \
                    CASE WHEN p.name_search LIKE $5 OR lower(coalesce(p.name_latin, '')) LIKE $5 THEN 0 ELSE 1 END::int2, \
                    p.name_search COLLATE \"C\", s.id) > ($9::int2, $10::text COLLATE \"C\", $11::uuid)) \
          ORDER BY {order} \
          LIMIT $12 OFFSET $18"
    );
    let rows = student_rows(tx, &sql, search, narrow, limit).await?;
    // The rank and the name come after the 18 + 1 + 4 columns above.
    let keys = 18 + 1 + 4;
    let mut items = Vec::with_capacity(rows.len());
    let mut last: Vec<Cursor> = Vec::with_capacity(rows.len());
    for r in &rows {
        let mut hit = hit_of(r)?;
        let via: Option<String> = r.try_get(18)?;
        hit.matched_via = via.as_deref().and_then(MatchedVia::parse);
        hit.via = brief(r.try_get(19)?, r.try_get(20)?, r.try_get(21)?, r.try_get(22)?);
        hit.insured = r.try_get(keys + 2)?;
        last.push(Cursor { rank: r.try_get(keys)?, name: r.try_get(keys + 1)?, id: hit.student_id });
        items.push(hit);
    }
    let more = i64::try_from(items.len()).unwrap_or(i64::MAX) >= limit;
    let size = usize::try_from(limit - 1).unwrap_or(0);
    let next = if more { last.get(size.saturating_sub(1)).cloned() } else { None };
    items.truncate(size);
    Ok(Page { items, next })
}

/// The counts of every view and the size of the current result, in one statement.
pub async fn student_counts(tx: &impl GenericClient, search: &StudentSearch<'_>, narrow: &Narrow<'_>) -> Result<StudentCounts> {
    let from = students_from();
    let result = current_result();
    let sql = format!(
        "SELECT count(*) FILTER (WHERE s.status = 'enrolled'), \
                count(*) FILTER (WHERE s.status = 'enrolled' AND {FLAGGED}), \
                count(*) FILTER (WHERE s.status = 'applicant'), \
                count(*) FILTER (WHERE s.status IN ('withdrawn', 'graduated')), \
                count(*) FILTER (WHERE {result}) \
           {from} \
          WHERE {IN_SCOPE}"
    );
    let rows = student_rows(tx, &sql, search, narrow, 1).await?;
    let r = rows.first().ok_or_else(|| Error::Data("counts returned no row".into()))?;
    Ok(StudentCounts { enrolled: r.try_get(0)?, attention: r.try_get(1)?, applicant: r.try_get(2)?, archived: r.try_get(3)?, total: r.try_get(4)? })
}

/// The groups each of `students` is in on `on`, by label.
pub async fn student_groups(tx: &impl GenericClient, students: &[Uuid], on: NaiveDate) -> Result<std::collections::HashMap<Uuid, Vec<(Uuid, String)>>> {
    let rows = tx
        .query_typed(
            "SELECT e.student_id, g.id, g.label \
               FROM public.group_enrolments e \
               JOIN public.groups g ON g.school_id = e.school_id AND g.id = e.group_id \
              WHERE e.school_id = (SELECT app.current_school_id()) AND e.student_id = ANY ($1) \
                AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on) \
              ORDER BY g.label, g.id",
            &[(&students, Type::UUID_ARRAY), (&on, Type::DATE)],
        )
        .await?;
    let mut out: std::collections::HashMap<Uuid, Vec<(Uuid, String)>> = Default::default();
    for r in &rows {
        out.entry(r.try_get(0)?).or_default().push((r.try_get(1)?, r.try_get(2)?));
    }
    Ok(out)
}

/// The choices of the `group` filter: the open groups, for a teacher those with a student in reach.
pub async fn student_group_choices(tx: &impl GenericClient, scope: Scope, on: NaiveDate) -> Result<Vec<(Uuid, String)>> {
    let membership = match scope {
        Scope::School => None,
        Scope::Reach { membership_id } => Some(membership_id),
    };
    let rows = tx
        .query_typed(
            "SELECT g.id, g.label FROM public.groups g \
              WHERE g.school_id = (SELECT app.current_school_id()) AND g.archived_at IS NULL \
                AND ($1::uuid IS NULL OR EXISTS (SELECT 1 FROM public.group_enrolments e \
                      WHERE e.school_id = g.school_id AND e.group_id = g.id \
                        AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on) \
                        AND e.student_id IN (SELECT app.student_ids_in_reach($1::uuid, $2)))) \
              ORDER BY g.label, g.id",
            &[(&membership, Type::UUID), (&on, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok((r.try_get(0)?, r.try_get(1)?))).collect()
}

/// The enrolment queue of the office homes: applicants first, then enrolled students with no
/// guardian, no number, an unverified number or an unverified link; at most [`QUEUE_SIZE`]. No
/// number is read, only whether there is one.
pub async fn queue(tx: &impl GenericClient, today: NaiveDate) -> Result<Vec<StudentHit>> {
    let sql = format!(
        "SELECT {COLUMNS} \
           FROM public.students s \
           JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id \
          {ATTENTION} \
          {PRIMARY} \
          WHERE s.school_id = (SELECT app.current_school_id()) \
            AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
            AND (s.status = 'applicant' \
                 OR (s.status = 'enrolled' AND (a.no_guardian OR a.no_phone OR a.unverified_phone OR a.unverified_link))) \
          ORDER BY (s.status <> 'applicant'), p.name_search COLLATE \"C\", s.id \
          LIMIT $2"
    );
    let limit = QUEUE_SIZE;
    let rows = tx.query_typed(&sql, &[(&today, Type::DATE), (&limit, Type::INT8)]).await?;
    rows.iter().map(hit_of).collect()
}

// ---------------------------------------------------------------------------------------------
// Guardians

/// A guardian search.
#[derive(Clone, Debug)]
pub struct GuardianSearch<'a> {
    pub q: &'a str,
    pub cursor: Option<&'a Cursor>,
    pub limit: i64,
    pub today: NaiveDate,
}

/// A guardian as the guardian-first search lists them.
#[derive(Clone, Debug)]
pub struct GuardianHit {
    pub guardian_id: Uuid,
    pub person_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    /// Current links.
    pub children: i64,
    pub identity_verified: bool,
    /// The registered number, only for a caller holding `contact_visibility` (through
    /// `app.reveal_contact_number`).
    pub number: Option<RevealedNumber>,
}

/// Guardians matching `q` by name and, with `contact_visibility`, by the last digits of their
/// number, first the names that start with the query. Whether the caller may search guardians at
/// all (`SearchGuardians`) is decided before this is called.
pub async fn guardians(tx: &impl GenericClient, search: &GuardianSearch<'_>) -> Result<Page<GuardianHit>> {
    let t = terms(search.q);
    let (c_rank, c_name, c_id): (Option<i16>, Option<&str>, Option<Uuid>) = match search.cursor {
        Some(c) => (Some(c.rank), Some(c.name.as_str()), Some(c.id)),
        None => (None, None, None),
    };
    let limit = search.limit.clamp(1, MAX_PAGE_SIZE) + 1;
    let sql = "\
        SELECT g.id, g.person_id, p.name_ar, p.name_latin, \
               (SELECT count(*) FROM public.guardian_links l \
                 WHERE l.school_id = g.school_id AND l.guardian_id = g.id \
                   AND l.starts_on <= $1 AND (l.ends_on IS NULL OR $1 < l.ends_on)), \
               g.identity_verified_at IS NOT NULL, \
               n.contact_number_id, n.number_e164, n.verified_at, \
               CASE WHEN p.name_search LIKE $4 OR lower(coalesce(p.name_latin, '')) LIKE $4 THEN 0 ELSE 1 END::int2 AS rank, \
               p.name_search \
          FROM public.guardians g \
          JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id \
         CROSS JOIN LATERAL (SELECT \
               (SELECT app.current_actor_kind()) = 'user' \
               AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
               AND 'contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])) AS may_contact) c \
          LEFT JOIN LATERAL app.reveal_contact_number(g.person_id, $1) n ON c.may_contact \
         WHERE g.school_id = (SELECT app.current_school_id()) AND p.archived_at IS NULL AND g.merged_into IS NULL \
           AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian') \
           AND (NOT EXISTS (SELECT 1 FROM unnest($2::text[]) t(pat) WHERE NOT (p.name_search LIKE t.pat)) \
                OR ($3::text IS NOT NULL AND c.may_contact AND EXISTS ( \
                      SELECT 1 FROM public.contact_numbers cn \
                       WHERE cn.school_id = g.school_id AND cn.person_id = g.person_id \
                         AND cn.starts_on <= $1 AND (cn.ends_on IS NULL OR $1 < cn.ends_on) \
                         AND cn.number_e164 LIKE '%' || $3::text))) \
           AND ($5::int2 IS NULL OR ( \
                   CASE WHEN p.name_search LIKE $4 OR lower(coalesce(p.name_latin, '')) LIKE $4 THEN 0 ELSE 1 END::int2, \
                   p.name_search COLLATE \"C\", g.id) > ($5::int2, $6::text COLLATE \"C\", $7::uuid)) \
         ORDER BY rank, p.name_search COLLATE \"C\", g.id \
         LIMIT $8";
    let rows = tx
        .query_typed(
            sql,
            &[
                (&search.today, Type::DATE),
                (&t.any, Type::TEXT_ARRAY),
                (&t.phone, Type::TEXT),
                (&t.prefix, Type::TEXT),
                (&c_rank, Type::INT2),
                (&c_name, Type::TEXT),
                (&c_id, Type::UUID),
                (&limit, Type::INT8),
            ],
        )
        .await?;
    let mut items = Vec::with_capacity(rows.len());
    let mut last = Vec::with_capacity(rows.len());
    for r in &rows {
        let number_id: Option<Uuid> = r.try_get(6)?;
        let number = match number_id {
            Some(contact_number_id) => Some(RevealedNumber { contact_number_id, number_e164: r.try_get(7)?, verified_at: r.try_get(8)? }),
            None => None,
        };
        let guardian_id: Uuid = r.try_get(0)?;
        items.push(GuardianHit {
            guardian_id,
            person_id: r.try_get(1)?,
            name_ar: r.try_get(2)?,
            name_latin: r.try_get(3)?,
            children: r.try_get(4)?,
            identity_verified: r.try_get(5)?,
            number,
        });
        last.push(Cursor { rank: r.try_get(9)?, name: r.try_get(10)?, id: guardian_id });
    }
    let more = i64::try_from(items.len()).unwrap_or(i64::MAX) >= limit;
    let size = usize::try_from(limit - 1).unwrap_or(0);
    let next = if more { last.get(size.saturating_sub(1)).cloned() } else { None };
    items.truncate(size);
    Ok(Page { items, next })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_normalised_and_split_into_words() {
        let t = terms("  مُحَمَّد   أَمِين ");
        assert_eq!(t.any, ["%محمد%", "%امين%"]);
        assert_eq!(t.prefix, "محمد امين%");
        assert_eq!(t.phone, None);
        assert!(terms("").is_empty());
        assert!(terms("   ").is_empty());
    }

    #[test]
    fn latin_and_school_ids_are_lowercased_and_marked_for_digits() {
        let t = terms("S26-001 Mohamed");
        assert_eq!(t.any, ["%s26-001%", "%mohamed%"]);
        assert_eq!(t.has_digit, [true, false]);
        assert_eq!(t.phone, None);
    }

    #[test]
    fn like_wildcards_in_a_query_are_escaped() {
        assert_eq!(terms("50%_").any, ["%50\\%\\_%"]);
        assert_eq!(terms("a_b").prefix, "a\\_b%");
    }

    #[test]
    fn a_number_is_four_or_more_digits_without_the_domestic_zero() {
        assert_eq!(terms("0555 11 22 33").phone.as_deref(), Some("555112233"));
        assert_eq!(terms("+213 555 112 233").phone.as_deref(), Some("213555112233"));
        assert_eq!(terms("١١٢٢٣٣").phone.as_deref(), Some("112233"), "Arabic-Indic digits are folded");
        assert_eq!(terms("2233").phone.as_deref(), Some("2233"));
        // Three digits are a name or a school ID, not a number; a name with digits is not a number.
        assert_eq!(terms("223").phone, None);
        assert_eq!(terms("طالب 0001").phone, None);
    }

    #[test]
    fn the_cursor_round_trips_and_refuses_what_it_did_not_write() {
        let c = Cursor { rank: 1, name: "محمد امين mohamed".into(), id: Uuid::from_u128(0x1234) };
        assert_eq!(Cursor::decode(&c.encode()), Some(c));
        for bad in ["", "x", "2.00000000000000000000000000001234.", "0.nothex.00", "0.00000000000000000000000000001234.abc", "0.00000000000000000000000000001234.zz"] {
            assert_eq!(Cursor::decode(bad), None, "{bad}");
        }
    }

    #[test]
    fn page_sizes_are_clamped() {
        assert_eq!(page_size(None), 25);
        assert_eq!(page_size(Some(0)), 1);
        assert_eq!(page_size(Some(500)), 100);
        assert_eq!(page_size(Some(40)), 40);
    }

    #[test]
    fn the_attention_values_are_the_contracts() {
        let names: Vec<&str> = Attention::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(names, ["no_guardian", "no_phone", "unverified_phone", "unverified_link", "no_payer"]);
        for a in Attention::ALL {
            assert_eq!(Attention::parse(a.as_str()), Some(a));
        }
        assert_eq!(Attention::parse("other"), None);
        for v in [MatchedVia::Student, MatchedVia::GuardianName, MatchedVia::GuardianPhone] {
            assert_eq!(MatchedVia::parse(v.as_str()), Some(v));
        }
    }
}
