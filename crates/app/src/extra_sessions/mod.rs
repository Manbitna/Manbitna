//! Feature 039, the exceptional extra session: what the web pages, the JSON API and MCP share.
//!
//! - Parsing the form ([`Form`] into `db::extra_sessions::add::NewExtra`) with field errors.
//! - The check for the viewer ([`check_view`]), worded once from `domain::extra_sessions::check`.
//! - The list and detail models ([`Item`], [`Summary`]) and their JSON (openapi `ExtraSession`).
//! - The mark of the week views ([`push_notes`], [`session_json`]).
//! - The channel of a request ([`channel`]).
//!
//! Every write is `db::extra_sessions::*`; this module only reads what the person typed and words the
//! answer. Logs never carry a reason, a note or a name (constitution, observability).

use std::collections::BTreeMap;

use chrono::{Datelike, Duration, NaiveDate, NaiveTime};
use db::extra_sessions::check::{Checked, TeacherChoice};
use db::extra_sessions::list::Row;
use db::extra_sessions::{Refusal, types::TypeRow};
use db::timetable::reads::SessionView;
use domain::extra_sessions::Channel;
use domain::extra_sessions::check::{self as rules, Asked, Viewer};
use i18n::{Args, Translator};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::render::SchoolFormat;

pub mod attention;

/// The channel of a request (FR-035): web pages, MCP, or the app that holds the API session. The API
/// does not carry the client kind in the request context, so the app is read from the User-Agent.
/// shortcut: the iPhone is told apart by its CFNetwork/Darwin User-Agent; upgrade to the session's
/// `client` once `app.begin_request` returns it.
pub fn channel(path: &str, user_agent: Option<&str>) -> Channel {
    if path.starts_with("/mcp") {
        Channel::Mcp
    } else if path.starts_with("/api/") {
        match user_agent {
            Some(ua) if ua.contains("CFNetwork") || ua.contains("Darwin") || ua.contains("iPhone") => Channel::Iphone,
            _ => Channel::Android,
        }
    } else {
        Channel::Web
    }
}

/// A type's label in the reader's language: the school's words, or the catalogue's for a default.
pub fn type_label(tr: Translator, default_key: Option<&str>, label: Option<&str>) -> String {
    match (label, default_key.and_then(domain::extra_sessions::types::default_key)) {
        (Some(l), _) => l.to_string(),
        (None, Some(key)) => tr.t(key),
        (None, None) => tr.t("extra-type-other"),
    }
}

/// The label of a stored type.
pub fn type_row_label(tr: Translator, t: &TypeRow) -> String {
    type_label(tr, t.default_key.as_deref(), t.label.as_deref())
}

/// The type as the sub-line and the note of an extra session, for the week views (FR-017, FR-018).
pub fn push_notes(view: &SessionView, tr: Translator, notes: &mut Vec<String>) {
    if let Some(x) = view.extra_info.as_ref().filter(|_| view.extra && view.status != "cancelled") {
        notes.push(type_label(tr, x.type_key.as_deref(), x.type_label.as_deref()));
        if let Some(n) = &x.note {
            notes.push(n.clone());
        }
    }
}

/// `extra_session` of the 003 `SessionView` payload (research R13): `null` unless an extra session.
pub fn session_json(view: &SessionView, tr: Translator) -> Value {
    match view.extra_info.as_ref().filter(|_| view.extra) {
        Some(x) => json!({ "type": type_label(tr, x.type_key.as_deref(), x.type_label.as_deref()), "note": x.note }),
        None => Value::Null,
    }
}

// ---------------------------------------------------------------------------------------------
// The form
// ---------------------------------------------------------------------------------------------

/// Field errors: field name to Fluent id.
pub type Errors = BTreeMap<&'static str, &'static str>;

/// What a person typed (web form, API body, MCP arguments), as text.
#[derive(Clone, Debug, Default)]
pub struct Form {
    pub group_id: String,
    pub date: String,
    pub start: String,
    pub end: String,
    pub teacher_id: String,
    /// The teacher the web picker chose by itself; another group replaces it (FR-014).
    pub teacher_auto: String,
    /// Empty: «بلا غرفة».
    pub room_id: String,
    pub type_id: String,
    pub note: String,
    pub reason: String,
    pub draft: bool,
}

fn uuid_field(text: &str, field: &'static str, required: bool, errors: &mut Errors) -> Option<Uuid> {
    let t = text.trim();
    if t.is_empty() {
        if required {
            errors.insert(field, "validation-required");
        }
        return None;
    }
    Uuid::parse_str(t).map_err(|_| errors.insert(field, "validation-choice-invalid")).ok()
}

