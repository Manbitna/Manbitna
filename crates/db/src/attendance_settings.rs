//! The attendance settings, the mode periods and the cover coordinator (feature 004 T035; data-model.md
//! `Attendance settings`, `Attendance mode period`, `Cover coordinator`; research R10, R14).
//!
//! - [`get`] and [`update`]: the one row of the school (made with defaults by the trigger on `schools`),
//!   edited by the director or an administrator, audited as `attendance_settings.updated` with the fields
//!   that changed. The bounds are `domain::attendance::AttendanceSettings::validate`'s and the table's
//!   check constraints'; the role is checked by the policy and, behind it, by a row-level policy.
//! - [`mode_on`] and [`mode_periods`]: the attendance mode in force on a date (effective-dated, so a change
//!   applies from the next school-local day and the past keeps its expectation).
//! - [`designate_coordinator`] and [`end_coordinator`]: the effective-dated designation of the cover
//!   coordinator, one membership at a time, with a reason when it ends (a replacement ends the old
//!   designation the day the new one starts). Audited as `cover_coordinator.designated` and
//!   `cover_coordinator.ended`. The coordinator gets the cover desk and nothing else (research R10).
//!
//! Every write runs in the request's transaction and records its audit event in it.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::Role;
use domain::attendance::{AttendanceSettings, MarkLabels, Mode, ReleasePolicy, SettingsError};
use serde_json::{Map, Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::memberships::MIN_REASON_CHARS;
use crate::{Error, Result};

/// The audit actions of this module. `cover_coordinator.ended` needs a reason (the `.ended` suffix rule).
pub mod actions {
    pub const SETTINGS_UPDATED: &str = "attendance_settings.updated";
    pub const COORDINATOR_DESIGNATED: &str = "cover_coordinator.designated";
    pub const COORDINATOR_ENDED: &str = "cover_coordinator.ended";

    pub const ALL: [&str; 3] = [SETTINGS_UPDATED, COORDINATOR_DESIGNATED, COORDINATOR_ENDED];
}

/// Why a write of this module was refused.
#[derive(Debug)]
pub enum Refusal {
    /// A value outside its bounds.
    Invalid(SettingsError),
    /// The role may not write this (the row-level policy refused it).
    Forbidden,
    /// No such membership in this school.
    NotFound,
    /// The membership is not an active member of staff (a guardian, a student, or one that ended).
    NotStaff,
    /// The designation must come from the director or an administrator.
    NotOffice,
    /// The membership is already the coordinator.
    AlreadyCoordinator,
    /// A reason is needed (ending a designation, or replacing one).
    ReasonRequired,
    /// There is no open designation to end.
    NoCoordinator,
    /// The dates run backwards, or overlap another designation.
    Dates,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::from(e))
    }
}

/// Maps the errors the guards and the constraints of the coordinator table raise.
fn refusal_of(e: tokio_postgres::Error) -> Refusal {
    match e
        .as_db_error()
        .map(|d| (d.code().code(), d.constraint().unwrap_or_default()))
    {
        Some((_, "cover_coordinators_member_is_staff")) => Refusal::NotStaff,
        Some((_, "cover_coordinators_designated_by_office")) => Refusal::NotOffice,
        Some((
            _,
            "cover_coordinators_one_open"
            | "cover_coordinators_no_overlap"
            | "cover_coordinators_range",
        )) => Refusal::Dates,
        // 42501: the row-level policy that keeps the designation to the director and the administrators.
        Some(("42501", _)) => Refusal::Forbidden,
        _ => Refusal::Db(Error::from(e)),
    }
}

// ---------------------------------------------------------------------------------------------
// The settings

/// The settings with the facts of their last change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub settings: AttendanceSettings,
    pub updated_at: DateTime<Utc>,
    pub updated_by: Option<Uuid>,
}

const SELECT_SETTINGS: &str = "SELECT release_policy::text, correction_window_teaching_days, daily_cutoff_time, \
        session_grace_minutes, excuse_conversion_roles::text[], mark_labels, updated_at, updated_by, \
        self_check_in, arrival_notifications, check_in_lead_minutes \
     FROM attendance_settings WHERE school_id = (SELECT app.current_school_id())";

