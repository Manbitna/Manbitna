//! The audit trail in words (001 FR-020a): what each stored field is called and how its value reads.
//!
//! [`FIELDS`] is a list of what may be shown. A field that is not on it, a code with no words and an id
//! that names nothing the viewer may open are left out, so a new field is never shown by accident. The
//! same list holds what is left out on purpose ([`As::Hidden`]): health data and free text about a
//! person's absence, message contents, internal references. The stored entries never change.

use std::collections::{HashMap, HashSet};

use arabic::digits::localise_digits;
use db::audit_trail::{AuditRow, Named};
use db::context::Actor;
use domain::{Action, Role};
use i18n::{Args, Gender, Translator};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::page::may;
use crate::render::{SchoolFormat, amount_text};

/// How the value of a field reads.
#[derive(Clone, Copy)]
enum As {
    /// A date, a moment, a number, yes or no, or text as written.
    Plain,
    /// An id: the name of what it points at.
    Name,
    /// A code, or a list of them: the first of these message prefixes that knows it.
    Code(&'static [&'static str]),
    Role,
    Weekday,
    Money,
    /// The last digits of a number, or the domain of an email: only for who may see contacts.
    Contact,
    /// A page of the school that a support operator opened: its ids are cut out.
    Page,
    /// Only that it changed: the value has no short reading.
    Changed,
    /// Known, and not shown.
    Hidden,
}
use As::{Changed, Code, Contact, Hidden, Money, Name, Page, Plain, Weekday};

