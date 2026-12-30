//! The audit trail, written in the same transaction as the change (research R8, constitution IV).
//!
//! `audit_events` is append-only: `manbitna_app` can only insert and select, and a trigger rejects
//! UPDATE, DELETE and TRUNCATE. A correction is a new event.

use serde_json::{Map, Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::{Actor, Job, Request};
use crate::{Error, Result};

/// Who did it.
#[derive(Clone, Copy, Debug)]
pub struct AuditActor {
    pub school_id: Uuid,
    /// `user`, `operator` or `system`.
    pub kind: &'static str,
    pub account_id: Option<Uuid>,
    pub membership_id: Option<Uuid>,
}

impl From<&Actor> for AuditActor {
    fn from(a: &Actor) -> Self {
        AuditActor {
            school_id: a.school_id,
            kind: "user",
            account_id: Some(a.account_id),
            membership_id: Some(a.membership_id),
        }
    }
}

impl From<&Request<'_>> for AuditActor {
    fn from(r: &Request<'_>) -> Self {
        AuditActor::from(&r.actor)
    }
}

impl From<&Job<'_>> for AuditActor {
    fn from(j: &Job<'_>) -> Self {
        AuditActor {
            school_id: j.school_id,
            kind: "system",
            account_id: None,
            membership_id: None,
        }
    }
}

/// One event.
#[derive(Clone, Debug)]
pub struct AuditEvent {
    /// e.g. `membership.ended`, `grant.created`, `settings.updated`.
    pub action: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    /// Required for ends, revocations and corrections.
    pub reason: Option<String>,
    /// `{field: [old, new]}`. Never put tokens or codes here.
    pub changes: Value,
}

impl AuditEvent {
    pub fn new(action: &str, entity_type: &str, entity_id: Uuid) -> Self {
        AuditEvent {
            action: action.to_string(),
            entity_type: entity_type.to_string(),
            entity_id,
            reason: None,
            changes: Value::Object(Map::new()),
        }
    }

    pub fn reason(mut self, reason: &str) -> Self {
        self.reason = Some(reason.to_string());
        self
    }

    /// Records a field change as `field: [old, new]`.
    pub fn change(mut self, field: &str, old: Value, new: Value) -> Self {
        if let Value::Object(map) = &mut self.changes {
            map.insert(field.to_string(), json!([old, new]));
        }
        self
    }

    fn validate(&self) -> Result<()> {
        let has_reason = self.reason.as_deref().is_some_and(|r| !r.trim().is_empty());
        if self.reason_required() && !has_reason {
            return Err(Error::Data(format!(
                "audit event `{}` needs a reason",
                self.action
            )));
        }
        if !self.changes.is_object() {
            return Err(Error::Data("audit changes must be a JSON object".into()));
        }
        if let Some(field) = clear_contact_data(&self.changes) {
            return Err(Error::Data(format!(
                "audit event `{}` holds a phone number or an email in clear text in `{field}`: \
                 write it with redact_number or redact_email",
                self.action
            )));
        }
        Ok(())
    }

    /// Whether this event must carry a reason: every end, revocation and correction (001), the
    /// 002 actions that data-model.md "Audit actions" lists as required, and a student update
    /// that changes a field other than a name.
    fn reason_required(&self) -> bool {
        let by_suffix = ["ended", "revoked", "corrected"]
            .iter()
            .any(|suffix| self.action.ends_with(&format!(".{suffix}")));
        let by_action = REASON_REQUIRED.contains(&self.action.as_str());
        let student_field_changed = self.action == actions::STUDENT_UPDATED
            && self
                .changes
                .as_object()
                .is_some_and(|c| c.keys().any(|k| k != "name_ar" && k != "name_latin"));
        by_suffix || by_action || student_field_changed
    }
}

