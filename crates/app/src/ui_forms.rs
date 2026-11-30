//! View types for the input, choice, date and branding macros (feature 009 T040, T046-T048).
//!
//! The macros live in `templates/components/{inputs,choices,date,branding}.html`. They take
//! plain strings and these small structs; every visible string is supplied by the caller (from
//! the Fluent catalog in product pages), so nothing here carries user-facing words.

use design::{Palette, Typeface};

/// One option of a select, radio group or segmented control.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    /// A second line (radio groups only). Empty means none.
    pub hint: String,
    pub disabled: bool,
}

impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Choice {
            value: value.into(),
            label: label.into(),
            ..Choice::default()
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }

    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
}

/// The school's calendar settings and the date picker's button labels (feature 001 settings,
/// spec FR-018 and FR-022). All fields reach the island as data attributes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateCfg {
    /// Weekend days as JavaScript weekdays (0 = Sunday), comma separated: `"5,6"`.
    pub weekend: String,
    /// The first column of the week, same numbering.
    pub first_day: u8,
    /// `gregory`, `hijri` or `both`.
    pub calendar: &'static str,
    /// Locale of month and weekday names: `ar-DZ` (Maghreb names), `ar-SA`, `fr`, `en`.
    pub month_locale: String,
    /// `latn` (0-9) or `arab` (٠-٩).
    pub digits: &'static str,
    /// Accessible name of the button that opens the calendar.
    pub open_label: String,
    pub prev_label: String,
    pub next_label: String,
    pub close_label: String,
    /// Label of the second field of a range.
    pub to_label: String,
}

/// The palette tiles' typeface choices, from the catalog.
pub fn typeface_choices() -> Vec<Choice> {
    Typeface::ALL
        .iter()
        .map(|t| Choice::new(t.id(), t.family()))
        .collect()
}

/// Strings of the branding picker; the caller supplies them.
#[derive(Clone, Debug, Default)]
pub struct BrandingText {
    pub palette_legend: String,
    pub typeface_legend: String,
    pub preview_label: String,
    /// Sample school name and the person's role line in the preview header.
    pub school_name: String,
    pub school_role: String,
    pub button: String,
    pub notice: String,
    pub save: String,
}

/// Everything `ui::branding_picker` renders.
#[derive(Clone, Debug)]
pub struct BrandingPicker {
    /// Where the form posts (the school settings route of feature 001).
    pub action: String,
    /// `post` in products; the `/design` reference uses `get`, so a save applies the pick to the
    /// page through its query switches.
    pub method: &'static str,
    /// The school's current palette id, or empty outside a school.
    pub current_palette: String,
    pub current_typeface: String,
    pub palettes: Vec<&'static Palette>,
    pub typefaces: Vec<Choice>,
    pub text: BrandingText,
}

impl BrandingPicker {
    /// Offers every palette with status `offered`, plus the school's current one when it was
    /// retired (spec FR-010): a school never loses the palette it chose.
    pub fn new(
        action: impl Into<String>,
        catalog: &'static [Palette],
        current_palette: Option<&str>,
        current_typeface: Typeface,
        text: BrandingText,
    ) -> Self {
        BrandingPicker {
            action: action.into(),
            method: "post",
            current_palette: current_palette.unwrap_or_default().to_string(),
            current_typeface: current_typeface.id().to_string(),
            palettes: catalog
                .iter()
                .filter(|p| p.offered || Some(p.id) == current_palette)
                .collect(),
            typefaces: typeface_choices(),
            text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design::{Colours, PALETTES};

    const C: Colours = Colours {
        main: "#111111",
        main_pressed: "#111111",
        main_tint: "#EEEEEE",
        main_text: "#111111",
        second: "#222222",
        second_ui: "#222222",
        on_main: "#FFFFFF",
    };

    static CATALOG: [Palette; 3] = [
        Palette {
            id: "aaa",
            name_ar: "أ",
            name_en: "A",
            offered: true,
            light: C,
            dark: C,
        },
        Palette {
            id: "old",
            name_ar: "ق",
            name_en: "Old",
            offered: false,
            light: C,
            dark: C,
        },
        Palette {
            id: "bbb",
            name_ar: "ب",
            name_en: "B",
            offered: true,
            light: C,
            dark: C,
        },
    ];

    fn ids(b: &BrandingPicker) -> Vec<&str> {
        b.palettes.iter().map(|p| p.id).collect()
    }

    #[test]
    fn retired_palettes_are_hidden_unless_current() {
        let t = BrandingText::default();
        let none = BrandingPicker::new("/s", &CATALOG, Some("aaa"), Typeface::Rubik, t.clone());
        assert_eq!(ids(&none), ["aaa", "bbb"]);
        let keeps = BrandingPicker::new("/s", &CATALOG, Some("old"), Typeface::Rubik, t.clone());
        assert_eq!(ids(&keeps), ["aaa", "old", "bbb"]);
        let outside = BrandingPicker::new("/s", &CATALOG, None, Typeface::ReadexPro, t);
        assert_eq!(ids(&outside), ["aaa", "bbb"]);
        assert_eq!(outside.current_palette, "");
        assert_eq!(outside.current_typeface, "readex_pro");
    }

    #[test]
    fn the_launch_catalog_offers_eight_palettes_and_two_typefaces() {
        let b = BrandingPicker::new("/s", &PALETTES, None, Typeface::ReadexPro, Default::default());
        assert_eq!(b.palettes.len(), 8);
        assert_eq!(b.typefaces.len(), 2);
    }
}
