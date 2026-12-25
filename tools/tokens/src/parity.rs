//! Component parity checklist generator (feature 009 T044, quickstart D5).
//!
//! Reads every numbered component (`### N. Name`) in `specs/009-design-system/contracts/components.md`
//! and verifies that its web Askama macro(s) under `crates/app/templates/components/`, its
//! Android composable(s) under `android/app/src/main/java/com/manbitna/app/ui/components/` and its
//! iOS SwiftUI type(s) under `ios/Manbitna/UI/Components/` exist (feature 017 research R9).

use std::collections::BTreeSet;
use std::path::Path;

pub const CONTRACT_PATH: &str = "specs/009-design-system/contracts/components.md";
pub const WEB_DIR: &str = "crates/app/templates/components";
pub const ANDROID_DIR: &str = "android/app/src/main/java/com/manbitna/app/ui/components";
pub const IOS_DIR: &str = "ios/Manbitna/UI/Components";

/// Whether a missing iOS component fails the check. The iOS components do not exist until feature
/// 017 tasks T019 and T020 land; until then iOS is reported as MISSING without failing. Flip to
/// `true` in the change that completes T020.
pub const IOS_PARITY_REQUIRED: bool = true;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentSpec {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ParityRow {
    pub id: u32,
    pub name: String,
    pub web_expected: Vec<&'static str>,
    pub web_missing: Vec<&'static str>,
    pub android_expected: Vec<&'static str>,
    pub android_missing: Vec<&'static str>,
    pub ios_expected: Vec<&'static str>,
    pub ios_missing: Vec<&'static str>,
    /// Whether `ios_missing` counts as a failure ([`IOS_PARITY_REQUIRED`]).
    pub ios_required: bool,
    pub unmapped: bool,
}

impl ParityRow {
    pub fn ok(&self) -> bool {
        !self.unmapped && self.web_missing.is_empty() && self.android_missing.is_empty() && (!self.ios_required || self.ios_missing.is_empty())
    }
}

#[derive(Debug, Clone)]
pub struct ParityReport {
    pub rows: Vec<ParityRow>,
}

impl ParityReport {
    pub fn failures(&self) -> Vec<&ParityRow> {
        self.rows.iter().filter(|r| !r.ok()).collect()
    }

    /// Rows whose iOS components are missing, required or not.
    pub fn ios_missing(&self) -> Vec<&ParityRow> {
        self.rows.iter().filter(|r| !r.unmapped && !r.ios_missing.is_empty()).collect()
    }

    pub fn render(&self) -> String {
        let mut out = String::from(" #  Component                              Web        Android    iOS\n");
        out.push_str("--- -------------------------------------- ---------- ---------- ----------\n");
        for r in &self.rows {
            let web_status = if r.unmapped {
                "UNMAPPED"
            } else if r.web_missing.is_empty() {
                "OK"
            } else {
                "MISSING"
            };
            let android_status = if r.unmapped {
                "UNMAPPED"
            } else if r.android_missing.is_empty() {
                "OK"
            } else {
                "MISSING"
            };
            let ios_status = if r.unmapped {
                "UNMAPPED"
            } else if r.ios_missing.is_empty() {
                "OK"
            } else {
                "MISSING"
            };
            out.push_str(&format!("{:>2}. {:<38} {:<10} {:<10} {:<10}\n", r.id, r.name, web_status, android_status, ios_status));
            if !r.web_missing.is_empty() {
                out.push_str(&format!("      missing web macro(s): {}\n", r.web_missing.join(", ")));
            }
            if !r.android_missing.is_empty() {
                out.push_str(&format!("      missing Android symbol(s): {}\n", r.android_missing.join(", ")));
            }
            if !r.ios_missing.is_empty() {
                let note = if r.ios_required { "" } else { " (not required yet)" };
                out.push_str(&format!("      missing iOS type(s){note}: {}\n", r.ios_missing.join(", ")));
            }
        }
        out
    }
}

/// Expected web Askama macro names and Android composable/object names for each component id in
/// `contracts/components.md`. The iOS type names are the Android ones.
fn expected_symbols(id: u32) -> Option<(&'static [&'static str], &'static [&'static str])> {
    Some(match id {
        1 => (&["button"], &["MbButton"]),
        2 => (&["icon_button"], &["MbIconButton"]),
        3 => (&["link"], &["MbLink"]),
        4 => (&["field"], &["MbTextField"]),
        5 => (&["textarea"], &["MbTextArea"]),
        6 => (&["code_input"], &["MbCodeInput"]),
        7 => (&["search"], &["MbSearchField"]),
        8 => (&["select"], &["MbSelect"]),
        9 => (&["date"], &["MbDatePicker"]),
        10 => (&["checkbox"], &["MbCheckbox"]),
        11 => (&["radio_group"], &["MbRadioGroup"]),
        12 => (&["switch"], &["MbSwitch"]),
        13 => (&["segmented"], &["MbSegmented"]),
        14 => (&["attendance"], &["MbAttendanceControl"]),
        15 => (&["branding_picker"], &["MbBrandingPicker"]),
        16 => (&["school_header"], &["MbSchoolHeader"]),
        17 => (&["context_switcher"], &["MbContextSwitcher"]),
        18 => (&["tabs"], &["MbTabs"]),
        19 => (&["bottom_bar"], &["MbBottomBar"]),
        20 => (&["side_nav"], &["MbNavigationRail"]),
        21 => (&["page_header"], &["MbTopBar"]),
        22 => (&["row"], &["MbListRow"]),
        23 => (&["section_header"], &["MbSectionHeader"]),
        24 => (&["status"], &["MbStatusChip"]),
        25 => (&["badge"], &["MbBadge"]),
        26 => (&["avatar"], &["MbAvatar"]),
        27 => (&["mark"], &["MbMark"]),
        28 => (&["notice_item", "notice"], &["MbNoticeItem", "MbNotice"]),
        29 => (&["thread", "composer"], &["MbThread", "MbComposer"]),
        30 => (&["details"], &["MbDetails"]),
        31 => (&["table"], &["MbTable"]),
        32 => (&["document"], &["PrintDocument"]),
        33 => (&["banner"], &["MbBanner"]),
        34 => (&["toast_region"], &["MbToastHost"]),
        35 => (&["dialog"], &["MbDialog"]),
        36 => (&["sheet"], &["MbBottomSheet"]),
        37 => (&["empty"], &["MbEmptyState"]),
        38 => (&["skeleton", "spinner"], &["MbSkeleton", "MbSpinner"]),
        39 => (&["sync_state"], &["MbSyncIndicator"]),
        40 => (&["field_message"], &["MbFieldMessage"]),
        41 => (&["file_picker"], &["MbFilePicker"]),
        42 => (&["data_view"], &["MbDataView"]),
        _ => return None,
    })
}