/// The audit actions of feature 002 (data-model.md "Audit actions"). Features write these names
/// through the constants, never as literals, so the access suite can assert one per action.
pub mod actions {
    pub const STUDENT_CREATED: &str = "student.created";
    pub const STUDENT_UPDATED: &str = "student.updated";
    pub const STUDENT_STATUS_CHANGED: &str = "student.status_changed";
    pub const GUARDIAN_CREATED: &str = "guardian.created";
    pub const GUARDIAN_UPDATED: &str = "guardian.updated";
    pub const GUARDIAN_VERIFIED: &str = "guardian.verified";
    /// A duplicate merged into another guardian (002 FR-026). Needs a reason.
    pub const GUARDIAN_MERGED: &str = "guardian.merged";
    pub const GUARDIAN_LINK_CREATED: &str = "guardian_link.created";
    pub const GUARDIAN_LINK_CHANGED: &str = "guardian_link.changed";
    pub const GUARDIAN_LINK_ENDED: &str = "guardian_link.ended";
    pub const GUARDIAN_LINK_REORDERED: &str = "guardian_link.reordered";
    pub const CONTACT_NUMBER_ADDED: &str = "contact_number.added";
    pub const CONTACT_NUMBER_CHANGED: &str = "contact_number.changed";
    pub const DUPLICATE_RESOLVED: &str = "duplicate.resolved";
    pub const IMPORT_STARTED: &str = "import.started";
    pub const IMPORT_CONFIRMED: &str = "import.confirmed";
    pub const IMPORT_COMPLETED: &str = "import.completed";
    pub const IMPORT_CANCELLED: &str = "import.cancelled";
    /// The rows an import will not create, downloaded with their names before confirming (FR-031).
    pub const IMPORT_LEFT_OUT_EXPORTED: &str = "import.left_out_exported";

    /// Every 002 action, for the suites that assert one event per action.
    pub const ALL_002: [&str; 17] = [
        STUDENT_CREATED,
        STUDENT_UPDATED,
        STUDENT_STATUS_CHANGED,
        GUARDIAN_CREATED,
        GUARDIAN_UPDATED,
        GUARDIAN_VERIFIED,
        GUARDIAN_LINK_CREATED,
        GUARDIAN_LINK_CHANGED,
        GUARDIAN_LINK_ENDED,
        GUARDIAN_LINK_REORDERED,
        CONTACT_NUMBER_ADDED,
        CONTACT_NUMBER_CHANGED,
        DUPLICATE_RESOLVED,
        IMPORT_STARTED,
        IMPORT_CONFIRMED,
        IMPORT_COMPLETED,
        IMPORT_CANCELLED,
    ];
}

/// The 002 actions whose reason is required (`guardian_link.ended` and the other `.ended` actions
/// are covered by their suffix; `student.updated` depends on the fields and is checked apart).
///
/// Feature 003 adds `calendar_exception.discarded` (the web dialog and the API both ask for a reason),
/// `group.archived`, `group_enrolment.transferred`, `group_enrolment.capacity_overridden` and `timetable.withdrawn`; its other
/// actions that need a reason end with `.ended`, which the suffix rule already covers.
///
/// Feature 004 adds `absence.withdrawn`, `cover.changed` and `register.submitted_late`; its
/// `cover_coordinator.ended` and `attendance.corrected` are covered by the suffix rule.
const REASON_REQUIRED: [&str; 26] = [
    actions::GUARDIAN_MERGED,
    crate::suggestions::PARTICIPATION_CHANGED,
    crate::conversations::actions::SETTINGS_UPDATED,
    crate::conversations::actions::MODERATED,
    crate::conversations::actions::CORRECTED,
    crate::settings::CAMPUS_ARCHIVED,
    actions::STUDENT_STATUS_CHANGED,
    actions::GUARDIAN_LINK_CHANGED,
    actions::CONTACT_NUMBER_CHANGED,
    actions::DUPLICATE_RESOLVED,
    crate::calendar::actions::EXCEPTION_DISCARDED,
    crate::groups::actions::GROUP_ARCHIVED,
    crate::groups::actions::ENROLMENT_TRANSFERRED,
    crate::groups::actions::CAPACITY_OVERRIDDEN,
    crate::timetable::actions::WITHDRAWN,
    crate::changes::actions::EXCEPTION_WITHDRAWN,
    crate::absences::actions::WITHDRAWN,
    crate::absences::actions::AMENDED,
    crate::cover::actions::CHANGED,
    crate::registers::actions::SUBMITTED_LATE,
    crate::inventory::actions::RETIRED,
    crate::inventory::actions::RESTORED,
    crate::progress::actions::VOIDED,
    crate::progress::actions::PRACTICE_REVERSED,
    crate::progress::actions::EXERCISE_WITHDRAWN,
    crate::progress::actions::HANDIN_REVERSED,
];