/// Every field the product writes: its stored name, the message that names it, how its value reads.
const FIELDS: &[(&str, &str, As)] = &[
    // People, groups and places
    ("student_id", "audit-field-student", Name),
    ("student", "audit-field-student", Name),
    ("pupil", "audit-field-student", Name),
    ("student_a_id", "audit-field-student", Name),
    ("student_b_id", "audit-field-other-student", Name),
    ("archived_student_id", "audit-field-archived-student", Name),
    ("guardian_id", "audit-field-guardian", Name),
    ("merged_from", "audit-field-merged-from", Name),
    ("merged_into", "audit-field-merged-into", Name),
    ("flags_united", "audit-field-flags-united", Plain),
    ("on_paper", "audit-field-on-paper", Plain),
    ("from_photo", "audit-field-from-photo", Plain),
    ("payer", "audit-field-payer", Name),
    ("person_id", "audit-field-staff-member", Name),
    ("staff_id", "audit-field-staff-member", Name),
    ("teacher_id", "audit-field-teacher", Name),
    ("substitute_staff_id", "audit-field-substitute", Name),
    ("membership_id", "audit-field-staff-member", Name),
    ("moderator_membership_id", "audit-field-moderator", Name),
    ("assignee_id", "audit-field-assignee", Name),
    ("supervisor", "audit-field-supervisor", Name),
    ("group_id", "audit-field-group", Name),
    ("programme_id", "audit-field-programme", Name),
    ("term_id", "audit-field-term", Name),
    ("academic_year_id", "audit-field-academic-year", Name),
    ("campus_id", "audit-field-campus", Name),
    ("room_id", "audit-field-room", Name),
    ("session_id", "audit-field-session", Name),
    ("type_id", "audit-field-type", Name),
    // Names and dates
    ("name", "audit-field-name", Plain),
    ("label", "audit-field-name", Plain),
    ("title", "audit-field-title", Plain),
    ("name_ar", "audit-field-name-ar", Plain),
    ("person.name_ar", "audit-field-name-ar", Plain),
    ("name_latin", "audit-field-name-latin", Plain),
    ("person.name_latin", "audit-field-name-latin", Plain),
    ("starts_on", "audit-field-starts-at", Plain),
    ("starts_at", "audit-field-starts-at", Plain),
    ("active_from", "audit-field-starts-at", Plain),
    ("effective_from", "audit-field-starts-at", Plain),
    ("effective_on", "audit-field-starts-at", Plain),
    ("membership.starts_on", "audit-field-starts-at", Plain),
    ("from", "audit-field-starts-at", Plain),
    ("ends_on", "audit-field-ends-on", Plain),
    ("ends_at", "audit-field-ends-at", Plain),
    ("expires_at", "audit-field-ends-at", Plain),
    ("active_until", "audit-field-ends-on", Plain),
    ("effective_to", "audit-field-ends-on", Plain),
    ("membership.ends_on", "audit-field-ends-on", Plain),
    ("to", "audit-field-ends-on", Plain),
    ("session_date", "audit-field-lesson-date", Plain),
    ("date", "audit-field-lesson-date", Plain),
    ("on", "audit-field-on", Plain),
    ("first_day", "audit-field-first-day", Plain),
    ("last_day", "audit-field-last-day", Plain),
    ("start_time", "audit-field-start-time", Plain),
    ("start", "audit-field-start-time", Plain),
    ("end_time", "audit-field-end-time", Plain),
    ("end", "audit-field-end-time", Plain),
    ("month", "audit-field-month", Plain),
    // Statuses and kinds
    // A timetable change (066): what was asked, for which weeks, and the change an undo takes back.
    ("action", "audit-field-timetable-change", Code(&["audit-timetable-change-"])),
    ("scope", "audit-field-timetable-scope", Code(&["audit-timetable-scope-"])),
    ("undoes_id", "audit-field-timetable-change", Hidden),
    ("status", "audit-field-status", Code(&["audit-status-"])),
    ("school.status", "audit-field-status", Code(&["audit-status-"])),
    ("membership.status", "audit-field-status", Code(&["audit-status-"])),
    ("invitation.status", "audit-field-status", Code(&["audit-status-"])),
    ("resolution", "audit-field-status", Code(&["audit-status-"])),
    ("archived", "audit-field-archived", Plain),
    ("active", "audit-field-active", Plain),
    ("enabled", "audit-field-enabled", Plain),
    ("kind", "audit-field-type", Code(&["audit-kind-"])),
    // Roles and permissions
    ("role", "audit-field-role", As::Role),
    ("membership.role", "audit-field-role", As::Role),
    ("permission", "audit-field-permission", Code(&["permission-"])),
    ("route", "audit-field-route", Code(&["audit-route-"])),
    ("revoked_sessions", "audit-field-revoked-sessions", Plain),
    ("level", "audit-field-level", Code(&["audit-level-"])),
    ("request", "audit-field-page", Page),
    // Students and families
    ("relationship", "audit-field-relationship", Code(&["audit-relationship-", "relationship-"])),
    ("priority", "audit-field-priority", Plain),
    ("receives_attendance", "audit-field-receives-attendance", Plain),
    ("can_see_charges", "audit-field-can-see-charges", Plain),
    ("is_payer", "audit-field-is-payer", Plain),
    ("left_without_guardian", "audit-field-left-without-guardian", Plain),
    ("contact_language", "audit-field-contact-language", Code(&["language-"])),
    ("has_email", "audit-field-has-email", Plain),
    ("person.has_email", "audit-field-has-email", Plain),
    ("email", "audit-field-email", Contact),
    ("invitation.email", "audit-field-email", Contact),
    ("number", "audit-field-item-number", Contact),
    ("number_verified", "audit-field-number-verified", Plain),
    ("document", "audit-field-document", Code(&["verification-document-"])),
    ("links", "audit-field-links", Plain),
    ("self", "audit-field-self", Plain),
    ("adult_learner", "audit-field-self", Plain),
    ("school_number", "audit-field-school-number", Plain),
    ("sex", "audit-field-sex", Changed),
    ("date_of_birth", "audit-field-date-of-birth", Plain),
    ("person.form_of_address", "field-form-of-address", Code(&["form-of-address-"])),
    ("insured", "audit-field-insured", Plain),
    ("purpose", "audit-field-purpose", Code(&["audit-purpose-"])),
    // Imports
    ("source_format", "audit-field-source-format", Plain),
    ("rows_expected", "audit-field-rows", Plain),
    ("rows_to_create", "audit-field-rows-to-create", Plain),
    ("rows_to_skip", "audit-field-rows-skipped", Plain),
    ("rows_error", "audit-field-rows-failed", Plain),
    ("students_created", "audit-field-students-created", Plain),
    ("guardians_created", "audit-field-guardians-created", Plain),
    ("guardians_linked", "audit-field-guardians-linked", Plain),
    ("rows_skipped", "audit-field-rows-skipped", Plain),
    ("rows_failed", "audit-field-rows-failed", Plain),
    // Staff, groups and the calendar
    ("teaching", "audit-field-teaching", Plain),
    ("assignments_ended", "audit-field-assignments-ended", Plain),
    ("windows", "audit-field-windows", Changed),
    ("capacity", "audit-field-capacity", Plain),
    ("teaching_days", "audit-field-teaching-days", Weekday),
    ("slots", "audit-field-slots", Plain),
    ("sessions_created", "audit-field-sessions-created", Plain),
    ("sessions_updated", "audit-field-sessions-updated", Plain),
    ("sessions_withdrawn", "audit-field-sessions-withdrawn", Plain),
    ("sessions_cancelled", "audit-field-sessions-cancelled", Plain),
    ("sessions_returned", "audit-field-sessions-returned", Plain),
    ("cancel_reason", "audit-field-cancel-reason", Code(&["audit-cancel-"])),
    ("item_number", "audit-field-item-number", Plain),
    ("type", "audit-field-type", Plain),
    ("room", "audit-field-room", Plain),
    ("needs_repair", "audit-field-needs-repair", Plain),
    // Attendance
    ("mark", "audit-field-mark", Code(&["mark-"])),
    ("present", "mark-present", Plain),
    ("absent", "mark-absent", Plain),
    ("late", "mark-late", Plain),
    ("excused", "mark-excused", Plain),
    ("on_behalf", "audit-field-on-behalf", Plain),
    ("entered_after_start", "audit-field-entered-after-start", Plain),
    ("release_policy", "attendance-settings-release-label", Code(&["attendance-settings-release-"])),
    ("correction_window_teaching_days", "attendance-settings-window-label", Plain),
    ("daily_cutoff_time", "attendance-settings-cutoff-label", Plain),
    ("session_grace_minutes", "attendance-settings-grace-label", Plain),
    ("excuse_conversion_roles", "attendance-settings-excuse-label", As::Role),
    ("mark_labels", "audit-field-mark-labels", Changed),
    ("labels", "audit-field-labels", Changed),
    ("self_check_in", "attendance-settings-check-in-title", Plain),
    ("arrival_notifications", "attendance-settings-arrival-notifications", Plain),
    ("check_in_lead_minutes", "attendance-settings-check-in-lead", Plain),
    // School settings
    ("timezone", "setting-timezone", Plain),
    ("currency", "setting-currency", Plain),
    ("weekend_days", "setting-weekend-days", Weekday),
    ("digit_system", "setting-digit-system", Code(&["digit-"])),
    ("month_names", "setting-month-names", Code(&["month-names-"])),
    ("calendar_display", "setting-calendar-display", Code(&["calendar-"])),
    ("default_language", "setting-default-language", Code(&["language-"])),
    ("enabled_languages", "setting-enabled-languages", Code(&["language-"])),
    ("attendance_mode", "setting-attendance-mode", Code(&["attendance-"])),
    ("phone_region", "setting-phone-region", Plain),
    ("palette_id", "setting-palette", Changed),
    ("logo_object_key", "setting-logo", Changed),
    ("contact_phone", "setting-contact-phone", Contact),
    ("contact_email", "setting-contact-email", Contact),
    ("contact_address", "setting-contact-address", Plain),
    // Messages
    ("duties", "audit-field-duties", Changed),
    ("student_question_ages", "audit-field-student-question-ages", Plain),
    ("sender_corrections", "audit-field-sender-corrections", Plain),
    ("recipient_count", "audit-field-recipient-count", Plain),
    ("unique_reach", "audit-field-recipient-count", Plain),
    ("group_chat_enabled", "audit-field-group-chat-enabled", Plain),
    ("notice_discussions_enabled", "audit-field-notice-discussions-enabled", Plain),
    ("staff", "audit-field-staff", Plain),
    ("guardians", "audit-field-guardians", Plain),
    // Activities
    ("answer", "audit-field-answer", Code(&["audit-answer-"])),
    ("accepted", "audit-field-accepted", Plain),
    ("supervisors", "audit-field-supervisors", Plain),
    // Progress
    ("learning_unit", "audit-field-learning-unit", Code(&["progress-unit-choice-"])),
    ("verse_group_size", "audit-field-verse-group-size", Plain),
    ("absence_deduction", "audit-field-absence-deduction", Plain),
    ("lesson_passage", "audit-field-lesson-passage", Plain),
    ("lesson_date", "audit-field-lesson-date", Plain),
    ("lesson_kind", "audit-field-lesson-kind", Code(&["progress-kind-"])),
    ("memorization_mark", "audit-field-memorization-mark", Plain),
    ("lesson_errors", "audit-field-lesson-errors", Plain),
    ("lesson_prompts", "audit-field-lesson-prompts", Plain),
    ("repetitions", "audit-field-repetitions", Plain),
    ("new_target", "audit-field-new-target", Plain),
    ("revision_target", "audit-field-revision-target", Plain),
    // Tuition
    ("amount", "audit-field-amount", Money),
    ("approval_limit", "audit-field-approval-limit", Money),
    ("method", "audit-field-method", Code(&["tuition-method-"])),
    ("posted", "audit-field-posted", Plain),
    ("legal_identifiers", "audit-field-legal-identifiers", Changed),
    // Lists prepared for printing
    ("directory", "audit-field-directory", Code(&["audit-directory-"])),
    ("rows", "audit-field-rows", Plain),
    // Left out: a free note or a reason about someone's absence may say why they are ill.
    ("reason", "", Hidden),
    ("note", "audit-field-note", Plain),
    // Left out: internal references, and what another line already says.
    ("adjustment", "", Hidden),
    ("allocations", "", Hidden),
    ("reversal", "", Hidden),
    ("replaces", "", Hidden),
    ("payment", "", Hidden),
    ("audience", "", Hidden),
    ("added_by_role", "", Hidden),
    ("applied_before", "", Hidden),
    ("after", "", Hidden),
    ("based_on_id", "", Hidden),
    ("channel", "", Hidden),
    ("currency_minor_units", "", Hidden),
    ("date_format", "", Hidden),
    ("ended_enrolment_id", "", Hidden),
    ("filters", "", Hidden),
    ("fresh_acknowledgement", "", Hidden),
    ("import_batch_id", "", Hidden),
    ("invitation.previous_status", "", Hidden),
    ("invitation.replaces", "", Hidden),
    ("links_created", "", Hidden),
    ("note_ids", "", Hidden),
    ("previous_id", "", Hidden),
    ("publication_id", "", Hidden),
    ("release_kind", "", Hidden),
    ("reopened_id", "", Hidden),
    ("replaces_absence_id", "", Hidden),
    ("replaces_id", "", Hidden),
    ("seen_by", "", Hidden),
    ("selected", "", Hidden),
    ("sequence", "", Hidden),
    ("skip_errors", "", Hidden),
];

