//! The staff directory: the rules the web pages and the API share (feature 003 US2; FR-004 to FR-007).
//!
//! A page or an API handler reads its request into the inputs below (dates as text: the web forms ask
//! for the last covered day and convert it with `domain::calendar::exclusive_end` first, the API sends
//! the exclusive end), calls one function and gets either the stored row or a [`Refused`]. What was
//! typed is checked by `domain::staff` and `domain::calendar`; what only the database can decide comes
//! back as `db::staff::Refusal` and is worded here once, so both surfaces refuse the same way.
//!
//! Reading follows research R8: the office reads and manages the directory; a teacher reads only their
//! own record; the phone number is read only through `app.reveal_contact_number` and only for a holder
//! of `contact_visibility` or for the person themselves. No function here reads or returns a pay
//! field (FR-007).

use chrono::NaiveDate;
use db::context::{Actor, Request};
use db::staff::contact::Contact;
use db::staff::directory::{Assignment, GroupRef, StaffRow};
use db::staff::stints::{Change, Ended, NewStint};
use db::staff::{self, Refusal};
use domain::calendar as calendar_rules;
use domain::staff::{StaffKind, Window, parse_time};
use domain::{Action, Decision, Resource};
use uuid::Uuid;

use crate::calendar::{Errors, Refused, Result, reason};
use crate::http::ProblemCode;
use crate::page::{member, translator_for_actor};
use crate::people::{PersonInput, create_person, validate_person};

/// How many directory rows a page or an API page shows.
pub const PAGE_SIZE: i64 = 50;

impl Refused {
    /// The refusal of a staff write. `date_field` is the form field an effective date in the past is
    /// shown on (`starts_on` for an add, `ends_on` for an end).
    fn staff(r: Refusal, date_field: &'static str) -> Refused {
        let one =
            |field: &'static str, key: &'static str| Refused::Invalid(Errors::from([(field, key)]));
        match r {
            Refusal::NotFound => Refused::NotFound,
            Refusal::EffectiveDateInPast => Refused::Code {
                code: ProblemCode::EffectiveDateInPast,
                field: Some(date_field),
            },
            Refusal::Stint(e) => one("ends_on", e.message_key()),
            Refusal::StartLocked => one("starts_on", "staff-error-start-locked"),
            Refusal::StintOverlap => one("starts_on", "staff-error-overlap"),
            Refusal::UnknownPerson => one("person_id", "validation-choice-invalid"),
            Refusal::EndLaterThanCurrent => one("ends_on", "staff-error-end-later"),
            Refusal::EndBeforeStart => one("ends_on", "staff-error-end-before-start"),
            Refusal::Window(e) => one("windows", e.message_key()),
            Refusal::ReasonRequired => one("reason", "validation-reason-required"),
            Refusal::Db(e) => Refused::Internal(e.to_string()),
        }
    }
}

fn invalid(errors: Errors) -> Result<()> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(Refused::Invalid(errors))
    }
}

// ---------------------------------------------------------------------------------------------
// Inputs

/// The form of a new staff member. `ends_on` is the exclusive end.
#[derive(Clone, Debug, Default)]
pub struct StaffForm {
    /// An existing person of the school; empty means a new person from the fields below.
    pub person_id: String,
    pub name_ar: String,
    pub name_latin: String,
    pub email: String,
    pub kind: String,
    pub teaching: bool,
    pub title: String,
    pub starts_on: String,
    pub ends_on: String,
    /// `f`, `m` or empty (012 FR-019): set on the person when the stint is added.
    pub form_of_address: String,
}

/// A change of title or kind (the web) and of the dates too (the API). `None` keeps the value.
#[derive(Clone, Debug, Default)]
pub struct UpdateForm {
    pub title: Option<String>,
    pub kind: Option<String>,
    pub starts_on: Option<String>,
    /// `Some("")` makes the stint open; otherwise the exclusive end.
    pub ends_on: Option<String>,
}

/// An end: the exclusive end date and the reason.
#[derive(Clone, Debug, Default)]
pub struct EndForm {
    pub ends_on: String,
    pub reason: String,
}

/// A window as typed: ISO weekday, `HH:MM` and `HH:MM`.
#[derive(Clone, Debug, Default)]
pub struct WindowInput {
    pub weekday: String,
    pub start: String,
    pub end: String,
}