/// The parsed form, or the field errors.
pub fn parse(form: &Form) -> Result<db::extra_sessions::add::NewExtra, Errors> {
    let mut errors = Errors::new();
    let group_id = uuid_field(&form.group_id, "group_id", true, &mut errors);
    let type_id = uuid_field(&form.type_id, "type_id", true, &mut errors);
    let teacher_id = uuid_field(&form.teacher_id, "teacher_id", false, &mut errors);
    let room_id = uuid_field(&form.room_id, "room_id", false, &mut errors);
    let date = domain::calendar::parse_date(form.date.trim()).map_err(|key| errors.insert("date", key)).ok();
    let times = domain::timetable::slot_times(form.start.trim(), form.end.trim()).map_err(|(field, key)| {
        errors.insert(if field == "end_time" { "end" } else { "start" }, key);
    });
    let note = domain::extra_sessions::note(Some(&form.note)).map_err(|key| errors.insert("note", key)).ok().flatten();
    let reason = domain::extra_sessions::reason(Some(&form.reason)).map_err(|key| errors.insert("reason", key)).ok().flatten();
    match (group_id, type_id, date, times) {
        (Some(group_id), Some(type_id), Some(date), Ok((start, end))) if errors.is_empty() => Ok(db::extra_sessions::add::NewExtra {
            group_id,
            date,
            start,
            end,
            teacher_id,
            room_id,
            type_id,
            note,
            reason,
            draft: form.draft,
        }),
        _ => Err(errors),
    }
}

/// Parses `HH:MM`.
pub fn time(text: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()
}

// ---------------------------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------------------------

/// One worded line of the check.
#[derive(Clone, Debug)]
pub struct CheckLine {
    pub kind: &'static str,
    pub severity: &'static str,
    pub field: &'static str,
    pub text: String,
    pub pupils: Vec<String>,
}

/// The check for one viewer.
#[derive(Clone, Debug, Default)]
pub struct CheckView {
    pub lines: Vec<CheckLine>,
    pub free_rooms: Vec<(Uuid, String)>,
    /// Office only (FR-014): free first, the others with why.
    pub teachers: Vec<TeacherChoice>,
    pub blocked: bool,
}

impl CheckView {
    /// The block on a field, for the form (the first one).
    pub fn block_on(&self, field: &str) -> Option<&CheckLine> {
        self.lines.iter().find(|l| l.severity == "block" && l.field == field)
    }
}

/// Words the check for the viewer.
pub fn check_view(checked: &Checked, viewer: Viewer, tr: Translator) -> CheckView {
    let asked = Asked { room: checked.room_name.as_deref(), teacher: checked.teacher_name.as_deref(), group: &checked.group_label };
    let v = rules::view(&checked.findings, viewer, &asked);
    let lines = v
        .lines
        .iter()
        .map(|l| {
            let mut args = Args::new();
            for (k, val) in &l.args {
                args = args.str(k, val.clone());
            }
            CheckLine { kind: l.kind, severity: l.severity.as_str(), field: l.field, text: tr.t_args(l.key, &args), pupils: l.pupils.clone() }
        })
        .collect();
    CheckView { blocked: v.blocked(), lines, free_rooms: v.free_rooms, teachers: Vec::new() }
}

