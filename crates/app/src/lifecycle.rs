//! A student's lifecycle, history and duplicate review, the part web and API share (feature 002,
//! user story 5: T096, T110, T111, T113, T114; FR-014, FR-016 to FR-019).
//!
//! - [`change_status`] activates, withdraws, graduates or re-enrols a student on the same record. A
//!   move to an archived status ends the student's group enrolments through feature 003's port
//!   (`Enrolments::new(&request)`) in the same transaction; 002 writes no membership.
//! - [`history`] reads the readable history of a student: status changes, link periods, number
//!   changes and desk checks from the database, and the group memberships from the port, newest
//!   first, paged by cursor, narrowed for a teacher (no flags, no numbers).
//! - [`duplicates`] and [`resolve_duplicate`] review the possible duplicates the office has not seen:
//!   "ليسا الشخص نفسه" or "نسخة مكررة" (the extra record is archived through a status change). There
//!   is no merge.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use db::context::Request;
use db::students::{
    DuplicatePage, EnrolmentPeriod, HistoryCursor, HistoryEvent, HistoryScope, Resolution,
};
use domain::Action;
use domain::ports::EnrolmentPort;
use domain::students::{Sex, StatusError, StudentStatus};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::http::uuid_v7;
use crate::page::{display_name, may};
use crate::students::{Code, Errors, LoadError, Loaded, parse_date, status_code, today};

// ---------------------------------------------------------------------------------------------
// Status

/// A status change as submitted.
#[derive(Clone, Debug, Default)]
pub struct StatusInput {
    /// `enrolled` (activate or re-enrol), `withdrawn` or `graduated`.
    pub to: String,
    /// `YYYY-MM-DD`; today or earlier and not before the previous change. Blank means today.
    pub effective_on: String,
    pub reason: String,
}

/// How [`change_status`] ended. Nothing was written unless `Changed`.
#[derive(Debug)]
pub enum StatusOutcome {
    Changed(db::status::StatusChanged),
    Invalid(Errors),
    NotFound,
    Problem(Code),
}

/// Moves a student along the state diagram (US5), audited as `student.status_changed`. A move to an
/// archived status ends the open group enrolments in the same transaction. The caller has checked
/// `WriteStudents`.
pub async fn change_status(
    req: &Request<'_>,
    student_id: Uuid,
    input: &StatusInput,
    now_ms: u64,
) -> db::Result<StatusOutcome> {
    let today = today(req).await?;
    let mut errors = Errors::new();
    let to = match StudentStatus::parse(input.to.trim()) {
        Some(s) if s != StudentStatus::Applicant => Some(s),
        _ => {
            errors.push(("to".into(), "validation-choice-invalid"));
            None
        }
    };
    let effective_on = match input.effective_on.trim() {
        "" => Some(today),
        text => match parse_date(text) {
            Some(d) => Some(d),
            None => {
                errors.push(("effective_on".into(), "validation-date-invalid"));
                None
            }
        },
    };
    if input.reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    let (Some(to), Some(effective_on)) = (to, effective_on) else {
        return Ok(StatusOutcome::Invalid(errors));
    };
    if !errors.is_empty() {
        return Ok(StatusOutcome::Invalid(errors));
    }
    let enrolments = crate::Enrolments::new(req);
    match db::status::change_status(
        &req.tx,
        &enrolments,
        &req.actor,
        req.request_id,
        student_id,
        to,
        effective_on,
        &input.reason,
        today,
        uuid_v7(now_ms),
    )
    .await
    {
        Ok(changed) => Ok(StatusOutcome::Changed(changed)),
        Err(e) => refuse(e),
    }
}

fn refuse(e: db::status::StatusFailure) -> db::Result<StatusOutcome> {
    use db::status::StatusFailure as F;
    match e {
        F::NotFound => Ok(StatusOutcome::NotFound),
        F::Rule(rule) => Ok(StatusOutcome::Problem(status_code(rule))),
        F::ReasonRequired => Ok(StatusOutcome::Invalid(vec![(
            "reason".into(),
            "validation-reason-required",
        )])),
        F::Port(p) => Err(db::Error::Data(p.to_string())),
        F::Db(e) => Err(e),
    }
}

