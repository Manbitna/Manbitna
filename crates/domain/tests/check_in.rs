//! Self check-in codes (feature 020 T006; research R1, R2, R4). The vectors in `fixtures/check_in_vectors.json`
//! are shared with the app's key derivation test and the Android and iPhone generators.

use chrono::{DateTime, Duration, NaiveDate, TimeZone, Utc};
use domain::attendance::check_in::{
    Code, CodeKind, MAC_BYTES, Outcome, check_time, format_code, grace_ends_at, mac_input, parse_code, phone_key_input,
    print_key_input, scan_open, scoped_scan, step_of, step_start, window, ScopedScan, ScopedScanInput,
};
use uuid::Uuid;

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/check_in_vectors.json")).unwrap()
}

fn uuid_at(v: &serde_json::Value, key: &str) -> Uuid {
    v[key].as_str().unwrap().parse().unwrap()
}

fn at(seconds: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(seconds, 0).unwrap()
}

#[test]
fn the_vector_codes_read_back_to_their_parts_and_print_the_same_text() {
    let v = vectors();
    let (session, teacher) = (uuid_at(&v, "session"), uuid_at(&v, "teacher"));
    for p in v["phone"].as_array().unwrap() {
        let text = p["code"].as_str().unwrap();
        let code = parse_code(text).expect("a phone code");
        assert_eq!((code.kind, code.session, code.teacher), (CodeKind::Phone, session, Some(teacher)));
        assert_eq!(code.step, p["step"].as_i64());
        assert_eq!(step_of(at(p["unix_seconds"].as_i64().unwrap())), p["step"].as_i64().unwrap());
        assert_eq!(format_code(&code), text);
    }
    let text = v["print"]["code"].as_str().unwrap();
    let code = parse_code(text).expect("a printed code");
    assert_eq!((code.kind, code.session, code.teacher, code.step), (CodeKind::Print, session, None, None));
    assert_eq!(format_code(&code), text);
}

#[test]
fn anything_else_is_not_a_code() {
    let v = vectors();
    let good = v["phone"][0]["code"].as_str().unwrap();
    for bad in [
        "",
        "MB1.T",
        "MB2.P.AZMAAAAAcACAAAAAAAoAAQ.W0l4SBu_dCtuUA",
        "MB1.P.AZMAAAAAcACAAAAAAAoA.W0l4SBu_dCtuUA",
        "MB1.P.AZMAAAAAcACAAAAAAAoAAQ.W0l4SBu_dCtu",
        &good.replace(".178000000.", ".-178000000."),
        &good.replace(".178000000.", ".+178000000."),
        &good.replace(".178000000.", ".x."),
        &format!("{good}.extra"),
        "https://example.invalid/MB1.P.AZMAAAAAcACAAAAAAAoAAQ.W0l4SBu_dCtuUA",
    ] {
        assert_eq!(parse_code(bad), None, "{bad}");
    }
}

#[test]
fn the_hashed_inputs_have_fixed_bytes() {
    let (school, session, teacher) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
    let phone = phone_key_input(school, session, teacher);
    assert_eq!(&phone[..5], b"phone");
    assert_eq!(phone.len(), 5 + 48);
    assert_eq!(print_key_input(school, session).len(), 5 + 32);
    let mac = mac_input(CodeKind::Phone, session, Some(258));
    assert_eq!(&mac[mac.len() - 8..], &[0, 0, 0, 0, 0, 0, 1, 2]);
    assert_eq!(mac_input(CodeKind::Print, session, None).len(), 5 + 16);
    assert_ne!(phone_key_input(school, session, teacher), phone_key_input(school, session, Uuid::from_u128(4)));
}

#[test]
fn the_window_opens_before_the_start_and_closes_at_the_end_or_the_submission() {
    let (start, end) = (at(10_000), at(13_600));
    assert_eq!(window(start, end, 15, None, false), Some((at(10_000 - 900), end)));
    assert_eq!(window(start, end, 0, Some(at(11_000)), false), Some((start, at(11_000))));
    assert_eq!(window(start, end, 15, Some(at(20_000)), false), Some((at(9_100), end)));
    assert_eq!(window(start, end, 15, None, true), None);
}