impl WindowInput {
    /// A row the person left empty (the grid shows spare rows).
    pub fn is_blank(&self) -> bool {
        [&self.weekday, &self.start, &self.end]
            .iter()
            .all(|v| v.trim().is_empty())
    }
}

/// Reads a date field that may stay empty.
fn optional_date(text: &str, field: &'static str, errors: &mut Errors) -> Option<NaiveDate> {
    if text.trim().is_empty() {
        return None;
    }
    calendar_rules::parse_date(text)
        .map_err(|key| errors.insert(field, key))
        .ok()
}

fn kind_of(text: &str, errors: &mut Errors) -> Option<StaffKind> {
    StaffKind::parse(text).or_else(|| {
        errors.insert(
            "kind",
            if text.trim().is_empty() {
                "validation-required"
            } else {
                "validation-choice-invalid"
            },
        );
        None
    })
}

fn planned_reason(actor: &Actor) -> String {
    translator_for_actor(actor).t("staff-planned-end-reason")
}

// ---------------------------------------------------------------------------------------------
// Writes

/// Adds a staff member from an existing person or a new one (`person.created` and `staff.created`).
pub async fn create(
    req: &Request<'_>,
    now_ms: u64,
    id: Uuid,
    form: &StaffForm,
) -> Result<StaffRow> {
    let mut errors = Errors::new();
    let kind = kind_of(&form.kind, &mut errors);
    let title = domain::staff::title(&form.title)
        .map_err(|key| errors.insert("title", key))
        .ok()
        .flatten();
    let starts_on = calendar_rules::parse_date(&form.starts_on)
        .map_err(|key| errors.insert("starts_on", key))
        .ok();
    let ends_on = optional_date(&form.ends_on, "ends_on", &mut errors);
    if let (Some(kind), Some(from)) = (kind, starts_on)
        && !errors.contains_key("ends_on")
        && let Err(e) = domain::staff::check_stint(kind, from, ends_on)
    {
        errors.insert("ends_on", e.message_key());
    }
    let form_of_address = crate::people::parse_form_of_address(&form.form_of_address)
        .map_err(|key| errors.insert("form_of_address", key))
        .ok()
        .flatten();
    let existing = form.person_id.trim();
    let person_id = if existing.is_empty() {
        None
    } else {
        match Uuid::parse_str(existing) {
            Ok(id) => Some(id),
            Err(_) => {
                errors.insert("person_id", "validation-choice-invalid");
                None
            }
        }
    };
    let new_person = if existing.is_empty() {
        match validate_person(&PersonInput {
            name_ar: Some(form.name_ar.clone()),
            name_latin: Some(form.name_latin.clone()),
            email: Some(form.email.clone()),
        }) {
            Ok(p) => Some(p),
            Err(found) => {
                errors.extend(found);
                None
            }
        }
    } else {
        None
    };
    invalid(errors)?;
    let (Some(kind), Some(starts_on)) = (kind, starts_on) else {
        return Err(Refused::Internal("checked above".into()));
    };

    // The date rules come first, so a new person is never created for a stint that is refused.
    let today = staff::today(req).await?;
    calendar_rules::check_effective_date(starts_on, today).map_err(|_| Refused::Code {
        code: ProblemCode::EffectiveDateInPast,
        field: Some("starts_on"),
    })?;
    let person_id = match (person_id, new_person) {
        (Some(id), _) => id,
        (None, Some(person)) => {
            create_person(req, &person, now_ms)
                .await
                .map_err(|found| {
                    if found.contains_key("") {
                        Refused::Internal("the person could not be created".into())
                    } else {
                        Refused::Invalid(found)
                    }
                })?
                .person_id
        }
        (None, None) => return Err(Refused::Internal("no person".into())),
    };
    let new = NewStint {
        id,
        person_id,
        kind,
        teaching: form.teaching,
        title,
        starts_on,
        ends_on,
        planned_reason: planned_reason(&req.actor),
    };
    let row = staff::stints::create(req, today, &new)
        .await
        .map_err(|r| Refused::staff(r, "starts_on"))?;
    if form_of_address.is_some() {
        crate::people::set_form_of_address(req, person_id, form_of_address)
            .await
            .map_err(|e| Refused::Internal(e.to_string()))?;
    }
    Ok(row)
}