/// The statuses a student can move to from `from` (the arrows of the state diagram), in the order the
/// record offers them. Applicants are activated or declined; an archived student is re-enrolled.
pub fn next_statuses(from: StudentStatus) -> Vec<StudentStatus> {
    StudentStatus::ALL
        .iter()
        .copied()
        .filter(|to| domain::students::can_move(from, *to))
        .collect()
}

/// A [`StatusError`] as the code that answers it (kept here so both surfaces name the same one).
pub fn status_problem(e: StatusError) -> Code {
    status_code(e)
}

// ---------------------------------------------------------------------------------------------
// History

/// One page of a student's history for the caller.
pub struct HistoryView {
    pub items: Vec<HistoryEvent>,
    pub next: Option<HistoryCursor>,
    /// Enrolment periods, newest first (a returning student has one per stay).
    pub periods: Vec<EnrolmentPeriod>,
    pub scope: HistoryScope,
    pub sex: Sex,
    pub today: NaiveDate,
}

/// The default and the largest page of the history.
pub const HISTORY_PAGE: i64 = 20;
pub const HISTORY_MAX: i64 = 100;

fn midnight(date: NaiveDate) -> DateTime<Utc> {
    Utc.from_utc_datetime(&date.and_hms_opt(0, 0, 0).unwrap_or_default())
}

/// The group memberships of the port as history events: one when the student joins, one when they
/// leave (the id of the second differs from the first by its lowest bit).
fn enrolment_events(groups: &[domain::ports::EnrolmentSummary]) -> Vec<HistoryEvent> {
    let mut out = Vec::new();
    for g in groups {
        let details = json!({ "group_id": g.group_id, "group_label": g.group_label, "programme_name": g.programme_name });
        out.push(HistoryEvent {
            id: g.id,
            kind: "enrolment".into(),
            occurred_at: midnight(g.starts_on),
            effective_on: Some(g.starts_on),
            actor_name_ar: None,
            actor_name_latin: None,
            action: "group_enrolment.created".into(),
            reason: None,
            details: details.clone(),
        });
        if let Some(end) = g.ends_on.filter(|end| *end > g.starts_on) {
            out.push(HistoryEvent {
                id: Uuid::from_u128(g.id.as_u128() ^ 1),
                kind: "enrolment".into(),
                occurred_at: midnight(end),
                effective_on: Some(end),
                actor_name_ar: None,
                actor_name_latin: None,
                action: "group_enrolment.ended".into(),
                reason: g.ended_reason.clone(),
                details,
            });
        }
    }
    out
}

/// Reads a page of the history of a student the caller may see. `Err` is the access refusal (404 for
/// an unknown or another school's id, 403 outside reach or for a role with no history).
pub async fn history(
    req: &Request<'_>,
    student_id: Uuid,
    cursor: Option<&HistoryCursor>,
    limit: Option<i64>,
) -> db::Result<Result<(Loaded, HistoryView), LoadError>> {
    let loaded = match crate::students::load(req, student_id).await? {
        Ok(l) => l,
        Err(e) => return Ok(Err(e)),
    };
    let scope = match loaded.perms.role {
        domain::Role::Director | domain::Role::Administrator => HistoryScope::Office,
        domain::Role::Teacher => HistoryScope::Teacher,
        _ => return Ok(Err(LoadError::Forbidden)),
    };
    let limit = limit.map_or(HISTORY_PAGE, |n| n.clamp(1, HISTORY_MAX));
    let page = db::students::history(&req.tx, student_id, scope, cursor, limit).await?;
    let groups = crate::Enrolments::new(req)
        .list_for_student(student_id)
        .await
        .map_err(|e| db::Error::Data(e.to_string()))?;

    // The memberships come from 003 with a date and no time: they are merged by the same key, newest
    // first. When the database has more, only those not older than its last event are in this page,
    // so the pages never interleave.
    let key = |e: &HistoryEvent| (e.occurred_at, e.id);
    let floor = page.next.as_ref().and(page.items.last()).map(key);
    let mut items = page.items;
    for e in enrolment_events(&groups) {
        let after_cursor = cursor.is_none_or(|c| (e.occurred_at, e.id) < (c.at, c.id));
        if after_cursor && floor.is_none_or(|f| key(&e) > f) {
            items.push(e);
        }
    }
    items.sort_by_key(|e| std::cmp::Reverse(key(e)));
    let mut next = page.next;
    let cap = usize::try_from(limit).unwrap_or(0);
    if items.len() > cap {
        items.truncate(cap);
        next = items.last().map(HistoryEvent::cursor);
    }
    let periods = db::students::enrolment_periods(&req.tx, student_id).await?;
    let sex = loaded.record.sex;
    let on = loaded.today;
    Ok(Ok((
        loaded,
        HistoryView {
            items,
            next,
            periods,
            scope,
            sex,
            today: on,
        },
    )))
}

