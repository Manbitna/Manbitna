#![allow(clippy::approx_constant)] // 6.28 is a contrast figure from the R2 table, not tau
//! T009: WCAG contrast, OKLCH round-trips and lightness-shift derivation. Reproduces the values
//! of the research R2 table.

use tokens::colour::*;
use tokens::derive::{derived_values, main_dark, roles, second_ui_light};
use tokens::model::Mode;

fn hex(s: &str) -> Rgb {
    parse_hex(s).unwrap()
}

const WHITE: &str = "#FFFFFF";
const DARK_PAGE: &str = "#0E1012";

#[test]
fn hex_parse_and_format() {
    assert_eq!(parse_hex("#1d5c4a"), Some([0x1D, 0x5C, 0x4A]));
    assert_eq!(to_hex([0x1D, 0x5C, 0x4A]), "#1D5C4A");
    for bad in ["1D5C4A", "#1D5C4", "#1D5C4AA", "#GG5C4A", "", "#1D5C4é"] {
        assert_eq!(parse_hex(bad), None, "{bad}");
    }
}

#[test]
fn contrast_known_values() {
    assert!((contrast(hex("#000000"), hex(WHITE)) - 21.0).abs() < 1e-9);
    assert!((contrast(hex(WHITE), hex(WHITE)) - 1.0).abs() < 1e-9);
    // The classic AA boundary: #767676 on white is 4.54:1, #777777 is 4.48:1.
    assert!((contrast(hex("#767676"), hex(WHITE)) - 4.54).abs() < 0.005);
    assert!((contrast(hex("#777777"), hex(WHITE)) - 4.48).abs() < 0.005);
    // Symmetric.
    assert_eq!(contrast(hex("#1D5C4A"), hex(WHITE)), contrast(hex(WHITE), hex("#1D5C4A")));
}

#[test]
fn contrast_matches_data_model_figures() {
    let r = |a, b| (contrast_hex(a, b).unwrap() * 10.0).round() / 10.0;
    assert_eq!(r("#121417", WHITE), 18.5); // fg light
    assert_eq!(r("#EDEFF1", DARK_PAGE), 16.5); // fg dark
    assert_eq!(r("#5C6168", WHITE), 6.2);
    assert_eq!(r("#A1A7AE", DARK_PAGE), 7.9);
    assert_eq!(r("#868C94", WHITE), 3.4);
    assert_eq!(r("#6B7179", DARK_PAGE), 3.9);
    assert_eq!(r(WHITE, "#1F6D44"), 6.3);
    assert_eq!(r("#4FBF8B", DARK_PAGE), 8.3);
}

#[test]
fn oklch_round_trips_every_8_bit_colour_on_a_grid() {
    // Quantising to 8 bits after the round trip must give the colour back.
    for r in (0..=255u16).step_by(15) {
        for g in (0..=255u16).step_by(15) {
            for b in (0..=255u16).step_by(15) {
                let c = [r as u8, g as u8, b as u8];
                assert_eq!(oklch_to_rgb(rgb_to_oklch(c)), c, "{}", to_hex(c));
            }
        }
    }
}

#[test]
fn oklch_known_anchors() {
    let white = rgb_to_oklch(hex(WHITE));
    assert!((white.l - 1.0).abs() < 1e-4 && white.c < 1e-4);
    let black = rgb_to_oklch(hex("#000000"));
    assert!(black.l.abs() < 1e-9 && black.c < 1e-9);
    // sRGB red in OKLCH (reference: L 0.6280, C 0.2577, h 29.23 degrees).
    let red = rgb_to_oklch(hex("#FF0000"));
    assert!((red.l - 0.6280).abs() < 1e-3);
    assert!((red.c - 0.2577).abs() < 1e-3);
    assert!((red.h.to_degrees() - 29.23).abs() < 0.05);
}

#[test]
fn lightness_shift_keeps_hue_and_moves_lightness() {
    let c = hex("#1D5C4A");
    let k = rgb_to_oklch(c);
    let up = rgb_to_oklch(with_lightness(c, k.l + 0.1));
    assert!((up.l - (k.l + 0.1)).abs() < 0.005);
    assert!((up.h - k.h).abs() < 0.02, "hue drifted: {} vs {}", up.h, k.h);
    assert_eq!(with_lightness(c, k.l), c);
}

#[test]
fn gamut_clamp_keeps_lightness_and_stays_valid() {
    // A very chromatic colour pushed light is out of gamut: chroma must give way, not lightness.
    let k = Oklch { l: 0.95, c: 0.30, h: 2.0 };
    let rgb = oklch_to_rgb(k);
    let back = rgb_to_oklch(rgb);
    assert!((back.l - 0.95).abs() < 0.01);
    assert!(back.c < 0.30);
    // Extremes never panic and stay in range.
    assert_eq!(oklch_to_rgb(Oklch { l: 1.5, c: 0.0, h: 0.0 }), [255, 255, 255]);
    assert_eq!(oklch_to_rgb(Oklch { l: -0.2, c: 0.0, h: 0.0 }), [0, 0, 0]);
}

