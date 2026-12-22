use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn repository_has_full_web_and_android_component_parity() {
    let report = tokens::parity::check_parity(&repo_root()).expect("parity check should load");
    assert_eq!(report.rows.len(), 41, "expected all 41 contract components");
    assert!(
        report.failures().is_empty(),
        "parity gaps found:\n{}",
        report.render()
    );
}

#[test]
fn parity_fails_when_web_macro_or_android_composable_is_missing() {
    let dir = std::env::temp_dir().join(format!("manbitna-parity-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("specs/009-design-system/contracts")).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::WEB_DIR)).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::ANDROID_DIR)).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::IOS_DIR)).unwrap();

    fs::write(
        dir.join(tokens::parity::CONTRACT_PATH),
        "### 1. Button · زر\n### 2. Icon button · زر أيقونة\n",
    )
    .unwrap();
    // Component 1 has web macro only; component 2 has Android composable only.
    fs::write(dir.join(tokens::parity::WEB_DIR).join("actions.html"), "{% macro button(label) %}{% endmacro %}\n").unwrap();
    fs::write(dir.join(tokens::parity::ANDROID_DIR).join("Actions.kt"), "fun MbIconButton() {}\n").unwrap();

    let report = tokens::parity::check_parity(&dir).unwrap();
    assert_eq!(report.failures().len(), 2);
    assert_eq!(report.rows[0].android_missing, vec!["MbButton"]);
    assert_eq!(report.rows[1].web_missing, vec!["icon_button"]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ios_is_reported_missing_but_fails_only_when_required() {
    let dir = std::env::temp_dir().join(format!("manbitna-parity-ios-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("specs/009-design-system/contracts")).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::WEB_DIR)).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::ANDROID_DIR)).unwrap();
    fs::create_dir_all(dir.join(tokens::parity::IOS_DIR)).unwrap();

    fs::write(dir.join(tokens::parity::CONTRACT_PATH), "### 1. Button · زر\n### 2. Icon button · زر أيقونة\n### 32. Print document · وثيقة\n").unwrap();
    fs::write(dir.join(tokens::parity::WEB_DIR).join("c.html"), "{% macro button() %}{% endmacro %}{% macro icon_button() %}{% endmacro %}{% macro document() %}{% endmacro %}\n").unwrap();
    fs::write(dir.join(tokens::parity::ANDROID_DIR).join("C.kt"), "fun MbButton() {}\nfun MbIconButton() {}\nobject PrintDocument\n").unwrap();
    // Swift declarations with modifiers count; a function with a similar name does not satisfy a different symbol.
    fs::write(dir.join(tokens::parity::IOS_DIR).join("C.swift"), "public struct MbButton: View {}\nfinal class PrintDocument {}\nfunc MbIconButtonHelper() {}\n").unwrap();

    let relaxed = tokens::parity::check_parity_with(&dir, false).unwrap();
    assert!(relaxed.failures().is_empty(), "{}", relaxed.render());
    assert_eq!(relaxed.ios_missing().len(), 1);
    assert_eq!(relaxed.rows[1].ios_missing, vec!["MbIconButton"]);
    assert!(relaxed.render().contains("MISSING"));

    let strict = tokens::parity::check_parity_with(&dir, true).unwrap();
    assert_eq!(strict.failures().len(), 1);
    assert_eq!(strict.failures()[0].id, 2);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn phone_web_matches_android_and_a_removed_entry_fails() {
    use tokens::parity::{ANDROID_LAYOUT, ANDROID_SECTIONS, WEB_NAV, phone_web_diff};
    assert_eq!(phone_web_diff(&repo_root()).unwrap(), Vec::<String>::new());

    let dir = std::env::temp_dir().join(format!("manbitna-parity-web-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for path in [WEB_NAV, ANDROID_LAYOUT, ANDROID_SECTIONS] {
        fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
        fs::copy(repo_root().join(path), dir.join(path)).unwrap();
    }
    let nav = fs::read_to_string(dir.join(WEB_NAV)).unwrap();
    for (removed, expected) in [
        ("Nav(\"inventory\"),", "community section"),
        ("Nav(\"my-groups\"),", "community section"),
        ("rows.push(entry(&root, \"scan\"", "attendance section"),
        ("bar.push(entry(&root, \"scan\"", "Hub bar"),
    ] {
        assert!(nav.contains(removed), "{removed}");
        fs::write(dir.join(WEB_NAV), nav.replacen(removed, "", 1)).unwrap();
        let diff = phone_web_diff(&dir).unwrap();
        assert!(diff.iter().any(|d| d.starts_with(expected)), "{removed}: {diff:?}");
    }
    let _ = fs::remove_dir_all(&dir);
}