/// Parses `### N. Name · الاسم` headings from `contracts/components.md`.
pub fn parse_contract_components(markdown: &str) -> Vec<ComponentSpec> {
    let mut out = Vec::new();
    for line in markdown.lines() {
        let Some(rest) = line.strip_prefix("### ") else { continue };
        let Some((num, tail)) = rest.split_once(". ") else { continue };
        let Ok(id) = num.trim().parse::<u32>() else { continue };
        let name = tail.split('·').next().unwrap_or(tail).trim().to_string();
        out.push(ComponentSpec { id, name });
    }
    out
}

/// Extracts `{% macro <name>(` identifiers from all `.html` files in `dir`.
pub fn scan_web_macros(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(found);
    }
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("html") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut slice = text.as_str();
        while let Some(pos) = slice.find("{% macro ") {
            slice = &slice[pos + "{% macro ".len()..];
            let name: String = slice
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                found.insert(name);
            }
        }
    }
    Ok(found)
}

/// Extracts `fun <Name>(` and `object <Name>` identifiers from all `.kt` files in `dir`.
pub fn scan_android_symbols(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(found);
    }
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("kt") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in text.lines() {
            let mut trimmed = line.trim_start();
            // A visibility modifier does not change what the symbol is (`internal fun InventoryScreen`).
            for modifier in ["public ", "internal ", "private "] {
                trimmed = trimmed.strip_prefix(modifier).unwrap_or(trimmed);
            }
            for prefix in ["fun ", "object "] {
                if let Some(rest) = trimmed.strip_prefix(prefix) {
                    let name: String = rest
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() {
                        found.insert(name);
                    }
                }
            }
        }
    }
    Ok(found)
}