#[test]
fn the_grace_ends_at_the_schools_midnight() {
    let algiers = "Africa/Algiers".parse().unwrap();
    let end = grace_ends_at(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(), algiers).unwrap();
    assert_eq!(end, Utc.with_ymd_and_hms(2026, 12, 10, 23, 0, 0).unwrap());
}

fn phone(step: i64) -> Code {
    Code { kind: CodeKind::Phone, session: Uuid::nil(), teacher: Some(Uuid::nil()), step: Some(step), mac: [0; MAC_BYTES] }
}

#[test]
fn freshness_refuses_forwarded_late_and_future_scans_and_keeps_honest_offline_ones() {
    let w = Some((at(1_000), at(5_000)));
    let grace = at(80_000);
    let code = phone(200); // shown at 2000
    // Online, a few seconds after the code was shown.
    assert_eq!(check_time(&code, w, false, at(2_005), at(2_006), grace), Ok(()));
    // Offline, scanned on time and sent hours later, before the grace.
    assert_eq!(check_time(&code, w, false, at(2_005), at(40_000), grace), Ok(()));
    // A forwarded photo scanned two minutes later.
    assert_eq!(check_time(&code, w, false, at(2_120), at(2_121), grace), Err(Outcome::Expired));
    // Stamped in the future.
    assert_eq!(check_time(&code, w, false, at(2_005), at(1_900), grace), Err(Outcome::Invalid));
    // After the grace.
    assert_eq!(check_time(&code, w, false, at(2_005), at(80_001), grace), Err(Outcome::Expired));
    // A code shown before the window opens or after it closes.
    assert_eq!(check_time(&phone(90), w, false, at(905), at(906), grace), Err(Outcome::Expired));
    assert_eq!(check_time(&phone(510), w, false, at(5_105), at(5_106), grace), Err(Outcome::Expired));
    // Cancelled or submitted.
    assert_eq!(check_time(&code, None, false, at(2_005), at(2_006), grace), Err(Outcome::Closed));
    assert_eq!(check_time(&code, w, true, at(2_005), at(2_006), grace), Err(Outcome::Closed));
    assert_eq!(step_start(200), Some(at(2_000)));
}

#[test]
fn a_printed_code_is_judged_by_the_scans_time_only() {
    let print = Code { kind: CodeKind::Print, session: Uuid::nil(), teacher: None, step: None, mac: [0; MAC_BYTES] };
    let w = Some((at(1_000), at(5_000)));
    assert_eq!(check_time(&print, w, false, at(4_999), at(30_000), at(80_000)), Ok(()));
    assert_eq!(check_time(&print, w, false, at(5_001), at(5_002), at(80_000)), Err(Outcome::Expired));
    assert_eq!(check_time(&print, w, false, at(999), at(999) + Duration::seconds(1), at(80_000)), Err(Outcome::Expired));
}

#[test]
fn self_check_in_is_on_by_default_and_the_lead_is_bounded() {
    use domain::attendance::{AttendanceSettings, SettingsError};
    let mut s = AttendanceSettings::defaults();
    assert!(s.self_check_in && s.arrival_notifications);
    assert_eq!(s.check_in_lead_minutes, 15);
    s.check_in_lead_minutes = 60;
    assert_eq!(s.validate(), Ok(()));
    s.check_in_lead_minutes = 61;
    assert_eq!(s.validate(), Err(SettingsError::CheckInLead));
}

#[test]
fn every_scan_is_taken_for_24_hours_after_the_window_closes() {
    let (start, end, due) = (at(10_000), at(13_600), at(13_000));
    let day = 24 * 3600;
    assert!(scan_open(false, start, end, due, 0, at(13_600 + day - 1)));
    assert!(!scan_open(false, start, end, due, 0, at(13_600 + day)));
    let input = |now| ScopedScanInput {
        switch_on: true, cancelled: false, submitted: false, day_scope: false, starts_at: start, ends_at: end,
        due_at: due, lead_minutes: 0, may_mark_by_hand: false, now: at(now),
    };
    assert_eq!(scoped_scan(&input(13_600 + 3600)), ScopedScan::Accepted { alert: false });
    assert_eq!(scoped_scan(&input(13_600 + day)), ScopedScan::Refused);
    let by_hand = ScopedScanInput { may_mark_by_hand: true, ..input(13_600 + day) };
    assert_eq!(scoped_scan(&by_hand), ScopedScan::Accepted { alert: false });
}