/// openapi `CheckResult`.
pub fn check_json(cv: &CheckView, tr: Translator) -> Value {
    let mut out = json!({
        "findings": cv.lines.iter().map(|l| json!({
            "kind": l.kind, "severity": l.severity, "field": l.field, "text": l.text, "pupils": l.pupils,
        })).collect::<Vec<_>>(),
        "free_rooms": cv.free_rooms.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
    });
    if !cv.teachers.is_empty() {
        out["free_teachers"] = json!(
            cv.teachers
                .iter()
                .map(|t| json!({
                    "id": t.staff_id, "name": t.name, "free": t.free, "teaching": t.teaching, "group_teacher": t.group_teacher,
                    "why_not": t.why_not.map(|w| tr.t(if w == "busy" { "extra-teacher-why-busy" } else { "extra-teacher-why-availability" })),
                }))
                .collect::<Vec<_>>()
        );
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------------------------

/// A refusal worded for every surface: an HTTP status, a stable code and a localised title, plus the
/// field errors or the check when there are some.
#[derive(Clone, Debug)]
pub struct Failure {
    pub status: u16,
    pub code: &'static str,
    pub title: String,
    pub fields: Errors,
    pub check: Option<CheckView>,
}

/// Words a db refusal. `viewer` decides how the check of a block is redacted.
pub fn failure(r: Refusal, viewer: Viewer, tr: Translator) -> Result<Failure, db::Error> {
    let f = |status, code: &'static str, key: &'static str| Failure { status, code, title: tr.t(key), fields: Errors::new(), check: None };
    Ok(match r {
        Refusal::NotReachable => f(403, "extra_group_not_reachable", "extra-error-not-reachable"),
        Refusal::NotFound => f(404, "not_found", "extra-error-not-reachable"),
        Refusal::NotEditable => f(409, "extra_not_editable", "extra-error-not-editable"),
        Refusal::TypeInactive => Failure { fields: Errors::from([("type_id", "extra-error-type-inactive")]), ..f(409, "extra_type_inactive", "extra-error-type-inactive") },
        Refusal::TypesLimit => f(409, "extra_types_limit", "extra-error-types-limit"),
        Refusal::Blocked(checked) => {
            let cv = check_view(&checked, viewer, tr);
            let code = cv.lines.iter().find(|l| l.severity == "block").map_or("extra_blocked", |l| block_code(l.kind));
            Failure { check: Some(cv), ..f(409, code, "extra-error-blocked") }
        }
        Refusal::Invalid(field, key) => Failure { fields: Errors::from([(field, key)]), ..f(422, "validation_failed", key) },
        Refusal::Timetable(db::timetable::Refusal::EffectiveDateInPast) => {
            Failure { fields: Errors::from([("date", "extra-check-outside-window")]), ..f(409, "extra_outside_window", "extra-check-outside-window") }
        }
        Refusal::Timetable(db::timetable::Refusal::SlotClash(_)) => f(409, "extra_blocked", "extra-error-blocked"),
        Refusal::Timetable(db::timetable::Refusal::Invalid(field, key)) => Failure { fields: Errors::from([(field, key)]), ..f(422, "validation_failed", key) },
        Refusal::Timetable(db::timetable::Refusal::UnknownReference(field)) => {
            Failure { fields: Errors::from([(field, "validation-choice-invalid")]), ..f(422, "validation_failed", "validation-choice-invalid") }
        }
        Refusal::Timetable(db::timetable::Refusal::TeacherInactive) => {
            Failure { fields: Errors::from([("teacher_id", "validation-choice-invalid")]), ..f(422, "validation_failed", "validation-choice-invalid") }
        }
        Refusal::Timetable(db::timetable::Refusal::GroupArchived) => f(403, "extra_group_not_reachable", "extra-error-not-reachable"),
        Refusal::Timetable(db::timetable::Refusal::NotFound) => f(404, "not_found", "extra-error-not-reachable"),
        Refusal::Timetable(other) => return Err(db::Error::Data(format!("an unexpected 003 refusal: {}", refusal_name(&other)))),
        Refusal::Db(e) => return Err(e),
    })
}

fn refusal_name(r: &db::timetable::Refusal) -> &'static str {
    use db::timetable::Refusal as R;
    match r {
        R::NotADraft => "not_a_draft",
        R::PublicationBlocked(_) => "publication_blocked",
        R::OutsideTeachingDays => "outside_teaching_days",
        _ => "other",
    }
}

/// The problem code of a hard block (web-routes.md "Error codes").
pub fn block_code(kind: &str) -> &'static str {
    match kind {
        "teacher_busy" => "extra_teacher_busy",
        "group_busy" => "extra_group_busy",
        "room_taken" => "extra_room_taken",
        "holiday" => "extra_holiday",
        "outside_window" => "extra_outside_window",
        _ => "extra_blocked",
    }
}

// ---------------------------------------------------------------------------------------------
// List and detail
// ---------------------------------------------------------------------------------------------

/// The period of the list (FR-019).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Week,
    Month,
    All,
}

impl Period {
    pub fn parse(text: &str) -> Period {
        match text {
            "month" => Period::Month,
            "all" => Period::All,
            _ => Period::Week,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Period::Week => "week",
            Period::Month => "month",
            Period::All => "all",
        }
    }

    /// `[from, to)` around `anchor`: the school week (from its first day), the calendar month, or all time.
    pub fn range(self, anchor: NaiveDate, week_start: i16) -> (Option<NaiveDate>, Option<NaiveDate>) {
        match self {
            Period::Week => {
                let (from, to) = crate::changes::week_of(anchor, week_start);
                (Some(from), Some(to))
            }
            Period::Month => {
                let from = anchor.with_day(1).unwrap_or(anchor);
                let to = from.checked_add_months(chrono::Months::new(1)).unwrap_or(from + Duration::days(31));
                (Some(from), Some(to))
            }
            Period::All => (None, None),
        }
    }
}

