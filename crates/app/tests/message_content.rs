//! 050 SC-001: every line and detail row of `contracts/content.md`, rendered from fixed facts.

use app::inbox::message::{Facts, Kind, Kind as K, Person, Sender, Variant, Variant as V, render};
use app::render::SchoolFormat;
use arabic::{DigitSystem, MonthNames};
use chrono::{NaiveDate, NaiveTime};
use i18n::{Lang, Translator};
use std::collections::{BTreeMap, BTreeSet};

const CONTENT: &str = include_str!("../../../specs/050-email-notifications/contracts/content.md");

fn day(d: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(2027, 1, d)
}
fn at(h: u32, m: u32) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(h, m, 0)
}
fn text(s: &str) -> Option<String> {
    Some(s.into())
}
fn person(first: &str, female: bool) -> Option<Person> {
    let full = if first == "سلمى" { "سلمى بن علي".into() } else { first.into() };
    Some(Person { first: first.into(), full, female })
}
const TODAY: u32 = 11;

struct Expected {
    lines: BTreeMap<(u32, String), String>,
    details: BTreeMap<u32, String>,
}

fn expected() -> Expected {
    let (mut lines, mut details) = (BTreeMap::new(), BTreeMap::new());
    let mut row = 0;
    for line in CONTENT.lines() {
        if let Some(rest) = line.strip_prefix("### ") {
            let number: String = rest.trim_start_matches("Row ").chars().take_while(char::is_ascii_digit).collect();
            row = number.parse().expect("row number");
        } else if let Some(rest) = line.strip_prefix("- approved") {
            let (label, text) = rest.split_once(": ").expect("approved line");
            // Detail labels and statuses are not lines.
            if !label.contains("detail labels") && !label.contains("status") {
                lines.insert((row, label.trim_start_matches(", ").to_string()), text.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("- details: ") {
            details.insert(row, rest.to_string());
        }
    }
    Expected { lines, details }
}

/// (row, label in content.md, kind, facts).
fn cases() -> Vec<(u32, &'static str, Kind, Facts)> {
    let salma = || Facts { child: person("سلمى", true), ..Facts::default() };
    let adam = || Facts { child: person("آدم", false), ..Facts::default() };
    let maryam = || person("مريم", true);
    let youssef = || person("يوسف", false);
    let with = |f: Facts, variant: Variant| Facts { variant, ..f };
    let mut out: Vec<(u32, &'static str, Kind, Facts)> = Vec::new();
    let mut add = |row, label, kind, facts| out.push((row, label, kind, facts));

    let urgent = Facts { date: day(TODAY), start: at(10, 40), place: text("مكتب الإدارة"), ..salma() };
    add(1, "", K::UrgentRequest, urgent.clone());
    add(1, "reminder", K::UrgentRequest, with(urgent, V::Reminded));
    add(2, "", K::UrgentCancelled, Facts { date: day(TODAY), start: at(11, 5), ..salma() });

    let office = |title: Option<&str>| Facts { title: title.map(Into::into), sender: Some(Sender::Office), ..Facts::default() };
    let closing = office(Some("إغلاق المدرسة غدًا"));
    add(3, "", K::UrgentNotice, closing.clone());
    add(3, "correction", K::UrgentNotice, with(closing.clone(), V::Corrected));
    add(3, "reminder", K::UrgentNotice, with(closing, V::Reminded));
    add(3, "no title", K::UrgentNotice, office(None));
    add(3, "no title, correction", K::UrgentNotice, with(office(None), V::Corrected));
    add(3, "no title, reminder", K::UrgentNotice, with(office(None), V::Reminded));

    let trip = text("الرحلة إلى المكتبة");
    let moved = Facts { variant: V::Changed, name: trip.clone(), date: day(16), start: at(9, 0), old_date: day(9), old_start: at(9, 0), ..salma() };
    add(4, "", K::ActivityChange, moved);
    add(4, "cancelled", K::ActivityChange, Facts { variant: V::Cancelled, name: trip.clone(), date: day(9), ..salma() });

    let meeting = office(Some("اجتماع أولياء الأمور"));
    add(5, "", K::Notice, meeting.clone());
    add(5, "correction", K::Notice, with(meeting.clone(), V::Corrected));
    add(5, "reminder", K::Notice, with(meeting, V::Reminded));
    add(5, "no title", K::Notice, office(None));
    add(5, "no title, correction", K::Notice, with(office(None), V::Corrected));
    add(5, "no title, reminder", K::Notice, with(office(None), V::Reminded));

    let request = Facts { date: day(14), place: text("مكتب الإدارة"), ..salma() };
    add(6, "", K::Request, request.clone());
    add(6, "reminder", K::Request, with(request, V::Reminded));

    let extra = Facts { group: text("فوج الهدى"), date: day(13), start: at(16, 0), end: at(17, 0), room: text("القاعة 2"), ..salma() };
    add(7, "", K::ExtraFamily, extra.clone());
    add(7, "changed", K::ExtraFamily, Facts { variant: V::Changed, date: day(14), ..extra.clone() });
    add(7, "cancelled", K::ExtraFamily, with(extra, V::Cancelled));

    let session = Facts { variant: V::Cancelled, group: text("فوج الهدى"), date: day(TODAY), start: at(16, 0), end: at(17, 0), ..salma() };
    add(8, "", K::SessionFamily, session.clone());
    add(8, "restored", K::SessionFamily, with(session, V::Restored));

    let outing = Facts { name: trip.clone(), date: day(9), start: at(9, 0), end: at(12, 0), ..salma() };
    add(9, "", K::Invitation, outing.clone());
    add(9, "reminder", K::Invitation, with(outing.clone(), V::Reminded));
    let supervise = Facts { child: None, ..outing };
    add(10, "", K::Supervisor, supervise.clone());
    add(10, "changed, for supervisors", K::Supervisor, Facts { variant: V::Changed, date: day(16), ..supervise.clone() });
    add(10, "cancelled, for supervisors", K::Supervisor, with(supervise, V::Cancelled));

    let late = Facts { group: text("فوج الهدى"), date: day(TODAY), start: at(8, 0), ..salma() };
    add(11, "", K::Attendance, late.clone());
    add(11, "absence", K::Attendance, with(late, V::Absent));
    add(12, "", K::Arrival, Facts { date: day(TODAY), start: at(7, 52), ..salma() });
    add(12, "male form", K::Arrival, Facts { date: day(TODAY), start: at(7, 52), ..adam() });
    add(13, "", K::Progress, Facts { teacher: maryam(), news: text("استظهار، وتكليف للمراجعة"), ..salma() });

    let note = Facts { teacher: maryam(), date: day(TODAY), ack_wanted: true, ..salma() };
    add(14, "", K::Note, note.clone());
    // content.md lists the note's correction and reminder under row 15.
    add(15, "correction", K::Note, with(note.clone(), V::Corrected));
    add(15, "reminder", K::Note, with(note, V::Reminded));
    add(15, "", K::NoteAnswer, Facts { teacher: maryam(), ..salma() });
    add(15, "male form", K::NoteAnswer, Facts { teacher: youssef(), ..adam() });

    add(16, "", K::ThreadReply, office(Some("طلب شهادة مدرسية")));
    add(16, "no title", K::ThreadReply, office(None));
    add(17, "", K::Conversation, Facts { name: text("فوج الهدى"), teacher: maryam(), ..Facts::default() });
    let decided = |v, title: &str| Facts { variant: v, title: text(title), ..Facts::default() };
    add(18, "", K::Decision, decided(V::Adopted, "توقيت خروج المساء"));
    add(18, "deferred", K::Decision, decided(V::Deferred, "توقيت خروج المساء"));

    let cover = Facts {
        group: text("فوج الهدى"), date: day(TODAY + 1), start: at(16, 0), end: at(17, 0), room: text("القاعة 2"),
        substitute: youssef(), teacher: maryam(), ..Facts::default()
    };
    add(19, "", K::Cover, cover.clone());
    add(19, "changed", K::Cover, with(cover.clone(), V::Changed));
    add(19, "cancelled", K::Cover, with(cover, V::Cancelled));
    let absence = Facts { date: day(13), ..Facts::default() };
    add(20, "", K::Absence, absence.clone());
    add(20, "withdrawn", K::Absence, with(absence, V::Withdrawn));
    let mine = Facts { variant: V::Cancelled, group: text("فوج الهدى"), date: day(TODAY), start: at(16, 0), end: at(17, 0), ..Facts::default() };
    add(21, "", K::OfficeSession, mine.clone());
    add(21, "restored", K::OfficeSession, with(mine.clone(), V::Restored));
    add(22, "", K::Register, Facts { group: text("فوج الهدى"), date: day(TODAY), start: at(8, 0), ..Facts::default() });
    let added = Facts { variant: V::Published, date: day(13), room: text("القاعة 2"), ..mine.clone() };
    add(23, "", K::ExtraTeacher, added.clone());
    add(23, "changed", K::ExtraTeacher, Facts { variant: V::Changed, date: day(14), ..added.clone() });
    add(23, "cancelled", K::ExtraTeacher, with(added, V::Cancelled));
    let replied = Facts { sender: Some(Sender::Guardian), ..salma() };
    add(24, "", K::NoteReply, replied.clone());
    add(24, "direction replies", K::NoteReply, Facts { variant: V::Direction, sender: Some(Sender::Office), ..replied });

    let timetable = office(Some("تغيير مواقيت الغد"));
    let staff = office(Some("اجتماع الأساتذة"));
    for row in [25, 37] {
        add(row, "", K::UrgentStaffNotice, timetable.clone());
        add(row, "no title", K::UrgentStaffNotice, office(None));
    }
    for row in [26, 38] {
        add(row, "", K::StaffNotice, staff.clone());
        add(row, "no title", K::StaffNotice, office(None));
    }
    let guardian = |title: Option<&str>| Facts { title: title.map(Into::into), sender: Some(Sender::Guardian), ..Facts::default() };
    add(27, "", K::ThreadReply, guardian(Some("مواعيد المراجعة")));
    add(27, "no title", K::ThreadReply, guardian(None));
    for row in [28, 39] {
        add(row, "", K::Conversation, Facts { name: text("الأساتذة"), teacher: youssef(), ..Facts::default() });
    }
    add(29, "", K::Decision, decided(V::Deferred, "تجهيز القاعة 2"));
    add(29, "adopted", K::Decision, decided(V::Adopted, "تجهيز القاعة 2"));

    let reported = |count, teacher| Facts { teacher, date: day(13), count: Some(count), ..Facts::default() };
    add(30, "", K::AbsenceReported, reported(2, maryam()));
    add(30, "male form", K::AbsenceReported, reported(2, youssef()));
    for (label, count) in [("count 0", 0), ("count 1", 1), ("count 3–10", 3), ("count 11–99", 11), ("count 100+", 100)] {
        add(30, label, K::AbsenceReported, reported(count, maryam()));
    }
    let cancelled = Facts { variant: V::Published, teacher: youssef(), ..mine };
    add(31, "", K::TeacherCancel, cancelled.clone());
    add(31, "female form", K::TeacherCancel, Facts { teacher: maryam(), ..cancelled });
    let escalated = Facts { start: at(10, 40), ..salma() };
    add(32, "", K::Escalation, escalated.clone());
    add(32, "guardian asks for a call", K::Escalation, with(escalated, V::Call));
    let by = |teacher, variant, date| Facts { variant, teacher, date, group: text("فوج الهدى"), start: at(16, 0), end: at(17, 0), ..Facts::default() };
    add(33, "", K::ExtraDirection, by(maryam(), V::Published, day(13)));
    add(33, "edited", K::ExtraDirection, by(maryam(), V::Changed, day(14)));
    add(33, "cancelled", K::ExtraDirection, by(maryam(), V::Cancelled, day(13)));
    add(33, "male form", K::ExtraDirection, by(youssef(), V::Published, day(13)));
    add(33, "male form, edited", K::ExtraDirection, by(youssef(), V::Changed, day(14)));
    add(33, "male form, cancelled", K::ExtraDirection, by(youssef(), V::Cancelled, day(13)));
    add(34, "", K::NoteDirection, Facts { teacher: maryam(), ..salma() });
    add(34, "male form", K::NoteDirection, Facts { teacher: youssef(), ..adam() });
    add(34, "family reply", K::NoteDirection, Facts { variant: V::FamilyReply, ..salma() });
    let new = |count| Facts { count: Some(count), ..Facts::default() };
    add(35, "", K::NewSuggestion, new(2));
    for (label, count) in [("count 1", 1), ("count 3–10", 3), ("count 11–99", 11), ("count 100+", 100)] {
        add(35, label, K::NewSuggestion, new(count));
    }
    let enquiry = guardian(Some("طلب شهادة مدرسية"));
    add(36, "", K::Enquiry, enquiry.clone());
    add(36, "assigned to you", K::Enquiry, with(enquiry, V::Assigned));
    add(36, "no title", K::Enquiry, guardian(None));
    add(36, "no title, assigned to you", K::Enquiry, with(guardian(None), V::Assigned));
    out
}

fn format(lang: Lang) -> (Translator, SchoolFormat) {
    let tr = Translator::new(lang, DigitSystem::Latn);
    (tr, SchoolFormat::console(tr).with_months(MonthNames::Egyptian))
}

#[test]
fn every_approved_line_and_detail_row_is_what_is_rendered() {
    let expected = expected();
    let (tr, fmt) = format(Lang::Ar);
    let mut seen = BTreeSet::new();
    let mut wrong = Vec::new();
    for (row, label, kind, facts) in cases() {
        let key = (row, label.to_string());
        let want = expected.lines.get(&key).unwrap_or_else(|| panic!("content.md has no row {row} «{label}»"));
        seen.insert(key);
        let Some(message) = render(kind, &facts, tr, &fmt, day(TODAY).unwrap()) else {
            wrong.push(format!("{row} «{label}»: nothing rendered"));
            continue;
        };
        if &message.line != want {
            wrong.push(format!("{row} «{label}»:\n  {}\n  {want}", message.line));
        }
        if label.is_empty() {
            if let Some(want) = expected.details.get(&row) {
                let got = message.details.iter().map(|(l, v)| format!("{l} = {v}")).collect::<Vec<_>>().join(" · ");
                // The contract writes the hours without the direction marks of 009 FR-037.
                let got = got.replace(['\u{2066}', '\u{200e}', '\u{2069}'], "");
                if &got != want {
                    wrong.push(format!("{row} details:\n  {got}\n  {want}"));
                }
            }
        }
    }
    let missing: Vec<_> = expected.lines.keys().filter(|k| !seen.contains(k)).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(missing.is_empty(), "lines without a case: {missing:?}");
}

#[test]
fn french_and_english_have_every_line() {
    for lang in [Lang::Fr, Lang::En] {
        let (tr, fmt) = format(lang);
        for (row, label, kind, facts) in cases() {
            let message = render(kind, &facts, tr, &fmt, day(TODAY).unwrap());
            assert!(message.is_some(), "{lang:?} {row} «{label}»");
        }
    }
}

#[test]
fn a_missing_fact_gives_no_line_rather_than_an_empty_slot() {
    let (tr, fmt) = format(Lang::Ar);
    assert_eq!(render(K::Arrival, &Facts::default(), tr, &fmt, day(TODAY).unwrap()), None);
}

/// content.md «Row 11, male form, status»: متأخّر (غائب).
#[test]
fn a_boy_s_status_is_masculine() {
    let (tr, fmt) = format(Lang::Ar);
    for (variant, status) in [(V::Published, "متأخّر"), (V::Absent, "غائب")] {
        let facts = Facts { variant, child: person("آدم", false), group: text("فوج الهدى"), date: day(TODAY), start: at(8, 0), ..Facts::default() };
        let message = render(K::Attendance, &facts, tr, &fmt, day(TODAY).unwrap()).unwrap();
        assert_eq!(message.details.last().unwrap().1, status);
    }
}

#[test]
fn a_long_title_is_cut_in_the_line_and_whole_in_the_details() {
    let (tr, fmt) = format(Lang::Ar);
    let title = "ع".repeat(120);
    let facts = Facts { title: Some(title.clone()), sender: Some(Sender::Office), ..Facts::default() };
    let message = render(K::Notice, &facts, tr, &fmt, day(TODAY).unwrap()).unwrap();
    assert_eq!(message.line, format!("إعلان جديد: {}…", "ع".repeat(60)));
    assert_eq!(message.details[0].1, title);
}
