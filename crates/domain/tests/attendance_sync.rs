//! Domain unit tests for offline sync merge, submit validation, canonical hashing,
//! mark-remaining-present, release rules and 3-day correction grace (feature 004 US3 T081).

use std::collections::BTreeMap;

use chrono::{Duration, TimeZone, Utc};
use domain::attendance::{
    CanonicalMarkOp, CanonicalSubmit, IncomingOp, Mark, MergeOutcome, ReleasePolicy, StoredDraft,
    WindowCheck, canonical_sync_bytes, check_correction_time, count_marks, decide_merge,
    releases_on_submission, remaining_unmarked, validate_submit, visible_event_on_correction,
    visible_events_on_release,
};
use uuid::Uuid;

fn dt(min: i64) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 11, 1, 8, 0, 0).single().unwrap() + Duration::minutes(min)
}

#[test]
fn attendance_sync_last_write_uses_min_marked_and_received_with_batch_tie() {
    let b1 = Uuid::from_u128(1);
    let b2 = Uuid::from_u128(2);
    let st = Uuid::from_u128(10);
    let stored = StoredDraft {
        mark: Some(Mark::Absent),
        marked_at: dt(10),
        received_at: dt(10),
        batch_id: b1,
    };

    // Fast device clock (+50m) clamped to received_at (+5m) loses to stored (+10m).
    let stale_fast_clock = IncomingOp {
        op_id: Uuid::from_u128(100),
        student_id: st,
        mark: Some(Mark::Present),
        marked_at: dt(50),
        batch_id: b2,
    };
    assert_eq!(
        decide_merge(Some(stored), stale_fast_clock, dt(5)),
        MergeOutcome::Conflict
    );

    // Same effective time (dt(10)), higher batch_id wins.
    let tie_higher = IncomingOp {
        op_id: Uuid::from_u128(101),
        student_id: st,
        mark: Some(Mark::Late),
        marked_at: dt(10),
        batch_id: b2,
    };
    assert_eq!(
        decide_merge(Some(stored), tie_higher, dt(12)),
        MergeOutcome::Apply
    );

    // Earlier marked_at loses even if received later.
    let older = IncomingOp {
        op_id: Uuid::from_u128(102),
        student_id: st,
        mark: Some(Mark::Present),
        marked_at: dt(8),
        batch_id: b2,
    };
    assert_eq!(
        decide_merge(Some(stored), older, dt(20)),
        MergeOutcome::Conflict
    );
}

#[test]
fn attendance_sync_mark_remaining_and_submit_validation() {
    let s1 = Uuid::from_u128(1);
    let s2 = Uuid::from_u128(2);
    let s3 = Uuid::from_u128(3);
    let roster = [s1, s2, s3];
    let mut marks = BTreeMap::new();
    marks.insert(s1, Some(Mark::Absent));
    marks.insert(s2, None);

    assert_eq!(remaining_unmarked(&roster, &marks), vec![s2, s3]);
    assert_eq!(validate_submit(&roster, &marks), Err(vec![s2, s3]));

    for id in remaining_unmarked(&roster, &marks) {
        marks.insert(id, Some(Mark::Present));
    }
    assert_eq!(validate_submit(&roster, &marks), Ok(()));
    let counts = count_marks(&roster, &marks);
    assert_eq!(
        (counts.present, counts.absent, counts.late, counts.excused),
        (2, 1, 0, 0)
    );
}

#[test]
fn attendance_sync_canonical_bytes_are_order_independent_and_detect_mutation() {
    let sess = Uuid::from_u128(9);
    let batch = Uuid::from_u128(99);
    let op1 = CanonicalMarkOp {
        op_id: Uuid::from_u128(1),
        student_id: Uuid::from_u128(10),
        mark: Some(Mark::Present),
        marked_at: dt(1),
    };
    let op2 = CanonicalMarkOp {
        op_id: Uuid::from_u128(2),
        student_id: Uuid::from_u128(20),
        mark: Some(Mark::Absent),
        marked_at: dt(2),
    };
    let sub_a = CanonicalSubmit {
        submitted_at: dt(3),
        student_ids: &[Uuid::from_u128(20), Uuid::from_u128(10)],
        late_reason: None,
    };
    let sub_b = CanonicalSubmit {
        submitted_at: dt(3),
        student_ids: &[Uuid::from_u128(10), Uuid::from_u128(20)],
        late_reason: None,
    };

    let bytes_a = canonical_sync_bytes(sess, batch, &[op1.clone(), op2.clone()], Some(&sub_a));
    let bytes_b = canonical_sync_bytes(sess, batch, &[op2.clone(), op1.clone()], Some(&sub_b));
    assert_eq!(bytes_a, bytes_b);

    let mut mutated = op2;
    mutated.mark = Some(Mark::Late);
    let bytes_c = canonical_sync_bytes(sess, batch, &[op1, mutated], Some(&sub_a));
    assert_ne!(bytes_a, bytes_c);
}

#[test]
fn attendance_sync_release_rules_and_offline_correction_grace() {
    assert!(releases_on_submission(ReleasePolicy::OnSubmission));
    assert!(!releases_on_submission(ReleasePolicy::OfficeReview));

    let reg = Uuid::from_u128(5);
    let events = visible_events_on_release(
        reg,
        &[
            (Uuid::from_u128(1), Uuid::from_u128(11), Mark::Present),
            (Uuid::from_u128(2), Uuid::from_u128(12), Mark::Absent),
            (Uuid::from_u128(3), Uuid::from_u128(13), Mark::Late),
            (Uuid::from_u128(4), Uuid::from_u128(14), Mark::Excused),
        ],
    );
    assert_eq!(
        events.len(),
        3,
        "present is not notified on initial release"
    );

    // Correction back to present on a released register DOES notify so the family knows it was corrected.
    assert!(
        visible_event_on_correction(
            true,
            reg,
            Uuid::from_u128(2),
            Uuid::from_u128(12),
            1,
            Some(Mark::Absent),
            Mark::Present
        )
        .is_some()
    );
    assert!(
        visible_event_on_correction(
            false,
            reg,
            Uuid::from_u128(2),
            Uuid::from_u128(12),
            1,
            Some(Mark::Absent),
            Mark::Present
        )
        .is_none()
    );

    // 3-day offline grace check.
    let window_end = dt(60);
    assert_eq!(
        check_correction_time(Some(window_end), dt(30), window_end + Duration::days(2)),
        WindowCheck::Open
    );
    assert_eq!(
        check_correction_time(Some(window_end), dt(30), window_end + Duration::days(4)),
        WindowCheck::Closed
    );
}
