//! Spreadsheet import rules (feature 002 T078; research R10): canonical rows, date parsing, the
//! issue codes and the name rules.
//!
//! Pure rules, no I/O. The browser island and the Android app only read a file and map its columns;
//! they send text. The Worker runs [`check_row`] over each uploaded row: it normalises the values
//! (digits folded, E.164 numbers through [`crate::phone`], sex and relationship words, dates), computes
//! the name keys and lists the issues it can know without the database. The matching against the
//! school's records (duplicates, shared numbers) is `app.analyse_import` in SQL.
//!
//! Dates are school-local; `today` is passed in.

use std::collections::BTreeSet;

use arabic::digits::fold_digits;
use chrono::NaiveDate;

use crate::phone;
use crate::students::{
    self, DateOfBirthError, DateOfBirthWarning, Relationship, SchoolNumberError, Sex,
};

/// The most rows in one batch.
pub const MAX_ROWS: usize = 2000;
/// The most rows in one chunk.
pub const CHUNK_ROWS: usize = 50;
/// The most guardian slots in one row.
pub const MAX_GUARDIANS: usize = 3;

// ---------------------------------------------------------------------------------------------
// Date formats and date parsing

/// `import_date_format`: how the dates of the file are written. `auto` refuses ambiguous ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFormat {
    Auto,
    Dmy,
    Mdy,
    Ymd,
}

impl DateFormat {
    pub const ALL: [DateFormat; 4] = [
        DateFormat::Auto,
        DateFormat::Dmy,
        DateFormat::Mdy,
        DateFormat::Ymd,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DateFormat::Auto => "auto",
            DateFormat::Dmy => "dmy",
            DateFormat::Mdy => "mdy",
            DateFormat::Ymd => "ymd",
        }
    }

    pub fn parse(text: &str) -> Option<DateFormat> {
        DateFormat::ALL.into_iter().find(|f| f.as_str() == text)
    }
}

/// What a date cell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateParse {
    Date(NaiveDate),
    /// Empty, not a date, or a day that does not exist.
    Invalid,
    /// `auto` and both of the first two numbers could be the day (`04/05/2015`).
    Ambiguous,
    /// A bare number of up to six digits: a spreadsheet date serial (or anything else), never trusted.
    Serial,
}

