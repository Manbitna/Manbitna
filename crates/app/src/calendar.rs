//! Years, terms, programmes, rooms and calendar exceptions: the rules the web pages and the API share
//! (feature 003 US1; FR-001 to FR-003).
//!
//! A page or an API handler reads its request into the inputs below (dates as text: the web forms ask
//! for the last covered day and convert it with `domain::calendar::exclusive_end` first, the API
//! sends the exclusive end), calls one function and gets either the stored row or a [`Refused`]. The
//! checks of what was typed are `domain::calendar`'s; what only the database can decide comes back as
//! `db::calendar::Refusal` and is worded here once, so both surfaces refuse the same way.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use db::calendar::{self, AcademicYear, CalendarException, Programme, Refusal, Room, Term};
use db::context::Request;
use domain::calendar as rules;
use uuid::Uuid;

use crate::http::ProblemCode;

/// A message id (Fluent) per field name.
pub type Errors = BTreeMap<&'static str, &'static str>;

/// Why a write was refused.
#[derive(Debug)]
pub enum Refused {
    /// `validation_failed`: a message per field.
    Invalid(Errors),
    /// A coded refusal of the contract. `field` is where a form shows it, if it belongs to one.
    Code {
        code: ProblemCode,
        field: Option<&'static str>,
    },
    NotFound,
    /// The database failed. Nothing of the cause is shown.
    Internal(String),
}

impl From<Refusal> for Refused {
    fn from(r: Refusal) -> Refused {
        let one =
            |field: &'static str, key: &'static str| Refused::Invalid(Errors::from([(field, key)]));
        match r {
            Refusal::NotFound => Refused::NotFound,
            Refusal::Duplicate("name") => one("name", "calendar-error-name-taken"),
            Refusal::Duplicate(field) => one(field, "calendar-error-label-taken"),
            Refusal::TermOverlap => one("starts_on", "calendar-error-term-overlap"),
            Refusal::TermOutsideYear => one("starts_on", "calendar-error-term-outside-year"),
            Refusal::YearExcludesTerms => one("starts_on", "calendar-error-year-excludes-terms"),
            Refusal::YearExcludesGroups => one("starts_on", "calendar-error-year-excludes-groups"),
            Refusal::TermHasTaughtSessions => Refused::Code {
                code: ProblemCode::TermHasTaughtSessions,
                field: Some("ends_on"),
            },
            Refusal::NotADraft => Refused::Code {
                code: ProblemCode::NotADraft,
                field: None,
            },
            Refusal::EffectiveDateInPast => Refused::Code {
                code: ProblemCode::EffectiveDateInPast,
                field: Some("starts_on"),
            },
            Refusal::UnknownReference(field) => one(field, "validation-choice-invalid"),
            Refusal::Db(e) => Refused::Internal(e.to_string()),
        }
    }
}