/// One extra session as the list, the sheet, the API and MCP show it.
#[derive(Clone, Debug)]
pub struct Item {
    pub row: Row,
    pub type_label: String,
    /// `08:00–09:00`, isolated, in the school's digits.
    pub time: String,
    pub date: String,
    /// The state chip: `new`, `office`, `scheduled`, `taught`, `cancelled`, `needs_decision`.
    pub state: &'static str,
    pub state_label: String,
    pub added_by: String,
    pub editable: bool,
}

/// The item of a row for the viewer. `office`: the viewer is the direction.
pub fn item(row: Row, tr: Translator, fmt: &SchoolFormat, office: bool, me: Uuid) -> Item {
    let state = if row.status == "cancelled" {
        "cancelled"
    } else if row.status == "taught" {
        "taught"
    } else if office && row.needs_decision {
        "needs_decision"
    } else if office && !row.seen {
        "new"
    } else if row.added_by_role == "office" {
        "office"
    } else {
        "scheduled"
    };
    let key = match state {
        "cancelled" => "extra-state-cancelled",
        "taught" => "extra-state-taught",
        "needs_decision" => "extra-state-needs-decision",
        "new" => "extra-state-new",
        "office" => "extra-state-office",
        _ => "extra-state-scheduled",
    };
    Item {
        type_label: type_label(tr, row.type_default_key.as_deref(), row.type_label.as_deref()),
        time: crate::schedule::span(fmt, row.start, row.end),
        date: fmt.session_day(row.date),
        state,
        state_label: tr.t(key),
        added_by: tr.t_args("extra-added-by", &Args::new().str("name", row.added_by_name.clone())),
        editable: row.open && (office || row.added_by == me),
        row,
    }
}

/// The week summary (FR-019): count, how many by teachers, total minutes (cancelled ones left out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub count: i64,
    pub by_teachers: i64,
    pub minutes: i64,
}

pub fn summary(rows: &[Row]) -> Summary {
    let live: Vec<&Row> = rows.iter().filter(|r| r.status != "cancelled").collect();
    Summary {
        count: live.len() as i64,
        by_teachers: live.iter().filter(|r| r.added_by_role == "teacher").count() as i64,
        minutes: live.iter().map(|r| r.minutes()).sum(),
    }
}

/// `H:MM` of a number of minutes, in the school's digits.
pub fn duration(fmt: &SchoolFormat, minutes: i64) -> String {
    fmt.digits(&format!("{}:{:02}", minutes / 60, minutes % 60))
}

/// openapi `ExtraSession`. `seen` and `needs_decision` only for the direction.
pub fn item_json(i: &Item, office: bool) -> Value {
    let r = &i.row;
    json!({
        "session_id": r.session_id,
        "group": { "id": r.group_id, "label": r.group_label },
        "date": r.date.to_string(),
        "start": domain::timetable::format_time(r.start),
        "end": domain::timetable::format_time(r.end),
        "room": r.room_id.map(|id| json!({ "id": id, "name": r.room_name })),
        "teacher": { "id": r.teacher_id, "name": r.teacher_name },
        "type": { "id": r.type_id, "label": i.type_label, "default_key": r.type_default_key, "active": r.type_active },
        "note": r.note,
        "status": r.status,
        "added_by_role": r.added_by_role,
        "added_by_name": r.added_by_name,
        "seen": if office { json!(r.seen) } else { Value::Null },
        "needs_decision": if office { json!(r.needs_decision) } else { Value::Null },
        "editable": i.editable,
    })
}

/// One history line, worded.
#[derive(Clone, Debug)]
pub struct HistoryLine {
    pub kind: String,
    pub text: String,
    pub actor: Option<String>,
    /// The channel, worded («من تطبيق آيفون»).
    pub channel: String,
    /// The channel code (`web`, `android`, `iphone`, `mcp`, `system`), for the JSON.
    pub channel_code: &'static str,
    pub at: chrono::DateTime<chrono::Utc>,
    pub when: String,
    pub reason: Option<String>,
}

