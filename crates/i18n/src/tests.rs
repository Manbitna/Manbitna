use std::collections::BTreeSet;

use fluent_syntax::ast::{CallArguments, Entry, Expression, InlineExpression, Pattern, PatternElement, VariantKey};

use super::*;

fn ar(digits: DigitSystem) -> Translator {
    Translator::new(Lang::Ar, digits)
}

#[test]
fn office_contact_order_messages_are_available_in_each_language() {
    for lang in Lang::ALL {
        let tr = Translator::new(lang, DigitSystem::Latn);
        for key in ["links-order-edit", "links-order-stale", "links-order-current", "links-order-proposed", "links-order-review-current"] {
            assert_ne!(tr.t(key), key, "missing {key} in {}", lang.code());
        }
    }
}

fn count(n: i64) -> String {
    ar(DigitSystem::Latn).t_args("account-sessions-count", &Args::new().num("count", n))
}

#[test]
fn six_arabic_plural_forms() {
    assert_eq!(count(0), "لا توجد جلسات نشطة"); // zero
    assert_eq!(count(1), "جلسة نشطة واحدة"); // one
    assert_eq!(count(2), "جلستان نشطتان"); // two
    assert_eq!(count(3), "3 جلسات نشطة"); // few: 3..10
    assert_eq!(count(10), "10 جلسات نشطة");
    assert_eq!(count(11), "11 جلسة نشطة"); // many: 11..99
    assert_eq!(count(99), "99 جلسة نشطة");
    assert_eq!(count(100), "100 جلسة نشطة"); // other: 100..102
    assert_eq!(count(102), "102 جلسة نشطة");
    // Known upstream limit: intl_pluralrules 7.0.2 tests `3..=10` / `11..=99` against the whole
    // integer instead of `n % 100`, so 103 and 111 select `other` rather than `few` / `many`.
    // Every count in 001 (minutes, seconds, days, attempts, sessions) is below 100.
}

#[test]
fn plural_forms_follow_digit_setting() {
    let t = ar(DigitSystem::Arab);
    assert_eq!(t.t_args("account-sessions-count", &Args::new().num("count", 12)), "١٢ جلسة نشطة");
    assert_eq!(t.t_args("problem-code-attempts-left", &Args::new().num("count", 4)), "بقيت ٤ محاولات.");
    assert_eq!(t.t_args("problem-code-attempts-left", &Args::new().num("count", 2)), "بقيت محاولتان.");
}

#[test]
fn other_languages_use_their_own_plurals() {
    let fr = Translator::new(Lang::Fr, DigitSystem::Latn);
    assert_eq!(fr.t_args("account-sessions-count", &Args::new().num("count", 1)), "1 session active");
    assert_eq!(fr.t_args("account-sessions-count", &Args::new().num("count", 3)), "3 sessions actives");
    let en = Translator::new(Lang::En, DigitSystem::Latn);
    assert_eq!(en.t_args("account-sessions-count", &Args::new().num("count", 1)), "1 active session");
    assert_eq!(en.t_args("account-sessions-count", &Args::new().num("count", 0)), "0 active sessions");
}

#[test]
fn gender_selector() {
    let t = ar(DigitSystem::Latn);
    assert_eq!(t.t_args("role-teacher-gendered", &Args::new().gender(Gender::Female)), "المعلّمة");
    assert_eq!(t.t_args("role-teacher-gendered", &Args::new().gender(Gender::Male)), "المعلّم");
    // `$gender` must be passed; without it the message does not format (falls back to the id).
    assert_eq!(t.t_args("role-student-gendered", &Args::new()), "role-student-gendered");
    assert_eq!(t.t_args("role-student-gendered", &Args::new().gender(Gender::Female)), "الطالبة");
}

#[test]
fn variables_are_not_wrapped_in_isolates() {
    let t = ar(DigitSystem::Latn);
    let s = t.t_args("invitation-intro", &Args::new().str("school", "مدرسة السدر").str("role", "المعلّم"));
    assert_eq!(s, "دعتك مدرسة السدر للانضمام بصفة المعلّم.");
    assert!(!s.contains('\u{2068}'));
}