fn stored(r: &tokio_postgres::Row) -> Result<Stored> {
    let policy: String = r.try_get(0)?;
    let window: i16 = r.try_get(1)?;
    let cutoff: NaiveTime = r.try_get(2)?;
    let grace: i16 = r.try_get(3)?;
    let roles: Vec<String> = r.try_get(4)?;
    let labels: Option<Value> = r.try_get(5)?;
    let lead: i16 = r.try_get(10)?;
    let mark_labels = match labels {
        None => MarkLabels::standard(),
        Some(Value::Object(map)) => {
            let pairs: Vec<(&str, &str)> = map
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.as_str(), v)))
                .collect();
            MarkLabels::from_pairs(pairs)
                .map_err(|e| Error::Data(format!("stored mark labels: {e:?}")))?
        }
        Some(other) => {
            return Err(Error::Data(format!(
                "stored mark labels are not an object: {other}"
            )));
        }
    };
    Ok(Stored {
        settings: AttendanceSettings {
            release_policy: ReleasePolicy::parse(&policy)
                .ok_or_else(|| Error::Data(format!("unknown release policy `{policy}`")))?,
            correction_window_teaching_days: u8::try_from(window)
                .map_err(|_| Error::Data(format!("window {window}")))?,
            daily_cutoff_time: cutoff,
            session_grace_minutes: u16::try_from(grace)
                .map_err(|_| Error::Data(format!("grace {grace}")))?,
            excuse_conversion_roles: roles
                .iter()
                .map(|r| Role::parse(r).ok_or_else(|| Error::Data(format!("unknown role `{r}`"))))
                .collect::<Result<Vec<_>>>()?,
            mark_labels,
            self_check_in: r.try_get(8)?,
            arrival_notifications: r.try_get(9)?,
            check_in_lead_minutes: u8::try_from(lead)
                .map_err(|_| Error::Data(format!("check-in lead {lead}")))?,
        },
        updated_at: r.try_get(6)?,
        updated_by: r.try_get(7)?,
    })
}

/// The settings of the caller's school. A school always has its row (the trigger and the migration make
/// it); a missing one is a data error.
pub async fn get(tx: &impl GenericClient) -> Result<Stored> {
    let rows = tx.query_typed(SELECT_SETTINGS, &[]).await?;
    rows.first()
        .map(stored)
        .transpose()?
        .ok_or_else(|| Error::Data("the school has no attendance settings".into()))
}

/// The jsonb of the school's wording: only the renamed marks, `NULL` when none is.
fn labels_json(labels: &MarkLabels) -> Option<Value> {
    let custom = labels.custom();
    if custom.is_empty() {
        return None;
    }
    let mut map = Map::new();
    for (mark, text) in custom {
        map.insert(mark.as_str().to_string(), json!(text));
    }
    Some(Value::Object(map))
}