fn digits_only(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn ymd(y: u32, m: u32, d: u32) -> DateParse {
    i32::try_from(y)
        .ok()
        .and_then(|y| NaiveDate::from_ymd_opt(y, m, d))
        .map_or(DateParse::Invalid, DateParse::Date)
}

/// Reads one date. ISO (`2014-05-12`, a four-digit year first) is accepted in every format; with the
/// year last, the declared format says which of the first two numbers is the day, and `auto` decides
/// only when it can (a number over 12, or both equal).
pub fn parse_date(text: &str, format: DateFormat) -> DateParse {
    let t = fold_digits(text.trim());
    if t.is_empty() {
        return DateParse::Invalid;
    }
    if digits_only(&t) {
        return match t.len() {
            1..=6 => DateParse::Serial,
            8 if matches!(format, DateFormat::Auto | DateFormat::Ymd) => {
                let n = |r: std::ops::Range<usize>| t[r].parse::<u32>().unwrap_or(0);
                ymd(n(0..4), n(4..6), n(6..8))
            }
            _ => DateParse::Invalid,
        };
    }
    let parts: Vec<&str> = t
        .split(['/', '-', '.', ' ', '\\'])
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() != 3
        || !parts.iter().all(|p| digits_only(p))
        || parts.iter().any(|p| p.len() > 4)
    {
        return DateParse::Invalid;
    }
    let n: Vec<u32> = parts.iter().map(|p| p.parse().unwrap_or(0)).collect();
    if parts[0].len() == 4 {
        return ymd(n[0], n[1], n[2]);
    }
    if parts[2].len() != 4 {
        return DateParse::Invalid;
    }
    let (a, b, y) = (n[0], n[1], n[2]);
    match format {
        DateFormat::Dmy => ymd(y, b, a),
        DateFormat::Mdy => ymd(y, a, b),
        DateFormat::Ymd => DateParse::Invalid,
        DateFormat::Auto => {
            if a > 12 && b <= 12 {
                ymd(y, b, a)
            } else if (b > 12 && a <= 12) || (a == b && a <= 12) {
                ymd(y, a, b)
            } else if a <= 12 && b <= 12 {
                DateParse::Ambiguous
            } else {
                DateParse::Invalid
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Issues (data-model.md Import row.issues)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        }
    }
}

/// The issue codes of a row. The Worker finds the first group; `app.analyse_import` the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueCode {
    // Errors the Worker finds.
    NameMissing,
    DobInvalid,
    DobAmbiguous,
    DobSerial,
    SexInvalid,
    PhoneInvalid,
    RelationshipInvalid,
    EnrolledOnInvalid,
    SchoolNumberInvalid,
    NoGuardian,
    // Warnings the Worker finds.
    DobImplausible,
    // Found by the analysis in SQL.
    SchoolNumberTaken,
    SchoolNumberInFile,
    PossibleDuplicate,
    DuplicateInFile,
    PhoneShared,
    PhoneNameMismatch,
    EmailInUse,
}

impl IssueCode {
    pub const ALL: [IssueCode; 18] = [
        IssueCode::NameMissing,
        IssueCode::DobInvalid,
        IssueCode::DobAmbiguous,
        IssueCode::DobSerial,
        IssueCode::SexInvalid,
        IssueCode::PhoneInvalid,
        IssueCode::RelationshipInvalid,
        IssueCode::EnrolledOnInvalid,
        IssueCode::SchoolNumberInvalid,
        IssueCode::NoGuardian,
        IssueCode::DobImplausible,
        IssueCode::SchoolNumberTaken,
        IssueCode::SchoolNumberInFile,
        IssueCode::PossibleDuplicate,
        IssueCode::DuplicateInFile,
        IssueCode::PhoneShared,
        IssueCode::PhoneNameMismatch,
        IssueCode::EmailInUse,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            IssueCode::NameMissing => "name_missing",
            IssueCode::DobInvalid => "dob_invalid",
            IssueCode::DobAmbiguous => "dob_ambiguous",
            IssueCode::DobSerial => "dob_serial",
            IssueCode::SexInvalid => "sex_invalid",
            IssueCode::PhoneInvalid => "phone_invalid",
            IssueCode::RelationshipInvalid => "relationship_invalid",
            IssueCode::EnrolledOnInvalid => "enrolled_on_invalid",
            IssueCode::SchoolNumberInvalid => "school_number_invalid",
            IssueCode::NoGuardian => "no_guardian",
            IssueCode::DobImplausible => "dob_implausible",
            IssueCode::SchoolNumberTaken => "school_number_taken",
            IssueCode::SchoolNumberInFile => "school_number_in_file",
            IssueCode::PossibleDuplicate => "possible_duplicate",
            IssueCode::DuplicateInFile => "duplicate_in_file",
            IssueCode::PhoneShared => "phone_shared",
            IssueCode::PhoneNameMismatch => "phone_name_mismatch",
            IssueCode::EmailInUse => "email_in_use",
        }
    }

    pub fn parse(text: &str) -> Option<IssueCode> {
        IssueCode::ALL.into_iter().find(|c| c.as_str() == text)
    }

    pub fn severity(self) -> Severity {
        match self {
            IssueCode::DobImplausible
            | IssueCode::PossibleDuplicate
            | IssueCode::DuplicateInFile
            | IssueCode::PhoneShared
            | IssueCode::PhoneNameMismatch
            | IssueCode::EmailInUse => Severity::Warning,
            _ => Severity::Error,
        }
    }

    /// The Fluent message of the code (`import-issue-…`).
    pub fn message_key(self) -> String {
        format!("import-issue-{}", self.as_str().replace('_', "-"))
    }

    /// Whether `app.analyse_import` computes the code (the others are written at upload).
    pub fn is_found_by_analysis(self) -> bool {
        matches!(
            self,
            IssueCode::SchoolNumberTaken
                | IssueCode::SchoolNumberInFile
                | IssueCode::PossibleDuplicate
                | IssueCode::DuplicateInFile
                | IssueCode::PhoneShared
                | IssueCode::PhoneNameMismatch
                | IssueCode::EmailInUse
        )
    }
}

/// An issue found at upload. `field` is the path the person sees (`student.date_of_birth`,
/// `guardians.0.phone`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub code: IssueCode,
    pub field: Option<String>,
}

/// The status of a row from its issue codes: `error`, `needs_review` or `ready`. The same rule as the
/// SQL of `app.analyse_import`: `dob_ambiguous` only needs a review (the date format of the mapping
/// step resolves it, and the row may be skipped), every other error blocks, and a possible or
/// in-file duplicate or a shared number needs a decision.
pub fn row_status<'a>(codes: impl IntoIterator<Item = &'a str>) -> &'static str {
    let codes: Vec<IssueCode> = codes.into_iter().filter_map(IssueCode::parse).collect();
    if codes
        .iter()
        .any(|c| c.severity() == Severity::Error && *c != IssueCode::DobAmbiguous)
    {
        "error"
    } else if codes.iter().any(|c| {
        matches!(
            c,
            IssueCode::DobAmbiguous
                | IssueCode::PossibleDuplicate
                | IssueCode::DuplicateInFile
                | IssueCode::PhoneShared
                | IssueCode::PhoneNameMismatch
        )
    }) {
        "needs_review"
    } else {
        "ready"
    }
}

// ---------------------------------------------------------------------------------------------
// Words: sex, relationship, yes and no

fn key(text: &str) -> String {
    arabic::normalise(text.trim())
}

