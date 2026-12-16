//! The pure attendance rules of feature 004 (T013; research R1, R2, R6): expected registers for both
//! modes, due times across a daylight-saving change, the correction window counted in teaching days and the
//! effective mark. The SQL (`app.expected_registers`, `app.correction_window_end`, the view
//! `student_attendance_effective`) is held to these by the access suite.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;
use domain::Role;
use domain::attendance::expected::{daily_due_at, is_outstanding, on_time, session_due_at};
use domain::attendance::{AttendanceSettings, Label, LabelError, SettingsError};
use domain::attendance::{
    Candidate, Correction, DueRules, ExistingRegister, Mark, MarkLabels, Mode, RegisterState,
    RegisterStatus, Scope, SessionStatus, WindowCheck, check_correction_time,
    correction_window_end, counts_as_absence, effective_mark, expected_registers, register_state,
};
use uuid::Uuid;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn time(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn session(n: u128, group: u128, date: NaiveDate, start: u32, end: u32) -> Candidate {
    Candidate {
        session_id: id(n),
        group_id: id(group),
        date,
        start: time(start, 0),
        end: time(end, 0),
        status: SessionStatus::Scheduled,
        has_enrolled_pupil: true,
    }
}

fn rules(zone: &str) -> DueRules {
    DueRules {
        timezone: zone.parse::<Tz>().unwrap(),
        daily_cutoff: time(10, 0),
        grace_minutes: 15,
    }
}

// --- expected registers ---------------------------------------------------------------------------------

#[test]
fn attendance_daily_mode_expects_one_register_per_group_per_day_on_the_first_session() {
    let d = day(2026, 11, 29);
    let sessions = [
        session(3, 1, d, 10, 11),
        session(1, 1, d, 8, 9),
        session(2, 2, d, 8, 9),
    ];
    let expected = expected_registers(&sessions, |_| Mode::Daily, &[], &rules("Africa/Algiers"));
    // Two groups, one register each; group 1's is anchored on its 08:00 session, not the 10:00 one.
    assert_eq!(
        expected.iter().map(|e| e.session_id).collect::<Vec<_>>(),
        vec![id(1), id(2)]
    );
    assert!(expected.iter().all(|e| e.scope == Scope::Day));
    // Due at the cutoff: 10:00 in Algiers (UTC+1).
    assert!(expected.iter().all(|e| e.due_at == utc(2026, 11, 29, 9, 0)));
}

#[test]
fn attendance_per_session_mode_expects_one_register_per_session() {
    let d = day(2026, 11, 29);
    let sessions = [
        session(1, 1, d, 8, 9),
        session(2, 1, d, 10, 11),
        session(3, 2, d, 8, 9),
    ];
    let expected = expected_registers(&sessions, |_| Mode::PerSession, &[], &rules("Europe/Paris"));
    assert_eq!(expected.len(), 3);
    assert!(expected.iter().all(|e| e.scope == Scope::Session));
    // Session end plus 15 minutes, in Paris (UTC+1 in November): 09:00 -> 08:15Z, 11:00 -> 10:15Z.
    let due = |n: u128| {
        expected
            .iter()
            .find(|e| e.session_id == id(n))
            .unwrap()
            .due_at
    };
    assert_eq!(due(1), utc(2026, 11, 29, 8, 15));
    assert_eq!(due(2), utc(2026, 11, 29, 10, 15));
}

#[test]
fn attendance_a_cancelled_withdrawn_or_empty_session_expects_nothing() {
    let d = day(2026, 11, 29);
    let mut cancelled = session(1, 1, d, 8, 9);
    cancelled.status = SessionStatus::Cancelled;
    let mut withdrawn = session(2, 2, d, 8, 9);
    withdrawn.status = SessionStatus::Withdrawn;
    let mut empty = session(3, 3, d, 8, 9);
    empty.has_enrolled_pupil = false;
    let mut taught = session(4, 4, d, 8, 9);
    taught.status = SessionStatus::Taught;
    let mut changed = session(5, 5, d, 8, 9);
    changed.status = SessionStatus::Changed;
    for mode in [Mode::Daily, Mode::PerSession] {
        let expected = expected_registers(
            &[cancelled, withdrawn, empty, taught, changed],
            |_| mode,
            &[],
            &rules("Africa/Algiers"),
        );
        assert_eq!(
            expected.iter().map(|e| e.session_id).collect::<Vec<_>>(),
            vec![id(4), id(5)],
            "{mode:?}"
        );
    }
}

#[test]
fn attendance_cancelling_the_anchor_moves_it_to_the_next_session_until_a_row_exists() {
    let d = day(2026, 11, 29);
    let mut first = session(1, 1, d, 8, 9);
    let second = session(2, 1, d, 10, 11);
    // Nothing stored yet: cancelling the first session moves the anchor.
    first.status = SessionStatus::Cancelled;
    let moved = expected_registers(
        &[first, second],
        |_| Mode::Daily,
        &[],
        &rules("Africa/Algiers"),
    );
    assert_eq!(
        moved.iter().map(|e| e.session_id).collect::<Vec<_>>(),
        vec![id(2)]
    );
    // A register row exists on the second session: it stays the anchor even though an earlier session is back.
    first.status = SessionStatus::Scheduled;
    let row = ExistingRegister {
        session_id: id(2),
        group_id: id(1),
        date: d,
        scope: Scope::Day,
        due_at: utc(2026, 11, 29, 9, 0),
    };
    let kept = expected_registers(
        &[first, second],
        |_| Mode::Daily,
        &[row],
        &rules("Africa/Algiers"),
    );
    assert_eq!(
        kept.iter().map(|e| e.session_id).collect::<Vec<_>>(),
        vec![id(2)]
    );
}

#[test]
fn attendance_a_register_row_keeps_its_stamped_due_time_whatever_the_settings_say_now() {
    let d = day(2026, 11, 29);
    let stamped = utc(2026, 11, 29, 7, 0);
    let row = ExistingRegister {
        session_id: id(1),
        group_id: id(1),
        date: d,
        scope: Scope::Day,
        due_at: stamped,
    };
    let late_cutoff = DueRules {
        daily_cutoff: time(14, 0),
        ..rules("Africa/Algiers")
    };
    let expected = expected_registers(
        &[session(1, 1, d, 8, 9)],
        |_| Mode::Daily,
        &[row],
        &late_cutoff,
    );
    assert_eq!(expected[0].due_at, stamped);
    // Without a row, the current settings are used.
    let fresh = expected_registers(
        &[session(1, 1, d, 8, 9)],
        |_| Mode::Daily,
        &[],
        &late_cutoff,
    );
    assert_eq!(fresh[0].due_at, utc(2026, 11, 29, 13, 0));
}

#[test]
fn attendance_a_mode_change_applies_from_its_date_and_leaves_the_past_alone() {
    let before = day(2026, 11, 29);
    let after = day(2026, 12, 2);
    let sessions = [
        session(1, 1, before, 8, 9),
        session(2, 1, before, 10, 11),
        session(3, 1, after, 8, 9),
        session(4, 1, after, 10, 11),
    ];
    let mode_on = |d: NaiveDate| {
        if d < day(2026, 12, 1) {
            Mode::Daily
        } else {
            Mode::PerSession
        }
    };
    let expected = expected_registers(&sessions, mode_on, &[], &rules("Africa/Algiers"));
    assert_eq!(
        expected
            .iter()
            .map(|e| (e.session_id, e.scope))
            .collect::<Vec<_>>(),
        vec![
            (id(1), Scope::Day),
            (id(3), Scope::Session),
            (id(4), Scope::Session),
        ]
    );
}

#[test]
fn attendance_due_times_follow_a_daylight_saving_change() {
    // Europe/Paris goes forward on Sunday 2027-03-28 at 02:00. The same wall-clock time is one hour
    // earlier in UTC afterwards.
    let rules = rules("Europe/Paris");
    assert_eq!(
        daily_due_at(day(2027, 3, 27), &rules),
        utc(2027, 3, 27, 9, 0)
    );
    assert_eq!(
        daily_due_at(day(2027, 3, 29), &rules),
        utc(2027, 3, 29, 8, 0)
    );
    assert_eq!(
        session_due_at(day(2027, 3, 27), time(9, 0), &rules),
        utc(2027, 3, 27, 8, 15)
    );
    assert_eq!(
        session_due_at(day(2027, 3, 29), time(9, 0), &rules),
        utc(2027, 3, 29, 7, 15)
    );
    // The hour that does not exist (02:30 on the change day) is read as 03:30, after the change.
    let skipped = DueRules {
        daily_cutoff: time(2, 30),
        ..rules
    };
    assert_eq!(
        daily_due_at(day(2027, 3, 28), &skipped),
        utc(2027, 3, 28, 1, 30)
    );
    // And the day clocks go back (2026-10-25): 10:00 is UTC+1 again.
    assert_eq!(
        daily_due_at(day(2026, 10, 25), &rules),
        utc(2026, 10, 25, 9, 0)
    );
    assert_eq!(
        daily_due_at(day(2026, 10, 24), &rules),
        utc(2026, 10, 24, 8, 0)
    );
    // The grace is absolute minutes: a session ending 23:50 with a 15-minute grace crosses midnight.
    assert_eq!(
        session_due_at(day(2026, 11, 29), time(23, 50), &rules),
        utc(2026, 11, 29, 23, 5)
    );
}

#[test]
fn attendance_outstanding_and_on_time_compare_with_the_stamped_due_time() {
    let due = utc(2026, 11, 29, 9, 0);
    assert!(
        !is_outstanding(due, false, utc(2026, 11, 29, 9, 0)),
        "due at 09:00 is still on time at 09:00"
    );
    assert!(is_outstanding(due, false, utc(2026, 11, 29, 9, 1)));
    assert!(
        !is_outstanding(due, true, utc(2026, 11, 30, 9, 0)),
        "a submitted register is never outstanding"
    );
    assert!(on_time(utc(2026, 11, 29, 9, 0), due));
    assert!(!on_time(utc(2026, 11, 29, 9, 1), due));
}

// --- the correction window ------------------------------------------------------------------------------

/// Sidr's calendar: Friday and Saturday are the weekend.
fn sidr_teaching(d: NaiveDate) -> bool {
    !matches!(d.weekday(), Weekday::Fri | Weekday::Sat)
}

#[test]
fn attendance_the_window_counts_teaching_days_and_skips_the_weekend() {
    let algiers: Tz = "Africa/Algiers".parse().unwrap();
    let thursday = day(2026, 11, 26);
    assert_eq!(thursday.weekday(), Weekday::Thu);
    // Window 1: the end of the next teaching day, Sunday, which is midnight (UTC+1) after it: 23:00Z Sunday.
    assert_eq!(
        correction_window_end(thursday, 1, algiers, sidr_teaching),
        Some(utc(2026, 11, 29, 23, 0))
    );
    // Window 0 closes at the end of the session's own date.
    assert_eq!(
        correction_window_end(thursday, 0, algiers, sidr_teaching),
        Some(utc(2026, 11, 26, 23, 0))
    );
    // Window 3: Sunday, Monday, Tuesday.
    assert_eq!(
        correction_window_end(thursday, 3, algiers, sidr_teaching),
        Some(utc(2026, 12, 1, 23, 0))
    );
    // A Sunday session with window 1 closes at the end of Monday.
    assert_eq!(
        correction_window_end(day(2026, 11, 29), 1, algiers, sidr_teaching),
        Some(utc(2026, 11, 30, 23, 0))
    );
}

#[test]
fn attendance_the_window_skips_a_closure_and_a_nour_weekend() {
    let paris: Tz = "Europe/Paris".parse().unwrap();
    let nour_teaching = |d: NaiveDate| !matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
    let friday = day(2026, 11, 27);
    // Friday + 1 teaching day is Monday; midnight after it in Paris (UTC+1) is 23:00Z Monday.
    assert_eq!(
        correction_window_end(friday, 1, paris, nour_teaching),
        Some(utc(2026, 11, 30, 23, 0))
    );
    // Monday 30 November is closed: the next teaching day is Tuesday.
    let closed = |d: NaiveDate| nour_teaching(d) && d != day(2026, 11, 30);
    assert_eq!(
        correction_window_end(friday, 1, paris, closed),
        Some(utc(2026, 12, 1, 23, 0))
    );
    // Across the daylight-saving change the end is still local midnight: Friday 26 March 2027, window 1.
    assert_eq!(
        correction_window_end(day(2027, 3, 26), 1, paris, nour_teaching),
        Some(utc(2027, 3, 29, 22, 0))
    );
}

#[test]
fn attendance_a_calendar_with_no_teaching_day_has_a_closed_window() {
    let algiers: Tz = "Africa/Algiers".parse().unwrap();
    assert_eq!(
        correction_window_end(day(2026, 11, 26), 1, algiers, |_| false),
        None
    );
    assert_eq!(
        check_correction_time(None, utc(2026, 11, 26, 8, 0), utc(2026, 11, 26, 8, 0)),
        WindowCheck::Closed
    );
}

#[test]
fn attendance_an_offline_correction_is_judged_at_the_earlier_time_with_a_three_day_grace() {
    let end = Some(utc(2026, 11, 29, 23, 0));
    // Made and received inside the window.
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 29, 8, 0), utc(2026, 11, 29, 8, 5)),
        WindowCheck::Open
    );
    // Made inside the window offline, received two days after it closed: accepted (grace).
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 29, 20, 0), utc(2026, 12, 1, 20, 0)),
        WindowCheck::Open
    );
    // Received more than three days after the close: refused.
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 29, 20, 0), utc(2026, 12, 3, 0, 0)),
        WindowCheck::Closed
    );
    // Made offline inside the window and received the day after it closed: the device time counts.
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 29, 10, 0), utc(2026, 11, 30, 10, 0)),
        WindowCheck::Open
    );
    // Made and received after the close: refused.
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 30, 10, 0), utc(2026, 11, 30, 10, 0)),
        WindowCheck::Closed
    );
    // A fast device clock cannot win against the server: the earlier of the two counts, so a claim of a
    // later time changes nothing, and a late arrival is judged at its real arrival.
    assert_eq!(
        check_correction_time(end, utc(2026, 12, 5, 0, 0), utc(2026, 11, 29, 22, 0)),
        WindowCheck::Open
    );
    assert_eq!(
        check_correction_time(end, utc(2026, 11, 29, 8, 0), utc(2026, 12, 9, 22, 0)),
        WindowCheck::Closed
    );
}

