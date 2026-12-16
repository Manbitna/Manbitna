//! School settings (feature 001 T054; FR-003; data-model.md School).
//!
//! [`apply`] takes the school's current settings and an update (only the fields sent) and returns
//! the new settings, or the refused fields with the Fluent message that explains each. The palette
//! is checked against the curated catalog of feature 009 (`crates/design`): free colours are
//! impossible. The same function serves the web form and the JSON API, so both refuse the same
//! things. The stored typeface is no longer a choice (012 research R13): it is kept as read and
//! never changed here.
//!
//! Where a stored value is no longer offered (a retired palette, a time zone that is not on the
//! supported list but was set before), the school keeps it as long as it does not change it:
//! [`apply`] only refuses a value that differs from the current one.

use std::collections::BTreeMap;

/// The time zones a school can choose, as IANA names. The Worker compiles only these into
/// `chrono-tz` (`CHRONO_TZ_TIMEZONE_FILTER` in `.cargo/config.toml`, research R10); a test in
/// `crates/app` keeps the two in step. Every name exists in PostgreSQL's `pg_timezone_names`, which
/// the `schools_timezone` trigger checks.
pub const SUPPORTED_TIMEZONES: [&str; 27] = [
    "Africa/Algiers",
    "Africa/Cairo",
    "Africa/Casablanca",
    "Africa/Khartoum",
    "Africa/Nouakchott",
    "Africa/Tripoli",
    "Africa/Tunis",
    "America/New_York",
    "America/Toronto",
    "Asia/Amman",
    "Asia/Baghdad",
    "Asia/Bahrain",
    "Asia/Beirut",
    "Asia/Damascus",
    "Asia/Dubai",
    "Asia/Gaza",
    "Asia/Kuwait",
    "Asia/Muscat",
    "Asia/Qatar",
    "Asia/Riyadh",
    "Europe/Berlin",
    "Europe/Brussels",
    "Europe/Istanbul",
    "Europe/London",
    "Europe/Madrid",
    "Europe/Paris",
    "Europe/Rome",
];

/// Interface languages (`enabled_languages`, `default_language`).
pub const LANGUAGES: [&str; 3] = ["ar", "fr", "en"];
pub const DIGIT_SYSTEMS: [&str; 2] = ["arab", "latn"];
pub const MONTH_NAMES: [&str; 3] = ["maghreb", "mashreq", "egyptian"];
pub const CALENDAR_DISPLAYS: [&str; 3] = ["gregorian", "hijri", "both"];
pub const ATTENDANCE_MODES: [&str; 2] = ["daily", "per_session"];

/// Currencies whose minor unit has three decimals (ISO 4217); every other currency has two.
const THREE_DECIMALS: [&str; 7] = ["BHD", "IQD", "JOD", "KWD", "LYD", "OMR", "TND"];

/// Longest name, in characters. A 60-character Arabic name is the design case (quickstart V7).
pub const NAME_MAX: usize = 120;
pub const ADDRESS_MAX: usize = 300;

/// The settings a director or administrator can change: the school row without its slug, status
/// and logo (the logo has its own upload).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub name_ar: String,
    pub name_latin: Option<String>,
    pub timezone: String,
    pub currency: String,
    pub currency_minor_units: i16,
    /// ISO weekdays 1 to 7, sorted, at most three.
    pub weekend_days: Vec<i16>,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub default_language: String,
    /// In the order of [`LANGUAGES`].
    pub enabled_languages: Vec<String>,
    pub attendance_mode: String,
    pub phone_region: String,
    pub palette_id: String,
    /// The retired 009 typeface choice, read as stored and ignored (012 research R13).
    pub typeface: String,
    pub contact_phone: Option<String>,
    pub contact_email: Option<String>,
    pub contact_address: Option<String>,
}

/// An update: only the fields that are `Some` change. For the optional text fields, `Some(None)`
/// clears the value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsUpdate {
    pub name_ar: Option<String>,
    pub name_latin: Option<Option<String>>,
    pub timezone: Option<String>,
    pub currency: Option<String>,
    pub weekend_days: Option<Vec<i16>>,
    pub digit_system: Option<String>,
    pub month_names: Option<String>,
    pub calendar_display: Option<String>,
    pub default_language: Option<String>,
    pub enabled_languages: Option<Vec<String>>,
    pub attendance_mode: Option<String>,
    pub phone_region: Option<String>,
    pub palette_id: Option<String>,
    pub contact_phone: Option<Option<String>>,
    pub contact_email: Option<Option<String>>,
    pub contact_address: Option<Option<String>>,
}