fn in_list(text: &str, list: &[&str]) -> bool {
    let k = key(text);
    list.iter().any(|w| key(w) == k)
}

/// Sex as a school writes it, in Arabic, French or English.
pub fn parse_sex(text: &str) -> Option<Sex> {
    if in_list(
        text,
        &[
            "ذكر", "ذ", "ولد", "ذكور", "male", "m", "boy", "garçon", "garcon", "masculin", "homme",
            "h",
        ],
    ) {
        Some(Sex::Male)
    } else if in_list(
        text,
        &[
            "أنثى", "ا", "بنت", "إناث", "اناث", "female", "f", "girl", "fille", "féminin",
            "feminin", "femme",
        ],
    ) {
        Some(Sex::Female)
    } else {
        None
    }
}

/// The relationship of a guardian to the student, in Arabic, French or English. `self` is never read
/// from a file: only an adult learner has it, and the importer creates it.
pub fn parse_relationship(text: &str) -> Option<Relationship> {
    const TABLE: [(Relationship, &[&str]); 9] = [
        (
            Relationship::Mother,
            &[
                "أم",
                "الأم",
                "والدة",
                "الوالدة",
                "ماما",
                "mère",
                "mere",
                "maman",
                "mother",
                "mom",
                "mum",
            ],
        ),
        (
            Relationship::Father,
            &[
                "أب",
                "الأب",
                "والد",
                "الوالد",
                "بابا",
                "père",
                "pere",
                "papa",
                "father",
                "dad",
            ],
        ),
        (
            Relationship::Grandmother,
            &[
                "جدة",
                "الجدة",
                "grand-mère",
                "grand mère",
                "grand-mere",
                "mamie",
                "grandmother",
                "grandma",
            ],
        ),
        (
            Relationship::Grandfather,
            &[
                "جد",
                "الجد",
                "grand-père",
                "grand père",
                "grand-pere",
                "papi",
                "grandfather",
                "grandpa",
            ],
        ),
        (
            Relationship::Aunt,
            &["عمة", "خالة", "العمة", "الخالة", "tante", "aunt"],
        ),
        (
            Relationship::Uncle,
            &["عم", "خال", "العم", "الخال", "oncle", "uncle"],
        ),
        (
            Relationship::Sibling,
            &[
                "أخ",
                "أخت",
                "الأخ",
                "الأخت",
                "frère",
                "frere",
                "sœur",
                "soeur",
                "brother",
                "sister",
                "sibling",
            ],
        ),
        (
            Relationship::LegalGuardian,
            &[
                "ولي",
                "وصي",
                "الولي",
                "الوصي",
                "ولي الأمر",
                "tuteur",
                "tutrice",
                "guardian",
                "legal guardian",
            ],
        ),
        (
            Relationship::Other,
            &["آخر", "أخرى", "اخر", "autre", "other"],
        ),
    ];
    TABLE
        .iter()
        .find(|(_, words)| in_list(text, words))
        .map(|(r, _)| *r)
}

/// Yes or no as a school writes it. `None` for anything else (and for blank).
pub fn parse_yes_no(text: &str) -> Option<bool> {
    if in_list(
        text,
        &["نعم", "ن", "yes", "y", "oui", "o", "1", "true", "x", "✓"],
    ) {
        Some(true)
    } else if in_list(text, &["لا", "no", "n", "non", "0", "false"]) {
        Some(false)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------------------------
// Names

/// Two name keys are compatible when they are equal or one contains the other. The database adds the
/// trigram test (`similarity >= 0.5`); this part serves the checks that need no database. An empty
/// key is compatible with nothing.
pub fn names_compatible(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && (a == b || a.contains(b) || b.contains(a))
}

/// A plausible email, lower-cased; `None` for anything else (the importer drops it).
pub fn normalise_email(input: &str) -> Option<String> {
    let email = input.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let ok = !local.is_empty()
        && email.len() <= 254
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.');
    ok.then_some(email)
}

// ---------------------------------------------------------------------------------------------
// Canonical rows

/// A student as read from the file: every value is text.
#[derive(Clone, Debug, Default)]
pub struct RawStudent {
    pub name_ar: String,
    pub name_latin: String,
    pub date_of_birth: String,
    pub sex: String,
    pub school_number: String,
    pub enrolled_on: String,
    pub adult_learner: String,
}

#[derive(Clone, Debug, Default)]
pub struct RawGuardian {
    pub name_ar: String,
    pub name_latin: String,
    pub relationship: String,
    pub phone: String,
    pub email: String,
    pub receives_attendance: String,
    pub can_see_charges: String,
    pub is_payer: String,
}

impl RawGuardian {
    /// A slot with nothing in the columns that identify a person.
    pub fn is_blank(&self) -> bool {
        [&self.name_ar, &self.name_latin, &self.phone, &self.email]
            .iter()
            .all(|v| v.trim().is_empty())
    }
}

/// One row of the file, as the client sent it.
#[derive(Clone, Debug, Default)]
pub struct RawRow {
    pub row_no: i32,
    pub student: RawStudent,
    pub guardians: Vec<RawGuardian>,
}

/// What a row is checked against.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// The school's date.
    pub today: NaiveDate,
    pub date_format: DateFormat,
    /// The school's `phone_region`.
    pub phone_region: &'a str,
    /// The importer holds `contact_visibility`: without it the phone column is ignored and nothing
    /// of it is stored.
    pub with_phone: bool,
}

/// The student as staged: normalised text, `""` where a value is absent or unreadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedStudent {
    pub name_ar: String,
    pub name_latin: String,
    /// `male`, `female` or `""`.
    pub sex: String,
    pub school_number: String,
    /// ISO date, or `""` (blank means today when applied).
    pub enrolled_on: String,
    pub adult_learner: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedGuardian {
    pub name_ar: String,
    pub name_latin: String,
    /// A `guardian_relationship` value other than `self`, or `""` (read as `other`).
    pub relationship: String,
    /// E.164, or `""`.
    pub phone: String,
    pub email: String,
    pub receives_attendance: bool,
    pub can_see_charges: bool,
    pub is_payer: bool,
}

/// A row checked and normalised, ready to stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub row_no: i32,
    pub student: StagedStudent,
    pub guardians: Vec<StagedGuardian>,
    pub student_name_key: String,
    pub guardian_name_keys: Vec<String>,
    pub student_dob: Option<NaiveDate>,
    /// One element per guardian slot; empty when the importer lacks `contact_visibility`.
    pub guardian_phones: Vec<Option<String>>,
    pub issues: Vec<Issue>,
}

