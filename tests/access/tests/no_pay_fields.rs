//! Contract test: no pay field in feature 003, and the staff phone number only inside its
//! permission-gated block (feature 003 T036; FR-005, FR-007; research R8).
//!
//! Pay lives in feature 007 and references `staff (school_id, id)`. Nothing of 003 may carry it:
//! not a response schema of the contract, not a page of this feature, not a column of its tables. The
//! number of a staff member is rendered only inside the block that is emitted for someone who may see
//! it. This suite reads the sources, so it needs no database; the rendered pages are exercised by the
//! Playwright suites (`tests/e2e/timetable/staff.spec.ts`), and the column rule by the migrations below.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Whether a name is a pay field: salary, compensation, wage, remuneration, stipend, payroll,
/// hourly rate, or `pay` itself (`pay`, `pay_rate`, `base_pay`). `payer` and `payload` are not.
fn is_pay_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["salary", "salaries", "compensation", "wage", "remuneration", "stipend", "payroll", "hourly_rate", "pay_rate"].iter().any(|w| n.contains(w))
        || n == "pay"
        || n.starts_with("pay_")
        || n.ends_with("_pay")
}

/// A template without its `{# … #}` comments (which may say "there is no phone number here").
fn without_comments(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(start) = rest.find("{#") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("#}").map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

fn files_under(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, extension, out);
        } else if path.extension().is_some_and(|e| e == extension) {
            out.push(path);
        }
    }
}

#[test]
fn no_response_schema_of_the_contract_has_a_pay_field() {
    let yaml = read(&root().join("specs/003-staff-groups-timetable/contracts/openapi.yaml"));
    let mut in_schemas = false;
    let mut checked = 0;
    for (n, line) in yaml.lines().enumerate() {
        if line.starts_with("  schemas:") {
            in_schemas = true;
            continue;
        }
        if in_schemas && !line.starts_with(' ') && !line.is_empty() {
            in_schemas = false;
        }
        // Every key of the schemas section is a schema or a property name.
        let trimmed = line.trim_start().trim_start_matches("- ");
        if let Some((key, _)) = trimmed.split_once(':')
            && in_schemas
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !key.is_empty()
        {
            checked += 1;
            assert!(!is_pay_name(key), "openapi.yaml line {}: `{key}` is a pay field; pay belongs to feature 007", n + 1);
        }
    }
    assert!(checked > 100, "the schemas section was not read ({checked} keys)");
    // The summary of a directory row says so in words, next to the staff schemas.
    assert!(yaml.contains("There is no phone number and no pay field, by design"));
}

#[test]
fn no_table_of_feature_003_has_a_pay_column() {
    let mut sql = Vec::new();
    files_under(&root().join("migrations"), "sql", &mut sql);
    sql.sort();
    let mut seen = 0;
    for path in sql {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let number: u32 = name.split('_').next().unwrap().parse().unwrap_or(0);
        if !(15..=22).contains(&number) && number != 24 {
            continue; // 0015 to 0022 and the staff start correction are feature 003's
        }
        seen += 1;
        for line in read(&path).lines() {
            let code = line.split("--").next().unwrap_or_default().trim();
            // A column definition or a GRANT column list: the first word is the column name.
            if let Some(first) = code.split_whitespace().next() {
                let first = first.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
                assert!(!is_pay_name(first), "{name}: `{code}` defines a pay column");
            }
        }
    }
    assert!(seen >= 8, "feature 003's migrations were not found ({seen})");
}

#[test]
fn no_page_of_feature_003_has_a_pay_field_and_the_number_stays_in_its_gated_block() {
    let templates = root().join("crates/app/templates");
    let mut pages = Vec::new();
    for dir in ["office", "schedule"] {
        files_under(&templates.join(dir), "html", &mut pages);
    }
    assert!(pages.len() >= 8, "the 003 templates were not found ({})", pages.len());
    let mut with_number = Vec::new();
    for path in &pages {
        let source = read(path);
        let rel = path.strip_prefix(&templates).unwrap().display().to_string();
        for word in ["salary", "compensation", "wage", "payroll", "stipend", "remuneration", "hourly"] {
            assert!(!source.to_lowercase().contains(word), "{rel} mentions `{word}`");
        }
        if source.contains("e164") || source.contains(".display") || source.contains("staff-phone") {
            with_number.push((rel, source));
        }
    }
    // Only the staff record and the teacher's own record carry the number, in the gated block.
    let names: Vec<&str> = with_number.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        { let mut n = names.clone(); n.sort_unstable(); n },
        vec!["office/staff_detail.html", "schedule/teacher_me.html"],
        "the number appears in these pages only"
    );
    for (rel, source) in &with_number {
        // The byte ranges of every `if let Some(c) = contact` block, following the nesting of `if` and `endif`.
        let mut open: Vec<Option<usize>> = Vec::new();
        let mut gates: Vec<(usize, usize)> = Vec::new();
        for (at, _) in source.match_indices("{% ") {
            let tag = &source[at + 3..];
            if tag.starts_with("if ") {
                open.push(tag.starts_with("if let Some(c) = contact %}").then_some(at));
            } else if tag.starts_with("endif ")
                && let Some(Some(start)) = open.pop()
            {
                gates.push((start, at));
            }
        }
        assert!(!gates.is_empty(), "{rel}: no gate");
        let gated = |i: usize| gates.iter().any(|(start, end)| (*start..*end).contains(&i));
        for marker in ["e164", ".display", "staff-phone\"", "staff-phone-number"] {
            for (i, _) in source.match_indices(marker) {
                // The header comment of a template may name the block.
                let in_comment = source[..i].rfind("{#").is_some_and(|c| !source[c..i].contains("#}"));
                assert!(in_comment || gated(i), "{rel}: `{marker}` outside a gated block");
            }
        }
        assert!(source.contains("data-testid=\"staff-phone\""), "{rel}: the number's block is gone");
    }
    // No other page names a phone at all (the directory rows and the lists carry none).
    for path in &pages {
        let rel = path.strip_prefix(&templates).unwrap().display().to_string();
        if with_number.iter().any(|(n, _)| *n == rel) {
            continue;
        }
        // The live-lesson join link draws the sprite's handset glyph; it shows no number.
        let source = without_comments(&read(path)).to_lowercase().replace("actions::sym(\"phone\"", "");
        assert!(!source.contains("phone") && !source.contains("contact-"), "{rel} mentions a phone");
    }
}

#[test]
fn no_staff_query_of_the_repository_selects_a_number() {
    // The module's own contract: a list or a record never joins `contact_numbers`; only `contact.rs`
    // reaches 002's function, and `app.reveal_contact_number` is the only way a number leaves.
    let dir = root().join("crates/db/src/staff");
    let mut files = Vec::new();
    files_under(&dir, "rs", &mut files);
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let code: String = read(&path).lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        assert!(!code.contains("contact_numbers"), "{name} reads the table directly");
        if name != "contact.rs" {
            assert!(!code.contains("reveal_contact_number") && !code.contains("reveal_number"), "{name} reaches for a number");
        }
    }
}