/// Reasons the product writes itself, as codes. A person's own words are shown as written.
const REASON_CODES: &[&str] = &[
    "added",
    "reorder",
    "enrolment",
    "confirmed_distinct_at_enrolment",
    "confirmed_distinct_at_import",
    "duplicate",
    "role default",
    "operator access",
    "sign out all",
    "assigned_by_office",
    "resolved_by_assignee",
    "enabled",
    "disabled",
    "teacher_prepared",
    "teacher_started",
    "teacher_ended",
    "opted_out",
    "deadline",
    "host_absent",
    "authority_lost",
    "withdrawn",
    "provider_inactive",
    "joined",
    "left",
    "host_rejoined",
    "host_left",
    "offered_turn",
    "ended_turn",
    "removed",
];

/// The message of a key, or nothing when the catalog has none.
fn known(tr: Translator, key: &str) -> Option<String> {
    // The gender only matters to the few messages that agree with a person (an enrolment's status).
    let text = tr.t_args(key, &Args::new().gender(Gender::Male));
    (text != key).then_some(text)
}

fn slug(code: &str) -> String {
    code.replace(['.', '_', ' '], "-")
}

/// The name of an action, when the catalog has one.
pub(super) fn action(tr: Translator, action: &str) -> Option<String> {
    known(tr, &format!("audit-action-{}", slug(action)))
}