/// Extracts `struct|enum|class|actor|func|typealias <Name>` identifiers from all `.swift` files in
/// `dir`, after any access or `final` modifiers.
pub fn scan_ios_symbols(dir: &Path) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    if !dir.is_dir() {
        return Ok(found);
    }
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("swift") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in text.lines() {
            let mut rest = line.trim_start();
            while let Some(r) = ["public ", "internal ", "package ", "open ", "private ", "fileprivate ", "final "].iter().find_map(|m| rest.strip_prefix(m)) {
                rest = r.trim_start();
            }
            for prefix in ["struct ", "enum ", "class ", "actor ", "func ", "typealias "] {
                if let Some(r) = rest.strip_prefix(prefix) {
                    let name: String = r.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                    if !name.is_empty() {
                        found.insert(name);
                    }
                }
            }
        }
    }
    Ok(found)
}

pub fn check_parity(root: &Path) -> Result<ParityReport, String> {
    check_parity_with(root, IOS_PARITY_REQUIRED)
}

/// [`check_parity`] with an explicit answer to "do missing iOS components fail?".
pub fn check_parity_with(root: &Path, ios_required: bool) -> Result<ParityReport, String> {
    let contract_path = root.join(CONTRACT_PATH);
    let contract = std::fs::read_to_string(&contract_path)
        .map_err(|e| format!("{}: {e}", contract_path.display()))?;
    let specs = parse_contract_components(&contract);
    if specs.is_empty() {
        return Err(format!("no numbered components found in {}", contract_path.display()));
    }
    let web = scan_web_macros(&root.join(WEB_DIR))?;
    let android = scan_android_symbols(&root.join(ANDROID_DIR))?;
    let ios = scan_ios_symbols(&root.join(IOS_DIR))?;

    let mut rows = Vec::with_capacity(specs.len());
    for spec in specs {
        match expected_symbols(spec.id) {
            None => rows.push(ParityRow {
                id: spec.id,
                name: spec.name,
                web_expected: vec![],
                web_missing: vec![],
                android_expected: vec![],
                android_missing: vec![],
                ios_expected: vec![],
                ios_missing: vec![],
                ios_required,
                unmapped: true,
            }),
            Some((w, a)) => {
                let web_missing = w.iter().copied().filter(|m| !web.contains(*m)).collect();
                let android_missing = a.iter().copied().filter(|c| !android.contains(*c)).collect();
                let ios_missing = a.iter().copied().filter(|c| !ios.contains(*c)).collect();
                rows.push(ParityRow {
                    id: spec.id,
                    name: spec.name,
                    web_expected: w.to_vec(),
                    web_missing,
                    android_expected: a.to_vec(),
                    android_missing,
                    ios_expected: a.to_vec(),
                    ios_missing,
                    ios_required,
                    unmapped: false,
                });
            }
        }
    }
    Ok(ParityReport { rows })
}

/// Android's page list and the iPhone's port (feature 017 FR-003, research R14).
pub const ANDROID_PAGES: &str = "android/app/src/main/java/com/manbitna/app/home/SchoolNavigation.kt";
pub const IOS_PAGES: &str = "ios/Manbitna/Navigation/SchoolNavigation.swift";

