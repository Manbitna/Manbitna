//! Deterministic canonical serialization for sync & correction receipt hashing
//! (feature 004 US3 T092; research R3; `register_syncs.request_hash`).
//!
//! Two replays with identical logical ops produce identical bytes regardless of JSON key order or
//! whitespace; a different body reusing the same `batch_id` produces different bytes (`batch_id_reused`).

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::attendance::Mark;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalMarkOp {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub mark: Option<Mark>,
    pub from_mark: Option<Mark>,
    pub marked_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalSubmit<'a> {
    pub submitted_at: DateTime<Utc>,
    pub student_ids: &'a [Uuid],
    pub late_reason: Option<&'a str>,
}

/// Canonical byte string for a `marks` sync request (sorted by `op_id`).
pub fn canonical_sync_bytes(
    session_id: Uuid,
    batch_id: Uuid,
    ops: &[CanonicalMarkOp],
    submit: Option<&CanonicalSubmit<'_>>,
) -> Vec<u8> {
    let mut sorted: Vec<&CanonicalMarkOp> = ops.iter().collect();
    sorted.sort_by_key(|o| o.op_id);
    let mut out = String::new();
    out.push_str(&format!("marks|{session_id}|{batch_id}|"));
    for op in sorted {
        let m = op.mark.map_or("_", Mark::as_str);
        out.push_str(&format!("{}:{}:{}:{}", op.op_id, op.student_id, m, op.marked_at.timestamp_millis()));
        // Only when it names a mark: batches sealed before `from_mark` existed keep their hash.
        if let Some(from) = op.from_mark {
            out.push_str(&format!(":{}", from.as_str()));
        }
        out.push(';');
    }
    if let Some(sub) = submit {
        let mut ids: Vec<Uuid> = sub.student_ids.to_vec();
        ids.sort();
        out.push_str(&format!("|submit|{}|", sub.submitted_at.timestamp_millis()));
        for id in ids {
            out.push_str(&format!("{id},"));
        }
        out.push('|');
        out.push_str(sub.late_reason.map(str::trim).unwrap_or(""));
    }
    out.into_bytes()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalCorrectionOp<'a> {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub from_mark: Option<Mark>,
    pub to_mark: Mark,
    pub reason: &'a str,
    pub marked_at: DateTime<Utc>,
}

/// Canonical byte string for a `corrections` request (sorted by `op_id`).
pub fn canonical_correction_bytes(
    session_id: Uuid,
    batch_id: Uuid,
    ops: &[CanonicalCorrectionOp<'_>],
) -> Vec<u8> {
    let mut sorted: Vec<&CanonicalCorrectionOp<'_>> = ops.iter().collect();
    sorted.sort_by_key(|o| o.op_id);
    let mut out = String::new();
    out.push_str(&format!("corrections|{session_id}|{batch_id}|"));
    for op in sorted {
        let from = op.from_mark.map_or("_", Mark::as_str);
        out.push_str(&format!(
            "{}:{}:{}:{}:{}:{};",
            op.op_id,
            op.student_id,
            from,
            op.to_mark.as_str(),
            op.reason.trim(),
            op.marked_at.timestamp_millis()
        ));
    }
    out.into_bytes()
}