// --- marks, the effective mark and the state of a register ----------------------------------------------

#[test]
fn attendance_the_effective_mark_is_the_latest_correction_else_the_submitted_mark() {
    assert_eq!(effective_mark(Mark::Absent, &[]), Mark::Absent);
    let corrections = [
        Correction {
            seq: 2,
            to_mark: Mark::Present,
        },
        Correction {
            seq: 1,
            to_mark: Mark::Excused,
        },
    ];
    assert_eq!(
        effective_mark(Mark::Absent, &corrections),
        Mark::Present,
        "the highest sequence wins, in any order"
    );
    assert_eq!(
        effective_mark(Mark::Absent, &corrections[1..]),
        Mark::Excused
    );
}

#[test]
fn attendance_only_a_submitted_register_of_a_session_that_counts_produces_an_absence() {
    assert!(counts_as_absence(
        RegisterStatus::Submitted,
        true,
        Mark::Absent
    ));
    assert!(
        !counts_as_absence(RegisterStatus::InProgress, true, Mark::Absent),
        "an unsubmitted register is no absence"
    );
    assert!(
        !counts_as_absence(RegisterStatus::Submitted, false, Mark::Absent),
        "a cancelled session is no absence"
    );
    assert!(!counts_as_absence(
        RegisterStatus::Submitted,
        true,
        Mark::Excused
    ));
    assert!(!counts_as_absence(
        RegisterStatus::Submitted,
        true,
        Mark::Late
    ));
}