fn enum_body<'a>(source: &'a str, header: &str) -> Option<&'a str> {
    let start = source.find(header)? + header.len();
    let open = start + source[start..].find('{')? + 1;
    let close = open + source[open..].find('}')?;
    Some(&source[open..close])
}

fn page_names(body: &str) -> BTreeSet<String> {
    body.lines()
        .map(|l| l.split("//").next().unwrap_or("").trim().trim_start_matches("case "))
        .flat_map(|l| l.split(','))
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric()))
        .collect()
}

/// Pages in only one of the two phone clients: `(android_only, ios_only)`. A feature that adds an
/// Android page adds its iPhone page in the same change.
pub fn school_pages_diff(root: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
    let android = read(ANDROID_PAGES)?;
    let ios = read(IOS_PAGES)?;
    let a = page_names(enum_body(&android, "enum class SchoolPage").ok_or("no SchoolPage in Android")?);
    let i = page_names(enum_body(&ios, "enum SchoolPage").ok_or("no SchoolPage in iOS")?);
    Ok((a.difference(&i).cloned().collect(), i.difference(&a).cloned().collect()))
}

#[cfg(test)]
mod school_pages_tests {
    use super::*;

    #[test]
    fn parses_kotlin_and_swift_enum_cases() {
        let k = "internal enum class SchoolPage {\n    Home, Account,\n    Register,\n}";
        let s = "enum SchoolPage: String, CaseIterable {\n    case Home, Account\n    case Register\n}";
        assert_eq!(page_names(enum_body(k, "enum class SchoolPage").unwrap()), page_names(enum_body(s, "enum SchoolPage").unwrap()));
        assert_eq!(page_names(enum_body(s, "enum SchoolPage").unwrap()).len(), 3);
    }
}

// ---------------------------------------------------------------------------------------------
// The shell and the home blocks (012 FR-055, 017 FR-003)
// ---------------------------------------------------------------------------------------------

/// The rows of `parity.md` under "Shell and home blocks".
pub const PARITY_PATH: &str = "specs/017-ios-app/contracts/parity.md";
const ANDROID_SRC: &str = "android/app/src/main/java/com/manbitna/app";
const IOS_SRC: &str = "ios/Manbitna";

/// One row: a piece of the shell or a home block, its server contract, and the Android and iPhone
/// types that draw it once it is built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockRow {
    pub id: String,
    pub name: String,
    /// `(feature number, identifier)`: the identifier must appear in that feature's `openapi.yaml`.
    pub contracts: Vec<(String, String)>,
    pub android: Vec<String>,
    pub ios: Vec<String>,
    pub built: bool,
}

#[derive(Debug, Clone)]
pub struct BlockResult {
    pub row: BlockRow,
    pub problems: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BlockReport {
    pub rows: Vec<BlockResult>,
}

impl BlockReport {
    pub fn failures(&self) -> Vec<&BlockResult> {
        self.rows.iter().filter(|r| !r.problems.is_empty()).collect()
    }

    pub fn pending(&self) -> usize {
        self.rows.iter().filter(|r| !r.row.built).count()
    }

    pub fn render(&self) -> String {
        let mut out = String::from("\nShell and home blocks (012 FR-055)\n");
        for r in &self.rows {
            let status = if !r.problems.is_empty() { "FAIL" } else if r.row.built { "OK" } else { "pending" };
            out.push_str(&format!("{:<4} {:<44} {status}\n", r.row.id, r.row.name));
            for p in &r.problems {
                out.push_str(&format!("       {p}\n"));
            }
        }
        out
    }
}

fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}

fn ticked(cell: &str) -> Vec<String> {
    cell.split(',').map(|s| s.trim().trim_matches('`').to_string()).filter(|s| !s.is_empty() && s != "—").collect()
}