#[test]
fn blend_is_a_per_channel_mix() {
    assert_eq!(blend(hex("#000000"), hex(WHITE), 0.1), hex("#E6E6E6"));
    assert_eq!(blend(hex("#123456"), hex("#ABCDEF"), 0.0), hex("#ABCDEF"));
    assert_eq!(blend(hex("#123456"), hex("#ABCDEF"), 1.0), hex("#123456"));
}

/// Research R2 table: (id, light main, light second, mark shade, dark main, white on dark main,
/// dark main against the page).
const R2: [(&str, &str, &str, &str, &str, f64, f64); 8] = [
    ("sidr", "#1D5C4A", "#C9A227", "#B38E14", "#2D6A57", 6.34, 3.01),
    ("nour", "#2F3E9E", "#E8765C", "#E37158", "#4457BA", 6.33, 3.01),
    ("zaytoun", "#4D5B23", "#E3A82B", "#BE8A16", "#57652D", 6.35, 3.00),
    ("rumman", "#8A1F3D", "#E7A977", "#C18554", "#A53953", 6.34, 3.00),
    ("bahr", "#0E6474", "#E6C27A", "#B18E46", "#166979", 6.30, 3.02),
    ("layl", "#1E2A44", "#6BA6D9", "#5D98CA", "#51607D", 6.33, 3.01),
    ("teen", "#8C3B23", "#A8C47A", "#829C54", "#9A4830", 6.28, 3.04),
    ("khuzama", "#4B2F7A", "#C9A0DC", "#AC84BF", "#6C519F", 6.33, 3.01),
];

#[test]
fn derivation_reproduces_the_r2_table() {
    for (id, main, second, mark, dark_main, white_on_dark, vs_page) in R2 {
        assert_eq!(to_hex(second_ui_light(hex(second), &[hex(WHITE)])), mark, "{id} mark shade");
        assert_eq!(to_hex(main_dark(hex(main), &[hex(DARK_PAGE)])), dark_main, "{id} dark main");
        let w = contrast_hex(WHITE, dark_main).unwrap();
        let p = contrast_hex(dark_main, DARK_PAGE).unwrap();
        assert!((w - white_on_dark).abs() < 0.006, "{id}: white on dark main {w:.3}");
        assert!((p - vs_page).abs() < 0.006, "{id}: dark main vs page {p:.3}");
        assert!(contrast_hex(mark, WHITE).unwrap() >= 3.07, "{id} mark shade >= 3.07");
        assert!(contrast_hex(second, DARK_PAGE).unwrap() >= 6.5, "{id} second on dark page");
    }
}

#[test]
fn sidr_dark_main_is_the_task_example() {
    let d = to_hex(main_dark(hex("#1D5C4A"), &[hex(DARK_PAGE)]));
    assert_eq!(d, "#2D6A57");
    assert!((contrast_hex(WHITE, &d).unwrap() - 6.34).abs() < 0.005);
    assert!((contrast_hex(&d, DARK_PAGE).unwrap() - 3.01).abs() < 0.005);
}

#[test]
fn derived_values_tuple_and_dark_second_equals_light_second() {
    let [su, dm, ds, dsu] = derived_values("#1D5C4A", "#C9A227", &[hex(WHITE)], &[hex(DARK_PAGE)]).unwrap();
    assert_eq!((su.as_str(), dm.as_str()), ("#B38E14", "#2D6A57"));
    assert_eq!(ds, "#C9A227");
    assert_eq!(dsu, ds);
}

#[test]
fn derivation_is_a_no_op_for_colours_that_already_pass() {
    // Already dark enough against white (>= 3.05): unchanged.
    assert_eq!(second_ui_light(hex("#1D5C4A"), &[hex(WHITE)]), hex("#1D5C4A"));
    // Already stands out from the dark page: unchanged.
    assert_eq!(main_dark(hex("#6BA6D9"), &[hex(DARK_PAGE)]), hex("#6BA6D9"));
}

#[test]
fn derived_roles() {
    let main = hex("#1D5C4A");
    let r = roles(main, hex("#C9A227"), hex("#B38E14"), hex(WHITE), hex(WHITE), Mode::Light);
    // Pressed: 8% lower OKLCH lightness.
    let l = rgb_to_oklch(main).l;
    let lp = rgb_to_oklch(hex(&r.main_pressed)).l;
    assert!((lp - l * 0.92).abs() < 0.005, "{lp} vs {}", l * 0.92);
    // Tint: 10% main over the page.
    assert_eq!(r.main_tint, to_hex(blend(main, hex(WHITE), 0.1)));
    // Light main already reads as text on white.
    assert_eq!(r.main_text, "#1D5C4A");
    // Dark: main is only 3:1 on the page, so the text colour is lightened to 4.5:1.
    let dm = hex("#2D6A57");
    let rd = roles(dm, hex("#C9A227"), hex("#C9A227"), hex(DARK_PAGE), hex(WHITE), Mode::Dark);
    assert!(contrast_hex(&rd.main_text, DARK_PAGE).unwrap() >= 4.5);
    assert!(rgb_to_oklch(hex(&rd.main_text)).l > rgb_to_oklch(dm).l);
    assert_eq!(rd.on_main, "#FFFFFF");
}