/// A person's name of a history event's actor.
pub fn actor_name(e: &HistoryEvent) -> String {
    display_name(e.actor_name_ar.as_deref(), e.actor_name_latin.as_deref())
}

fn detail_text(details: &Value, key: &str) -> String {
    details
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn guardian_name(details: &Value) -> String {
    let ar = details.get("guardian_name_ar").and_then(Value::as_str);
    let latin = details.get("guardian_name_latin").and_then(Value::as_str);
    display_name(ar, latin)
}

/// The localised sentence of a history event, in the language of `tr` and with the words agreeing
/// with the student's sex (FR-002). Never holds more than the last four digits of a number.
pub fn summary(tr: i18n::Translator, e: &HistoryEvent, sex: Sex) -> String {
    use i18n::Args;
    let gender = if sex.is_female() {
        i18n::Gender::Female
    } else {
        i18n::Gender::Male
    };
    let status = |key: &str| {
        let value = StudentStatus::parse(&detail_text(&e.details, key));
        value.map_or_else(String::new, |s| crate::students::status_word(tr, s, sex))
    };
    let relationship = || {
        domain::students::Relationship::parse(&detail_text(&e.details, "relationship")).map_or_else(
            || tr.t("relationship-other"),
            |r| tr.t_args(r.message_key(), &Args::new().gender(gender)),
        )
    };
    let name = guardian_name(&e.details);
    match e.action.as_str() {
        "student.created" => tr.t_args(
            "history-student-created",
            &Args::new().str("status", status("to")).gender(gender),
        ),
        "student.status_changed" => tr.t_args(
            "history-status-changed",
            &Args::new()
                .str("from", status("from"))
                .str("to", status("to"))
                .gender(gender),
        ),
        "guardian_link.created" => tr.t_args(
            "history-link-created",
            &Args::new()
                .str("name", name)
                .str("relationship", relationship()),
        ),
        "guardian_link.changed" => tr.t_args(
            "history-link-changed",
            &Args::new()
                .str("name", name)
                .str("relationship", relationship())
                .str("flags", flags_text(tr, &e.details)),
        ),
        "guardian_link.reordered" => tr.t_args(
            "history-link-reordered",
            &Args::new().str("name", name).num(
                "priority",
                e.details
                    .get("priority")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            ),
        ),
        "guardian_link.ended" => tr.t_args(
            "history-link-ended",
            &Args::new()
                .str("name", name)
                .str("relationship", relationship()),
        ),
        "contact_number.added" => tr.t_args(
            "history-number-added",
            &Args::new()
                .str("name", name)
                .str("number", detail_text(&e.details, "number")),
        ),
        "contact_number.changed" => tr.t_args(
            "history-number-changed",
            &Args::new()
                .str("name", name)
                .str("number", detail_text(&e.details, "number")),
        ),
        "guardian.verified" => {
            let document =
                domain::students::VerificationDocument::parse(&detail_text(&e.details, "document"))
                    .map(|d| tr.t(d.message_key()))
                    .unwrap_or_default();
            let covers: Vec<String> = e
                .details
                .get("covers")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(|c| tr.t(&format!("history-covers-{c}")))
                        .collect()
                })
                .unwrap_or_default();
            tr.t_args(
                "history-verified",
                &Args::new()
                    .str("name", name)
                    .str("document", document)
                    .str("covers", covers.join("، ")),
            )
        }
        "group_enrolment.created" => tr.t_args(
            "history-group-joined",
            &Args::new()
                .str("group", detail_text(&e.details, "group_label"))
                .gender(gender),
        ),
        "group_enrolment.ended" => tr.t_args(
            "history-group-left",
            &Args::new()
                .str("group", detail_text(&e.details, "group_label"))
                .gender(gender),
        ),
        other => other.to_string(),
    }
}