#[test]
fn attendance_a_register_is_untouched_in_progress_or_submitted() {
    assert_eq!(register_state(None, 0), RegisterState::Untouched);
    assert_eq!(
        register_state(Some(RegisterStatus::InProgress), 0),
        RegisterState::Untouched,
        "a row with no mark is untouched"
    );
    assert_eq!(
        register_state(Some(RegisterStatus::InProgress), 3),
        RegisterState::InProgress
    );
    assert_eq!(
        register_state(Some(RegisterStatus::Submitted), 25),
        RegisterState::Submitted
    );
    for state in [
        RegisterState::Untouched,
        RegisterState::InProgress,
        RegisterState::Submitted,
    ] {
        assert!(state.message_key().starts_with("register-status-"));
    }
}

#[test]
fn attendance_marks_round_trip_their_database_values() {
    for mark in Mark::ALL {
        assert_eq!(Mark::parse(mark.as_str()), Some(mark));
        assert_eq!(mark.message_key(), format!("mark-{}", mark.as_str()));
    }
    assert_eq!(Mark::parse("Present"), None);
    assert_eq!(Mark::parse("unmarked"), None);
}

#[test]
fn attendance_a_school_may_reword_the_four_marks_and_nothing_else() {
    let standard = MarkLabels::standard();
    assert_eq!(standard.label(Mark::Late), Label::Standard("mark-late"));
    let custom = MarkLabels::from_pairs([("present", "  حاضر  "), ("late", "تأخر")]).unwrap();
    assert_eq!(
        custom.label(Mark::Present),
        Label::Custom("حاضر"),
        "trimmed"
    );
    assert_eq!(custom.label(Mark::Absent), Label::Standard("mark-absent"));
    assert_eq!(
        custom.custom(),
        vec![(Mark::Present, "حاضر"), (Mark::Late, "تأخر")]
    );
    assert_eq!(
        MarkLabels::from_pairs([("holiday", "عطلة")]),
        Err(LabelError::UnknownKey("holiday".into()))
    );
    assert_eq!(
        MarkLabels::from_pairs([("absent", "   ")]),
        Err(LabelError::Blank(Mark::Absent))
    );
    assert_eq!(
        MarkLabels::from_pairs([("absent", "ا".repeat(25).as_str())]),
        Err(LabelError::TooLong(Mark::Absent))
    );
    assert!(
        MarkLabels::from_pairs([("absent", "ا".repeat(24).as_str())]).is_ok(),
        "24 characters is the limit, counted as characters"
    );
}