/// The fields that differ, as `(name, old, new)`.
pub fn diff(
    old: &AttendanceSettings,
    new: &AttendanceSettings,
) -> Vec<(&'static str, Value, Value)> {
    let roles = |s: &AttendanceSettings| {
        json!(
            s.excuse_conversion_roles
                .iter()
                .map(|r| r.as_str())
                .collect::<Vec<_>>()
        )
    };
    let mut out = Vec::new();
    if old.release_policy != new.release_policy {
        out.push((
            "release_policy",
            json!(old.release_policy.as_str()),
            json!(new.release_policy.as_str()),
        ));
    }
    if old.correction_window_teaching_days != new.correction_window_teaching_days {
        out.push((
            "correction_window_teaching_days",
            json!(old.correction_window_teaching_days),
            json!(new.correction_window_teaching_days),
        ));
    }
    if old.daily_cutoff_time != new.daily_cutoff_time {
        out.push((
            "daily_cutoff_time",
            json!(old.daily_cutoff_time.format("%H:%M").to_string()),
            json!(new.daily_cutoff_time.format("%H:%M").to_string()),
        ));
    }
    if old.session_grace_minutes != new.session_grace_minutes {
        out.push((
            "session_grace_minutes",
            json!(old.session_grace_minutes),
            json!(new.session_grace_minutes),
        ));
    }
    let (mut a, mut b) = (
        old.excuse_conversion_roles.clone(),
        new.excuse_conversion_roles.clone(),
    );
    a.sort_by_key(|r| r.as_str());
    b.sort_by_key(|r| r.as_str());
    if a != b {
        out.push(("excuse_conversion_roles", roles(old), roles(new)));
    }
    if old.mark_labels != new.mark_labels {
        out.push((
            "mark_labels",
            labels_json(&old.mark_labels).unwrap_or(Value::Null),
            labels_json(&new.mark_labels).unwrap_or(Value::Null),
        ));
    }
    if old.self_check_in != new.self_check_in {
        out.push((
            "self_check_in",
            json!(old.self_check_in),
            json!(new.self_check_in),
        ));
    }
    if old.arrival_notifications != new.arrival_notifications {
        out.push((
            "arrival_notifications",
            json!(old.arrival_notifications),
            json!(new.arrival_notifications),
        ));
    }
    if old.check_in_lead_minutes != new.check_in_lead_minutes {
        out.push((
            "check_in_lead_minutes",
            json!(old.check_in_lead_minutes),
            json!(new.check_in_lead_minutes),
        ));
    }
    out
}

/// Saves `new` over the school's settings and records one `attendance_settings.updated` event with the
/// fields that changed. Returns those field names; nothing is written and nothing audited when nothing
/// changed. The policy (`ManageAttendanceSettings`) decides who may call it; behind it a row-level policy
/// lets only the director and the administrators update the row.
pub async fn update(
    req: &Request<'_>,
    new: &AttendanceSettings,
) -> std::result::Result<Vec<&'static str>, Refusal> {
    new.validate().map_err(Refusal::Invalid)?;
    let before = get(&req.tx).await?;
    let changes = diff(&before.settings, new);
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    let policy = new.release_policy.as_str();
    let window = i16::from(new.correction_window_teaching_days);
    let grace = i16::try_from(new.session_grace_minutes).unwrap_or(i16::MAX);
    let roles: Vec<&str> = new
        .excuse_conversion_roles
        .iter()
        .map(|r| r.as_str())
        .collect();
    let labels = labels_json(&new.mark_labels);
    let lead = i16::from(new.check_in_lead_minutes);
    let done = req
        .tx
        .query_typed(
            "UPDATE attendance_settings SET release_policy = $1::text::release_policy, \
                    correction_window_teaching_days = $2, daily_cutoff_time = $3, session_grace_minutes = $4, \
                    excuse_conversion_roles = $5::text[]::role[], mark_labels = $6, \
                    updated_at = now(), updated_by = $7, self_check_in = $8, arrival_notifications = $9, \
                    check_in_lead_minutes = $10 \
              WHERE school_id = (SELECT app.current_school_id()) RETURNING school_id",
            &[
                (&policy, Type::TEXT),
                (&window, Type::INT2),
                (&new.daily_cutoff_time, Type::TIME),
                (&grace, Type::INT2),
                (&roles, Type::TEXT_ARRAY),
                (&labels, Type::JSONB),
                (&req.actor.membership_id, Type::UUID),
                (&new.self_check_in, Type::BOOL),
                (&new.arrival_notifications, Type::BOOL),
                (&lead, Type::INT2),
            ],
        )
        .await
        .map_err(refusal_of)?;
    if done.is_empty() {
        // The row-level policy hid or refused it: the role may not write the settings.
        return Err(Refusal::Forbidden);
    }
    let mut event = AuditEvent::new(
        actions::SETTINGS_UPDATED,
        "attendance_settings",
        req.actor.school_id,
    );
    let fields = changes.iter().map(|(f, _, _)| *f).collect();
    for (field, old, new) in changes {
        event = event.change(field, old, new);
    }
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(fields)
}

// ---------------------------------------------------------------------------------------------
// The mode periods (research R14)

