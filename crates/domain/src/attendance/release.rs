//! Family release policy and `attendance.visible` emission rules (feature 004 US3 T093; research R12).

use uuid::Uuid;

use crate::attendance::{Mark, ReleasePolicy};
use crate::events::{Event, MarkOrSeq, mark_is_notified};

/// Whether a register is automatically released in the same transaction that submits it.
pub fn releases_on_submission(policy: ReleasePolicy) -> bool {
    policy == ReleasePolicy::OnSubmission
}

/// Builds `attendance.visible` events on initial release (automatic or manual):
/// emitted for `absent`, `late`, and `excused` marks only.
pub fn visible_events_on_release(
    register_id: Uuid,
    marks: &[(Uuid, Uuid, Mark)], // (student_id, mark_id, effective_mark)
) -> Vec<Event> {
    marks
        .iter()
        .filter(|(_, _, m)| mark_is_notified(*m))
        .map(|(student_id, mark_id, m)| {
            Event::attendance_visible(register_id, *student_id, *mark_id, MarkOrSeq::Mark(*m))
        })
        .collect()
}

/// Builds an `attendance.visible` event when a released register's mark is corrected:
/// emitted whenever the effective mark changes (including back to `present`, research R12).
pub fn visible_event_on_correction(
    is_released: bool,
    register_id: Uuid,
    student_id: Uuid,
    mark_id: Uuid,
    seq: i32,
    old_mark: Option<Mark>,
    new_mark: Mark,
) -> Option<Event> {
    if !is_released || old_mark == Some(new_mark) {
        return None;
    }
    Some(Event::attendance_visible(
        register_id,
        student_id,
        mark_id,
        MarkOrSeq::Seq(seq),
    ))
}