/// The refused fields: field name (the JSON and form name) to the Fluent message id.
pub type Refused = BTreeMap<&'static str, &'static str>;

fn blank_to_none(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn one_of(value: &str, allowed: &[&str]) -> bool {
    allowed.contains(&value)
}

/// Whether `value` is a plausible email address: one `@`, a dotted domain, no spaces.
pub fn plausible_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !value.chars().any(char::is_whitespace)
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// A phone number as a school writes it: digits of either style, spaces, `+`, `-`, `.` and
/// parentheses, with 6 to 15 digits.
fn plausible_phone(value: &str) -> bool {
    let digits = value
        .chars()
        .filter(|c| arabic::digits::fold_digit(*c).is_some())
        .count();
    value.chars().all(|c| {
        arabic::digits::fold_digit(c).is_some() || matches!(c, ' ' | '+' | '-' | '.' | '(' | ')')
    }) && (6..=15).contains(&digits)
}

/// Minor units of a currency: three for the ISO three-decimal currencies, else two.
pub fn minor_units(currency: &str) -> i16 {
    if THREE_DECIMALS.contains(&currency) {
        3
    } else {
        2
    }
}

/// Applies `update` to `current`.
///
/// Refuses, field by field:
/// - `name_ar` blank or longer than [`NAME_MAX`]; `name_latin` and the contacts too long;
/// - a `palette_id` that is not in the catalog, or is retired and is not the current one
///   (`validation-palette-not-offered`);
/// - a `timezone` outside [`SUPPORTED_TIMEZONES`] (unless it is the current one);
/// - a `currency` that is not three capital letters; a `phone_region` that is not two;
/// - `weekend_days` with more than three days, a repeat or a day outside 1 to 7;
/// - an enumerated value outside its list;
/// - `enabled_languages` empty, or not containing `default_language`;
/// - an email or a phone number that does not look like one.
pub fn apply(current: &Settings, update: &SettingsUpdate) -> Result<Settings, Refused> {
    let mut out = current.clone();
    let mut refused = Refused::new();

    if let Some(name) = &update.name_ar {
        let name = name.trim();
        if name.is_empty() {
            refused.insert("name_ar", "validation-required");
        } else if name.chars().count() > NAME_MAX {
            refused.insert("name_ar", "validation-too-long");
        } else {
            out.name_ar = name.to_string();
        }
    }
    if let Some(name) = &update.name_latin {
        let name = blank_to_none(name);
        if name
            .as_deref()
            .is_some_and(|n| n.chars().count() > NAME_MAX)
        {
            refused.insert("name_latin", "validation-too-long");
        } else {
            out.name_latin = name;
        }
    }

    if let Some(zone) = &update.timezone {
        let zone = zone.trim();
        if zone == current.timezone || SUPPORTED_TIMEZONES.contains(&zone) {
            out.timezone = zone.to_string();
        } else {
            refused.insert("timezone", "validation-timezone-unsupported");
        }
    }
    if let Some(code) = &update.currency {
        let code = code.trim();
        if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
            out.currency = code.to_string();
            if code != current.currency {
                out.currency_minor_units = minor_units(code);
            }
        } else {
            refused.insert("currency", "validation-currency-invalid");
        }
    }
    if let Some(days) = &update.weekend_days {
        let mut days = days.clone();
        days.sort_unstable();
        let distinct = days.windows(2).all(|w| w[0] != w[1]);
        if days.len() <= 3 && distinct && days.iter().all(|d| (1..=7).contains(d)) {
            out.weekend_days = days;
        } else {
            refused.insert("weekend_days", "validation-weekend-days");
        }
    }

    for (field, value, allowed, slot) in [
        (
            "digit_system",
            &update.digit_system,
            &DIGIT_SYSTEMS[..],
            &mut out.digit_system,
        ),
        (
            "month_names",
            &update.month_names,
            &MONTH_NAMES[..],
            &mut out.month_names,
        ),
        (
            "calendar_display",
            &update.calendar_display,
            &CALENDAR_DISPLAYS[..],
            &mut out.calendar_display,
        ),
        (
            "attendance_mode",
            &update.attendance_mode,
            &ATTENDANCE_MODES[..],
            &mut out.attendance_mode,
        ),
    ] {
        if let Some(value) = value {
            let value = value.trim();
            if one_of(value, allowed) {
                *slot = value.to_string();
            } else {
                refused.insert(field, "validation-choice-invalid");
            }
        }
    }

    if let Some(region) = &update.phone_region {
        let region = region.trim();
        if region.len() == 2 && region.bytes().all(|b| b.is_ascii_uppercase()) {
            out.phone_region = region.to_string();
        } else {
            refused.insert("phone_region", "validation-phone-region-invalid");
        }
    }

    if let Some(id) = &update.palette_id {
        let id = id.trim();
        // Only an `offered` palette is a new choice; a school keeps a palette retired after it chose
        // it (009 FR-010), but cannot go back to one it left.
        if design::is_offered(id) || (id == current.palette_id && design::palette(id).is_some()) {
            out.palette_id = id.to_string();
        } else {
            refused.insert("palette_id", "validation-palette-not-offered");
        }
    }

    if let Some(lang) = &update.default_language {
        let lang = lang.trim();
        if one_of(lang, &LANGUAGES) {
            out.default_language = lang.to_string();
        } else {
            refused.insert("default_language", "validation-choice-invalid");
        }
    }
    if let Some(langs) = &update.enabled_languages {
        if langs.iter().all(|l| one_of(l.trim(), &LANGUAGES)) {
            out.enabled_languages = LANGUAGES
                .iter()
                .filter(|l| langs.iter().any(|x| x.trim() == **l))
                .map(|l| (*l).to_string())
                .collect();
        } else {
            refused.insert("enabled_languages", "validation-choice-invalid");
        }
    }
    if !refused.contains_key("enabled_languages") && !refused.contains_key("default_language") {
        if out.enabled_languages.is_empty() {
            refused.insert("enabled_languages", "validation-required");
        } else if !out.enabled_languages.contains(&out.default_language) {
            refused.insert("default_language", "validation-language-not-enabled");
        }
    }

    if let Some(phone) = &update.contact_phone {
        let phone = blank_to_none(phone);
        if phone.as_deref().is_some_and(|p| !plausible_phone(p)) {
            refused.insert("contact_phone", "validation-contact-phone-invalid");
        } else {
            out.contact_phone = phone;
        }
    }
    if let Some(email) = &update.contact_email {
        let email = blank_to_none(email).map(|e| e.to_lowercase());
        if email
            .as_deref()
            .is_some_and(|e| !plausible_email(e) || e.chars().count() > NAME_MAX)
        {
            refused.insert("contact_email", "validation-email-invalid");
        } else {
            out.contact_email = email;
        }
    }
    if let Some(address) = &update.contact_address {
        let address = blank_to_none(address);
        if address
            .as_deref()
            .is_some_and(|a| a.chars().count() > ADDRESS_MAX)
        {
            refused.insert("contact_address", "validation-too-long");
        } else {
            out.contact_address = address;
        }
    }

    if refused.is_empty() {
        Ok(out)
    } else {
        Err(refused)
    }
}