/// Changes a stint's title, kind, start (while it is in the future) or planned end.
pub async fn update(req: &Request<'_>, id: Uuid, form: &UpdateForm) -> Result<StaffRow> {
    let mut errors = Errors::new();
    let title = form.title.as_deref().and_then(|t| {
        domain::staff::title(t)
            .map_err(|key| errors.insert("title", key))
            .ok()
    });
    let kind = form.kind.as_deref().and_then(|k| kind_of(k, &mut errors));
    let starts_on = form.starts_on.as_deref().and_then(|d| {
        calendar_rules::parse_date(d)
            .map_err(|key| errors.insert("starts_on", key))
            .ok()
    });
    let ends_on = form
        .ends_on
        .as_deref()
        .map(|d| optional_date(d, "ends_on", &mut errors));
    invalid(errors)?;
    let today = staff::today(req).await?;
    let change = Change {
        title,
        kind,
        starts_on,
        ends_on,
    };
    staff::stints::update(req, id, today, &change, &planned_reason(&req.actor))
        .await
        .map_err(|r| Refused::staff(r, "ends_on"))
}

/// Ends a stint from a date, with a reason; the person's open assignments end the same day.
pub async fn end(req: &Request<'_>, id: Uuid, form: &EndForm) -> Result<Ended> {
    let mut errors = Errors::new();
    let ends_on = calendar_rules::parse_date(&form.ends_on)
        .map_err(|key| errors.insert("ends_on", key))
        .ok();
    let why = reason(&form.reason)
        .map_err(|key| errors.insert("reason", key))
        .ok();
    invalid(errors)?;
    let (Some(ends_on), Some(why)) = (ends_on, why) else {
        return Err(Refused::Internal("checked above".into()));
    };
    let today = staff::today(req).await?;
    staff::stints::end(req, id, today, ends_on, &why)
        .await
        .map_err(|r| Refused::staff(r, "ends_on"))
}

/// Replaces the weekly windows. Blank rows are skipped; an empty set means "not declared".
pub async fn replace_availability(
    req: &Request<'_>,
    id: Uuid,
    rows: &[WindowInput],
) -> Result<Vec<Window>> {
    let mut errors = Errors::new();
    let mut windows = Vec::new();
    for row in rows.iter().filter(|r| !r.is_blank()) {
        let weekday = row.weekday.trim().parse::<i16>().ok();
        let start = parse_time(&row.start)
            .map_err(|key| errors.insert("windows", key))
            .ok();
        let end = parse_time(&row.end)
            .map_err(|key| errors.insert("windows", key))
            .ok();
        match (weekday, start, end) {
            (Some(weekday), Some(start), Some(end)) => windows.push(Window {
                weekday,
                start,
                end,
            }),
            (None, _, _) => {
                errors.insert("windows", "staff-error-window-day");
            }
            _ => {}
        }
    }
    invalid(errors)?;
    staff::availability::replace(req, id, &windows)
        .await
        .map_err(|r| Refused::staff(r, "windows"))
}

/// A typed phone number as E.164, with the school's region: `None` when it is not a number.
pub fn phone_e164(actor: &Actor, typed: &str) -> Option<String> {
    domain::phone::normalise(typed, &actor.school.phone_region).ok()
}

/// Sets the staff member's phone number through 002's number change. The caller has checked
/// `Action::ChangeContactNumber` (`contact_visibility`) and normalised the number with
/// [`phone_e164`]. `reason` is needed to replace an existing number.
pub async fn set_contact(
    req: &Request<'_>,
    id: Uuid,
    number_e164: &str,
    reason_text: &str,
    new_id: Uuid,
) -> Result<Contact> {
    let row = staff::directory::get(&req.tx, id)
        .await?
        .ok_or(Refused::NotFound)?;
    let why = reason_text.trim();
    let why = (!why.is_empty())
        .then(|| reason(why))
        .transpose()
        .map_err(|key| Refused::Invalid(Errors::from([("reason", key)])))?;
    let today = staff::today(req).await?;
    staff::contact::set(
        req,
        new_id,
        row.person_id,
        number_e164,
        why.as_deref(),
        today,
    )
    .await
    .map_err(|r| Refused::staff(r, "phone"))?;
    staff::contact::read(&req.tx, row.person_id, today)
        .await?
        .ok_or_else(|| Refused::Internal("the number just written cannot be read".into()))
}