impl Staged {
    /// `error` when the Worker already knows the row cannot be created, else `pending` until analysed.
    pub fn initial_status(&self) -> &'static str {
        if self
            .issues
            .iter()
            .any(|i| i.code.severity() == Severity::Error)
        {
            "error"
        } else {
            "pending"
        }
    }
}

fn clean(s: &str) -> String {
    s.trim().to_string()
}

/// A phone cell, read as [`phone::normalise`] reads typed numbers, with one addition for files:
/// a spreadsheet stores `0555 12 34 56` as the number 555123456 and drops the national `0`. A cell
/// of 8 to 10 digits only, without `+`, `00` or the `0`, is therefore read as a national number
/// whose `0` was lost (data-model.md `Import row.payload`). Anything else is refused as before.
pub fn spreadsheet_phone(text: &str, region: &str) -> Result<String, phone::PhoneError> {
    match phone::normalise(text, region) {
        Err(phone::PhoneError::NoPrefix) => {
            let digits: String = text
                .trim()
                .chars()
                .filter_map(arabic::digits::fold_digit)
                .collect();
            let bare = text
                .trim()
                .chars()
                .all(|c| arabic::digits::fold_digit(c).is_some() || c == ' ');
            if bare && (8..=10).contains(&digits.len()) {
                phone::normalise(&format!("0{digits}"), region)
            } else {
                Err(phone::PhoneError::NoPrefix)
            }
        }
        other => other,
    }
}

fn or_none(s: &str) -> Option<&str> {
    Some(s.trim()).filter(|t| !t.is_empty())
}

