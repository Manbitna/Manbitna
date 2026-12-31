//! JSON types of the request-body fields that are not text.
//!
//! A tool's schema lists only its path and query parameters (text). Some clients type every
//! argument they cannot see in the schema as a string, so `rows_expected: 34` or a `rows` array
//! reached the API as text and was refused. Declaring the non-text fields fixes both ends: the
//! schema tells the client the real type, and [`coerce`] parses a stringified value back for a
//! client that still sends text (FR-007).

use serde_json::{Map, Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Integer,
    Boolean,
    Array,
    Object,
}

impl Kind {
    fn schema_type(self) -> &'static str {
        match self {
            Kind::Integer => "integer",
            Kind::Boolean => "boolean",
            Kind::Array => "array",
            Kind::Object => "object",
        }
    }

    fn parse(self, text: &str) -> Option<Value> {
        let t = text.trim();
        let v = match self {
            Kind::Integer => Value::from(t.parse::<i64>().ok()?),
            Kind::Boolean => Value::Bool(t.parse::<bool>().ok()?),
            Kind::Array | Kind::Object => serde_json::from_str::<Value>(t).ok()?,
        };
        let fits = match self {
            Kind::Array => v.is_array(),
            Kind::Object => v.is_object(),
            _ => true,
        };
        fits.then_some(v)
    }
}

use Kind::{Array, Boolean, Integer, Object};

/// Every tool with a non-text body field, from the request schemas of the feature contracts.
const TABLE: &[(&str, &[(&str, Kind)])] = &[
    ("students_set_insurance", &[("insured", Boolean), ("ids", Array), ("all", Boolean), ("filters", Object)]),
    ("staff_set_insurance", &[("insured", Boolean), ("ids", Array), ("all", Boolean), ("filters", Object)]),
    ("admin_people_set_insurance", &[("insured", Boolean), ("ids", Array), ("all", Boolean), ("filters", Object)]),
    ("activity_record_supervisor_reply", &[("accepted", Boolean)]),
    ("activity_create", &[("consent_required", Boolean), ("group_ids", Array), ("student_ids", Array), ("supervisors", Array)]),
    ("activity_update", &[("consent_required", Boolean), ("group_ids", Array), ("student_ids", Array), ("supervisors", Array)]),
    ("notification_preferences_set", &[("enabled", Boolean)]),
    ("presence_send", &[("slots", Array), ("recipientGuardianIds", Array), ("confirmNoRecipient", Boolean)]),
    ("pupil_absence_notice_change", &[("version", Integer)]),
    ("pupil_absence_notice_cancel", &[("version", Integer)]),
    ("session_cancel", &[("notifyFamilies", Boolean), ("callGuardians", Boolean)]),
    ("lesson_change_apply", &[("notifyFamilies", Boolean), ("fingerprints", Object)]),
    ("admin_grant_create", &[("scope", Object)]),
    ("admin_invitation_bulk", &[("person_ids", Array), ("student_ids", Array)]),
    ("admin_invitation_create", &[("grants", Array)]),
    ("admin_settings_update", &[("weekend_days", Array), ("enabled_languages", Array)]),
    ("attendance_settings_update", &[("correction_window_teaching_days", Integer), ("self_check_in", Boolean), ("arrival_notifications", Boolean), ("check_in_lead_minutes", Integer), ("session_grace_minutes", Integer), ("excuse_conversion_roles", Array)]),
    ("changes_publish", &[("session_change_ids", Array), ("calendar_exception_ids", Array), ("notify_families", Boolean)]),
    ("changes_publish_preview", &[("session_change_ids", Array), ("calendar_exception_ids", Array)]),
    ("cover_decide", &[("allow_announcements", Boolean)]),
    // 039 exceptional session
    ("extra_session_add", &[("draft", Boolean)]),
    ("groups_create", &[("capacity", Integer)]),
    ("guardians_set_number", &[("confirmations", Object)]),
    ("guardians_update", &[("confirmations", Object)]),
    ("guardians_verify", &[("verify_number", Boolean), ("student_ids", Array)]),
    ("inbox_draft_publish", &[("draftRevision", Integer)]),
    ("inbox_draft_update", &[("expectedRevision", Integer), ("content", Object)]),
    ("inbox_drafts_create", &[("selection", Object), ("flags", Object)]),
    ("inbox_notice_archive", &[("sequence", Integer)]),
    ("inbox_notice_correct", &[("sequence", Integer), ("freshAcknowledgement", Boolean)]),
    ("inbox_notice_remind", &[("sequence", Integer)]),
    ("inbox_settings_update", &[("approvalLimit", Integer)]),
    ("inventory_add", &[("number", Integer), ("quantity", Integer)]),
    ("inventory_update", &[("number", Integer)]),
    ("inventory_change_many", &[("ids", Array), ("all", Boolean), ("filters", Object)]),
    ("programmes_create", &[("teaching_days", Array), ("enabled", Boolean)]),
    ("programmes_update", &[("teaching_days", Array), ("enabled", Boolean)]),
    ("register_correct", &[("corrections", Array)]),
    ("register_sync", &[("base_revision", Integer), ("ops", Array), ("submit", Object)]),
    ("staff_create", &[("teaching", Boolean), ("person", Object)]),
    ("staff_set_availability", &[("windows", Array)]),
    ("student_guardians_add", &[("new_guardian", Object), ("link", Object), ("confirmations", Object)]),
    ("student_guardians_change", &[("priority", Integer), ("receives_attendance", Boolean), ("can_see_charges", Boolean), ("is_payer", Boolean), ("confirmations", Object)]),
    ("student_guardians_end", &[("confirmations", Object)]),
    ("student_guardians_reorder", &[("guardian_ids", Array)]),
    ("student_imports_confirm", &[("skip_errors", Boolean)]),
    ("student_imports_create", &[("rows_expected", Integer)]),
    ("student_imports_decisions", &[("decisions", Array)]),
    ("student_imports_upload_chunk", &[("rows", Array)]),
    ("students_add_to_group", &[("student_ids", Array)]),
    ("guardians_merge", &[("unite_flags", Boolean)]),
    ("students_change_status", &[("confirmations", Object)]),
    ("students_create", &[("adult_learner", Boolean), ("guardians", Array), ("confirmations", Object)]),
    ("students_update", &[("adult_learner", Boolean), ("confirmations", Object)]),
    ("timetable_slots_add", &[("weekday", Integer)]),
    ("timetable_slots_remove", &[("revision", Integer)]),
    ("timetable_hours_update", &[("hours", Array)]),
    ("timetable_slots_update", &[("revision", Integer), ("weekday", Integer)]),
    ("timetables_publish", &[("confirm_withdrawn_one_offs", Boolean)]),
    ("timetables_publish_preview", &[("confirm_withdrawn_one_offs", Boolean)]),
    ("tuition_charge_adjust", &[("amount", Integer)]),
    ("tuition_charge_create", &[("amount", Integer), ("instalments", Array)]),
    ("tuition_fee_schedule_create", &[("amount", Integer), ("dueDay", Integer)]),
    ("tuition_payment_record", &[("amount", Integer), ("allocations", Array)]),
    ("tuition_refund_record", &[("amount", Integer)]),
    ("tuition_settings_update", &[("approvalLimit", Integer)]),
    // 040 behaviour notes
    ("correct_behaviour_note", &[("motives", Array), ("expectedVersion", Integer)]),
    ("forward_behaviour_note", &[("guardianIds", Array), ("ackRequested", Boolean)]),
    ("set_behaviour_follow_up", &[("done", Boolean)]),
    ("preview_behaviour_notes", &[("notes", Array), ("motives", Array)]),
    ("send_behaviour_notes", &[("notes", Array), ("motives", Array)]),
];