/// What a viewer may read in the details of the entries.
pub(super) struct Reader<'a> {
    pub tr: Translator,
    pub fmt: &'a SchoolFormat,
    pub names: &'a HashMap<Uuid, Named>,
    /// The school's currency and its minor units.
    pub currency: (String, u8),
    tuition: bool,
    behaviour: bool,
    contacts: bool,
}

impl<'a> Reader<'a> {
    pub fn new(actor: &Actor, tr: Translator, fmt: &'a SchoolFormat, names: &'a HashMap<Uuid, Named>) -> Self {
        Reader {
            tr,
            fmt,
            names,
            currency: (actor.school.currency.clone(), u8::try_from(actor.school.currency_minor_units).unwrap_or(2)),
            tuition: may(actor, Action::ViewTuition),
            behaviour: may(actor, Action::DirectBehaviourNotes),
            contacts: may(actor, Action::ViewContacts),
        }
    }

    /// Whether the viewer may read more than that the action happened: a behaviour note belongs to the
    /// direction (040), an amount to who handles tuition (006).
    fn opens(&self, action: &str) -> bool {
        !(action.starts_with("behaviour_note.") && !self.behaviour || action.starts_with("tuition.") && !self.tuition)
    }

    /// The details of an entry, one line each.
    pub fn details(&self, row: &AuditRow) -> Vec<String> {
        if !self.opens(&row.action) {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let subject = crate::page::display_name(row.subject_name_ar.as_deref(), row.subject_name_latin.as_deref());
        if subject.is_empty() {
            lines.extend(self.name(&row.entity_id));
        } else {
            lines.push(subject);
        }
        lines.extend(self.changes(&row.action, &row.changes));
        // An entry about a session names the same thing twice.
        let mut seen = HashSet::new();
        lines.retain(|line| seen.insert(line.clone()));
        lines
    }

    /// One line per changed field that has a reading.
    pub fn changes(&self, action: &str, changes: &Value) -> Vec<String> {
        let mut lines = Vec::new();
        let Some(stored) = changes.as_object() else { return lines };
        let nested = nested(stored);
        for (field, pair) in stored.iter().chain(&nested) {
            let Some((_, label, reads)) = FIELDS.iter().find(|(name, ..)| name == field) else { continue };
            let (old, new) = match pair.as_array().map(Vec::as_slice) {
                Some([old, new]) => (old, new),
                _ => (&Value::Null, pair),
            };
            // A free note is the inventory's; elsewhere it may be about a person.
            let reads = match field.as_str() {
                "note" if !action.starts_with("inventory_item.") => Hidden,
                "number" if action.starts_with("tuition.") => Plain,
                "slots" if new.is_object() => Changed,
                _ => *reads,
            };
            lines.extend(self.line(action, label, reads, old, new));
        }
        lines
    }

    fn line(&self, action: &str, label: &str, reads: As, old: &Value, new: &Value) -> Option<String> {
        let label = known(self.tr, label)?;
        match reads {
            Hidden => return None,
            Contact if !self.contacts => return Some(label),
            Changed => return Some(label),
            _ => {}
        }
        let set = |value| self.tr.t_args("audit-change-set", &Args::new().str("name", label.clone()).str("to", value));
        let (from, to) = (self.value(action, reads, old), self.value(action, reads, new));
        match (from, to) {
            (Some(from), Some(to)) => Some(self.tr.t_args("audit-change-from-to", &Args::new().str("name", label).str("from", from).str("to", to))),
            // A value that appears or disappears is one fact, not a change from something to nothing.
            (from, to) => to.or(from).map(set),
        }
    }

    /// A value as a person reads it, or nothing when it has no reading.
    fn value(&self, action: &str, reads: As, value: &Value) -> Option<String> {
        if let Value::Array(items) = value {
            let read: Vec<String> = items.iter().filter_map(|item| self.value(action, reads, item)).collect();
            return (!read.is_empty()).then(|| read.join(if self.tr.lang == i18n::Lang::Ar { "، " } else { ", " }));
        }
        match (reads, value) {
            (_, Value::Null | Value::Array(_) | Value::Object(_)) | (Hidden | Changed, _) => None,
            (Name, Value::String(id)) => self.name(&Uuid::parse_str(id).ok()?),
            (Code(prefixes), Value::String(code)) => self.code(action, prefixes, code),
            (As::Role, Value::String(code)) => Role::parse(code).map(|role| self.tr.t(role.message_key())),
            (Weekday, Value::Number(day)) => known(self.tr, &format!("weekday-{day}")),
            (Money, Value::Number(minor)) => {
                Some(amount_text(minor.as_i64()?, self.currency.1, self.tr.digits, &self.currency.0, &self.tr))
            }
            (Page, Value::String(page)) => Some(format!("\u{2066}{}\u{2069}", without_ids(page))),
            (Name | Code(_) | As::Role | Weekday | Money | Page, _) => None,
            (Contact, Value::String(text)) => Some(format!("\u{2066}{}\u{2069}", localise_digits(text, self.tr.digits))),
            (_, Value::Bool(yes)) => Some(self.tr.t(if *yes { "audit-value-yes" } else { "audit-value-no" })),
            (_, Value::Number(n)) => Some(localise_digits(&n.to_string(), self.tr.digits)),
            (_, Value::String(text)) => self.text(text),
        }
    }

    fn text(&self, text: &str) -> Option<String> {
        if text.trim().is_empty() || Uuid::parse_str(text).is_ok() {
            return None;
        }
        Some(match (text.parse::<chrono::NaiveDate>(), chrono::DateTime::parse_from_rfc3339(text)) {
            (Ok(day), _) => self.fmt.date(day),
            (_, Ok(at)) => self.fmt.datetime(at.to_utc()),
            _ => localise_digits(text, self.tr.digits),
        })
    }

    fn code(&self, action: &str, prefixes: &[&str], code: &str) -> Option<String> {
        let (of, code) = (slug(action.split('.').next().unwrap_or_default()), slug(code));
        // «regular» is one thing for a person's work and another for a timetable.
        prefixes
            .iter()
            .flat_map(|prefix| [format!("{prefix}{of}-{code}"), format!("{prefix}{code}")])
            .find_map(|key| known(self.tr, &key))
    }

    fn name(&self, id: &Uuid) -> Option<String> {
        let named = self.names.get(id)?;
        Some(match named.day {
            Some(day) => format!("{} · {}", named.name, self.fmt.date(day)),
            None => localise_digits(&named.name, self.tr.digits),
        })
    }

    /// Why, in the words of whoever did it. A reason about a person's presence may say that they are
    /// ill: the entry says where it is kept instead.
    pub fn reason(&self, row: &AuditRow) -> Option<String> {
        let reason = row.reason.as_deref().map(str::trim).filter(|r| !r.is_empty())?;
        if REASON_CODES.contains(&reason) {
            return known(self.tr, &format!("audit-reason-{}", slug(reason)));
        }
        if reason == "behaviour_note_history" || !self.opens(&row.action) {
            return None;
        }
        if row.action.starts_with("absence.") || row.action == "attendance.corrected" {
            return Some(self.tr.t("audit-reason-kept"));
        }
        Some(reason.to_string())
    }
}

/// The parts of a published change to one session, each as a field of its own.
fn nested(stored: &Map<String, Value>) -> Map<String, Value> {
    let part = |name: &str| stored.get(name).and_then(|pair| pair.get(1)).and_then(Value::as_object);
    let before = part("applied_before");
    part("after")
        .into_iter()
        .flatten()
        .map(|(field, new)| {
            let old = before.and_then(|b| b.get(field)).cloned().unwrap_or(Value::Null);
            (field.clone(), serde_json::json!([old, new]))
        })
        .collect()
}

fn without_ids(page: &str) -> String {
    page.split('/')
        .map(|part| {
            let (path, _) = part.split_once('?').unwrap_or((part, ""));
            if Uuid::parse_str(path).is_ok() { "…" } else { path }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// The ids whose names the details of `rows` need.
pub(super) fn ids(rows: &[AuditRow]) -> Vec<Uuid> {
    fn collect(value: &Value, into: &mut HashSet<Uuid>) {
        match value {
            Value::String(text) => into.extend(Uuid::parse_str(text).ok()),
            Value::Array(items) => items.iter().for_each(|v| collect(v, into)),
            Value::Object(map) => map.values().for_each(|v| collect(v, into)),
            _ => {}
        }
    }
    let mut found = HashSet::new();
    for row in rows {
        found.insert(row.entity_id);
        collect(&row.changes, &mut found);
    }
    found.into_iter().collect()
}

#[cfg(test)]
pub(super) fn field_label(field: &str) -> Option<&'static str> {
    FIELDS.iter().find(|(name, ..)| *name == field).map(|(_, label, _)| *label)
}

#[cfg(test)]
pub(super) fn reason_codes() -> &'static [&'static str] {
    REASON_CODES
}
