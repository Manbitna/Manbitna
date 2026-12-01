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
