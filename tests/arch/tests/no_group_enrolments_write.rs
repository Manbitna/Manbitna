//! 002 never writes `group_enrolments` (feature 002 T107; plan.md "Ports 002 calls"; research R9).
//!
//! Memberships belong to feature 003: a withdrawal ends them through
//! `EnrolmentPort::end_enrolments_for_student` and a transfer is 003's own action. The test fails when
//! the SQL or Rust of 002 inserts into, updates or deletes `group_enrolments`, in one line or in a
//! statement wrapped over several. 002's files are the student, guardian, link, number, status,
//! search and relationship modules, the shared application code of the family records and their
//! pages and endpoints; 003's module, the fixtures and the tests may write the table.

use arch_tests::{files, repo_root, scan_except};

/// 002's source: nothing here may write `group_enrolments`. A path ending in `/` is a directory.
const OF_002: [&str; 20] = [
    "crates/domain/src/students.rs",
    "crates/domain/src/phone.rs",
    "crates/domain/src/import.rs",
    "crates/domain/src/ports.rs",
    "crates/db/src/students.rs",
    "crates/db/src/guardians.rs",
    "crates/db/src/links.rs",
    "crates/db/src/numbers.rs",
    "crates/db/src/status.rs",
    "crates/db/src/search.rs",
    "crates/db/src/imports.rs",
    "crates/db/src/relationships/family.rs",
    "crates/app/src/students.rs",
    "crates/app/src/links.rs",
    "crates/app/src/lifecycle.rs",
    "crates/app/src/web/students/",
    "crates/app/src/api/students/",
    "crates/app/templates/students/",
    // 002's migrations: the table is created by 003's, which also owns its functions.
    "migrations/0010_students_guardians.sql",
    "migrations/0012_student_imports.sql",
];

fn is_of_002(relative: &str) -> bool {
    OF_002.iter().any(|p| relative == *p || (p.ends_with('/') && relative.starts_with(p)))
}

/// The 1-based lines that start a write of `group_enrolments`: `INSERT INTO`, `UPDATE` or
/// `DELETE FROM` followed by the table (also `public.group_enrolments`), the table being on the same
/// line or within the next two (a SQL string wrapped over several lines). Comments are ignored.
fn writes_group_enrolments(text: &str) -> Vec<usize> {
    let lowered: Vec<String> = text.lines().map(str::to_lowercase).collect();
    let mut hits = Vec::new();
    for (i, line) in lowered.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with("--") || trimmed.starts_with('*') || trimmed.starts_with('#') {
            continue;
        }
        let window = lowered[i..lowered.len().min(i + 3)].join(" ");
        for verb in ["insert into", "update", "delete from"] {
            let Some(at) = line.find(verb) else { continue };
            // The verb must start a word: `update_person_names` or `guardian_updated` are not it.
            let before = line[..at].chars().next_back();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let tail = &window[window.find(verb).unwrap_or(at) + verb.len()..];
            let after = tail.trim_start().trim_start_matches('"').trim_start_matches("public.");
            if after.starts_with("group_enrolments") {
                hits.push(i + 1);
            }
        }
    }
    hits
}

#[test]
fn no_sql_or_rust_of_002_writes_group_enrolments() {
    let root = repo_root();
    let mut found = Vec::new();
    let mut scanned = 0;
    for path in files(&root, &["rs", "sql", "html"]) {
        let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        if !is_of_002(&relative) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        scanned += 1;
        for line in writes_group_enrolments(&text) {
            found.push(format!("{relative}:{line}"));
        }
    }
    assert!(scanned >= 15, "the list names 002's files, and only {scanned} of them exist: update OF_002");
    assert!(
        found.is_empty(),
        "002 never writes `group_enrolments` (a withdrawal goes through EnrolmentPort::end_enrolments_for_student, a transfer is 003's):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scanner_flags_a_write_in_every_form_and_ignores_reads_and_comments() {
    for sql in [
        "INSERT INTO group_enrolments (id) VALUES (1)",
        "insert into public.group_enrolments",
        "tx.execute(\"UPDATE group_enrolments SET ends_on = $1\", &[])",
        "\"DELETE FROM public.group_enrolments WHERE id = 1\"",
        "\"INSERT INTO\n public.group_enrolments (id)\"",
        "r#\"UPDATE\n   group_enrolments\n SET x\"#",
    ] {
        assert!(!writes_group_enrolments(sql).is_empty(), "must flag: {sql}");
    }
    for ok in [
        "// UPDATE group_enrolments is 003's",
        "-- INSERT INTO group_enrolments is 003's",
        "SELECT * FROM group_enrolments WHERE student_id = $1",
        "\"UPDATE guardian_links SET ends_on = $1\"",
        "/// 002 never writes `group_enrolments`",
        "fn update_group_enrolments_label() {}",
        "\"UPDATE students SET status = 'x'\"\n\"SELECT 1 FROM group_enrolments\"",
    ] {
        assert!(writes_group_enrolments(ok).is_empty(), "must not flag: {ok}");
    }
}

/// The table has one writer outside the fixtures and the tests: 003's `db::groups`. A second one in
/// the application code would be a hole in the rule above, whichever feature it belongs to.
#[test]
fn only_db_groups_writes_the_table_in_the_application() {
    let writers = scan_except(&repo_root(), &["rs"], &["crates/db/src/groups.rs", "tools/seed/", "tests/", "crates/app/tests/"], |line| {
        let lower = line.trim_start().to_lowercase();
        !lower.starts_with("//")
            && ["insert into group_enrolments", "insert into public.group_enrolments", "update group_enrolments ", "update public.group_enrolments ", "delete from group_enrolments", "delete from public.group_enrolments"]
                .iter()
                .any(|w| lower.contains(w))
    });
    assert!(writers.is_empty(), "only db::groups writes group_enrolments outside the fixtures and tests:\n{}", writers.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
}