impl From<db::Error> for Refused {
    fn from(e: db::Error) -> Refused {
        Refused::Internal(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Refused>;

fn invalid(errors: Errors) -> Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(Refused::Invalid(errors))
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// A label and a date range: a year, a term or a holiday. `ends_on` is the exclusive end.
#[derive(Clone, Debug, Default)]
pub struct RangeInput {
    pub label: String,
    pub starts_on: String,
    pub ends_on: String,
}

#[derive(Clone, Debug, Default)]
pub struct ProgrammeForm {
    pub name: String,
    /// `None` is the school's default days; `Some` an explicit set of ISO weekdays.
    pub teaching_days: Option<Vec<i16>>,
    /// `None` keeps the current value.
    pub enabled: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct RoomForm {
    pub name: String,
    /// Empty: no campus.
    pub campus_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct ExceptionForm {
    pub kind: String,
    pub range: RangeInput,
    /// Empty: all programmes.
    pub programme_id: String,
}

/// Checks a label and a range, collecting every field's refusal.
fn checked_range(
    input: &RangeInput,
) -> std::result::Result<(String, NaiveDate, NaiveDate), Errors> {
    let mut errors = Errors::new();
    let label = rules::label(&input.label)
        .map_err(|key| errors.insert("label", key))
        .ok();
    let starts_on = rules::parse_date(&input.starts_on)
        .map_err(|key| errors.insert("starts_on", key))
        .ok();
    let ends_on = rules::parse_date(&input.ends_on)
        .map_err(|key| errors.insert("ends_on", key))
        .ok();
    if let (Some(from), Some(to)) = (starts_on, ends_on)
        && let Err(key) = rules::check_range(from, to)
    {
        errors.insert("ends_on", key);
    }
    match (label, starts_on, ends_on) {
        (Some(l), Some(from), Some(to)) if errors.is_empty() => Ok((l, from, to)),
        _ => Err(errors),
    }
}

fn programme_id(text: &str) -> std::result::Result<Option<Uuid>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        Ok(None)
    } else {
        Uuid::parse_str(text)
            .map(Some)
            .map_err(|_| "validation-choice-invalid")
    }
}

/// A reason of 3 to 500 characters (the dialog's rule, checked again here).
pub fn reason(raw: &str) -> std::result::Result<String, &'static str> {
    let text = raw.trim();
    match text.chars().count() {
        0..=2 => Err("validation-reason-required"),
        3..=500 => Ok(text.to_string()),
        _ => Err("validation-too-long"),
    }
}

// ---------------------------------------------------------------------------------------------
// Years and terms

pub async fn create_year(req: &Request<'_>, id: Uuid, input: &RangeInput) -> Result<AcademicYear> {
    let (label, starts_on, ends_on) = checked_range(input).map_err(Refused::Invalid)?;
    Ok(calendar::years::create(
        req,
        id,
        &calendar::YearInput {
            label,
            starts_on,
            ends_on,
        },
    )
    .await?)
}

pub async fn update_year(req: &Request<'_>, id: Uuid, input: &RangeInput) -> Result<AcademicYear> {
    let (label, starts_on, ends_on) = checked_range(input).map_err(Refused::Invalid)?;
    Ok(calendar::years::update(
        req,
        id,
        &calendar::YearInput {
            label,
            starts_on,
            ends_on,
        },
    )
    .await?)
}

pub async fn create_term(
    req: &Request<'_>,
    id: Uuid,
    year_id: Uuid,
    input: &RangeInput,
) -> Result<Term> {
    let (label, starts_on, ends_on) = checked_range(input).map_err(Refused::Invalid)?;
    Ok(calendar::terms::create(
        req,
        id,
        year_id,
        &calendar::TermInput {
            label,
            starts_on,
            ends_on,
        },
    )
    .await?)
}

pub async fn update_term(req: &Request<'_>, id: Uuid, input: &RangeInput) -> Result<Term> {
    let (label, starts_on, ends_on) = checked_range(input).map_err(Refused::Invalid)?;
    Ok(calendar::terms::update(
        req,
        id,
        &calendar::TermInput {
            label,
            starts_on,
            ends_on,
        },
    )
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Programmes

fn checked_programme(input: &ProgrammeForm) -> Result<calendar::ProgrammeInput> {
    let mut errors = Errors::new();
    let name = rules::label(&input.name)
        .map_err(|key| errors.insert("name", key))
        .ok();
    let days = match &input.teaching_days {
        None => None,
        Some(days) if !days.is_empty() && days.iter().all(|d| (1..=7).contains(d)) => {
            let mut days = days.clone();
            days.sort_unstable();
            days.dedup();
            Some(days)
        }
        Some(_) => {
            errors.insert("teaching_days", "calendar-error-days-invalid");
            None
        }
    };
    invalid(errors.clone())?;
    Ok(calendar::ProgrammeInput {
        name: name.unwrap_or_default(),
        teaching_days: days,
        enabled: input.enabled,
    })
}

pub async fn create_programme(
    req: &Request<'_>,
    id: Uuid,
    input: &ProgrammeForm,
) -> Result<Programme> {
    Ok(calendar::programmes::create(req, id, &checked_programme(input)?).await?)
}

pub async fn update_programme(
    req: &Request<'_>,
    id: Uuid,
    input: &ProgrammeForm,
) -> Result<Programme> {
    Ok(calendar::programmes::update(req, id, &checked_programme(input)?).await?)
}

// ---------------------------------------------------------------------------------------------
// Rooms

fn checked_room(input: &RoomForm) -> Result<calendar::RoomInput> {
    let mut errors = Errors::new();
    let name = rules::label(&input.name)
        .map_err(|key| errors.insert("name", key))
        .ok();
    let campus_id = programme_id(&input.campus_id)
        .map_err(|key| errors.insert("campus_id", key))
        .ok()
        .flatten();
    invalid(errors)?;
    Ok(calendar::RoomInput {
        name: name.unwrap_or_default(),
        campus_id,
    })
}

pub async fn create_room(req: &Request<'_>, id: Uuid, input: &RoomForm) -> Result<Room> {
    Ok(calendar::rooms::create(req, id, &checked_room(input)?).await?)
}

pub async fn update_room(req: &Request<'_>, id: Uuid, input: &RoomForm) -> Result<Room> {
    Ok(calendar::rooms::update(req, id, &checked_room(input)?).await?)
}

pub async fn archive_room(req: &Request<'_>, id: Uuid) -> Result<Room> {
    Ok(calendar::rooms::archive(req, id).await?)
}

// ---------------------------------------------------------------------------------------------
// Calendar exceptions (drafts)

fn checked_exception(input: &ExceptionForm) -> Result<calendar::ExceptionInput> {
    let mut errors = Errors::new();
    let kind = input.kind.trim();
    if !calendar::exceptions::KINDS.contains(&kind) {
        errors.insert("kind", "calendar-error-kind-invalid");
    }
    let programme = programme_id(&input.programme_id)
        .map_err(|key| errors.insert("programme_id", key))
        .ok()
        .flatten();
    let range = match checked_range(&input.range) {
        Ok(range) => Some(range),
        Err(range_errors) => {
            errors.extend(range_errors);
            None
        }
    };
    invalid(errors)?;
    let (label, starts_on, ends_on) = range.ok_or_else(|| Refused::Internal("range".into()))?;
    Ok(calendar::ExceptionInput {
        kind: kind.to_string(),
        label,
        starts_on,
        ends_on,
        programme_id: programme,
    })
}

pub async fn draft_exception(
    req: &Request<'_>,
    id: Uuid,
    input: &ExceptionForm,
) -> Result<CalendarException> {
    Ok(calendar::exceptions::draft(req, id, &checked_exception(input)?).await?)
}

pub async fn update_exception(
    req: &Request<'_>,
    id: Uuid,
    input: &ExceptionForm,
) -> Result<CalendarException> {
    Ok(calendar::exceptions::update(req, id, &checked_exception(input)?).await?)
}

pub async fn discard_exception(
    req: &Request<'_>,
    id: Uuid,
    why: &str,
) -> Result<CalendarException> {
    let why = reason(why).map_err(|key| Refused::Invalid(Errors::from([("reason", key)])))?;
    Ok(calendar::exceptions::discard(req, id, &why).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(label: &str, from: &str, to: &str) -> RangeInput {
        RangeInput {
            label: label.into(),
            starts_on: from.into(),
            ends_on: to.into(),
        }
    }

    #[test]
    fn a_good_range_is_read_and_every_bad_field_is_named() {
        let (label, from, to) =
            checked_range(&range(" 2026/2027 ", "2026-09-01", "2027-07-01")).unwrap();
        assert_eq!(label, "2026/2027");
        assert_eq!(from.to_string(), "2026-09-01");
        assert_eq!(to.to_string(), "2027-07-01");

        let errors = checked_range(&range("", "", "x")).unwrap_err();
        assert_eq!(errors.get("label"), Some(&"validation-required"));
        assert_eq!(errors.get("starts_on"), Some(&"validation-required"));
        assert_eq!(errors.get("ends_on"), Some(&"calendar-error-date-invalid"));

        let errors = checked_range(&range("x", "2027-03-10", "2027-03-10")).unwrap_err();
        assert_eq!(errors.get("ends_on"), Some(&"calendar-error-range-order"));
    }

    #[test]
    fn programme_days_are_sorted_and_checked() {
        let ok = checked_programme(&ProgrammeForm {
            name: "العربية".into(),
            teaching_days: Some(vec![6, 1, 6]),
            enabled: None,
        })
        .unwrap();
        assert_eq!(ok.teaching_days, Some(vec![1, 6]));
        let default = checked_programme(&ProgrammeForm {
            name: "x".into(),
            teaching_days: None,
            enabled: Some(false),
        })
        .unwrap();
        assert_eq!(default.teaching_days, None);
        assert_eq!(default.enabled, Some(false));
        for bad in [vec![], vec![0], vec![8]] {
            let err = checked_programme(&ProgrammeForm {
                name: "x".into(),
                teaching_days: Some(bad),
                enabled: None,
            })
            .unwrap_err();
            assert!(
                matches!(err, Refused::Invalid(e) if e.get("teaching_days") == Some(&"calendar-error-days-invalid"))
            );
        }
    }

    #[test]
    fn an_exception_needs_a_known_kind_and_a_real_programme_id() {
        let good = ExceptionForm {
            kind: "holiday".into(),
            range: range("عطلة الربيع", "2027-03-10", "2027-03-15"),
            programme_id: String::new(),
        };
        let ok = checked_exception(&good).unwrap();
        assert_eq!(ok.programme_id, None);
        assert_eq!(ok.kind, "holiday");
        let bad = ExceptionForm {
            kind: "party".into(),
            programme_id: "nope".into(),
            ..good
        };
        let Refused::Invalid(errors) = checked_exception(&bad).unwrap_err() else {
            panic!("not invalid")
        };
        assert_eq!(errors.get("kind"), Some(&"calendar-error-kind-invalid"));
        assert_eq!(
            errors.get("programme_id"),
            Some(&"validation-choice-invalid")
        );
    }

    #[test]
    fn a_reason_is_three_to_five_hundred_characters() {
        assert_eq!(reason("  لا حاجة  ").as_deref(), Ok("لا حاجة"));
        assert_eq!(reason("ab"), Err("validation-reason-required"));
        assert_eq!(reason("   "), Err("validation-reason-required"));
        assert!(reason(&"ا".repeat(500)).is_ok());
        assert_eq!(reason(&"ا".repeat(501)), Err("validation-too-long"));
    }

    #[test]
    fn the_database_refusals_become_the_contracts_words() {
        assert!(matches!(
            Refused::from(Refusal::NotFound),
            Refused::NotFound
        ));
        assert!(matches!(
            Refused::from(Refusal::EffectiveDateInPast),
            Refused::Code {
                code: ProblemCode::EffectiveDateInPast,
                field: Some("starts_on")
            }
        ));
        assert!(matches!(
            Refused::from(Refusal::NotADraft),
            Refused::Code {
                code: ProblemCode::NotADraft,
                field: None
            }
        ));
        let Refused::Invalid(e) = Refused::from(Refusal::Duplicate("name")) else {
            panic!()
        };
        assert_eq!(e.get("name"), Some(&"calendar-error-name-taken"));
        let Refused::Invalid(e) = Refused::from(Refusal::TermOverlap) else {
            panic!()
        };
        assert_eq!(e.get("starts_on"), Some(&"calendar-error-term-overlap"));
    }
}