/// The attendance mode in force on `on` (the school's calendar day), from the effective-dated periods.
pub async fn mode_on(tx: &impl GenericClient, on: NaiveDate) -> Result<Option<Mode>> {
    let rows = tx
        .query_typed(
            "SELECT app.mode_on((SELECT app.current_school_id()), $1)::text",
            &[(&on, Type::DATE)],
        )
        .await?;
    let text: Option<String> = rows[0].try_get(0)?;
    text.map(|t| {
        Mode::parse(&t).ok_or_else(|| Error::Data(format!("unknown attendance mode `{t}`")))
    })
    .transpose()
}

/// The periods of the school, oldest first: from which day each mode applies.
pub async fn mode_periods(tx: &impl GenericClient) -> Result<Vec<(NaiveDate, Mode)>> {
    let rows = tx
        .query_typed(
            "SELECT starts_on, mode::text FROM attendance_mode_periods \
              WHERE school_id = (SELECT app.current_school_id()) ORDER BY starts_on",
            &[],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let mode: String = r.try_get(1)?;
            Ok((
                r.try_get(0)?,
                Mode::parse(&mode)
                    .ok_or_else(|| Error::Data(format!("unknown attendance mode `{mode}`")))?,
            ))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The cover coordinator (research R10)

/// A designation of the cover coordinator, with the person's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coordinator {
    pub id: Uuid,
    pub membership_id: Uuid,
    pub name_ar: Option<String>,
    pub name_latin: Option<String>,
    pub starts_on: NaiveDate,
    /// Exclusive: the first day without the designation. `None` while it is open.
    pub ends_on: Option<NaiveDate>,
    pub designated_by: Uuid,
    pub ended_by: Option<Uuid>,
    pub ended_reason: Option<String>,
}

const SELECT_COORDINATORS: &str = "SELECT c.id, c.membership_id, p.name_ar, p.name_latin, c.starts_on, c.ends_on, \
        c.designated_by, c.ended_by, c.ended_reason \
     FROM cover_coordinators c \
     JOIN memberships m ON m.school_id = c.school_id AND m.id = c.membership_id \
     JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
    WHERE c.school_id = (SELECT app.current_school_id())";

fn coordinator(r: &tokio_postgres::Row) -> Result<Coordinator> {
    Ok(Coordinator {
        id: r.try_get(0)?,
        membership_id: r.try_get(1)?,
        name_ar: r.try_get(2)?,
        name_latin: r.try_get(3)?,
        starts_on: r.try_get(4)?,
        ends_on: r.try_get(5)?,
        designated_by: r.try_get(6)?,
        ended_by: r.try_get(7)?,
        ended_reason: r.try_get(8)?,
    })
}

/// The coordinator designated on `on` (half-open), if any.
pub async fn current_coordinator(
    tx: &impl GenericClient,
    on: NaiveDate,
) -> Result<Option<Coordinator>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT_COORDINATORS} AND c.starts_on <= $1 AND (c.ends_on IS NULL OR $1 < c.ends_on) ORDER BY c.starts_on DESC LIMIT 1"),
            &[(&on, Type::DATE)],
        )
        .await?;
    rows.first().map(coordinator).transpose()
}

/// Every designation of the school, newest first: the history of who coordinated when.
pub async fn coordinators(tx: &impl GenericClient) -> Result<Vec<Coordinator>> {
    let rows = tx
        .query_typed(
            &format!("{SELECT_COORDINATORS} ORDER BY c.starts_on DESC, c.id DESC"),
            &[],
        )
        .await?;
    rows.iter().map(coordinator).collect()
}

/// A designation to make.
#[derive(Clone, Debug)]
pub struct NewDesignation<'a> {
    pub id: Uuid,
    pub membership_id: Uuid,
    /// The first day of the designation (school-local); an open designation ends on this day.
    pub starts_on: NaiveDate,
    /// Why the current coordinator is replaced: required when there is one, written as the reason it ends.
    pub replace_reason: Option<&'a str>,
}

