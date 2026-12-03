//! T011: check rules and catalog stability.

use std::path::Path;
use tokens::check::*;
use tokens::model::{Catalog, PaletteStatus, Tokens};
use tokens::schema::{parse_catalog, parse_tokens};

fn repo(path: &str) -> String {
    std::fs::read_to_string(format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn catalog() -> Catalog {
    parse_catalog(&repo("design/catalog.json")).unwrap()
}

fn tokens() -> Tokens {
    parse_tokens(&repo("design/tokens.json")).unwrap()
}

fn failed(r: &Report) -> Vec<String> {
    r.failures().iter().map(|l| l.name.clone()).collect()
}

#[test]
fn launch_catalog_passes_every_rule() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let r = check_all(&catalog(), &tokens(), Some(&PreviousCatalog::from(&catalog())), &root).unwrap();
    assert!(r.ok(), "{}", r.render());
    assert!(r.lines.len() > 100);
}

#[test]
fn white_on_main_below_4_5_fails_in_the_right_mode() {
    let t = tokens();
    // Light mode: a pale main.
    let mut c = catalog();
    c.palettes[0].light.main = "#C9A227".to_string();
    let r = check_palette(&c.palettes[0], &c, &t).unwrap();
    assert!(failed(&r).contains(&"sidr light: on_main on main".to_string()), "{}", r.render());
    // Dark mode: a pale dark main.
    let mut c = catalog();
    c.palettes[0].dark.main = "#7FB5A2".to_string();
    let r = check_palette(&c.palettes[0], &c, &t).unwrap();
    assert!(failed(&r).contains(&"sidr dark: on_main on main".to_string()), "{}", r.render());
    assert!(!failed(&r).contains(&"sidr light: on_main on main".to_string()));
}

#[test]
fn dark_main_must_stand_out_from_the_dark_page() {
    let mut c = catalog();
    c.palettes[0].dark.main = "#1D5C4A".to_string(); // about 2.2:1 on the Waha dark page
    let r = check_palette(&c.palettes[0], &c, &tokens()).unwrap();
    assert!(failed(&r).contains(&"sidr dark waha: main on page".to_string()), "{}", r.render());
}

#[test]
fn second_ui_below_3_fails() {
    let mut c = catalog();
    c.palettes[0].light.second_ui = "#C9A227".to_string(); // a raw gold: about 2.2:1 on the Waha page
    let r = check_palette(&c.palettes[0], &c, &tokens()).unwrap();
    assert!(failed(&r).contains(&"sidr light waha: second_ui on page".to_string()), "{}", r.render());
    let mut c = catalog();
    c.palettes[0].dark.second_ui = "#303030".to_string();
    let r = check_palette(&c.palettes[0], &c, &tokens()).unwrap();
    assert!(failed(&r).contains(&"sidr dark waha: second_ui on page".to_string()), "{}", r.render());
}

#[test]
fn every_style_is_checked_for_every_palette() {
    // A second style with a darker page: the palette's derived values no longer hold there.
    let mut c = catalog();
    c.styles[1].neutrals.light.bg = "#C9C2B5".to_string();
    let r = check_palette(&c.palettes[0], &c, &tokens()).unwrap();
    let f = failed(&r);
    assert!(f.iter().any(|n| n.starts_with("sidr light daftar:")), "{}", r.render());
    assert!(!f.iter().any(|n| n.starts_with("sidr light waha:")), "{}", r.render());
}

#[test]
fn a_hand_edited_derived_value_is_reported_as_stale() {
    let mut c = catalog();
    c.palettes[1].dark.main = "#4457BB".to_string();
    let r = check_derived_current(&c.palettes[1], &c).unwrap();
    assert_eq!(failed(&r), vec!["nour: derived values current".to_string()]);
    // Retired palettes are exempt: they keep whatever they had.
    c.palettes[1].status = PaletteStatus::Retired;
    assert!(check_derived_current(&c.palettes[1], &c).unwrap().ok());
}

#[test]
fn status_on_status_text_is_checked_against_each_fill() {
    let mut t = tokens();
    t.colour.get_mut("on_status").unwrap().dark = "#FFFFFF".to_string(); // white on light dark-mode fills
    let r = check_neutrals_and_status(&catalog(), &t).unwrap();
    assert!(failed(&r).iter().any(|n| n == "waha dark: on_status on present"), "{}", r.render());
    assert!(failed(&r).iter().any(|n| n == "waha dark: on_status on late"));
    assert!(!failed(&r).iter().any(|n| n.starts_with("waha light:")));
}

#[test]
fn neutral_rules_fail_when_a_figure_slips() {
    let mut c = catalog();
    c.styles[0].neutrals.light.stone = "#B0B5BB".to_string();
    c.styles[0].neutrals.dark.fg2 = "#555B62".to_string();
    c.styles[0].neutrals.light.on_rail = "#C9C2B5".to_string();
    let mut t = tokens();
    t.colour.get_mut("stone").unwrap().light = "#C0C5CB".to_string(); // unmarked falls back to tokens.json stone
    let r = check_neutrals_and_status(&c, &t).unwrap();
    let f = failed(&r);
    assert!(f.contains(&"waha light: stone on page".to_string()), "{}", r.render());
    assert!(f.contains(&"waha light: unmarked boundary on page".to_string()));
    assert!(f.contains(&"waha dark: fg2 on page".to_string()));
    assert!(f.contains(&"waha light: on_rail on rail".to_string()));
    assert!(!f.iter().any(|n| n.starts_with("daftar dark:")));
}

#[test]
fn the_ink_palette_on_main_is_checked_in_both_modes() {
    let mut t = tokens();
    // A dark-mode ink that is mid-grey cannot carry the page colour as text.
    t.colour.get_mut("ink").unwrap().dark = "#555B62".to_string();
    let r = check_neutrals_and_status(&catalog(), &t).unwrap();
    assert!(failed(&r).contains(&"ink dark: on_main on main".to_string()), "{}", r.render());
}

#[test]
fn dropping_an_id_from_the_previous_catalog_fails() {
    let prev = PreviousCatalog::from(&catalog());
    let mut cur = catalog();
    cur.palettes.retain(|p| p.id != "layl");
    let r = check_stability(&prev, &cur);
    assert_eq!(failed(&r), vec!["layl: still in the catalog".to_string()]);
    // Adding a palette is fine.
    let mut more = catalog();
    let mut extra = more.palettes[0].clone();
    extra.id = "fajr".to_string();
    more.palettes.push(extra);
    assert!(check_stability(&prev, &more).ok());
}

#[test]
fn a_retired_entry_keeping_its_values_passes() {
    let prev = PreviousCatalog::from(&catalog());
    let mut cur = catalog();
    cur.palettes[3].status = PaletteStatus::Retired;
    let r = check_stability(&prev, &cur);
    assert!(r.ok(), "{}", r.render());
    assert!(r.lines.iter().any(|l| l.name == "rumman: retired keeps its colours" && l.ok));
}

#[test]
fn a_retired_entry_that_changes_a_colour_fails() {
    let prev = PreviousCatalog::from(&catalog());
    let mut cur = catalog();
    cur.palettes[3].status = PaletteStatus::Retired;
    cur.palettes[3].light.main = "#8A1F3E".to_string();
    assert_eq!(failed(&check_stability(&prev, &cur)), vec!["rumman: retired keeps its colours".to_string()]);
    // A palette retired earlier stays retired and unchanged.
    let mut prev2 = catalog();
    prev2.palettes[3].status = PaletteStatus::Retired;
    let mut cur2 = prev2.clone();
    assert!(check_stability(&PreviousCatalog::from(&prev2), &cur2).ok());
    cur2.palettes[3].dark.second = "#000000".to_string();
    assert!(!check_stability(&PreviousCatalog::from(&prev2), &cur2).ok());
}

#[test]
fn dropping_a_typeface_or_a_style_fails() {
    let prev = PreviousCatalog::from(&catalog());
    let mut cur = catalog();
    cur.typefaces.retain(|t| t.id != "ibm_plex_sans_arabic");
    assert!(!check_stability(&prev, &cur).ok());
    let mut cur = catalog();
    cur.styles.retain(|s| s.id != "daftar");
    assert_eq!(failed(&check_stability(&prev, &cur)), vec!["style daftar: still in the catalog".to_string()]);
}

#[test]
fn the_009_catalog_loads_as_previous_and_its_typefaces_may_leave() {
    // The 009 catalog shape (no styles, `default_typeface`) still parses for `--previous`.
    let old = r##"{ "version": 1,
      "palettes": [{ "id": "sidr", "name_ar": "السدر", "name_en": "Sidr", "status": "offered",
        "light": { "main": "#1D5C4A", "second": "#C9A227", "second_ui": "#B38E14" },
        "dark":  { "main": "#2D6A57", "second": "#C9A227", "second_ui": "#C9A227" } }],
      "typefaces": [{ "id": "readex_pro" }, { "id": "rubik" }, { "id": "comic" }],
      "default_typeface": "readex_pro" }"##;
    let prev = PreviousCatalog::parse(old).unwrap();
    let r = check_stability(&prev, &catalog());
    assert_eq!(failed(&r), vec!["typeface comic: still in the catalog".to_string()], "{}", r.render());
}