#[test]
fn attendance_settings_start_with_the_pilot_defaults_and_stay_within_their_bounds() {
    let defaults = AttendanceSettings::defaults();
    assert_eq!(defaults.correction_window_teaching_days, 1);
    assert_eq!(defaults.daily_cutoff_time, time(10, 0));
    assert_eq!(defaults.session_grace_minutes, 15);
    assert_eq!(defaults.excuse_conversion_roles, vec![Role::Administrator]);
    assert_eq!(defaults.validate(), Ok(()));
    let mut s = defaults.clone();
    s.correction_window_teaching_days = 6;
    assert_eq!(s.validate(), Err(SettingsError::Window));
    s.correction_window_teaching_days = 5;
    s.session_grace_minutes = 241;
    assert_eq!(s.validate(), Err(SettingsError::Grace));
    s.session_grace_minutes = 240;
    s.excuse_conversion_roles = vec![Role::Teacher, Role::Guardian];
    assert_eq!(s.validate(), Err(SettingsError::ExcuseRole(Role::Guardian)));
    s.excuse_conversion_roles = vec![Role::Teacher];
    assert_eq!(s.validate(), Ok(()));
}

#[test]
fn attendance_the_director_may_always_convert_an_absence_to_excused_and_others_only_when_listed() {
    let mut s = AttendanceSettings::defaults();
    assert!(s.may_convert_to_excused(Role::Director));
    assert!(s.may_convert_to_excused(Role::Administrator));
    assert!(!s.may_convert_to_excused(Role::Teacher));
    s.excuse_conversion_roles.clear();
    assert!(
        s.may_convert_to_excused(Role::Director),
        "the director is always allowed (FR-025)"
    );
    assert!(!s.may_convert_to_excused(Role::Administrator));
    assert!(!s.may_convert_to_excused(Role::Guardian));
}
