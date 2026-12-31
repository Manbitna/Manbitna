//! `sex` is used only for Arabic wording and group organisation (feature 002 T031; FR-002,
//! research R13; quickstart V23).
//!
//! The column is read for the grammatical gender of the interface (the `i18n` gender argument),
//! for 003's group filter and in the student form (enrolment, record, edit). Nothing else may read
//! it: no report, search, directory column, export or statistic. The test fails when SQL or Rust
//! outside those places names the column; a feature that legitimately needs it adds its file to
//! [`ALLOWED`] in the same change, which is the review the rule asks for.

use arch_tests::{repo_root, scan_except};

/// Where `sex` may appear: the definition of the column, the rules and the queries of the student
/// form, the pages and endpoints of the student form, the fixtures and the tests. 003's group
/// filter adds its own file here.
const ALLOWED: [&str; 30] = [
    "migrations/",
    "crates/domain/src/students.rs",
    "crates/db/src/students.rs",
    "crates/app/src/students.rs",
    "crates/app/src/web/students/",
    "crates/app/src/api/students/",
    "tools/seed/",
    "tests/",
    "crates/app/tests/",
    // The student's own record read by the gender of the wording: the status words are gendered
    // from the student's sex through Fluent (001 R10).
    "crates/i18n/",
    // The family pages word a child's status and relationship by the child's sex (001 T060, FR-002).
    "crates/app/src/web/family.rs",
    // The family home words the child's day ("وصلت"/"وصل") by the child's sex (012 FR-019, FR-023).
    "crates/app/src/web/family/home.rs",
    "crates/db/src/relationships/family.rs",
    // The authorized call sheet uses the pupil's grammatical gender for the same relationship
    // wording as their record (015 FR-028). It is neither displayed nor used to decide access.
    "crates/db/src/contact.rs",
    // Notification texts name the child in the grammatical gender of the pupil (050), and nothing
    // else is done with it.
    "crates/db/src/inbox/facts.rs",
    "crates/app/src/web/office/attendance/contact.rs",
    // The directory words each row's status and guardian relationship by the student's sex (002 US2,
    // FR-002): the search hit carries it for that and for nothing else; no filter, sort or column.
    "crates/db/src/search.rs",
    // `ChildProfile.sex` of the family API: the linked guardian and the student read it (openapi
    // ChildProfile; the matrix gives sex to guardian and student, never to a teacher or finance).
    "crates/app/src/api/family.rs",
    // The spreadsheet import reads and stores the student form's sex column like enrolment does (002 US3,
    // FR-002): checked, normalised and written as the student's sex, never filtered or sorted by.
    "crates/app/src/imports.rs",
    // The demo's sample-only import compares an uploaded row with the sample's row, field by field, equal
    // or not (010 FR-013); the value is never worded, filtered or sorted by.
    "crates/app/src/demo/samples.rs",
    "crates/db/src/imports.rs",
    "crates/domain/src/import.rs",
    // The history sentences and the effect line of a scheduled link change word the student's status
    // and relationship by the student's sex (002 US4 and US5, FR-002): no filter, sort or column.
    "crates/app/src/lifecycle.rs",
    "crates/app/src/links.rs",
    // The audit log names the corrected field of the student form, without its value (001 FR-020a).
    "crates/app/src/web/admin/audit_words.rs",
    // 040 behaviour notes: the preset motives are worded by the pupil's sex (040 FR-007), on screen and
    // in the family's copy; never shown, filtered or sorted by.
    "crates/db/src/behaviour/",
    "crates/app/src/behaviour/",
    "crates/app/src/api/behaviour.rs",
    "crates/app/src/web/behaviour.rs",
    // The group roster words a guardian's relationship by the pupil's grammatical gender (002 FR-002).
    "crates/app/src/web/office/groups.rs",
];

/// A line that names the `sex` column or a type or field called `Sex`/`sex`: the word on its own,
/// not `sex_kind`, `BirthSex` or a comment that mentions it.
fn names_sex(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") || trimmed.starts_with("--") || trimmed.starts_with('*') || trimmed.starts_with('#') {
        return false;
    }
    let lower = line.to_lowercase();
    let bytes = lower.as_bytes();
    let mut from = 0;
    while let Some(at) = lower[from..].find("sex") {
        let start = from + at;
        let end = start + 3;
        let before = start.checked_sub(1).map(|i| bytes[i] as char);
        let after = bytes.get(end).map(|b| *b as char);
        let is_word = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        if is_word(before) && is_word(after) {
            return true;
        }
        from = end;
    }
    false
}

#[test]
fn sex_is_read_only_for_wording_and_the_student_form() {
    let hits = scan_except(&repo_root(), &["rs", "sql"], &ALLOWED, names_sex);
    assert!(
        hits.is_empty(),
        "`sex` is for Arabic grammatical gender, 003's group filter and the student form only (FR-002). \
         Remove the read, or add the file to ALLOWED with the reason:\n{}",
        hits.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn the_matcher_finds_the_column_and_leaves_comments_and_look_alikes() {
    for line in ["SELECT s.sex FROM students s", "let x = students.sex;", "    sex: Sex,", "ORDER BY sex", "sex_by_group(sex)"] {
        assert!(names_sex(line), "{line}");
    }
    for line in ["// sex is used for wording", "-- sex column", "/// sex and date of birth", "ViewStudentBirthSex", "CREATE TYPE sex_kind", "let sexy = 1;", "essex"] {
        assert!(!names_sex(line), "{line}");
    }
}

#[test]
fn the_scan_does_see_the_allowed_places() {
    // The allow-list is not hiding an empty scan: the student form really does name the column.
    let all = arch_tests::scan(&repo_root(), &["rs", "sql"], names_sex);
    assert!(all.iter().any(|h| h.file == "crates/db/src/students.rs"), "the student queries read it");
    assert!(all.iter().any(|h| h.file == "migrations/0010_students_guardians.sql"), "the migration defines it");
}
