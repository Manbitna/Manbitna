//! Unit tests of teacher absence domain rules (feature 004 T045; FR-001, FR-002, FR-011).

use chrono::{Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::{Africa, Europe};
use domain::absence::{
    AbsenceError, AbsenceStatus, DeskState, MAX_ABSENCE_DAYS, MAX_TEXT_CHARS, SessionCandidate,
    affected_sessions, session_overlaps_absence, validate_edit, validate_report,
    validate_required_reason,
};
use domain::attendance::SessionStatus;
use domain::cover::DecisionKind;
use uuid::Uuid;

fn dt(y: i32, m: u32, d: u32, h: u32, min: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().unwrap()
}

#[test]
fn absence_range_rejects_empty_backwards_and_over_sixty_days() {
    let s = dt(2026, 11, 1, 7, 30);
    assert_eq!(validate_edit(s, s, None), Err(AbsenceError::RangeInvalid));
    assert_eq!(
        validate_edit(s, s - Duration::minutes(1), None),
        Err(AbsenceError::RangeInvalid)
    );
    assert!(validate_edit(s, s + Duration::days(MAX_ABSENCE_DAYS), None).is_ok());
    assert_eq!(
        validate_edit(
            s,
            s + Duration::days(MAX_ABSENCE_DAYS) + Duration::seconds(1),
            None
        ),
        Err(AbsenceError::TooLong)
    );
}

#[test]
fn absence_reason_is_optional_and_bounded_to_280_chars() {
    let s = dt(2026, 11, 1, 7, 30);
    let e = dt(2026, 11, 1, 11, 0);
    assert_eq!(validate_edit(s, e, Some("   ")), Ok(None));
    let exact = "أ".repeat(MAX_TEXT_CHARS);
    assert_eq!(validate_edit(s, e, Some(&exact)), Ok(Some(exact)));
    let over = "أ".repeat(MAX_TEXT_CHARS + 1);
    assert_eq!(
        validate_edit(s, e, Some(&over)),
        Err(AbsenceError::ReasonTooLong)
    );
    assert_eq!(
        validate_required_reason(Some("ab")),
        Err(AbsenceError::ReasonRequired)
    );
    assert_eq!(
        validate_required_reason(Some("  عذر ")),
        Ok("عذر".to_string())
    );
}

#[test]
fn absence_late_reason_is_required_only_when_on_behalf_and_after_start() {
    let start = dt(2026, 11, 1, 7, 30);
    let end = dt(2026, 11, 1, 11, 0);
    // Teacher reporting her own absence after start needs no late reason.
    let self_late = validate_report(start, end, None, false, dt(2026, 11, 1, 8, 30), None).unwrap();
    assert!(!self_late.on_behalf);
    assert!(self_late.entered_after_start);
    // Office entering ahead of start needs no late reason.
    let office_early =
        validate_report(start, end, None, true, dt(2026, 11, 1, 7, 0), None).unwrap();
    assert!(office_early.on_behalf);
    assert!(!office_early.entered_after_start);
    // Office entering after start requires late_reason (>= 3 chars).
    assert_eq!(
        validate_report(start, end, None, true, dt(2026, 11, 1, 8, 30), None),
        Err(AbsenceError::LateReasonRequired)
    );
    assert_eq!(
        validate_report(start, end, None, true, dt(2026, 11, 1, 8, 30), Some("لا")),
        Err(AbsenceError::LateReasonRequired)
    );
    let ok = validate_report(
        start,
        end,
        Some("طارئ عائلي"),
        true,
        dt(2026, 11, 1, 8, 30),
        Some("أبلغت هاتفياً بعد الثامنة"),
    )
    .unwrap();
    assert!(ok.on_behalf && ok.entered_after_start);
    assert_eq!(ok.late_reason.as_deref(), Some("أبلغت هاتفياً بعد الثامنة"));
}

#[test]
fn absence_state_machine_enforces_transitions_and_editability() {
    use AbsenceStatus::*;
    assert!(Reported.can_become(Confirmed));
    assert!(Reported.can_become(Withdrawn));
    assert!(Confirmed.can_become(Withdrawn));
    assert!(!Confirmed.can_become(Reported));
    assert!(!Withdrawn.can_become(Reported));
    assert!(!Withdrawn.can_become(Confirmed));
    assert!(
        Reported.can_edit()
            && Reported.can_confirm()
            && Reported.can_withdraw()
            && !Reported.can_amend()
    );
    assert!(
        !Confirmed.can_edit()
            && !Confirmed.can_confirm()
            && Confirmed.can_withdraw()
            && Confirmed.can_amend()
    );
    assert!(!Withdrawn.can_edit() && !Withdrawn.can_withdraw() && !Withdrawn.can_amend());
    assert_eq!(
        DeskState::derive(Reported, None),
        DeskState::PendingConfirmation
    );
    assert_eq!(DeskState::derive(Confirmed, None), DeskState::Pending);
    assert_eq!(
        DeskState::derive(Confirmed, Some(DecisionKind::Assigned)),
        DeskState::Assigned
    );
}

#[test]
fn absence_affected_sessions_respects_school_timezone_and_half_open_bounds() {
    let tz = Africa::Algiers; // UTC+1
    let day = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
    // Absence 07:30-11:00 Algiers = 06:30-10:00 UTC.
    let starts = dt(2026, 11, 1, 6, 30);
    let ends = dt(2026, 11, 1, 10, 0);
    let amina = Uuid::from_u128(1);
    let other = Uuid::from_u128(2);

    let s1 = Uuid::from_u128(101); // 08:00-09:00 Algiers -> affected
    let s2 = Uuid::from_u128(102); // 10:00-11:00 Algiers -> affected (ends at 11:00)
    let s3 = Uuid::from_u128(103); // 11:00-12:00 Algiers -> boundary touches, half-open -> NOT affected
    let s4 = Uuid::from_u128(104); // 08:00-09:00 other teacher -> NOT affected
    let s5 = Uuid::from_u128(105); // 08:00-09:00 cancelled -> NOT affected unless decision exists

    let cands = [
        SessionCandidate {
            session_id: s1,
            session_date: day,
            start_time: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            status: SessionStatus::Scheduled,
            teacher_of_record_id: Some(amina),
            has_decision_for_absence: false,
        },
        SessionCandidate {
            session_id: s2,
            session_date: day,
            start_time: NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
            status: SessionStatus::Changed,
            teacher_of_record_id: Some(amina),
            has_decision_for_absence: false,
        },
        SessionCandidate {
            session_id: s3,
            session_date: day,
            start_time: NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
            status: SessionStatus::Scheduled,
            teacher_of_record_id: Some(amina),
            has_decision_for_absence: false,
        },
        SessionCandidate {
            session_id: s4,
            session_date: day,
            start_time: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            status: SessionStatus::Scheduled,
            teacher_of_record_id: Some(other),
            has_decision_for_absence: false,
        },
        SessionCandidate {
            session_id: s5,
            session_date: day,
            start_time: NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
            status: SessionStatus::Cancelled,
            teacher_of_record_id: Some(amina),
            has_decision_for_absence: false,
        },
    ];

    assert_eq!(
        affected_sessions(tz, amina, AbsenceStatus::Confirmed, starts, ends, &cands),
        vec![s1, s2]
    );
    assert!(
        affected_sessions(tz, amina, AbsenceStatus::Withdrawn, starts, ends, &cands).is_empty()
    );

    // Paris summer (UTC+2): 09:00-10:00 local is 07:00-08:00 UTC.
    let summer = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
    assert!(session_overlaps_absence(
        Europe::Paris,
        summer,
        NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
        dt(2026, 6, 15, 7, 30),
        dt(2026, 6, 15, 8, 30),
    ));
    assert!(!session_overlaps_absence(
        Europe::Paris,
        summer,
        NaiveTime::from_hms_opt(9, 0, 0).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
        dt(2026, 6, 15, 8, 0),
        dt(2026, 6, 15, 9, 0),
    ));
}
