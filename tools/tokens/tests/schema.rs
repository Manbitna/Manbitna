//! T010: schema validation (contracts/tokens.schema.json).

use serde_json::{Value, json};
use tokens::schema::{Kind, parse_catalog, parse_tokens, validate};

fn repo(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn catalog() -> Value {
    serde_json::from_str(&repo("design/catalog.json")).unwrap()
}

fn tokens() -> Value {
    serde_json::from_str(&repo("design/tokens.json")).unwrap()
}

fn errors(kind: Kind, v: &Value) -> String {
    validate(kind, v).expect_err("expected the schema to reject this").join("\n")
}

#[test]
fn the_real_files_are_valid() {
    assert!(validate(Kind::Catalog, &catalog()).is_ok());
    assert!(validate(Kind::Tokens, &tokens()).is_ok());
    assert!(parse_catalog(&repo("design/catalog.json")).is_ok());
    assert!(parse_tokens(&repo("design/tokens.json")).is_ok());
}

#[test]
fn a_catalog_is_not_a_tokens_file_and_vice_versa() {
    assert!(validate(Kind::Tokens, &catalog()).is_err());
    assert!(validate(Kind::Catalog, &tokens()).is_err());
}

#[test]
fn malformed_hex_is_rejected() {
    for bad in ["1D5C4A", "#1d5c4a", "#1D5C4", "#1D5C4AFF", "#GG5C4A", "green"] {
        let mut c = catalog();
        c["palettes"][0]["light"]["main"] = json!(bad);
        let e = errors(Kind::Catalog, &c);
        assert!(e.contains("/palettes/0/light/main"), "{bad}: {e}");
    }
}

#[test]
fn malformed_typefaces_and_styles_are_rejected() {
    // A typeface needs at least one file, each with a CSS weight and repository paths.
    let mut c = catalog();
    c["typefaces"][0]["files"] = json!([]);
    assert!(errors(Kind::Catalog, &c).contains("/typefaces/0/files"));
    for bad in ["bold", "450", "400-700", "400 700 900"] {
        let mut c = catalog();
        c["typefaces"][1]["files"][0]["weight"] = json!(bad);
        assert!(errors(Kind::Catalog, &c).contains("/typefaces/1/files/0/weight"), "{bad}");
    }
    let mut c = catalog();
    c["typefaces"][1]["files"][0]["web_file"] = json!("fonts/plex.ttf");
    assert!(errors(Kind::Catalog, &c).contains("/typefaces/1/files/0/web_file"));
    // The 009 shape is gone.
    let mut c = catalog();
    c["default_typeface"] = json!("readex_pro");
    assert!(errors(Kind::Catalog, &c).contains("default_typeface"));
    // Styles: status, every neutral, lattice opacity within 0..1.
    let mut c = catalog();
    c["styles"][0]["status"] = json!("retired");
    assert!(errors(Kind::Catalog, &c).contains("/styles/0/status"));
    let mut c = catalog();
    c["styles"][0]["neutrals"]["dark"].as_object_mut().unwrap().remove("sunken");
    assert!(errors(Kind::Catalog, &c).contains("/styles/0/neutrals/dark"));
    let mut c = catalog();
    c["styles"][1]["lattice_opacity"]["light"] = json!(1.5);
    assert!(errors(Kind::Catalog, &c).contains("/styles/1/lattice_opacity/light"));
    let mut c = catalog();
    c.as_object_mut().unwrap().remove("default_style");
    assert!(validate(Kind::Catalog, &c).is_err());
}

#[test]
fn missing_second_ui_is_rejected_in_either_mode() {
    for mode in ["light", "dark"] {
        let mut c = catalog();
        c["palettes"][2][mode].as_object_mut().unwrap().remove("second_ui");
        let e = errors(Kind::Catalog, &c);
        assert!(e.contains("second_ui"), "{mode}: {e}");
        assert!(e.contains(&format!("/palettes/2/{mode}")), "{mode}: {e}");
    }
}

#[test]
fn other_catalog_shape_errors() {
    let mut c = catalog();
    c["palettes"][0]["id"] = json!("Sidr1");
    assert!(errors(Kind::Catalog, &c).contains("/palettes/0/id"));
    let mut c = catalog();
    c["palettes"][0]["status"] = json!("proposed");
    assert!(errors(Kind::Catalog, &c).contains("/palettes/0/status"));
    let mut c = catalog();
    c["palettes"][0]["surprise"] = json!(1);
    assert!(!validate(Kind::Catalog, &c).is_ok());
    let mut c = catalog();
    c["palettes"] = json!([]);
    assert!(!validate(Kind::Catalog, &c).is_ok());
    let mut c = catalog();
    c["typefaces"][0]["web_file"] = json!("fonts/readex.woff2");
    assert!(errors(Kind::Catalog, &c).contains("web_file"));
    let mut c = catalog();
    c["typefaces"][0]["weights"] = json!([400, 500]);
    assert!(!validate(Kind::Catalog, &c).is_ok());
}

#[test]
fn tokens_shape_errors() {
    // The neutral `on_status` is required.
    let mut t = tokens();
    t["colour"].as_object_mut().unwrap().remove("on_status");
    assert!(errors(Kind::Tokens, &t).contains("on_status"));
    // A pair needs both modes.
    let mut t = tokens();
    t["colour"]["bg"].as_object_mut().unwrap().remove("dark");
    assert!(errors(Kind::Tokens, &t).contains("/colour/bg"));
    // Motion is capped at 200 ms.
    let mut t = tokens();
    t["motion"]["base_ms"] = json!(400);
    assert!(errors(Kind::Tokens, &t).contains("/motion/base_ms"));
    // Type weights are from the loaded set.
    let mut t = tokens();
    t["type"]["body"]["weight"] = json!(300);
    assert!(errors(Kind::Tokens, &t).contains("/type/body/weight"));
    // Icon names are lowercase Lucide names.
    let mut t = tokens();
    t["icons"][0]["name"] = json!("Arrow_Left");
    assert!(errors(Kind::Tokens, &t).contains("/icons/0/name"));
}

#[test]
fn schema_valid_tokens_must_still_supply_what_generators_read() {
    // `scrim` is not required by the schema but the generators need it.
    let mut t = tokens();
    t["colour"].as_object_mut().unwrap().remove("scrim");
    let e = parse_tokens(&t.to_string()).unwrap_err().join("\n");
    assert!(e.contains("colour.scrim"), "{e}");
}

#[test]
fn bad_json_is_reported_not_panicked() {
    assert!(parse_catalog("{ nope").is_err());
    assert!(parse_tokens("").is_err());
}