/// A phone number for the audit trail: the last four digits, `…1234`. The audit trail is read by
/// the director and the administrator, so it must not widen access to contact data; the full
/// history of numbers stays in `contact_numbers` behind `contact_visibility`.
pub fn redact_number(number: &str) -> String {
    domain::phone::mask_last_four(number)
}

/// An email for the audit trail: only the domain, `…@school.example`.
pub fn redact_email(email: &str) -> String {
    match email.rsplit_once('@') {
        Some((_, domain)) if !domain.is_empty() => format!("…@{domain}"),
        _ => "…".to_string(),
    }
}

/// Keys whose values are contact data: whatever is written under them must already be redacted.
const CONTACT_KEYS: [&str; 5] = ["number", "number_e164", "phone", "email", "contact"];

/// The first field of `changes` that holds a number or an email that is not redacted, if any.
///
/// Two rules, both free of false positives for a school ID: a value under a contact key must
/// start with the redaction mark `…`, and no value anywhere may look like an email address
/// (`x@y.z`) or an international number (`+` and 8 or more digits).
fn clear_contact_data(changes: &Value) -> Option<String> {
    fn clear(key: &str, v: &Value) -> bool {
        match v {
            Value::String(s) => {
                let s = s.trim();
                (CONTACT_KEYS.contains(&key) && !s.is_empty() && !s.starts_with('…'))
                    || looks_like_email(s)
                    || looks_like_international_number(s)
            }
            Value::Array(items) => items.iter().any(|i| clear(key, i)),
            Value::Object(map) => map.iter().any(|(k, v)| clear(k, v)),
            _ => false,
        }
    }
    let Value::Object(map) = changes else { return None };
    map.iter().find(|(k, v)| clear(k, v)).map(|(k, _)| k.clone())
}

fn looks_like_email(s: &str) -> bool {
    match s.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty() && !local.starts_with('…') && domain.contains('.') && !domain.starts_with('.')
        }
        None => false,
    }
}

fn looks_like_international_number(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('+') else { return false };
    let digits = rest
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '.'))
        .map(arabic::digits::fold_digit)
        .collect::<Option<Vec<char>>>();
    digits.is_some_and(|d| d.len() >= 8)
}

/// Writes one event.
pub async fn audit(
    tx: &impl GenericClient,
    actor: impl Into<AuditActor>,
    request_id: Uuid,
    event: &AuditEvent,
) -> Result<()> {
    audit_many(tx, actor, request_id, std::slice::from_ref(event)).await
}

/// Validates every event (required reason, no clear contact data) before writing.
pub(crate) fn validate_many(events: &[AuditEvent]) -> Result<()> {
    for event in events {
        event.validate()?;
    }
    Ok(())
}