#[test]
fn catalog_shape_rules() {
    let mut c = catalog();
    c.palettes[1].id = "sidr".to_string();
    assert!(!check_catalog_shape(&c).ok());
    let mut c = catalog();
    c.default_style = "daftar".to_string(); // a preview style cannot be the default
    assert!(!check_catalog_shape(&c).ok());
    let mut c = catalog();
    c.default_style = "nope".to_string();
    assert!(!check_catalog_shape(&c).ok());
    let mut c = catalog();
    c.styles[1].id = "waha".to_string();
    assert!(!check_catalog_shape(&c).ok());
    let mut c = catalog();
    c.styles[0].fonts.heading = "comic".to_string();
    assert!(!check_catalog_shape(&c).ok());
    let mut c = catalog();
    for p in &mut c.palettes {
        p.status = PaletteStatus::Retired;
    }
    assert!(!check_catalog_shape(&c).ok());
}

#[test]
fn typeface_coverage_reads_a_font_and_reports_missing_characters() {
    use tokens::font::{missing_chars, sample_chars, synthetic_font};
    let full = synthetic_font(&[(0x20, 0x7E), (0xA0, 0xFF), (0x60C, 0x61F), (0x621, 0x652), (0x660, 0x669)]);
    assert_eq!(missing_chars(&full).unwrap(), Vec::<char>::new());
    // Without the Arabic-Indic digits.
    let no_digits = synthetic_font(&[(0x20, 0x7E), (0xA0, 0xFF), (0x60C, 0x61F), (0x621, 0x652)]);
    let missing = missing_chars(&no_digits).unwrap();
    assert_eq!(missing.len(), 10);
    assert!(missing.iter().all(|c| ('\u{660}'..='\u{669}').contains(c)));
    // Latin-only font misses all Arabic.
    let latin = synthetic_font(&[(0x20, 0x7E), (0xA0, 0xFF)]);
    assert!(missing_chars(&latin).unwrap().len() > 28);
    assert!(sample_chars().contains(&'ة') && sample_chars().contains(&'é') && sample_chars().contains(&'٣'));
    // Garbage is an error, not a panic.
    assert!(missing_chars(b"not a font at all").is_err());
}