/// A campus name: trimmed, not blank, at most [`NAME_MAX`] characters.
pub fn campus_name(name: &str) -> Result<String, &'static str> {
    let name = name.trim();
    if name.is_empty() {
        Err("validation-required")
    } else if name.chars().count() > NAME_MAX {
        Err("validation-too-long")
    } else {
        Ok(name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sidr() -> Settings {
        Settings {
            name_ar: "مدرسة السدر".into(),
            name_latin: Some("Sidr School".into()),
            timezone: "Africa/Algiers".into(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "both".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into(), "fr".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    fn refuse(update: SettingsUpdate) -> Refused {
        apply(&sidr(), &update).unwrap_err()
    }

    #[test]
    fn an_empty_update_changes_nothing() {
        assert_eq!(apply(&sidr(), &SettingsUpdate::default()).unwrap(), sidr());
    }

    #[test]
    fn only_catalog_palettes_are_accepted_and_the_typeface_is_kept() {
        let ok = apply(
            &sidr(),
            &SettingsUpdate {
                palette_id: Some("nour".into()),
                ..Default::default()
            },
        )
        .unwrap();
        // The stored typeface is carried through untouched (012 research R13).
        assert_eq!(
            (ok.palette_id.as_str(), ok.typeface.as_str()),
            ("nour", "readex_pro")
        );
        for bad in ["#1D5C4A", "SIDR", "nope", "", "ink"] {
            let r = refuse(SettingsUpdate {
                palette_id: Some(bad.into()),
                ..Default::default()
            });
            assert_eq!(
                r.get("palette_id"),
                Some(&"validation-palette-not-offered"),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_retired_palette_is_kept_only_when_it_is_the_current_one() {
        // `ink` is in the catalog's palette lookup only if it is a palette; the launch catalog
        // retires none, so use the rule through a school whose palette is not offered.
        let retired = design::PALETTES.iter().find(|p| !p.offered);
        if let Some(p) = retired {
            let mut school = sidr();
            school.palette_id = p.id.to_string();
            let same = SettingsUpdate {
                palette_id: Some(p.id.to_string()),
                ..Default::default()
            };
            assert!(apply(&school, &same).is_ok());
            assert!(apply(&sidr(), &same).is_err());
        }
        // The current palette always stays selectable, an unknown one never does.
        let mut school = sidr();
        school.palette_id = "gone".into();
        let r = apply(
            &school,
            &SettingsUpdate {
                palette_id: Some("gone".into()),
                ..Default::default()
            },
        );
        assert_eq!(
            r.unwrap_err().get("palette_id"),
            Some(&"validation-palette-not-offered")
        );
    }

    #[test]
    fn the_time_zone_must_be_supported_unless_it_is_unchanged() {
        assert!(
            apply(
                &sidr(),
                &SettingsUpdate {
                    timezone: Some("Europe/Paris".into()),
                    ..Default::default()
                }
            )
            .is_ok()
        );
        for bad in ["Mars/Olympus", "algiers", "Asia/Tokyo", ""] {
            let r = refuse(SettingsUpdate {
                timezone: Some(bad.into()),
                ..Default::default()
            });
            assert_eq!(
                r.get("timezone"),
                Some(&"validation-timezone-unsupported"),
                "{bad}"
            );
        }
        let mut odd = sidr();
        odd.timezone = "Asia/Tokyo".into();
        assert!(
            apply(
                &odd,
                &SettingsUpdate {
                    timezone: Some("Asia/Tokyo".into()),
                    ..Default::default()
                }
            )
            .is_ok()
        );
    }

    #[test]
    fn weekend_days_are_zero_to_three_distinct_isoweekdays() {
        let ok = |d: Vec<i16>| {
            apply(
                &sidr(),
                &SettingsUpdate {
                    weekend_days: Some(d),
                    ..Default::default()
                },
            )
        };
        assert_eq!(ok(vec![]).unwrap().weekend_days, Vec::<i16>::new());
        assert_eq!(ok(vec![6, 5]).unwrap().weekend_days, vec![5, 6]);
        assert!(ok(vec![5, 6, 7]).is_ok());
        for bad in [vec![1, 2, 3, 4], vec![5, 5], vec![0], vec![8], vec![-1]] {
            assert_eq!(
                ok(bad.clone()).unwrap_err().get("weekend_days"),
                Some(&"validation-weekend-days"),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn the_default_language_must_be_enabled() {
        let r = refuse(SettingsUpdate {
            enabled_languages: Some(vec!["fr".into()]),
            ..Default::default()
        });
        assert_eq!(
            r.get("default_language"),
            Some(&"validation-language-not-enabled")
        );
        let r = refuse(SettingsUpdate {
            default_language: Some("en".into()),
            ..Default::default()
        });
        assert_eq!(
            r.get("default_language"),
            Some(&"validation-language-not-enabled")
        );
        let ok = apply(
            &sidr(),
            &SettingsUpdate {
                default_language: Some("fr".into()),
                enabled_languages: Some(vec!["fr".into(), "ar".into(), "fr".into()]),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            ok.enabled_languages,
            ["ar", "fr"],
            "canonical order, no repeats"
        );
        let r = refuse(SettingsUpdate {
            enabled_languages: Some(vec![]),
            ..Default::default()
        });
        assert_eq!(r.get("enabled_languages"), Some(&"validation-required"));
        let r = refuse(SettingsUpdate {
            enabled_languages: Some(vec!["de".into()]),
            ..Default::default()
        });
        assert_eq!(
            r.get("enabled_languages"),
            Some(&"validation-choice-invalid")
        );
    }

    #[test]
    fn the_phone_region_is_two_capital_letters() {
        assert!(
            apply(
                &sidr(),
                &SettingsUpdate {
                    phone_region: Some("FR".into()),
                    ..Default::default()
                }
            )
            .is_ok()
        );
        for bad in ["fr", "F", "FRA", "F1", "", "دز"] {
            let r = refuse(SettingsUpdate {
                phone_region: Some(bad.into()),
                ..Default::default()
            });
            assert_eq!(
                r.get("phone_region"),
                Some(&"validation-phone-region-invalid"),
                "{bad}"
            );
        }
    }

    #[test]
    fn choices_names_currency_and_contacts_are_checked() {
        let r = refuse(SettingsUpdate {
            digit_system: Some("roman".into()),
            month_names: Some("x".into()),
            calendar_display: Some("lunar".into()),
            attendance_mode: Some("never".into()),
            currency: Some("dzd".into()),
            name_ar: Some("   ".into()),
            contact_email: Some(Some("not an email".into())),
            contact_phone: Some(Some("abc".into())),
            ..Default::default()
        });
        for field in [
            "digit_system",
            "month_names",
            "calendar_display",
            "attendance_mode",
            "currency",
            "name_ar",
            "contact_email",
            "contact_phone",
        ] {
            assert!(r.contains_key(field), "{field}");
        }
        let long = "ا".repeat(NAME_MAX + 1);
        assert_eq!(
            refuse(SettingsUpdate {
                name_ar: Some(long),
                ..Default::default()
            })
            .get("name_ar"),
            Some(&"validation-too-long")
        );
        // The design case: a 60-character Arabic name.
        let sixty = "مدرسة الأمل "
            .repeat(6)
            .trim()
            .chars()
            .take(60)
            .collect::<String>();
        assert_eq!(sixty.chars().count(), 60);
        assert!(
            apply(
                &sidr(),
                &SettingsUpdate {
                    name_ar: Some(sixty),
                    ..Default::default()
                }
            )
            .is_ok()
        );
    }

    #[test]
    fn contacts_are_trimmed_and_can_be_cleared() {
        let ok = apply(
            &sidr(),
            &SettingsUpdate {
                contact_email: Some(Some(" Office@School.Example ".into())),
                contact_phone: Some(Some("٠٢١ ٢٣ ٤٥ ٦٧".into())),
                contact_address: Some(Some("  شارع الاستقلال  ".into())),
                name_latin: Some(Some("  ".into())),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(ok.contact_email.as_deref(), Some("office@school.example"));
        assert_eq!(ok.contact_phone.as_deref(), Some("٠٢١ ٢٣ ٤٥ ٦٧"));
        assert_eq!(ok.contact_address.as_deref(), Some("شارع الاستقلال"));
        assert_eq!(ok.name_latin, None);
        let cleared = apply(
            &ok,
            &SettingsUpdate {
                contact_email: Some(None),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(cleared.contact_email, None);
    }

    #[test]
    fn minor_units_follow_the_currency() {
        let ok = |c: &str| {
            apply(
                &sidr(),
                &SettingsUpdate {
                    currency: Some(c.into()),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        assert_eq!(ok("TND").currency_minor_units, 3);
        assert_eq!(ok("EUR").currency_minor_units, 2);
        assert_eq!(ok("DZD").currency_minor_units, 2);
    }

    #[test]
    fn campus_names_are_trimmed_and_bounded() {
        assert_eq!(campus_name("  الفرع الشرقي ").unwrap(), "الفرع الشرقي");
        assert_eq!(campus_name("  "), Err("validation-required"));
        assert_eq!(
            campus_name(&"ف".repeat(NAME_MAX + 1)),
            Err("validation-too-long")
        );
    }

    #[test]
    fn the_supported_zones_are_sorted_and_distinct() {
        let mut sorted = SUPPORTED_TIMEZONES;
        sorted.sort_unstable();
        assert_eq!(sorted, SUPPORTED_TIMEZONES);
        sorted.windows(2).for_each(|w| assert_ne!(w[0], w[1]));
        assert!(
            SUPPORTED_TIMEZONES.contains(&"Africa/Algiers")
                && SUPPORTED_TIMEZONES.contains(&"Europe/Paris")
        );
    }
}
