//! Design values for Manbitna (feature 009): palettes, typefaces, neutral and status colours.
//!
//! Everything in [`generated`] is produced by `tools/tokens` from `design/catalog.json` and
//! `design/tokens.json`; do not edit it. This crate has no dependencies and builds for
//! `wasm32-unknown-unknown`.

mod generated;
pub use generated::*;

fn channel(hex: &str, i: usize) -> Option<f64> {
    let v = u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()?;
    let c = f64::from(v) / 255.0;
    Some(if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) })
}

fn luminance(hex: &str) -> Option<f64> {
    if hex.len() != 7 || !hex.starts_with('#') {
        return None;
    }
    Some(0.2126 * channel(hex, 1)? + 0.7152 * channel(hex, 3)? + 0.0722 * channel(hex, 5)?)
}

/// WCAG 2.x contrast ratio of two `#RRGGBB` colours (1.0 to 21.0). `None` if either is malformed.
pub fn contrast_ratio(a: &str, b: &str) -> Option<f64> {
    let (la, lb) = (luminance(a)?, luminance(b)?);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    Some((hi + 0.05) / (lo + 0.05))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_of_black_and_white_is_21() {
        let r = contrast_ratio("#000000", "#FFFFFF").unwrap();
        assert!((r - 21.0).abs() < 1e-9);
        assert_eq!(contrast_ratio("#FFFFFF", "#000000"), Some(r));
    }

    #[test]
    fn malformed_colours_are_none() {
        assert_eq!(contrast_ratio("FFFFFF", "#000000"), None);
        assert_eq!(contrast_ratio("#GGGGGG", "#000000"), None);
        assert_eq!(contrast_ratio("#FFF", "#000000"), None);
        assert_eq!(contrast_ratio("#FFFFFF1A", "#000000"), None);
    }

    #[test]
    fn every_palette_holds_white_text_in_both_modes() {
        for p in PALETTES.iter() {
            for c in [&p.light, &p.dark] {
                assert!(contrast_ratio(c.on_main, c.main).unwrap() >= 4.5, "{}", p.id);
            }
        }
    }

    #[test]
    fn ink_palette_flips_on_main_with_the_page() {
        assert_eq!(INK.light.on_main, "#FFFFFF");
        assert_eq!(INK.dark.on_main, "#0E1012");
        assert!(contrast_ratio(INK.dark.on_main, INK.dark.main).unwrap() >= 4.5);
    }

    #[test]
    fn lookup_and_offering() {
        assert_eq!(palette("sidr").unwrap().name_ar, "السدر");
        assert!(is_offered("layl"));
        assert!(!is_offered("ink"));
        assert!(!is_offered("nope"));
        assert!(palette("nope").is_none());
    }

    #[test]
    fn typeface_ids_round_trip() {
        for t in Typeface::ALL {
            assert_eq!(Typeface::from_id(t.id()), Some(t));
        }
        assert_eq!(Typeface::from_id("comic"), None);
        assert_eq!(DEFAULT_TYPEFACE, Typeface::ReadexPro);
        assert_eq!(DEFAULT_TYPEFACE.family(), "Readex Pro");
    }

    #[test]
    fn status_and_neutrals_are_present() {
        assert_eq!(STATUS_LIGHT.present, "#22774A");
        assert_eq!(STATUS_DARK.unmarked, NEUTRALS_DARK.stone);
        assert_eq!(NEUTRALS_LIGHT.bg, "#FFFFFF");
    }
}