/// Designates the cover coordinator from `starts_on`. An open designation of someone else ends the same
/// day, with `replace_reason`, in the same transaction; both are audited. The membership must be an active
/// member of staff (any role but guardian and student) and the actor the director or an administrator.
pub async fn designate_coordinator(
    req: &Request<'_>,
    new: &NewDesignation<'_>,
) -> std::result::Result<Coordinator, Refusal> {
    let member = req
        .tx
        .query_typed(
            "SELECT 1 FROM memberships WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
            &[(&new.membership_id, Type::UUID)],
        )
        .await?;
    if member.is_empty() {
        return Err(Refusal::NotFound);
    }
    let open = req
        .tx
        .query_typed(
            "SELECT id, membership_id FROM cover_coordinators \
              WHERE school_id = (SELECT app.current_school_id()) AND ends_on IS NULL FOR UPDATE",
            &[],
        )
        .await?;
    if let Some(row) = open.first() {
        let (open_id, open_member): (Uuid, Uuid) = (row.try_get(0)?, row.try_get(1)?);
        if open_member == new.membership_id {
            return Err(Refusal::AlreadyCoordinator);
        }
        let reason = new
            .replace_reason
            .map(str::trim)
            .filter(|r| r.chars().count() >= MIN_REASON_CHARS)
            .ok_or(Refusal::ReasonRequired)?;
        end_row(req, open_id, new.starts_on, reason).await?;
    }
    req.tx
        .execute_typed(
            "INSERT INTO cover_coordinators (id, school_id, membership_id, starts_on, designated_by) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4)",
            &[(&new.id, Type::UUID), (&new.membership_id, Type::UUID), (&new.starts_on, Type::DATE), (&req.actor.membership_id, Type::UUID)],
        )
        .await
        .map_err(refusal_of)?;
    let event = AuditEvent::new(actions::COORDINATOR_DESIGNATED, "cover_coordinator", new.id)
        .change(
            "membership_id",
            Value::Null,
            json!(new.membership_id.to_string()),
        )
        .change("starts_on", Value::Null, json!(new.starts_on.to_string()));
    audit(&req.tx, req, req.request_id, &event).await?;
    let rows = req
        .tx
        .query_typed(
            &format!("{SELECT_COORDINATORS} AND c.id = $1"),
            &[(&new.id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(coordinator)
        .transpose()?
        .ok_or(Refusal::NoCoordinator)
}

/// Ends the open designation at `ends_on` (exclusive), with a reason, and audits `cover_coordinator.ended`.
pub async fn end_coordinator(
    req: &Request<'_>,
    ends_on: NaiveDate,
    reason: &str,
) -> std::result::Result<Coordinator, Refusal> {
    let reason = reason.trim();
    if reason.chars().count() < MIN_REASON_CHARS {
        return Err(Refusal::ReasonRequired);
    }
    let open = req
        .tx
        .query_typed(
            "SELECT id FROM cover_coordinators WHERE school_id = (SELECT app.current_school_id()) AND ends_on IS NULL FOR UPDATE",
            &[],
        )
        .await?;
    let id: Uuid = open.first().ok_or(Refusal::NoCoordinator)?.try_get(0)?;
    end_row(req, id, ends_on, reason).await?;
    let rows = req
        .tx
        .query_typed(
            &format!("{SELECT_COORDINATORS} AND c.id = $1"),
            &[(&id, Type::UUID)],
        )
        .await?;
    rows.first()
        .map(coordinator)
        .transpose()?
        .ok_or(Refusal::NoCoordinator)
}

async fn end_row(
    req: &Request<'_>,
    id: Uuid,
    ends_on: NaiveDate,
    reason: &str,
) -> std::result::Result<(), Refusal> {
    let done = req
        .tx
        .execute_typed(
            "UPDATE cover_coordinators SET ends_on = $2, ended_by = $3, ended_reason = $4 \
              WHERE school_id = (SELECT app.current_school_id()) AND id = $1 AND ends_on IS NULL",
            &[
                (&id, Type::UUID),
                (&ends_on, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
                (&reason, Type::TEXT),
            ],
        )
        .await
        .map_err(refusal_of)?;
    if done == 0 {
        // The row-level policy hid it: the role may not change the designation.
        return Err(Refusal::Forbidden);
    }
    let event = AuditEvent::new(actions::COORDINATOR_ENDED, "cover_coordinator", id)
        .change("ends_on", Value::Null, json!(ends_on.to_string()))
        .reason(reason);
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}