// ---------------------------------------------------------------------------------------------
// Reading

/// Whether the actor may do a staff action on the record of `person_id` (research R8).
pub fn may_on_record(actor: &Actor, action: Action, person_id: Uuid) -> bool {
    matches!(
        domain::can(
            &domain::Actor::Member(member(actor)),
            action,
            &Resource::Staff {
                school_id: actor.school_id,
                person_id
            }
        ),
        Decision::Allow
    )
}

/// A staff record with what the actor may see of it.
#[derive(Clone, Debug)]
pub struct Detail {
    pub row: StaffRow,
    pub assignments: Vec<Assignment>,
    pub availability: Vec<Window>,
    /// Only for a holder of `contact_visibility` and for the person themselves; `None` also when the
    /// person has no number.
    pub contact: Option<Contact>,
    /// Whether the actor may see numbers on this record at all (the block is shown, perhaps empty).
    pub contact_visible: bool,
}

/// Why a record is not shown.
#[derive(Debug)]
pub enum LoadError {
    NotFound,
    Forbidden,
    Db(db::Error),
}

impl From<db::Error> for LoadError {
    fn from(e: db::Error) -> Self {
        LoadError::Db(e)
    }
}

/// Loads one staff record for the actor: the office reads any record, anyone else only their own. A
/// record that does not exist is `NotFound` for the office and `Forbidden` for everyone else, so a
/// teacher learns nothing about a colleague's id.
pub async fn load_detail(req: &Request<'_>, id: Uuid) -> std::result::Result<Detail, LoadError> {
    let office = crate::page::may(&req.actor, Action::ViewStaffDirectory);
    let Some(row) = staff::directory::get(&req.tx, id).await? else {
        return Err(if office {
            LoadError::NotFound
        } else {
            LoadError::Forbidden
        });
    };
    detail_of(req, row).await
}

/// The signed-in person's own record (their active stint, or their latest one).
pub async fn load_own(req: &Request<'_>) -> std::result::Result<Detail, LoadError> {
    let today = staff::today(req).await?;
    let Some(row) = staff::directory::of_person(&req.tx, req.actor.person_id, today).await? else {
        return Err(LoadError::NotFound);
    };
    detail_of(req, row).await
}

async fn detail_of(req: &Request<'_>, row: StaffRow) -> std::result::Result<Detail, LoadError> {
    if !may_on_record(&req.actor, Action::ViewStaffRecord, row.person_id) {
        return Err(LoadError::Forbidden);
    }
    let today = staff::today(req).await?;
    let contact_visible = may_on_record(&req.actor, Action::ViewStaffContact, row.person_id);
    // The database decides again: the number comes back only for the holder of the grant or the person.
    let contact = if contact_visible {
        staff::contact::read(&req.tx, row.person_id, today).await?
    } else {
        None
    };
    let assignments = staff::directory::assignments(&req.tx, row.id).await?;
    let availability = staff::availability::list(&req.tx, row.id).await?;
    Ok(Detail {
        row,
        assignments,
        availability,
        contact,
        contact_visible,
    })
}

/// A page of the directory with the groups each person teaches today.
pub async fn list(
    req: &Request<'_>,
    query: &staff::Query,
) -> std::result::Result<Vec<(StaffRow, Vec<GroupRef>)>, db::Error> {
    let today = staff::today(req).await?;
    let rows = staff::directory::list(&req.tx, query, today).await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut groups = staff::directory::current_groups(&req.tx, &ids, today).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let g = groups.remove(&r.id).unwrap_or_default();
            (r, g)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_row_left_empty_is_skipped_and_a_partial_one_is_not() {
        assert!(WindowInput::default().is_blank());
        assert!(
            WindowInput {
                weekday: " ".into(),
                start: "".into(),
                end: "".into()
            }
            .is_blank()
        );
        assert!(
            !WindowInput {
                weekday: "1".into(),
                ..WindowInput::default()
            }
            .is_blank()
        );
    }
}
