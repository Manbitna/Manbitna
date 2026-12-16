//! Unit tests of cover eligibility, decision reason rules and concurrency (feature 004 US2 T066).

use domain::cover::{
    BlockedReason, CandidateInput, CoverError, DecisionKind, Eligibility, OverrideFlag,
    check_expected_decision, classify, validate_decision,
};
use uuid::Uuid;

#[test]
fn cover_eligibility_separates_suggested_override_and_blocked() {
    let free = CandidateInput {
        is_absent_person: false,
        has_confirmed_absence: false,
        active_on_date: true,
        has_overlapping_session: false,
        within_availability: true,
    };
    assert_eq!(classify(&free), Eligibility::Suggested);

    let busy = CandidateInput {
        has_overlapping_session: true,
        ..free
    };
    assert_eq!(
        classify(&busy),
        Eligibility::NeedsOverride(vec![OverrideFlag::Busy])
    );

    let outside = CandidateInput {
        within_availability: false,
        ..free
    };
    assert_eq!(
        classify(&outside),
        Eligibility::NeedsOverride(vec![OverrideFlag::OutsideAvailability])
    );

    let self_absent = CandidateInput {
        is_absent_person: true,
        ..free
    };
    assert_eq!(
        classify(&self_absent),
        Eligibility::Blocked(vec![BlockedReason::AbsentThemselves])
    );

    let inactive = CandidateInput {
        active_on_date: false,
        has_confirmed_absence: true,
        ..free
    };
    assert_eq!(
        classify(&inactive),
        Eligibility::Blocked(vec![
            BlockedReason::ConfirmedAbsence,
            BlockedReason::NotActive
        ])
    );
}

#[test]
fn cover_decision_enforces_notes_override_change_and_late_reasons() {
    let sub = Some(Uuid::from_u128(10));

    // First decision before start with suggested candidate needs no reason or note.
    let ok = validate_decision(
        DecisionKind::Assigned,
        false,
        false,
        None,
        None,
        sub,
        Some(&Eligibility::Suggested),
        None,
    )
    .unwrap();
    assert!(ok.override_flags.is_empty());

    // Override candidate requires override_reason.
    let override_elig = Eligibility::NeedsOverride(vec![OverrideFlag::Busy]);
    assert_eq!(
        validate_decision(
            DecisionKind::Assigned,
            false,
            false,
            None,
            None,
            sub,
            Some(&override_elig),
            None
        ),
        Err(CoverError::OverrideReasonRequired)
    );
    let ok_ov = validate_decision(
        DecisionKind::Assigned,
        false,
        false,
        None,
        None,
        sub,
        Some(&override_elig),
        Some("دمج الفوجين مؤقتًا"),
    )
    .unwrap();
    assert_eq!(ok_ov.override_flags, vec![OverrideFlag::Busy]);

    // Blocked candidate is always refused.
    let blocked = Eligibility::Blocked(vec![BlockedReason::AbsentThemselves]);
    assert_eq!(
        validate_decision(
            DecisionKind::Assigned,
            false,
            false,
            None,
            None,
            sub,
            Some(&blocked),
            Some("سبب")
        ),
        Err(CoverError::SubstituteUnavailable)
    );

    // Uncovered needs a note.
    assert_eq!(
        validate_decision(
            DecisionKind::Uncovered,
            false,
            false,
            None,
            None,
            None,
            None,
            None
        ),
        Err(CoverError::NoteRequired)
    );
    assert!(
        validate_decision(
            DecisionKind::Uncovered,
            false,
            false,
            Some("لا بديل متاح"),
            None,
            None,
            None,
            None
        )
        .is_ok()
    );

    // Changing a decision or deciding late requires change_reason.
    assert_eq!(
        validate_decision(
            DecisionKind::Cancelled,
            true,
            false,
            None,
            None,
            None,
            None,
            None
        ),
        Err(CoverError::ReasonRequired)
    );
    assert_eq!(
        validate_decision(
            DecisionKind::Cancelled,
            false,
            true,
            None,
            None,
            None,
            None,
            None
        ),
        Err(CoverError::ReasonRequired)
    );
    assert!(
        validate_decision(
            DecisionKind::Cancelled,
            true,
            true,
            None,
            Some("البديل اعتذر"),
            None,
            None,
            None
        )
        .is_ok()
    );

    // Concurrency check.
    let d1 = Uuid::from_u128(1);
    let d2 = Uuid::from_u128(2);
    assert!(check_expected_decision(None, None).is_ok());
    assert!(check_expected_decision(Some(d1), Some(d1)).is_ok());
    assert_eq!(
        check_expected_decision(None, Some(d1)),
        Err(CoverError::CoverConflict)
    );
    assert_eq!(
        check_expected_decision(Some(d1), Some(d2)),
        Err(CoverError::CoverConflict)
    );
}