/// Parses the table under `## Shell and home blocks`: `| # | Block | Contract | Android | iPhone | Status |`.
pub fn parse_block_rows(markdown: &str) -> Vec<BlockRow> {
    let Some(start) = markdown.find("## Shell and home blocks") else { return Vec::new() };
    let section = &markdown[start..];
    let end = section[3..].find("\n## ").map_or(section.len(), |e| e + 3);
    section[..end]
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| #") && !l.starts_with("|---"))
        .filter_map(|l| {
            let c = cells(l);
            let [id, name, contract, android, ios, status] = c.as_slice() else { return None };
            let contracts = ticked(contract)
                .into_iter()
                .filter_map(|t| t.split_once(':').map(|(f, i)| (f.trim().to_string(), i.trim().to_string())))
                .collect();
            Some(BlockRow { id: id.clone(), name: name.clone(), contracts, android: ticked(android), ios: ticked(ios), built: status == "built" })
        })
        .collect()
}

fn walk_symbols(dir: &Path, scan: fn(&Path) -> Result<BTreeSet<String>, String>) -> Result<BTreeSet<String>, String> {
    let mut all = scan(dir)?;
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                all.extend(walk_symbols(&path, scan)?);
            }
        }
    }
    Ok(all)
}

fn contract_text(root: &Path, feature: &str) -> Option<String> {
    let specs = root.join("specs");
    let dir = std::fs::read_dir(specs).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&format!("{feature}-"))))?;
    std::fs::read_to_string(dir.join("contracts/openapi.yaml")).ok()
}

/// Checks the rows: every contract identifier exists in its `openapi.yaml`; a row marked `built`
/// names its Android and iPhone types, and both exist (the apps draw the same block, FR-055).
pub fn check_blocks(root: &Path) -> Result<BlockReport, String> {
    let md = std::fs::read_to_string(root.join(PARITY_PATH)).map_err(|e| format!("{PARITY_PATH}: {e}"))?;
    let rows = parse_block_rows(&md);
    if rows.is_empty() {
        return Err(format!("no rows under `## Shell and home blocks` in {PARITY_PATH}"));
    }
    let android = walk_symbols(&root.join(ANDROID_SRC), scan_android_symbols)?;
    let ios = walk_symbols(&root.join(IOS_SRC), scan_ios_symbols)?;
    let results = rows
        .into_iter()
        .map(|row| {
            let mut problems = Vec::new();
            for (feature, ident) in &row.contracts {
                match contract_text(root, feature) {
                    Some(text) if text.contains(ident.as_str()) => {}
                    Some(_) => problems.push(format!("contract {feature} has no `{ident}`")),
                    None => problems.push(format!("no contracts/openapi.yaml for feature {feature}")),
                }
            }
            if row.built {
                if row.android.is_empty() || row.ios.is_empty() {
                    problems.push("built, but the Android and iPhone types are not both named".into());
                }
                problems.extend(row.android.iter().filter(|s| !android.contains(*s)).map(|s| format!("Android type `{s}` not found")));
                problems.extend(row.ios.iter().filter(|s| !ios.contains(*s)).map(|s| format!("iPhone type `{s}` not found")));
            } else if !row.android.is_empty() != !row.ios.is_empty() {
                problems.push("only one app names its type: the other must follow in the same change (017 FR-003)".into());
            }
            BlockResult { row, problems }
        })
        .collect();
    Ok(BlockReport { rows: results })
}

#[cfg(test)]
mod block_tests {
    use super::*;

    const MD: &str = "## Shell and home blocks\n\n| # | Block | Contract | Android type | iPhone type | Status |\n|---|---|---|---|---|---|\n| H01 | Decisions | `012:decisions` | `DecisionBlock` | `DecisionBlock` | built |\n| H02 | Calm | `012:calm`, `006:x` | — | — | pending |\n\n## Next\n| X | y | z | a | b | built |\n";

    #[test]
    fn rows_parse_with_contracts_and_types() {
        let rows = parse_block_rows(MD);
        assert_eq!(rows.len(), 2, "the next section is not read");
        assert_eq!(rows[0].android, ["DecisionBlock"]);
        assert!(rows[0].built && !rows[1].built);
        assert_eq!(rows[1].contracts, [("012".to_string(), "calm".to_string()), ("006".to_string(), "x".to_string())]);
    }