#[test]
fn lookup_and_fallback() {
    let t = ar(DigitSystem::Latn);
    assert_eq!(t.t("role-teacher"), "المعلّم");
    assert_eq!(t.t("role-guardian"), "وليّ الأمر");
    assert_eq!(Translator::new(Lang::Fr, DigitSystem::Latn).t("role-teacher"), "Enseignant");
    assert_eq!(Translator::new(Lang::En, DigitSystem::Latn).t("role-teacher"), "Teacher");
    // Unknown id: the id itself, never a panic or an empty string.
    assert_eq!(t.t("no-such-message"), "no-such-message");
    // A message needing arguments looked up without them falls back to Arabic, then the id.
    assert_eq!(Translator::new(Lang::Fr, DigitSystem::Latn).t("invitation-intro"), "invitation-intro");
    assert_eq!(super::t("role-teacher", &ar(DigitSystem::Latn)), "المعلّم");
}

#[test]
fn missing_french_message_falls_back_to_arabic() {
    // Simulate a message missing from a non-Arabic catalog: only Arabic answers.
    let c = catalog();
    assert!(c.format_exact(Lang::Fr, "only-in-arabic", None, DigitSystem::Latn).is_none());
    assert_eq!(c.lookup(Lang::Fr, "role-operator", None, DigitSystem::Latn), "Opérateur de la plateforme");
}

#[test]
fn catalogs_parse_without_errors() {
    for lang in Lang::ALL {
        let parsed = fluent_syntax::parser::parse(lang.source());
        assert!(parsed.is_ok(), "{lang:?} has syntax errors: {:?}", parsed.err().map(|(_, e)| e));
    }
}

#[test]
fn every_locale_has_exactly_the_arabic_ids() {
    let source: BTreeSet<_> = Catalog::message_ids(Lang::Ar).into_iter().collect();
    for lang in [Lang::Fr, Lang::En] {
        let ids = Catalog::message_ids(lang);
        let set: BTreeSet<_> = ids.iter().cloned().collect();
        assert_eq!(set.len(), ids.len(), "{lang:?} has duplicate ids");
        assert_eq!(set.difference(&source).collect::<Vec<_>>(), Vec::<&String>::new(), "{lang:?} has ids not in ar");
        assert_eq!(source.difference(&set).collect::<Vec<_>>(), Vec::<&String>::new(), "{lang:?} misses ids from ar");
    }
}

#[test]
fn arabic_has_no_exclamation_marks_and_fr_en_have_none_either() {
    for lang in Lang::ALL {
        for (n, line) in lang.source().lines().enumerate() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            assert!(!line.contains('!') && !line.contains('！'), "{lang:?}:{}: {line}", n + 1);
        }
    }
}

