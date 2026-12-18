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

/// The non-text body fields of a tool, by tool name.
pub fn fields(tool: &str) -> &'static [(&'static str, Kind)] {
    match tool {
        "students_create" => &[
            ("adult_learner", Boolean),
            ("guardians", Array),
            ("confirmations", Object),
        ],
        "students_update" => &[("adult_learner", Boolean), ("confirmations", Object)],
        "students_change_status" | "student_guardians_end" => &[("confirmations", Object)],
        "student_guardians_add" => &[
            ("new_guardian", Object),
            ("link", Object),
            ("verification_document", Object),
            ("confirmations", Object),
        ],
        "student_guardians_change" => &[
            ("priority", Integer),
            ("receives_attendance", Boolean),
            ("can_see_charges", Boolean),
            ("is_payer", Boolean),
        ],
        "student_guardians_reorder" => &[("guardian_ids", Array)],
        "guardians_verify" => &[("verify_number", Boolean), ("student_ids", Array)],
        "student_imports_create" => &[("rows_expected", Integer)],
        "student_imports_upload_chunk" => &[("rows", Array)],
        "student_imports_decisions" => &[("decisions", Array)],
        _ => &[],
    }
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