/// Writes several events in one statement.
pub async fn audit_many(
    tx: &impl GenericClient,
    actor: impl Into<AuditActor>,
    request_id: Uuid,
    events: &[AuditEvent],
) -> Result<()> {
    if events.is_empty() {
        return Ok(());
    }
    validate_many(events)?;
    let actor = actor.into();
    let actions: Vec<&str> = events.iter().map(|e| e.action.as_str()).collect();
    let entity_types: Vec<&str> = events.iter().map(|e| e.entity_type.as_str()).collect();
    let entity_ids: Vec<Uuid> = events.iter().map(|e| e.entity_id).collect();
    let reasons: Vec<Option<&str>> = events.iter().map(|e| e.reason.as_deref()).collect();
    let changes: Vec<&Value> = events.iter().map(|e| &e.changes).collect();
    tx.query_typed(
        "INSERT INTO audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, \
                                   action, entity_type, entity_id, reason, changes, request_id) \
         SELECT $1, $2::text::actor_kind, $3, $4, e.action, e.entity_type, e.entity_id, e.reason, e.changes, $10 \
           FROM unnest($5::text[], $6::text[], $7::uuid[], $8::text[], $9::jsonb[]) \
                AS e(action, entity_type, entity_id, reason, changes)",
        &[
            (&actor.school_id, Type::UUID),
            (&actor.kind, Type::TEXT),
            (&actor.account_id, Type::UUID),
            (&actor.membership_id, Type::UUID),
            (&actions, Type::TEXT_ARRAY),
            (&entity_types, Type::TEXT_ARRAY),
            (&entity_ids, Type::UUID_ARRAY),
            (&reasons, Type::TEXT_ARRAY),
            (&changes, Type::JSONB_ARRAY),
            (&request_id, Type::UUID),
        ],
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(action: &str) -> AuditEvent {
        AuditEvent::new(action, "student", Uuid::from_u128(1))
    }

    #[test]
    fn numbers_and_emails_are_redacted_to_the_last_four_and_the_domain() {
        assert_eq!(redact_number("+213555123456"), "…3456");
        assert_eq!(redact_email("fatima@example.test"), "…@example.test");
        assert_eq!(redact_email("a@b@example.test"), "…@example.test");
        assert_eq!(redact_email("not an email"), "…");
        assert!(!redact_number("+213555123456").contains("213"));
    }

    #[test]
    fn a_redacted_number_or_email_is_accepted() {
        let ok = event(actions::CONTACT_NUMBER_ADDED)
            .change("number", Value::Null, json!(redact_number("+213555123456")))
            .change("email", json!(redact_email("old@example.test")), json!(redact_email("new@example.test")));
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn a_clear_number_or_email_is_rejected_wherever_it_hides() {
        for changes in [
            json!({"number": [null, "+213555123456"]}),
            json!({"number_e164": ["…3456", "0555123456"]}),
            json!({"email": [null, "fatima@example.test"]}),
            json!({"note": "+213 555 12 34 56"}),
            json!({"note": "fatima@example.test"}),
            json!({"contact": {"number": "+٢١٣٥٥٥١٢٣٤٥٦"}}),
        ] {
            let e = AuditEvent { changes: changes.clone(), ..event(actions::GUARDIAN_UPDATED) };
            assert!(e.validate().is_err(), "{changes}");
        }
    }

    #[test]
    fn a_school_number_and_ids_are_not_mistaken_for_contact_data() {
        let e = event(actions::STUDENT_UPDATED)
            .reason("تصحيح الرقم المدرسي")
            .change("school_number", json!("0555123456"), json!("20260001"))
            .change("guardian_id", Value::Null, json!(Uuid::from_u128(0x1234_5678_9012).to_string()))
            .change("date_of_birth", json!("2015-03-02"), json!("2015-03-03"));
        assert!(e.validate().is_ok());
    }

    #[test]
    fn the_required_reasons_of_the_002_actions() {
        for action in [
            actions::STUDENT_STATUS_CHANGED,
            actions::GUARDIAN_LINK_CHANGED,
            actions::GUARDIAN_LINK_ENDED,
            actions::CONTACT_NUMBER_CHANGED,
            actions::DUPLICATE_RESOLVED,
        ] {
            assert!(event(action).validate().is_err(), "{action} without a reason");
            assert!(event(action).reason("   ").validate().is_err(), "{action} with a blank reason");
            assert!(event(action).reason("سبب").validate().is_ok(), "{action} with a reason");
        }
        for action in [
            actions::STUDENT_CREATED,
            actions::GUARDIAN_CREATED,
            actions::GUARDIAN_UPDATED,
            actions::GUARDIAN_VERIFIED,
            actions::GUARDIAN_LINK_CREATED,
            actions::GUARDIAN_LINK_REORDERED,
            actions::CONTACT_NUMBER_ADDED,
            actions::IMPORT_STARTED,
            actions::IMPORT_CONFIRMED,
            actions::IMPORT_COMPLETED,
            actions::IMPORT_CANCELLED,
        ] {
            assert!(event(action).validate().is_ok(), "{action} needs no reason");
        }
    }

    #[test]
    fn a_student_update_needs_a_reason_only_when_more_than_a_name_changes() {
        let names = event(actions::STUDENT_UPDATED)
            .change("name_ar", json!("أمين"), json!("محمد أمين"))
            .change("name_latin", Value::Null, json!("Mohamed Amine"));
        assert!(names.validate().is_ok());
        let birth = event(actions::STUDENT_UPDATED).change("date_of_birth", json!("2015-03-02"), json!("2015-03-03"));
        assert!(birth.validate().is_err());
        assert!(birth.reason("خطأ في الإدخال").validate().is_ok());
    }

    #[test]
    fn every_002_action_is_listed_once_and_named_entity_dot_verb() {
        let mut seen = std::collections::BTreeSet::new();
        for a in actions::ALL_002 {
            assert!(seen.insert(a), "{a} listed twice");
            assert!(a.split_once('.').is_some_and(|(e, v)| !e.is_empty() && !v.is_empty()), "{a}");
        }
    }
}