/// Checks and normalises one row. Never fails: what is wrong becomes an issue.
pub fn check_row(raw: &RawRow, ctx: &Context<'_>) -> Staged {
    let mut issues: Vec<Issue> = Vec::new();
    let mut push = |code: IssueCode, field: &str| {
        issues.push(Issue {
            code,
            field: Some(field.to_string()),
        })
    };

    // The student.
    let s = &raw.student;
    let (name_ar, name_latin) = (clean(&s.name_ar), clean(&s.name_latin));
    if name_ar.is_empty() && name_latin.is_empty() {
        push(IssueCode::NameMissing, "student.name");
    }
    let sex = match parse_sex(&s.sex) {
        Some(sex) => sex.as_str().to_string(),
        None => {
            push(IssueCode::SexInvalid, "student.sex");
            String::new()
        }
    };
    let adult_learner = parse_yes_no(&s.adult_learner).unwrap_or(false);
    let school_number = match students::check_school_number(Some(&s.school_number)) {
        Ok(n) => n.unwrap_or_default(),
        Err(SchoolNumberError::Pattern) => {
            push(IssueCode::SchoolNumberInvalid, "student.school_number");
            String::new()
        }
    };
    let student_dob = match parse_date(&s.date_of_birth, ctx.date_format) {
        DateParse::Date(d) => match students::check_date_of_birth(d, ctx.today, adult_learner) {
            Ok(None) => Some(d),
            Ok(Some(DateOfBirthWarning::Implausible)) => {
                push(IssueCode::DobImplausible, "student.date_of_birth");
                Some(d)
            }
            Err(DateOfBirthError::OutOfRange) => {
                push(IssueCode::DobInvalid, "student.date_of_birth");
                None
            }
        },
        DateParse::Invalid => {
            push(IssueCode::DobInvalid, "student.date_of_birth");
            None
        }
        DateParse::Ambiguous => {
            push(IssueCode::DobAmbiguous, "student.date_of_birth");
            None
        }
        DateParse::Serial => {
            push(IssueCode::DobSerial, "student.date_of_birth");
            None
        }
    };
    let enrolled_on = if s.enrolled_on.trim().is_empty() {
        String::new()
    } else {
        match parse_date(&s.enrolled_on, ctx.date_format) {
            DateParse::Date(d) if d <= ctx.today => d.to_string(),
            _ => {
                push(IssueCode::EnrolledOnInvalid, "student.enrolled_on");
                String::new()
            }
        }
    };

    // The guardian slots: blank ones are dropped, so the slot numbers are the positions that are left.
    let mut guardians: Vec<StagedGuardian> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut phones: Vec<Option<String>> = Vec::new();
    for g in raw
        .guardians
        .iter()
        .filter(|g| !g.is_blank())
        .take(MAX_GUARDIANS)
    {
        let i = guardians.len();
        let (g_ar, g_latin) = (clean(&g.name_ar), clean(&g.name_latin));
        let key = students::duplicate_name_key(or_none(&g_ar), or_none(&g_latin));
        if key.is_empty() {
            push(IssueCode::NameMissing, &format!("guardians.{i}.name"));
        }
        let relationship = match or_none(&g.relationship) {
            None => String::new(),
            Some(text) => match parse_relationship(text) {
                Some(r) => r.as_str().to_string(),
                None => {
                    push(
                        IssueCode::RelationshipInvalid,
                        &format!("guardians.{i}.relationship"),
                    );
                    String::new()
                }
            },
        };
        let phone = match (ctx.with_phone, or_none(&g.phone)) {
            (true, Some(text)) => match spreadsheet_phone(text, ctx.phone_region) {
                Ok(e164) => e164,
                Err(_) => {
                    push(IssueCode::PhoneInvalid, &format!("guardians.{i}.phone"));
                    String::new()
                }
            },
            _ => String::new(),
        };
        // The same person twice in a row (same number, compatible names) is one guardian.
        let twice = !phone.is_empty()
            && guardians
                .iter()
                .zip(&keys)
                .any(|(prev, prev_key)| prev.phone == phone && names_compatible(prev_key, &key));
        if twice {
            continue;
        }
        keys.push(key);
        phones.push(Some(phone.clone()).filter(|p| !p.is_empty()));
        guardians.push(StagedGuardian {
            name_ar: g_ar,
            name_latin: g_latin,
            relationship,
            phone,
            email: normalise_email(&g.email).unwrap_or_default(),
            receives_attendance: parse_yes_no(&g.receives_attendance).unwrap_or(true),
            can_see_charges: parse_yes_no(&g.can_see_charges).unwrap_or(false),
            is_payer: parse_yes_no(&g.is_payer).unwrap_or(false),
        });
    }
    if !adult_learner && guardians.is_empty() {
        push(IssueCode::NoGuardian, "guardians");
    }
    if !ctx.with_phone {
        phones.clear();
    }

    let student_name_key = students::duplicate_name_key(or_none(&name_ar), or_none(&name_latin));
    Staged {
        row_no: raw.row_no,
        student: StagedStudent {
            name_ar,
            name_latin,
            sex,
            school_number,
            enrolled_on,
            adult_learner,
        },
        guardians,
        student_name_key,
        guardian_name_keys: keys,
        student_dob,
        guardian_phones: phones,
        issues,
    }
}