    #[test]
    fn a_built_row_needs_both_apps_and_the_contract() {
        let dir = std::env::temp_dir().join(format!("manbitna-blocks-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("specs/017-ios-app/contracts")).unwrap();
        std::fs::create_dir_all(dir.join("specs/012-x/contracts")).unwrap();
        std::fs::create_dir_all(dir.join(ANDROID_SRC).join("home")).unwrap();
        std::fs::create_dir_all(dir.join(IOS_SRC).join("Home")).unwrap();
        std::fs::write(dir.join(PARITY_PATH), MD).unwrap();
        std::fs::write(dir.join("specs/012-x/contracts/openapi.yaml"), "decisions:\n").unwrap();
        std::fs::write(dir.join(ANDROID_SRC).join("home/D.kt"), "fun DecisionBlock() {}\n").unwrap();
        // iPhone lacks the type: the row fails; the pending row's missing contract fails too.
        let report = check_blocks(&dir).unwrap();
        let problems: Vec<_> = report.failures().iter().flat_map(|r| r.problems.clone()).collect();
        assert!(problems.iter().any(|p| p.contains("iPhone type `DecisionBlock`")), "{problems:?}");
        assert!(problems.iter().any(|p| p.contains("`calm`")), "{problems:?}");
        std::fs::write(dir.join(IOS_SRC).join("Home/D.swift"), "struct DecisionBlock: View {}\n").unwrap();
        std::fs::write(dir.join("specs/012-x/contracts/openapi.yaml"), "decisions:\ncalm:\n").unwrap();
        std::fs::create_dir_all(dir.join("specs/006-y/contracts")).unwrap();
        std::fs::write(dir.join("specs/006-y/contracts/openapi.yaml"), "x:\n").unwrap();
        let report = check_blocks(&dir).unwrap();
        assert!(report.failures().is_empty(), "{}", report.render());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---------------------------------------------------------------------------------------------
// The web's table of places against the two apps' (050 FR-020, contracts/navigation.md)
// ---------------------------------------------------------------------------------------------

pub const WEB_PLACES: &str = "crates/app/src/places.rs";
pub const ANDROID_LAYOUT: &str = "android/app/src/main/java/com/manbitna/app/home/RoleLayout.kt";
pub const ANDROID_SECTIONS: &str = "android/app/src/main/java/com/manbitna/app/home/SchoolSections.kt";
pub const IOS_LAYOUT: &str = "ios/Manbitna/Navigation/RoleLayout.swift";
pub const IOS_SECTIONS: &str = "ios/Manbitna/Navigation/NavSections.swift";

/// Tabs and rows only the web has (research R10). The publication log is a view of «changes», not a tab.
const WEB_ONLY: &[&str] = &[
    "presence", "tuition-reconciliation", "tuition-schedules", "progress-settings", "tuition-settings", "inbox-settings",
];
/// The roles whose entries and tabs the apps tabulate; Messages is segments there, not a table entry.
const TABLES: &[(&str, &str, &str)] = &[
    ("OFFICE", "OFFICE_PLACES", "officePlaces"),
    ("TEACHER", "TEACHER_PLACES", "teacherPlaces"),
    ("FINANCE", "FINANCE_PLACES", "financePlaces"),
];
/// The Android bar pages and the web ids they stand for.
const BAR_IDS: &[(&str, &str)] = &[
    ("Home", "home"), ("Today", "today"), ("Week", "week"), ("Scan", "scan"), ("messagesRoot", "messages"),
    ("School", "school"), ("Groups", "groups"), ("Tuition", "tuition"), ("Students", "students"),
    ("FamilyAttendance", "attendance"), ("FamilyWeek", "week"),
];

/// Entries (or groups) in order, each with its tabs (or rows) in order.
type Table = Vec<(String, Vec<String>)>;

/// The text from `start` to the next `end`, without `//` comments.
fn between(source: &str, start: &str, end: &str) -> Result<String, String> {
    let code: String = source.lines().map(|l| format!("{}\n", l.split("//").next().unwrap_or(""))).collect();
    let from = code.find(start).ok_or_else(|| format!("`{start}` not found"))? + start.len();
    let len = code[from..].find(end).ok_or_else(|| format!("no `{end}` after `{start}`"))?;
    Ok(code[from..from + len].to_string())
}

fn name_at(text: &str) -> String {
    text.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect()
}

/// The identifier after each occurrence of `marker`, in source order.
fn after(text: &str, marker: &str) -> Vec<String> {
    text.match_indices(marker).map(|(i, _)| name_at(&text[i + marker.len()..])).collect()
}

/// The first quoted id of each `marker(` call: `place(\n "id"`.
fn quoted(chunk: &str) -> String {
    chunk.split_once('"').map_or_else(String::new, |(_, rest)| name_at(rest))
}

fn web_places(source: &str, role: &str) -> Result<Table, String> {
    let places = between(source, "pub const PLACES", "\n];")?;
    let shared = after(&between(source, "const TUITION", "\n];")?, "tab(\"");
    Ok(places
        .split("Place {")
        .filter(|c| c.contains(&format!("roles: {role},")))
        .map(|c| {
            let tabs = if c.contains("tabs: TUITION") { shared.clone() } else { after(c, "tab(\"") };
            (quoted(c), tabs)
        })
        .collect())
}

/// The apps' `place("id", …, tab("id", …))` calls inside one list.
fn app_places(source: &str, start: &str, end: &str) -> Result<Table, String> {
    Ok(between(source, start, end)?.split("place(").skip(1).map(|c| (quoted(c), after(c, "tab(\""))).collect())
}

fn web_rows(source: &str) -> Result<Table, String> {
    let mut out: Table = Vec::new();
    for c in between(source, "pub const ROWS", "\n];")?.split("row(\"").skip(1) {
        let (group, id) = (name_at(c), after(c, "tab(\"").concat());
        match out.last_mut() {
            Some((g, rows)) if *g == group => rows.push(id),
            _ => out.push((group, vec![id])),
        }
    }
    Ok(out)
}

/// `label` marks a group's own name; the rows are its `row("id"` calls.
fn app_rows(source: &str, start: &str, end: &str, label: &str) -> Result<Table, String> {
    Ok(between(source, start, end)?
        .split("AdminGroup(")
        .skip(1)
        .map(|c| (after(c, label).first().map_or_else(String::new, |g| g.replace('_', "-")), after(c, "row(\"")))
        .collect())
}

/// `Ok` when the app's table is the web's without the web-only ids, in the same order.
fn table_diff(what: &str, web: &Table, app: &Table) -> Option<String> {
    let web: Table = web
        .iter()
        .map(|(k, v)| (k.clone(), v.iter().filter(|id| !WEB_ONLY.contains(&id.as_str())).cloned().collect()))
        .collect();
    (web != *app).then(|| format!("{what}: web {web:?}, app {app:?}"))
}

/// The office's bar ends with «المدرسة», which the web adds after the list.
fn web_bar(source: &str, role: &str) -> Result<Vec<String>, String> {
    let bar = between(source, "pub fn bar", "\n}")?;
    let line = bar.lines().find(|l| l.contains(role) && l.contains("=> &[")).ok_or_else(|| format!("no bar for {role}"))?;
    let list = line.split_once("&[").map_or("", |(_, l)| l);
    let mut ids: Vec<String> = after(list, "\"").into_iter().filter(|id| !id.is_empty()).collect();
    if role == "Role::Director" {
        ids.push("school".into());
    }
    Ok(ids)
}

fn android_bar(layout: &str, roles: &str) -> Result<Vec<String>, String> {
    let line = between(layout, &format!("{roles} -> listOf("), "\n")?;
    let mut hits: Vec<(usize, String)> = line.match_indices("SchoolPage.").map(|(i, m)| (i, name_at(&line[i + m.len()..]))).collect();
    hits.extend(line.match_indices("messagesRoot").map(|(i, m)| (i, m.to_string())));
    hits.sort();
    Ok(hits
        .into_iter()
        .map(|(_, p)| BAR_IDS.iter().find(|(a, _)| *a == p).map_or_else(|| format!("SchoolPage.{p}"), |(_, id)| id.to_string()))
        .collect())
}

/// Differences between the web's table of places and the two apps'; empty when they agree. The two apps'
/// bars are held together by their own tests, so the bar is read from Android only.
pub fn phone_web_diff(root: &Path) -> Result<Vec<String>, String> {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).map_err(|e| format!("{p}: {e}"));
    let (web, android, ios) = (read(WEB_PLACES)?, read(ANDROID_SECTIONS)?, read(IOS_SECTIONS)?);
    let layout = read(ANDROID_LAYOUT)?;
    let mut diff = Vec::new();
    for (role, kotlin, swift) in TABLES {
        let places = web_places(&web, role)?;
        let a = app_places(&android, &format!("val {kotlin} = listOf("), "\n)\n")?;
        let i = app_places(&ios, &format!("let {swift}: [Place] = ["), "\n    ]\n")?;
        diff.extend(table_diff(&format!("{role} entries on Android"), &places, &a));
        diff.extend(table_diff(&format!("{role} entries on iPhone"), &places, &i));
    }
    let rows = web_rows(&web)?;
    let a = app_rows(&android, "val ADMIN = listOf(", "\n)\n", "R.string.")?;
    let i = app_rows(&ios, "let admin: [AdminGroup] = [", "\n    ]\n", "labelKey: \"")?;
    diff.extend(table_diff("Administration rows on Android", &rows, &a));
    diff.extend(table_diff("Administration rows on iPhone", &rows, &i));
    for (web_role, android_roles) in [
        ("Role::Director", "\"director\", \"administrator\""),
        ("Role::Teacher", "\"teacher\""),
        ("Role::FinanceOfficer", "\"finance_officer\""),
        ("_", "else"),
    ] {
        let (w, a) = (web_bar(&web, web_role)?, android_bar(&layout, android_roles)?);
        if w != a {
            diff.push(format!("{web_role} bar: web {w:?}, Android {a:?}"));
        }
    }
    Ok(diff)
}

#[cfg(test)]
mod places_tests {
    use super::*;

    const WEB: &str = "const TUITION: &[Tab] = &[\n    tab(\"tuition\"),\n];\npub const PLACES: &[Place] = &[\n    Place { id: \"today\", roles: OFFICE, tabs: &[\n        tab(\"today\"),\n        tab(\"absent\"),\n        tab(\"presence\"),\n    ] },\n    Place { id: \"tuition\", roles: OFFICE, tabs: TUITION },\n];";

    fn app(tabs: &str) -> Table {
        let source = format!("val X = listOf(\n    place(\n        \"today\", a,\n{tabs}\n    ),\n    place(\n        \"tuition\", a,\n        tab(\"tuition\", p),\n    ),\n)\n");
        app_places(&source, "val X = listOf(", "\n)\n").unwrap()
    }

    #[test]
    fn web_only_tabs_are_named_and_everything_else_must_match_in_order() {
        let web = web_places(WEB, "OFFICE").unwrap();
        assert_eq!(table_diff("t", &web, &app("tab(\"today\"), tab(\"absent\"),")), None);
        assert!(table_diff("t", &web, &app("tab(\"absent\"), tab(\"today\"),")).is_some(), "wrong order");
        assert!(table_diff("t", &web, &app("tab(\"today\"),")).is_some(), "missing tab");
        assert!(table_diff("t", &web, &app("tab(\"today\"), tab(\"absent\"), tab(\"new-page\"),")).is_some(), "unknown page");
    }
}