/// The non-text body fields of a tool, by tool name.
pub fn fields(tool: &str) -> &'static [(&'static str, Kind)] {
    TABLE.iter().find(|(name, _)| *name == tool).map_or(&[], |(_, fields)| fields)
}

/// The `properties` entries a tool adds to its input schema.
pub fn schema_properties(tool: &str) -> impl Iterator<Item = (String, Value)> {
    fields(tool)
        .iter()
        .map(|&(name, kind)| (name.to_string(), json!({ "type": kind.schema_type() })))
}

/// Parses the declared fields that arrived as text back to their type. A value that does not
/// parse is left as sent, so the API reports it.
pub fn coerce(tool: &str, body: &mut Map<String, Value>) {
    for &(name, kind) in fields(tool) {
        if let Some(Value::String(text)) = body.get(name)
            && let Some(v) = kind.parse(text)
        {
            body.insert(name.to_string(), v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn every_declared_tool_exists_and_takes_a_body() {
        for (name, fields) in TABLE {
            let tool = crate::mcp::catalog::TOOLS.iter().find(|t| t.name == *name);
            assert!(tool.is_some_and(|t| t.method.has_body()), "{name} is not a write tool");
            assert!(!fields.is_empty(), "{name} declares no fields");
        }
    }

    #[test]
    fn text_arguments_get_their_declared_type() {
        let mut b = body(json!({ "file_name": "a.csv", "rows_expected": "34" }));
        coerce("student_imports_create", &mut b);
        assert_eq!(b["rows_expected"], json!(34));
        assert_eq!(b["file_name"], json!("a.csv"));

        let mut b = body(json!({ "rows": "[{\"row_no\":2,\"student\":{\"name_ar\":\"x\"}}]" }));
        coerce("student_imports_upload_chunk", &mut b);
        assert!(b["rows"].is_array());

        let mut b = body(
            json!({ "link": "{\"relationship\":\"father\",\"priority\":1}", "new_guardian": "{}" }),
        );
        coerce("student_guardians_add", &mut b);
        assert_eq!(b["link"]["priority"], json!(1));
    }

    #[test]
    fn typed_arguments_unparseable_text_and_other_tools_are_untouched() {
        let mut b = body(json!({ "rows_expected": 34 }));
        coerce("student_imports_create", &mut b);
        assert_eq!(b["rows_expected"], json!(34));

        let mut b = body(json!({ "rows_expected": "many", "rows": "[1" }));
        coerce("student_imports_create", &mut b);
        coerce("student_imports_upload_chunk", &mut b);
        assert_eq!(b["rows_expected"], json!("many"));
        assert_eq!(b["rows"], json!("[1"));

        // A text field is never converted: a school number of digits stays text.
        let mut b = body(json!({ "school_number": "12345", "name_ar": "{}" }));
        coerce("students_create", &mut b);
        assert_eq!(b["school_number"], json!("12345"));
        assert_eq!(b["name_ar"], json!("{}"));
    }
}