/// The codes of a list of issues, without repeats, in code order (for counts and tests).
pub fn distinct_codes(issues: &[Issue]) -> Vec<IssueCode> {
    issues
        .iter()
        .map(|i| i.code)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn ctx(format: DateFormat, with_phone: bool) -> Context<'static> {
        Context {
            today: d(2026, 12, 1),
            date_format: format,
            phone_region: "DZ",
            with_phone,
        }
    }

    #[test]
    fn iso_dates_are_accepted_in_every_format_and_arabic_digits_are_folded() {
        for f in DateFormat::ALL {
            assert_eq!(parse_date("2014-05-12", f), DateParse::Date(d(2014, 5, 12)));
            assert_eq!(
                parse_date(" ٢٠١٤/٠٥/١٢ ", f),
                DateParse::Date(d(2014, 5, 12))
            );
        }
        assert_eq!(
            parse_date("20140512", DateFormat::Auto),
            DateParse::Date(d(2014, 5, 12))
        );
        assert_eq!(parse_date("20140512", DateFormat::Dmy), DateParse::Invalid);
    }

    #[test]
    fn auto_decides_only_when_it_can() {
        assert_eq!(
            parse_date("25/12/2014", DateFormat::Auto),
            DateParse::Date(d(2014, 12, 25))
        );
        assert_eq!(
            parse_date("12/25/2014", DateFormat::Auto),
            DateParse::Date(d(2014, 12, 25))
        );
        assert_eq!(
            parse_date("05/05/2014", DateFormat::Auto),
            DateParse::Date(d(2014, 5, 5))
        );
        assert_eq!(
            parse_date("04/05/2015", DateFormat::Auto),
            DateParse::Ambiguous
        );
        assert_eq!(
            parse_date("31/02/2014", DateFormat::Auto),
            DateParse::Invalid
        );
        assert_eq!(
            parse_date("13/14/2014", DateFormat::Auto),
            DateParse::Invalid
        );
    }

    #[test]
    fn a_declared_format_resolves_the_ambiguity() {
        assert_eq!(
            parse_date("04/05/2015", DateFormat::Dmy),
            DateParse::Date(d(2015, 5, 4))
        );
        assert_eq!(
            parse_date("04/05/2015", DateFormat::Mdy),
            DateParse::Date(d(2015, 4, 5))
        );
        assert_eq!(
            parse_date("04/05/2015", DateFormat::Ymd),
            DateParse::Invalid
        );
        assert_eq!(
            parse_date("31/02/2014", DateFormat::Dmy),
            DateParse::Invalid
        );
        assert_eq!(
            parse_date("04.05.2015", DateFormat::Dmy),
            DateParse::Date(d(2015, 5, 4))
        );
    }

    #[test]
    fn a_bare_number_is_a_serial_never_a_date() {
        for f in DateFormat::ALL {
            assert_eq!(parse_date("42005", f), DateParse::Serial);
            assert_eq!(parse_date("٤٢٠٠٥", f), DateParse::Serial);
        }
        assert_eq!(parse_date("", DateFormat::Auto), DateParse::Invalid);
        assert_eq!(parse_date("hello", DateFormat::Auto), DateParse::Invalid);
        assert_eq!(
            parse_date("12/05/14", DateFormat::Dmy),
            DateParse::Invalid,
            "two-digit years are refused"
        );
    }

    #[test]
    fn issue_codes_round_trip_and_have_a_severity() {
        let mut seen = BTreeSet::new();
        for c in IssueCode::ALL {
            assert!(seen.insert(c.as_str()));
            assert_eq!(IssueCode::parse(c.as_str()), Some(c));
            assert!(c.message_key().starts_with("import-issue-"));
        }
        assert_eq!(IssueCode::DobAmbiguous.severity(), Severity::Error);
        assert_eq!(IssueCode::PossibleDuplicate.severity(), Severity::Warning);
        assert_eq!(
            IssueCode::EmailInUse.message_key(),
            "import-issue-email-in-use"
        );
    }

    #[test]
    fn the_status_of_a_row_follows_its_issues() {
        assert_eq!(row_status([]), "ready");
        assert_eq!(row_status(["dob_implausible", "email_in_use"]), "ready");
        assert_eq!(row_status(["possible_duplicate"]), "needs_review");
        assert_eq!(
            row_status(["duplicate_in_file", "phone_shared"]),
            "needs_review"
        );
        assert_eq!(row_status(["dob_ambiguous"]), "needs_review");
        assert_eq!(row_status(["dob_invalid"]), "error");
        assert_eq!(row_status(["dob_ambiguous", "name_missing"]), "error");
        assert_eq!(
            row_status(["school_number_taken", "possible_duplicate"]),
            "error"
        );
    }

    #[test]
    fn sex_relationship_and_yes_no_in_three_languages() {
        for (text, sex) in [
            ("ذكر", Sex::Male),
            ("Garçon", Sex::Male),
            ("M", Sex::Male),
            ("أنثى", Sex::Female),
            ("انثى", Sex::Female),
            ("Fille", Sex::Female),
            ("female", Sex::Female),
        ] {
            assert_eq!(parse_sex(text), Some(sex), "{text}");
        }
        assert_eq!(parse_sex(""), None);
        assert_eq!(parse_sex("?"), None);
        for (text, r) in [
            ("أم", Relationship::Mother),
            ("الأب", Relationship::Father),
            ("Mère", Relationship::Mother),
            ("grand-père", Relationship::Grandfather),
            ("خالة", Relationship::Aunt),
            ("Tuteur", Relationship::LegalGuardian),
            ("autre", Relationship::Other),
        ] {
            assert_eq!(parse_relationship(text), Some(r), "{text}");
        }
        assert_eq!(
            parse_relationship("self"),
            None,
            "`self` is never read from a file"
        );
        assert_eq!(parse_yes_no("نعم"), Some(true));
        assert_eq!(parse_yes_no("Non"), Some(false));
        assert_eq!(parse_yes_no(""), None);
    }

    fn raw(name: &str, dob: &str, sex: &str, guardians: Vec<RawGuardian>) -> RawRow {
        RawRow {
            row_no: 2,
            student: RawStudent {
                name_ar: name.into(),
                date_of_birth: dob.into(),
                sex: sex.into(),
                ..RawStudent::default()
            },
            guardians,
        }
    }

    fn guardian(name: &str, relationship: &str, phone: &str) -> RawGuardian {
        RawGuardian {
            name_ar: name.into(),
            relationship: relationship.into(),
            phone: phone.into(),
            ..RawGuardian::default()
        }
    }

    fn codes(s: &Staged) -> Vec<&'static str> {
        distinct_codes(&s.issues)
            .into_iter()
            .map(IssueCode::as_str)
            .collect()
    }

    #[test]
    fn a_clean_row_is_normalised_and_has_no_issue() {
        let row = raw(
            "ياسين العلوي",
            "2014-05-12",
            "ذكر",
            vec![guardian("سعاد العلوي", "أم", "0555 80 00 01")],
        );
        let staged = check_row(&row, &ctx(DateFormat::Auto, true));
        assert!(staged.issues.is_empty(), "{:?}", staged.issues);
        assert_eq!(staged.student.sex, "male");
        assert_eq!(staged.student_dob, Some(d(2014, 5, 12)));
        assert_eq!(staged.guardians[0].relationship, "mother");
        assert_eq!(staged.guardians[0].phone, "+213555800001");
        assert_eq!(
            staged.guardian_phones,
            vec![Some("+213555800001".to_string())]
        );
        assert_eq!(staged.student_name_key, "ياسين العلوي");
        assert_eq!(staged.initial_status(), "pending");
    }

    #[test]
    fn what_is_wrong_becomes_an_issue_with_its_field() {
        let row = raw("", "31/02/2014", "?", vec![guardian("", "cousin", "12")]);
        let staged = check_row(&row, &ctx(DateFormat::Auto, true));
        assert_eq!(
            codes(&staged),
            vec![
                "name_missing",
                "dob_invalid",
                "sex_invalid",
                "phone_invalid",
                "relationship_invalid"
            ]
        );
        assert!(
            staged
                .issues
                .iter()
                .any(|i| i.field.as_deref() == Some("guardians.0.phone"))
        );
        assert_eq!(staged.initial_status(), "error");
        assert_eq!(staged.student_dob, None);
    }

    #[test]
    fn ambiguous_and_serial_dates_are_their_own_codes() {
        let a = check_row(
            &raw("س", "04/05/2015", "ذكر", vec![guardian("ع", "", "")]),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&a), vec!["dob_ambiguous"]);
        let b = check_row(
            &raw("س", "04/05/2015", "ذكر", vec![guardian("ع", "", "")]),
            &ctx(DateFormat::Dmy, true),
        );
        assert!(b.issues.is_empty());
        assert_eq!(b.student_dob, Some(d(2015, 5, 4)));
        let c = check_row(
            &raw("س", "42005", "ذكر", vec![guardian("ع", "", "")]),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&c), vec!["dob_serial"]);
    }

    #[test]
    fn a_future_birth_date_is_invalid_and_an_odd_age_only_a_warning() {
        let future = check_row(
            &raw("س", "2027-01-01", "ذكر", vec![guardian("ع", "", "")]),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&future), vec!["dob_invalid"]);
        let old = check_row(
            &raw("س", "1980-01-01", "ذكر", vec![guardian("ع", "", "")]),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&old), vec!["dob_implausible"]);
        assert_eq!(old.initial_status(), "pending");
        let mut adult = raw("س", "1980-01-01", "ذكر", vec![]);
        adult.student.adult_learner = "نعم".into();
        let adult = check_row(&adult, &ctx(DateFormat::Auto, true));
        assert!(
            adult.issues.is_empty(),
            "an adult learner needs no guardian and any adult age: {:?}",
            adult.issues
        );
        assert!(adult.student.adult_learner);
    }

    #[test]
    fn a_row_without_a_guardian_is_refused_unless_the_learner_is_an_adult() {
        let none = check_row(
            &raw("س", "2014-05-12", "ذكر", vec![RawGuardian::default()]),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&none), vec!["no_guardian"]);
        assert!(none.guardians.is_empty(), "a blank slot is dropped");
    }

    #[test]
    fn enrolled_on_blank_is_today_and_a_future_or_unreadable_date_is_refused() {
        let mut row = raw("س", "2014-05-12", "ذكر", vec![guardian("ع", "", "")]);
        let ok = check_row(&row, &ctx(DateFormat::Auto, true));
        assert_eq!(ok.student.enrolled_on, "");
        row.student.enrolled_on = "2026-09-01".into();
        assert_eq!(
            check_row(&row, &ctx(DateFormat::Auto, true))
                .student
                .enrolled_on,
            "2026-09-01"
        );
        row.student.enrolled_on = "2027-09-01".into();
        assert_eq!(
            codes(&check_row(&row, &ctx(DateFormat::Auto, true))),
            vec!["enrolled_on_invalid"]
        );
        row.student.enrolled_on = "soon".into();
        assert_eq!(
            codes(&check_row(&row, &ctx(DateFormat::Auto, true))),
            vec!["enrolled_on_invalid"]
        );
    }

    #[test]
    fn without_contact_visibility_the_phone_is_ignored_and_not_even_validated() {
        let row = raw(
            "س",
            "2014-05-12",
            "ذكر",
            vec![guardian("ع", "أم", "not a number")],
        );
        let staged = check_row(&row, &ctx(DateFormat::Auto, false));
        assert!(staged.issues.is_empty());
        assert_eq!(staged.guardians[0].phone, "");
        assert!(
            staged.guardian_phones.is_empty(),
            "nothing of the number is kept"
        );
    }

    #[test]
    fn the_same_guardian_twice_in_a_row_is_kept_once_but_two_people_sharing_a_number_are_not_merged()
     {
        let same = check_row(
            &raw(
                "س",
                "2014-05-12",
                "ذكر",
                vec![
                    guardian("سعاد العلوي", "أم", "+213555800001"),
                    guardian("سعاد", "أم", "0555800001"),
                ],
            ),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(same.guardians.len(), 1);
        let two = check_row(
            &raw(
                "س",
                "2014-05-12",
                "ذكر",
                vec![
                    guardian("سعاد العلوي", "أم", "+213555800001"),
                    guardian("عمر بن علي", "أب", "+213555800001"),
                ],
            ),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(two.guardians.len(), 2);
        assert_eq!(two.guardian_phones.len(), 2);
    }

    #[test]
    fn school_numbers_are_folded_and_checked_and_emails_are_lower_cased_or_dropped() {
        let mut row = raw(
            "س",
            "2014-05-12",
            "ذكر",
            vec![RawGuardian {
                email: " Souad@Example.TEST ".into(),
                ..guardian("ع", "", "")
            }],
        );
        row.student.school_number = "٢٠٢٦/١٠".into();
        let staged = check_row(&row, &ctx(DateFormat::Auto, true));
        assert_eq!(staged.student.school_number, "2026/10");
        assert_eq!(staged.guardians[0].email, "souad@example.test");
        row.student.school_number = "bad id!".into();
        row.guardians[0].email = "nope".into();
        let staged = check_row(&row, &ctx(DateFormat::Auto, true));
        assert_eq!(codes(&staged), vec!["school_number_invalid"]);
        assert_eq!(staged.guardians[0].email, "");
    }

    #[test]
    fn a_phone_cell_whose_national_zero_the_spreadsheet_dropped_is_completed() {
        assert_eq!(
            spreadsheet_phone("555123456", "DZ").as_deref(),
            Ok("+213555123456")
        );
        assert_eq!(
            spreadsheet_phone("٥٥٥١٢٣٤٥٦", "DZ").as_deref(),
            Ok("+213555123456")
        );
        assert_eq!(
            spreadsheet_phone("21345678", "DZ").as_deref(),
            Ok("+21321345678")
        );
        assert_eq!(
            spreadsheet_phone("0555 12 34 56", "DZ").as_deref(),
            Ok("+213555123456")
        );
        assert_eq!(
            spreadsheet_phone("+33612345678", "DZ").as_deref(),
            Ok("+33612345678")
        );
        // Too short or too long to be a national number without its 0, or not bare digits.
        assert_eq!(
            spreadsheet_phone("1234567", "DZ"),
            Err(phone::PhoneError::NoPrefix)
        );
        assert_eq!(
            spreadsheet_phone("213555123456", "DZ"),
            Err(phone::PhoneError::NoPrefix)
        );
        assert_eq!(
            spreadsheet_phone("555-123-456", "DZ"),
            Err(phone::PhoneError::NoPrefix)
        );
        let staged = check_row(
            &raw(
                "س",
                "2014-05-12",
                "ذكر",
                vec![guardian("ع", "أم", "555123456")],
            ),
            &ctx(DateFormat::Auto, true),
        );
        assert_eq!(codes(&staged), Vec::<&str>::new());
        assert_eq!(staged.guardians[0].phone, "+213555123456");
    }

    #[test]
    fn name_keys_follow_the_search_normalisation() {
        let row = RawRow {
            row_no: 3,
            student: RawStudent {
                name_ar: "أَمِينَة".into(),
                name_latin: "Amina".into(),
                date_of_birth: "2014-05-12".into(),
                sex: "أنثى".into(),
                ..RawStudent::default()
            },
            guardians: vec![guardian("زهرة", "أم", "")],
        };
        let staged = check_row(&row, &ctx(DateFormat::Auto, true));
        assert_eq!(staged.student_name_key, "امينه amina");
        assert_eq!(staged.guardian_name_keys, vec!["زهره".to_string()]);
        assert!(names_compatible("سعاد العلوي", "سعاد"));
        assert!(!names_compatible("سعاد", "عمر"));
        assert!(!names_compatible("", ""));
    }
}