#[test]
fn typeface_coverage_check_uses_font_files_when_present() {
    use tokens::font::synthetic_font;
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-fonts");
    let font_dir = dir.join("android/app/src/main/res/font");
    std::fs::create_dir_all(&font_dir).unwrap();
    std::fs::write(font_dir.join("plex_arabic_600.ttf"), synthetic_font(&[(0x20, 0x7E)])).unwrap();
    for f in ["noto_kufi_arabic.ttf", "plex_arabic_400.ttf"] {
        let _ = std::fs::remove_file(font_dir.join(f));
    }
    let r = check_typefaces(&catalog(), &dir);
    // Every file of a typeface is checked on its own.
    assert_eq!(failed(&r), vec!["typeface ibm_plex_sans_arabic 600: coverage".to_string()], "{}", r.render());
    // The absent files are skipped, not failed.
    assert!(r.lines.iter().any(|l| l.name == "typeface ibm_plex_sans_arabic 400: coverage" && l.ok && l.note.contains("skipped")));
    assert!(r.lines.iter().any(|l| l.name == "typeface noto_kufi_arabic 400 700: coverage" && l.ok && l.note.contains("skipped")));
}

#[test]
fn icon_check_flags_missing_and_unlisted_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut t = tokens();
    assert!(check_icons(&t, &root).ok());
    t.icons.push(tokens::model::Icon { name: "no-such-icon".to_string(), mirror: false });
    assert!(!check_icons(&t, &root).ok());
    let mut t = tokens();
    t.icons.pop();
    let r = check_icons(&t, &root);
    assert!(!r.ok() && r.render().contains("not listed"), "{}", r.render());
}