#[test]
fn every_message_without_arguments_or_with_standard_ones_formats() {
    let args = Args::new()
        .num("count", 3)
        .str("school", "مدرسة السدر")
        .str("role", "المعلّم")
        .str("name", "أمينة")
        .str("code", "123456")
        .str("link", "https://example.test/i/x")
        .str("size", "512 KB")
        .str("from", "2026-01-10")
        .str("to", "2026-01-24")
        .str("date", "2026-11-30")
        .str("document", "بطاقة الهوية")
        .num("number", 2)
        // Grants, support access and the operator console (feature 001 US6, US7).
        .str("reason", "سبب")
        .str("operator", "operator@example.test")
        .str("time", "2026-01-10 14:30 UTC")
        .str("purpose", "مساعدة")
        .str("metric", "الرسائل")
        .str("percent", "70")
        // Tuition reminders and the approval limit (006 FR-004, FR-014).
        .str("months", "نوفمبر 2026")
        .str("student", "ريان")
        .str("amount", "8 000.00 د.ج")
        .str("kind", "تخفيض")
        .str("charge", "رسوم نوفمبر")
        // The student directory and the call sheet (feature 002 US2).
        .str("relationship", "الأم")
        .str("q", "أمين")
        // Groups and memberships (feature 003 US3).
        .num("capacity", 10)
        .str("group", "الأولى أ")
        // The spreadsheet import (feature 002 US3).
        .str("file", "roster.csv")
        .num("slot", 1)
        .num("row", 2)
        .num("max", 2000)
        .num("n", 12)
        .num("done", 5)
        .num("total", 12)
        .num("ready", 8)
        .num("review", 3)
        .num("error", 1)
        .num("create", 9)
        .num("skip", 3)
        .num("students", 9)
        .num("guardians", 10)
        // One-off changes and personal timetables (feature 003 US5, US6).
        .str("note", "غياب المعلّم")
        .str("label", "عطلة الشتاء")
        .str("usual", "القاعة ١")
        .num("scheduled", 12)
        .num("changed", 1)
        .num("cancelled", 3)
        .str("room", "القاعة ٣")
        // The weekly timetable (feature 003 US4).
        .str("day", "الأحد")
        .str("teacher", "أمينة")
        .str("when", "2026-12-01 09:30")
        .str("kept", "2")
        .str("orphaned", "1")
        // Links over time, status, history and duplicates (feature 002 US4, US5).
        .str("effect", "الأم دافعة")
        .str("who", "الأم")
        .num("priority", 2)
        .str("status", "منسحبة")
        .str("flags", "الدافع: نعم")
        .str("covers", "الهوية")
        // Attendance and cover (feature 004).
        .str("by", "يوسف")
        .str("zone", "Africa/Algiers")
        .str("names", "أمينة، يوسف")
        .num("on_time", 4)
        .num("expected", 5)
        // The Waha homes, register and search (feature 012).
        .str("name", "نبيلة")
        .str("time", "13:05")
        .str("group", "الأولى أ")
        .str("marked", "7")
        .str("total", "10")
        .num("opened", 61)
        .num("families", 76)
        .num("first", 1)
        .num("last", 10)
        .str("seats", "108/136")
        .num("full", 1)
        .str("kind", "عرضي")
        .str("programme", "العربية")
        .num("sessions", 34)
        .num("groups", 8)
        // Subject weeks (feature 019).
        .str("start", "2027-01-03")
        // The late registers' period chips (feature 027).
        .str("days", "7")
        // Tuition (feature 006).
        .str("year", "2026")
        .str("month", "نوفمبر")
        .str("words", "ثمانية آلاف دينار جزائري")
        .str("limit", "1000.00 DA")
        // School inventory (feature 021).
        .str("next", "12")
        .num("min", 1)
        .num("max", 50)
        // Student progress (feature 029).
        .str("unexcused", "3")
        .str("excused", "3")
        .str("done", "3")
        .str("target", "3")
        .str("surah", "3")
        .str("from", "3")
        .str("to", "3")
        .str("other", "3")
        .str("page", "3")
        .str("range", "3")
        .str("errors", "3")
        .str("prompts", "3")
        .str("unit", "3")
        .str("shown", "3")
        .str("number", "3")
        .str("hizb", "3")
        .str("state", "3")
        .str("value", "3")
        .str("verse", "3")
        .str("label", "3")
        .str("period", "3")
        .str("subject", "3")
        .str("all", "3")
        // Register progress on the phones (feature 028).
        .str("remaining", "3")
        .str("total", "3")
        .str("column", "3")
        // 045 printable documents.
        .str("at", "3")
        // Attendance notices in the inbox (feature 005 FR-028).
        .str("child", "سارة")
        .str("mark", "غائب")
        // 038 guardian presence request.
        .str("reason", "3")
        .str("place", "3")
        .str("when", "3")
        .num("minutes", 30)
        .num("answered", 3)
        .str("who", "3")
        .str("answer", "3")
        .str("guardian", "3")
        .str("outcome", "3")
        .str("collector", "3")
        .str("slot", "3")
        .str("relationship", "3")
        .str("group", "3")
        .str("date", "3")
        .str("duration", "3")
        .str("first", "3")
        .str("second", "3")
        // 047 activities
        .str("agreed", "3")
        .str("bring", "3")
        // 046 data view
        .str("sent", "3") .str("loaded", "3")
        .str("total", "3")
        // 040 behaviour notes
        .str("term", "3")
        .str("praise", "3")
        .str("concern", "3")
        .str("incident", "3")
        .str("author", "3")
        .str("time", "3")
        // 048 pupil overview
        .str("years", "3")
        // 053 operator access
        .str("level", "3")
        .str("since", "3")
        .str("name", "3")
        // 050 email
        // 052 audio lessons
        .str("order", "3")
        .str("email", "3")
        .str("category", "3")
        .str("status", "3")
        // 004 a mark the school kept
        .str("absent", "3")
        .str("phone", "3")
        // 038 reminder counts
        .str("unreachable", "3")
        // 054 direct messages
        .str("actor", "3")
        // 061 paper sheets
        .str("present", "3")
        .str("others", "3")
        .str("returned", "3")
        .str("expected", "3")
        .str("day", "3")
        .str("position", "3")
        .str("total", "3")
        .str("chosen", "3")
        // 060 sheet photo reading
        .str("choice", "3")
        .str("clear", "3")
        .str("teacher", "3")
        .str("pages", "3")
        .str("title", "3")
        // 066 lesson changes
        .str("groups", "3")
        .str("until", "3")
        .str("before", "3")
        .str("after", "3")
        .str("text", "3")
        .gender(Gender::Female);
    for lang in Lang::ALL {
        for id in Catalog::message_ids(lang) {
            let out = catalog().format_exact(lang, &id, Some(&args), DigitSystem::Latn);
            assert!(out.is_some_and(|s| !s.trim().is_empty()), "{lang:?} {id} does not format");
        }
    }
}