pub fn history(events: Vec<db::extra_sessions::events::Event>, tr: Translator, fmt: &SchoolFormat) -> Vec<HistoryLine> {
    events
        .into_iter()
        .map(|e| HistoryLine {
            text: tr.t(domain::extra_sessions::event_key(&e.kind)),
            channel: tr.t(e.channel.key()),
            channel_code: e.channel.as_str(),
            when: fmt.datetime(e.at),
            actor: e.actor_name,
            reason: e.reason,
            at: e.at,
            kind: e.kind,
        })
        .collect()
}

/// openapi `ExtraSessionDetail`'s additions. The reason goes to the direction and the adding teacher only.
pub fn detail_json(i: &Item, office: bool, check: &CheckView, history: &[HistoryLine], tr: Translator) -> Value {
    let mut v = item_json(i, office);
    v["reason"] = Some(i.row.reason.as_str()).filter(|r| !r.trim().is_empty()).map_or(Value::Null, |r| json!(r));
    v["check"] = check_json(check, tr);
    v["history"] = json!(
        history
            .iter()
            .map(|h| json!({ "kind": h.kind, "actor": h.actor, "channel": h.channel_code, "at": h.at.to_rfc3339(), "reason": h.reason }))
            .collect::<Vec<_>>()
    );
    v
}

/// openapi `SessionType`.
pub fn type_json(t: &TypeRow, tr: Translator) -> Value {
    json!({ "id": t.id, "label": type_row_label(tr, t), "default_key": t.default_key, "active": t.active })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_channel_follows_the_surface() {
        assert_eq!(channel("/s/nour/teacher/extra-sessions", None), Channel::Web);
        assert_eq!(channel("/mcp", None), Channel::Mcp);
        assert_eq!(channel("/api/v1/m/x/extra-sessions", Some("okhttp/4.12.0")), Channel::Android);
        assert_eq!(channel("/api/v1/m/x/extra-sessions", Some("Manbitna/1 CFNetwork/1568 Darwin/25.0.0")), Channel::Iphone);
    }

    #[test]
    fn the_form_keeps_errors_per_field() {
        let bad = Form { group_id: "x".into(), date: "".into(), start: "9".into(), end: "".into(), type_id: "".into(), note: "ن".repeat(301), ..Form::default() };
        let errors = parse(&bad).unwrap_err();
        for field in ["group_id", "date", "type_id", "note"] {
            assert!(errors.contains_key(field), "{field}: {errors:?}");
        }
        let good = Form {
            group_id: Uuid::nil().to_string(),
            type_id: Uuid::nil().to_string(),
            date: "2027-01-06".into(),
            start: "13:30".into(),
            end: "14:30".into(),
            reason: "  ".into(),
            ..Form::default()
        };
        let new = parse(&good).unwrap();
        assert_eq!(new.reason, None);
        assert_eq!(new.room_id, None);
    }

    #[test]
    fn a_month_runs_to_the_first_of_the_next() {
        let d = |m, day| NaiveDate::from_ymd_opt(2027, m, day).unwrap();
        assert_eq!(Period::Month.range(d(1, 20), 1), (Some(d(1, 1)), Some(d(2, 1))));
        assert_eq!(Period::All.range(d(1, 20), 1), (None, None));
        assert_eq!(Period::parse("nonsense"), Period::Week);
    }
}

// ---------------------------------------------------------------------------------------------
// After the commit: announce what the change queued
// ---------------------------------------------------------------------------------------------

/// What a write queued for after its commit: the families' notice outbox rows and the staff alerts.
#[derive(Clone, Debug, Default)]
pub struct Pending {
    pub outbox: Vec<Uuid>,
    pub alerts: Vec<Uuid>,
}

/// Reads, before the commit, what this transaction queued (an add, edit, cancel or draft publish).
pub async fn pending(tx: &impl db::tokio_postgres::GenericClient) -> db::Result<Pending> {
    Ok(Pending {
        outbox: db::extra_sessions::notices::written_here(tx).await?,
        alerts: db::extra_sessions::alerts::written_here(tx).await?,
    })
}

/// After the commit: sends the outbox rows to `EVENTS_QUEUE` (the families' notice) and the staff alerts
/// to the inbox queue. A failure is never the change's: the sweeps re-send what this misses.
pub async fn announce(db: &crate::http::Db, queue: Option<&crate::jobs::EventsQueue>, school_id: Uuid, pending: Pending, now_ms: u64) {
    if let Some(q) = queue {
        if !pending.outbox.is_empty() {
            let _ = crate::jobs::enqueue_events(db, q.as_ref(), school_id, &pending.outbox, now_ms).await;
        }
        crate::inbox::delivery::announce_staff(Some(q), school_id, pending.alerts).await;
    }
}
