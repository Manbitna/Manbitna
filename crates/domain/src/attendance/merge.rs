//! Per-pupil last-write merge and "mark remaining present" (feature 004 US3 T092; research R3).

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::attendance::Mark;

/// Server's stored state for one draft mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredDraft {
    pub mark: Option<Mark>,
    pub marked_at: DateTime<Utc>,
    pub received_at: DateTime<Utc>,
    pub batch_id: Uuid,
}

impl StoredDraft {
    /// Effective timestamp used for ordering: `min(marked_at, received_at)` (a fast device clock
    /// cannot defeat server time, research R3).
    pub fn effective_time(self) -> DateTime<Utc> {
        self.marked_at.min(self.received_at)
    }
}

/// One incoming mark op in a sync batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IncomingOp {
    pub op_id: Uuid,
    pub student_id: Uuid,
    pub mark: Option<Mark>,
    pub marked_at: DateTime<Utc>,
    pub batch_id: Uuid,
}

impl IncomingOp {
    pub fn effective_time(self, received_at: DateTime<Utc>) -> DateTime<Utc> {
        self.marked_at.min(received_at)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeOutcome {
    Apply,
    Conflict,
}

/// Compares an incoming op against an existing draft mark under the last-write rule:
/// apply if there is no existing mark, or if `(effective_time, batch_id)` is strictly newer (or same batch).
pub fn decide_merge(
    existing: Option<StoredDraft>,
    incoming: IncomingOp,
    received_at: DateTime<Utc>,
) -> MergeOutcome {
    let Some(cur) = existing else {
        return MergeOutcome::Apply;
    };
    let in_time = incoming.effective_time(received_at);
    let cur_time = cur.effective_time();
    if in_time > cur_time || (in_time == cur_time && incoming.batch_id >= cur.batch_id) {
        MergeOutcome::Apply
    } else {
        MergeOutcome::Conflict
    }
}

/// "Mark remaining present" (FR-014): returns the unmarked roster pupils to set to `Present`,
/// leaving every already-marked pupil untouched.
pub fn remaining_unmarked(
    roster_ids: &[Uuid],
    current: &BTreeMap<Uuid, Option<Mark>>,
) -> Vec<Uuid> {
    roster_ids
        .iter()
        .copied()
        .filter(|id| current.get(id).copied().flatten().is_none())
        .collect()
}