/// The flags of a link period, as words, for the office's history ("الدافع: نعم، …").
fn flags_text(tr: i18n::Translator, details: &Value) -> String {
    let flag = |key: &str, label: &str| {
        details.get(key).and_then(Value::as_bool).map(|on| {
            format!(
                "{}: {}",
                tr.t(label),
                tr.t(if on {
                    "guardians-flag-yes"
                } else {
                    "guardians-flag-no"
                })
            )
        })
    };
    [
        flag("receives_attendance", "guardians-flag-attendance"),
        flag("can_see_charges", "guardians-flag-charges"),
        flag("is_payer", "guardians-flag-payer"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("، ")
}

// ---------------------------------------------------------------------------------------------
// Duplicates

/// A page of unreviewed pairs, for the director and the administrator (`None`: 403).
pub async fn duplicates(
    req: &Request<'_>,
    after: Option<(Uuid, Uuid)>,
    limit: Option<i64>,
) -> db::Result<Option<(DuplicatePage, NaiveDate)>> {
    if !may(&req.actor, Action::ReviewDuplicates) {
        return Ok(None);
    }
    let on = today(req).await?;
    let limit = limit.map_or(20, |n| n.clamp(1, 100));
    Ok(Some((
        db::students::duplicate_pairs(&req.tx, after, limit, on).await?,
        on,
    )))
}

/// A review as submitted.
#[derive(Clone, Debug, Default)]
pub struct ResolveInput {
    pub student_a_id: Option<Uuid>,
    pub student_b_id: Option<Uuid>,
    /// `distinct` or `duplicate_archived`.
    pub resolution: String,
    /// For `duplicate_archived`: the extra record. Blank archives the more recently created one.
    pub archive_student_id: Option<Uuid>,
    pub reason: String,
}

/// How [`resolve_duplicate`] ended.
#[derive(Debug)]
pub enum ResolveOutcome {
    Resolved,
    Invalid(Errors),
    NotFound,
    Problem(Code),
}

/// Records a review of a pair (FR-014, research R7), audited as `duplicate.resolved`. There is no
/// merge. The caller has checked `ReviewDuplicates`.
pub async fn resolve_duplicate(
    req: &Request<'_>,
    input: &ResolveInput,
    now_ms: u64,
) -> db::Result<ResolveOutcome> {
    let mut errors = Errors::new();
    if input.reason.trim().chars().count() < 3 {
        errors.push(("reason".into(), "validation-reason-required"));
    }
    if !matches!(input.resolution.as_str(), "distinct" | "duplicate_archived") {
        errors.push(("resolution".into(), "validation-choice-invalid"));
    }
    let (Some(a), Some(b)) = (input.student_a_id, input.student_b_id) else {
        errors.push(("student_a_id".into(), "validation-required"));
        return Ok(ResolveOutcome::Invalid(errors));
    };
    if !errors.is_empty() {
        return Ok(ResolveOutcome::Invalid(errors));
    }
    let today = today(req).await?;
    let resolution = if input.resolution == "distinct" {
        Resolution::Distinct
    } else {
        let archive = match input.archive_student_id {
            Some(id) => id,
            None => {
                // The more recently created record is the extra one.
                let (Some(x), Some(y)) = (
                    db::students::get(&req.tx, a).await?,
                    db::students::get(&req.tx, b).await?,
                ) else {
                    return Ok(ResolveOutcome::NotFound);
                };
                if (y.created_at, b) > (x.created_at, a) {
                    b
                } else {
                    a
                }
            }
        };
        Resolution::DuplicateArchived { archive }
    };
    let enrolments = crate::Enrolments::new(req);
    let mut new_id = || uuid_v7(now_ms);
    use db::students::DuplicateError as E;
    match db::students::resolve_pair(
        &req.tx,
        &enrolments,
        &req.actor,
        req.request_id,
        a,
        b,
        resolution,
        &input.reason,
        today,
        &mut new_id,
    )
    .await
    {
        Ok(_) => Ok(ResolveOutcome::Resolved),
        Err(E::NotFound) => Ok(ResolveOutcome::NotFound),
        Err(E::NotAPair) => Ok(ResolveOutcome::Invalid(vec![(
            "student_b_id".into(),
            "validation-choice-invalid",
        )])),
        Err(E::AlreadyReviewed) => Ok(ResolveOutcome::Problem(Code::DuplicateReviewed)),
        Err(E::ReasonRequired) => Ok(ResolveOutcome::Invalid(vec![(
            "reason".into(),
            "validation-reason-required",
        )])),
        Err(E::Status(f)) => match refuse(f)? {
            StatusOutcome::Problem(code) => Ok(ResolveOutcome::Problem(code)),
            StatusOutcome::NotFound => Ok(ResolveOutcome::NotFound),
            _ => Ok(ResolveOutcome::Invalid(vec![(
                "resolution".into(),
                "validation-choice-invalid",
            )])),
        },
        Err(E::Db(e)) => Err(e),
    }
}

/// The cursor text of a duplicates page: the two ids of its last pair.
pub fn pair_cursor(pair: (Uuid, Uuid)) -> String {
    format!("{}.{}", pair.0.simple(), pair.1.simple())
}

/// Reads a cursor written by [`pair_cursor`].
pub fn parse_pair_cursor(text: &str) -> Option<(Uuid, Uuid)> {
    let (a, b) = text.split_once('.')?;
    Some((Uuid::parse_str(a).ok()?, Uuid::parse_str(b).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_offers_exactly_the_arrows_of_the_diagram() {
        assert_eq!(
            next_statuses(StudentStatus::Applicant),
            vec![StudentStatus::Enrolled, StudentStatus::Withdrawn]
        );
        assert_eq!(
            next_statuses(StudentStatus::Enrolled),
            vec![StudentStatus::Withdrawn, StudentStatus::Graduated]
        );
        assert_eq!(
            next_statuses(StudentStatus::Withdrawn),
            vec![StudentStatus::Enrolled]
        );
        assert_eq!(
            next_statuses(StudentStatus::Graduated),
            vec![StudentStatus::Enrolled]
        );
    }

    #[test]
    fn a_pair_cursor_round_trips() {
        let pair = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(parse_pair_cursor(&pair_cursor(pair)), Some(pair));
        assert_eq!(parse_pair_cursor("x"), None);
    }

    #[test]
    fn a_membership_is_two_events_and_the_ids_differ() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 9, d).unwrap();
        let g = domain::ports::EnrolmentSummary {
            id: Uuid::from_u128(8),
            group_id: Uuid::from_u128(9),
            group_label: "الثانية ب".into(),
            programme_name: "دوام كامل".into(),
            starts_on: day(1),
            ends_on: Some(day(20)),
            ended_reason: Some("transfer".into()),
        };
        let events = enrolment_events(&[g]);
        assert_eq!(events.len(), 2);
        assert_ne!(events[0].id, events[1].id);
        assert_eq!(events[1].action, "group_enrolment.ended");
        assert_eq!(events[1].reason.as_deref(), Some("transfer"));
    }
}