fn visit_pattern(p: &Pattern<&str>, f: &mut impl FnMut(&Expression<&str>)) {
    for el in &p.elements {
        if let PatternElement::Placeable { expression } = el {
            f(expression);
        }
    }
}

fn select_keys(expr: &Expression<&str>) -> Option<(String, Vec<String>)> {
    if let Expression::Select { selector, variants } = expr {
        let name = match selector {
            InlineExpression::VariableReference { id } => id.name.to_string(),
            _ => String::new(),
        };
        let keys = variants
            .iter()
            .map(|v| match &v.key {
                VariantKey::Identifier { name } => name.to_string(),
                VariantKey::NumberLiteral { value } => value.to_string(),
            })
            .collect();
        return Some((name, keys));
    }
    None
}

#[test]
fn arabic_count_selectors_cover_all_six_categories() {
    use fluent_syntax::parser::parse;
    let res = parse(AR_FTL).expect("ar.ftl parses");
    let mut plural_messages = 0;
    for entry in &res.body {
        if let Entry::Message(m) = entry {
            let Some(pattern) = &m.value else { continue };
            visit_pattern(pattern, &mut |expr| {
                if let Some((selector, keys)) = select_keys(expr) {
                    if selector == "count" {
                        plural_messages += 1;
                        for cat in ["zero", "one", "two", "few", "many", "other"] {
                            assert!(keys.iter().any(|k| k == cat), "{} lacks [{cat}]", m.id.name);
                        }
                    } else {
                        assert_eq!(selector, "gender", "{}: unsupported selector", m.id.name);
                        assert!(keys.iter().any(|k| k == "female") && keys.iter().any(|k| k == "male"), "{}", m.id.name);
                    }
                }
            });
        }
    }
    assert!(plural_messages >= 6);
    // Silence unused import warnings for syntax types only used in helpers.
    let _ = std::mem::size_of::<CallArguments<&str>>();
}

#[test]
fn language_helpers() {
    assert_eq!(Lang::parse("ar"), Some(Lang::Ar));
    assert_eq!(Lang::parse("de"), None);
    assert_eq!(Lang::Ar.dir(), "rtl");
    assert_eq!(Lang::Fr.dir(), "ltr");
}
