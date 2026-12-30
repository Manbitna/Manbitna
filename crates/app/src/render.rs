//! Rendering with the school's settings (feature 001 T057; FR-003 to FR-005, FR-018, FR-022).
//!
//! Every page of a school wears that school's settings: the layout takes `data-palette` from the
//! school row and the default `data-style` ([`crate::page::layout_for_actor`]), and the numbers, month
//! names, calendar and clock below follow the school's digit style, month naming, calendar display
//! and time zone. [`SchoolFormat`] holds those settings; the Askama filters in [`filters`] apply them
//! in templates, and the same methods serve handlers that build strings themselves.
//!
//! ```text
//! {% import … %}                      (in the module of the template: `use crate::render::filters;`)
//! {{ count|digits(fmt) }}             Western or Arabic-Indic digits
//! {{ 3|month_name(fmt) }}             جانفي, آذار or مارس, or Janvier / March in French and English
//! {{ day|school_date(fmt) }}          15 جانفي 2026 · 26 رجب 1447 هـ   (Gregorian, Hijri or both)
//! {{ instant|school_time(fmt) }}      14:05 in the school's time zone
//! {{ day|session_day(fmt) }}          الخميس 15 جانفي, with the year when it is not the current one
//! {{ instant|school_datetime(fmt) }}  the session day and the time, in the school's time zone
//! ```
//!
//! Times are stored in UTC and shown in the school's zone (FR-005); a `NaiveDate` is already a
//! school-local calendar day and is never shifted. Hijri dates are the Umm al-Qura table of
//! `crates/arabic`, for display only. `chrono-tz` is compiled with only the zones a school can choose
//! (`CHRONO_TZ_TIMEZONE_FILTER` in `.cargo/config.toml`), so the Worker stays small.

use arabic::digits::{format_int, format_padded, localise_digits};
use arabic::hijri;
use arabic::months::{MonthNames, format_hijri, month_name};
use arabic::DigitSystem;
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use db::context::SchoolContext;
use i18n::{Lang, Translator};

/// How a school shows dates and numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalendarDisplay {
    Gregorian,
    Hijri,
    Both,
}

impl CalendarDisplay {
    pub fn from_code(code: &str) -> CalendarDisplay {
        match code {
            "hijri" => CalendarDisplay::Hijri,
            "both" => CalendarDisplay::Both,
            _ => CalendarDisplay::Gregorian,
        }
    }
}

/// A school's display settings, as pages apply them.
#[derive(Clone, Copy, Debug)]
pub struct SchoolFormat {
    pub digits: DigitSystem,
    pub months: MonthNames,
    pub calendar: CalendarDisplay,
    pub zone: Tz,
    /// The page's language: month names of Arabic pages follow `months`, French and English pages
    /// use their own names.
    pub lang: Lang,
    /// The school's day, which lets a session day drop the current year; `None` always keeps the year.
    today: Option<NaiveDate>,
    translator: Translator,
}

impl SchoolFormat {
    /// The operator console, outside any school: the operator's digits, Gregorian dates, UTC.
    pub fn console(tr: Translator) -> SchoolFormat {
        SchoolFormat { digits: tr.digits, months: MonthNames::Maghreb, calendar: CalendarDisplay::Gregorian, zone: Tz::UTC, lang: tr.lang, today: None, translator: tr }
    }

    /// The settings of a school row, for a page in the language of `tr`. A value the code does not
    /// know (it cannot be stored, but an old row is possible) falls back to the Algerian defaults:
    /// Western digits, Maghreb months, Gregorian, `Africa/Algiers`.
    pub fn new(school: &SchoolContext, tr: Translator) -> SchoolFormat {
        SchoolFormat {
            digits: DigitSystem::from_code(&school.digit_system).unwrap_or(DigitSystem::Latn),
            months: MonthNames::from_code(&school.month_names).unwrap_or(MonthNames::Maghreb),
            calendar: CalendarDisplay::from_code(&school.calendar_display),
            zone: school.timezone.parse::<Tz>().unwrap_or(Tz::Africa__Algiers),
            lang: tr.lang,
            today: Some(school.today),
            translator: tr,
        }
    }

    /// The settings read with a dispatch (050), where there is no request context.
    pub fn of(tr: Translator, months: &str, calendar: &str, zone: &str) -> SchoolFormat {
        SchoolFormat {
            months: MonthNames::from_code(months).unwrap_or(MonthNames::Maghreb),
            calendar: CalendarDisplay::from_code(calendar),
            zone: zone.parse::<Tz>().unwrap_or(Tz::Africa__Algiers),
            ..SchoolFormat::console(tr)
        }
    }

    pub fn with_months(mut self, months: MonthNames) -> SchoolFormat {
        self.months = months;
        self
    }

    /// The text with its digits in the school's style. Only digits change.
    pub fn digits(&self, text: &str) -> String {
        localise_digits(text, self.digits)
    }

    /// The name of a Gregorian month (1 to 12); empty for any other number.
    /// The twelve month names a date of this school can be written with: Gregorian, then Hijri.
    pub(crate) fn month_names(&self) -> Vec<Vec<String>> {
        let gregorian = (1..=12).map(|m| self.month_name(m)).collect();
        let hijri = (1..=12).map(|m| arabic::months::hijri_month_name(m).unwrap_or_default().to_string()).collect();
        vec![gregorian, hijri]
    }

    pub fn month_name(&self, month: u32) -> String {
        match self.lang {
            Lang::Ar => month_name(self.months, month).unwrap_or_default().to_string(),
            _ if (1..=12).contains(&month) => self.translator.t(&format!("month-{month}")),
            _ => String::new(),
        }
    }

    fn gregorian(&self, d: NaiveDate) -> String {
        format!(
            "{} {} {}",
            format_int(d.day().into(), self.digits),
            self.month_name(d.month()),
            format_int(d.year().into(), self.digits)
        )
    }

    fn hijri(&self, d: NaiveDate) -> Option<String> {
        let h = hijri::from_gregorian(d.year(), d.month(), d.day())?;
        Some(format!("{} {}", format_hijri(h, self.digits), self.translator.t("hijri-era-suffix")))
    }

    /// A calendar day as the school writes it: Gregorian, Hijri, or both (Gregorian first). A day
    /// outside the Hijri table is shown Gregorian only.
    pub fn date(&self, d: NaiveDate) -> String {
        match self.calendar {
            CalendarDisplay::Gregorian => self.gregorian(d),
            CalendarDisplay::Hijri => self.hijri(d).unwrap_or_else(|| self.gregorian(d)),
            CalendarDisplay::Both => match self.hijri(d) {
                Some(h) => format!("{} · {h}", self.gregorian(d)),
                None => self.gregorian(d),
            },
        }
    }

    /// A day in a week's column header: the year is in the week's range above it.
    pub fn day_month(&self, d: NaiveDate) -> String {
        match self.calendar {
            CalendarDisplay::Hijri => self.date(d),
            _ => format!("{} {}", format_int(d.day().into(), self.digits), self.month_name(d.month())),
        }
    }

    /// The day of a session: weekday, day and month, with the year when it is not the current one (009
    /// FR-036). A school that shows Hijri dates always reads the whole date.
    pub fn session_day(&self, d: NaiveDate) -> String {
        let weekday = self.translator.t(&format!("weekday-{}", d.weekday().number_from_monday()));
        let weekday = if self.lang == Lang::Fr { weekday.to_lowercase() } else { weekday };
        let short = self.calendar == CalendarDisplay::Gregorian && self.current_year() == Some(d.year());
        format!("{weekday} {}", if short { self.day_month(d) } else { self.date(d) })
    }

    /// The year a date written without one belongs to.
    pub(crate) fn current_year(&self) -> Option<i32> {
        self.today.map(|t| t.year())
    }

    /// `08:00–09:00` in the school's digits, the start first in either direction (009 FR-037). The marks
    /// beside the dash keep Arabic-Indic digits in order, which the isolate alone does not.
    pub fn time_range(&self, start: NaiveTime, end: NaiveTime) -> String {
        self.range_of(&start.format("%H:%M").to_string(), &end.format("%H:%M").to_string())
    }

    /// [`Self::time_range`] of two times already written `HH:MM`.
    pub fn range_of(&self, start: &str, end: &str) -> String {
        format!("\u{2066}{}\u{200e}–\u{200e}{}\u{2069}", self.digits(start), self.digits(end))
    }

    /// An instant on the school's wall clock.
    pub fn local(&self, at: DateTime<Utc>) -> NaiveDateTime {
        self.zone.from_utc_datetime(&at.naive_utc()).naive_local()
    }

    /// The school-local calendar day of an instant.
    pub fn local_date(&self, at: DateTime<Utc>) -> NaiveDate {
        self.local(at).date()
    }

    /// `HH:MM` in the school's zone, 24-hour, in the school's digits.
    pub fn time(&self, at: DateTime<Utc>) -> String {
        let t = self.local(at);
        format!(
            "{}:{}",
            format_padded(t.hour().into(), 2, self.digits),
            format_padded(t.minute().into(), 2, self.digits)
        )
    }

    /// The session day and the 24-hour time of an instant, in the school's zone (009 FR-036).
    pub fn datetime(&self, at: DateTime<Utc>) -> String {
        self.moment(self.local(at))
    }

    /// [`Self::datetime`] of a time already on the school's clock.
    pub fn moment(&self, local: NaiveDateTime) -> String {
        format!("{} {}", self.session_day(local.date()), self.digits(&local.format("%H:%M").to_string()))
    }

    /// The time of an absence (004 FR-043): a whole day by its day, several by the first and the last,
    /// anything else with its times.
    pub fn absence_range(&self, starts_at: DateTime<Utc>, ends_at: DateTime<Utc>) -> String {
        let (from, to) = (self.local(starts_at), self.local(ends_at));
        let words = |from: String, to: String| self.translator.t_args("absence-range", &i18n::Args::new().str("from", from).str("to", to));
        let midnight = NaiveTime::MIN;
        if from.time() == midnight && to.time() == midnight && to > from {
            let last = to.date().pred_opt().unwrap_or(to.date());
            return if last == from.date() {
                self.translator.t_args("absence-whole-day", &i18n::Args::new().str("day", self.session_day(last)))
            } else {
                words(self.session_day(from.date()), self.session_day(last))
            };
        }
        if from.date() == to.date() {
            return format!("{} {}", self.session_day(from.date()), self.time_range(from.time(), to.time()));
        }
        words(self.moment(from), self.moment(to))
    }

    /// The offset of the school's zone from UTC at `at`, as `+01:00`, for a sample line on the
    /// settings page.
    pub fn utc_offset(&self, at: DateTime<Utc>) -> String {
        let seconds = self.zone.offset_from_utc_datetime(&at.naive_utc()).fix().local_minus_utc();
        let sign = if seconds < 0 { '-' } else { '+' };
        let minutes = seconds.unsigned_abs() / 60;
        self.digits(&format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60))
    }
}

/// The Askama filters of the school's settings. Bring them into a template's module with
/// `use crate::render::filters;`.
pub mod filters {
    use std::fmt::Display;

    use askama::Values;
    use chrono::{DateTime, NaiveDate, Utc};

    use super::SchoolFormat;

    /// `{{ value|digits(fmt) }}`: any displayed number or text with the school's digits.
    #[askama::filter_fn]
    pub fn digits(value: impl Display, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.digits(&value.to_string()))
    }

    /// `{{ 3|month_name(fmt) }}`.
    #[askama::filter_fn]
    pub fn month_name(month: u32, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.month_name(month))
    }

    /// `{{ day|school_date(fmt) }}` for a `NaiveDate`.
    #[askama::filter_fn]
    pub fn school_date(day: &NaiveDate, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.date(*day))
    }

    /// `{{ day|session_day(fmt) }}` for a `NaiveDate`.
    #[askama::filter_fn]
    pub fn session_day(day: &NaiveDate, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.session_day(*day))
    }

    /// `{{ instant|school_time(fmt) }}` for a `DateTime<Utc>`.
    #[askama::filter_fn]
    pub fn school_time(at: &DateTime<Utc>, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.time(*at))
    }

    /// `{{ instant|school_datetime(fmt) }}` for a `DateTime<Utc>`.
    #[askama::filter_fn]
    pub fn school_datetime(at: &DateTime<Utc>, _: &dyn Values, fmt: &SchoolFormat) -> askama::Result<String> {
        Ok(fmt.datetime(*at))
    }
}

/// An amount of money (006 T009): `minor` in the currency's minor unit, shown with the school's
/// digits, thousands grouped by a narrow no-break space, the decimal separator of the digits (`٫`
/// with Arabic-Indic digits, `.` otherwise) and the localised symbol (`currency-DZD`, else the
/// code). Wrapped in `<bdi>` so a number never reorders an RTL line; render it with `|safe`.
pub fn format_amount(minor: i64, minor_units: u8, digits: DigitSystem, currency: &str, tr: &Translator) -> String {
    format!("<bdi>{}</bdi>", amount_text(minor, minor_units, digits, currency, tr))
}

/// [`format_amount`] without the `<bdi>`, for places that isolate the text themselves (a table cell
/// flagged `ltr`, an escaped template value).
pub fn amount_text(minor: i64, minor_units: u8, digits: DigitSystem, currency: &str, tr: &Translator) -> String {
    let scale = 10_i64.pow(u32::from(minor_units));
    let whole = arabic::digits::format_grouped(minor.abs() / scale, digits);
    let sign = if minor < 0 { "-" } else { "" };
    let number = if minor_units == 0 {
        format!("{sign}{whole}")
    } else {
        let sep = if digits == DigitSystem::Arab { '٫' } else { '.' };
        let frac = format_padded((minor.abs() % scale) as u64, minor_units.into(), digits);
        format!("{sign}{whole}{sep}{frac}")
    };
    let key = format!("currency-{currency}");
    let symbol = match tr.t(&key) {
        s if s == key => currency.to_string(),
        s => s,
    };
    format!("{number}\u{a0}{symbol}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use askama::Template;
    use chrono::TimeZone;
    use domain::settings::SUPPORTED_TIMEZONES;

    fn school(digits: &str, months: &str, calendar: &str, zone: &str) -> SchoolContext {
        SchoolContext {
            slug: "x".into(),
            status: "active".into(),
            name_ar: "مدرسة".into(),
            name_latin: None,
            timezone: zone.into(),
            today: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: digits.into(),
            month_names: months.into(),
            calendar_display: calendar.into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            logo_object_key: None,
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        }
    }

    fn fmt(digits: &str, months: &str, calendar: &str, zone: &str, lang: Lang) -> SchoolFormat {
        let d = DigitSystem::from_code(digits).unwrap();
        SchoolFormat::new(&school(digits, months, calendar, zone), Translator::new(lang, d))
    }

    const DAY: (i32, u32, u32) = (2026, 1, 15);

    /// 004 FR-043: a whole day reads as its day, several by the first and the last, the rest with their times.
    #[test]
    fn an_absence_is_written_as_the_school_reads_it() {
        let f = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Ar);
        let at = |d, h, m| Utc.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap() - chrono::Duration::hours(1);
        assert_eq!(f.absence_range(at(28, 0, 0), at(29, 0, 0)), "الاثنين 28 ديسمبر · اليوم كله");
        assert_eq!(f.absence_range(at(28, 0, 0), at(31, 0, 0)), "من الاثنين 28 ديسمبر إلى الأربعاء 30 ديسمبر");
        assert_eq!(f.absence_range(at(30, 10, 30), at(30, 15, 0)), "الأربعاء 30 ديسمبر \u{2066}10:30\u{200e}–\u{200e}15:00\u{2069}");
        assert_eq!(f.absence_range(at(29, 10, 30), at(30, 12, 0)), "من الثلاثاء 29 ديسمبر 10:30 إلى الأربعاء 30 ديسمبر 12:00");
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(DAY.0, DAY.1, DAY.2).unwrap()
    }

    #[test]
    fn sidr_and_nour_show_the_same_day_differently() {
        let sidr = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Ar);
        let nour = fmt("arab", "mashreq", "gregorian", "Europe/Paris", Lang::Ar);
        assert_eq!(sidr.date(day()), "15 جانفي 2026");
        assert_eq!(nour.date(day()), "١٥ كانون الثاني ٢٠٢٦");
        assert_eq!(sidr.month_name(8), "أوت");
        assert_eq!(nour.month_name(8), "آب");
        assert_eq!(fmt("latn", "egyptian", "gregorian", "Africa/Cairo", Lang::Ar).month_name(1), "يناير");
        assert_eq!(sidr.digits("12 / 2026"), "12 / 2026");
        assert_eq!(nour.digits("12 / 2026 abc"), "١٢ / ٢٠٢٦ abc");
    }

    #[test]
    fn the_calendar_display_follows_the_setting() {
        let both = fmt("latn", "maghreb", "both", "Africa/Algiers", Lang::Ar).date(day());
        assert!(both.starts_with("15 جانفي 2026 · "), "{both}");
        assert!(both.ends_with("هـ"), "{both}");
        let hijri = fmt("latn", "maghreb", "hijri", "Africa/Algiers", Lang::Ar).date(day());
        assert!(!hijri.contains("2026") && hijri.ends_with("هـ"), "{hijri}");
        assert_eq!(both, format!("15 جانفي 2026 · {hijri}"));
        // 15 January 2026 is 26 Rajab 1447 (Umm al-Qura).
        assert!(hijri.starts_with("26 رجب 1447"), "{hijri}");
        // Outside the Hijri table the day is still shown.
        let far = NaiveDate::from_ymd_opt(1700, 1, 1).unwrap();
        assert_eq!(fmt("latn", "maghreb", "hijri", "Africa/Algiers", Lang::Ar).date(far), "1 جانفي 1700");
    }

    #[test]
    fn french_and_english_pages_use_their_own_month_names() {
        assert_eq!(fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Fr).date(day()), "15 janvier 2026");
        assert_eq!(fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::En).date(day()), "15 January 2026");
        for lang in [Lang::Fr, Lang::En] {
            let f = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", lang);
            let names: std::collections::BTreeSet<String> = (1..=12).map(|m| f.month_name(m)).collect();
            assert_eq!(names.len(), 12);
            assert!(f.month_name(0).is_empty() && f.month_name(13).is_empty());
        }
    }

    #[test]
    fn times_are_shown_in_the_school_zone_and_digits() {
        // 14 January 2026 23:30 UTC is 00:30 on the 15th in Paris and 00:30 in Algiers (UTC+1 both).
        let at = Utc.with_ymd_and_hms(2026, 1, 14, 23, 30, 0).unwrap();
        let algiers = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Ar);
        assert_eq!(algiers.time(at), "00:30");
        assert_eq!(algiers.local_date(at), day());
        assert_eq!(algiers.datetime(at), "الخميس 15 جانفي 00:30");
        // In July Paris is UTC+2 and Algiers UTC+1: the same instant reads differently.
        let july = Utc.with_ymd_and_hms(2026, 7, 1, 12, 0, 0).unwrap();
        let paris = fmt("arab", "mashreq", "gregorian", "Europe/Paris", Lang::Ar);
        assert_eq!(paris.time(july), "١٤:٠٠");
        assert_eq!(algiers.time(july), "13:00");
        assert_eq!(paris.utc_offset(july), "+٠٢:٠٠");
        assert_eq!(algiers.utc_offset(july), "+01:00");
        let riyadh = fmt("latn", "egyptian", "gregorian", "Asia/Riyadh", Lang::Ar);
        assert_eq!(riyadh.utc_offset(july), "+03:00");
        assert_eq!(fmt("latn", "maghreb", "gregorian", "America/New_York", Lang::En).utc_offset(july), "-04:00");
    }

    #[test]
    fn a_session_day_keeps_the_year_unless_it_is_the_current_one() {
        let ar = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Ar);
        assert_eq!(ar.session_day(day()), "الخميس 15 جانفي");
        assert_eq!(ar.session_day(NaiveDate::from_ymd_opt(2025, 1, 15).unwrap()), "الأربعاء 15 جانفي 2025");
        assert_eq!(fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Fr).session_day(day()), "jeudi 15 janvier");
        assert!(fmt("latn", "maghreb", "hijri", "Africa/Algiers", Lang::Ar).session_day(day()).starts_with("الخميس 26 رجب 1447"));
        // A notice is read later, maybe in another year.
        let notice = SchoolFormat::of(Translator::new(Lang::Ar, DigitSystem::Latn), "maghreb", "gregorian", "Africa/Algiers");
        assert_eq!(notice.session_day(day()), "الخميس 15 جانفي 2026");
    }

    #[test]
    fn a_time_range_starts_with_its_start_in_both_digit_styles() {
        let at = |h| NaiveTime::from_hms_opt(h, 0, 0).unwrap();
        for (digits, expected) in [("latn", "\u{2066}08:00\u{200e}–\u{200e}09:00\u{2069}"), ("arab", "\u{2066}٠٨:٠٠\u{200e}–\u{200e}٠٩:٠٠\u{2069}")] {
            assert_eq!(fmt(digits, "maghreb", "gregorian", "Africa/Algiers", Lang::Ar).time_range(at(8), at(9)), expected, "009 FR-037");
        }
    }

    #[test]
    fn an_unknown_setting_falls_back_to_the_algerian_defaults() {
        let f = fmt("latn", "maghreb", "gregorian", "Nowhere/Land", Lang::Ar);
        assert_eq!(f.zone, Tz::Africa__Algiers);
        let s = SchoolFormat::new(&school("??", "??", "??", "Africa/Algiers"), Translator::new(Lang::Ar, DigitSystem::Latn));
        assert_eq!((s.digits, s.months, s.calendar), (DigitSystem::Latn, MonthNames::Maghreb, CalendarDisplay::Gregorian));
    }

    /// Every supported zone is compiled into `chrono-tz` (the build's filter, `.cargo/config.toml`),
    /// and the filter is applied.
    #[test]
    fn every_supported_zone_is_compiled_in_and_nothing_else_is() {
        for zone in SUPPORTED_TIMEZONES {
            assert!(zone.parse::<Tz>().is_ok(), "{zone} is supported but not compiled into chrono-tz: add it to CHRONO_TZ_TIMEZONE_FILTER");
        }
        for zone in ["Asia/Tokyo", "America/Los_Angeles", "Australia/Sydney", "Pacific/Auckland"] {
            assert!(zone.parse::<Tz>().is_err(), "{zone} is compiled in but is not supported: the filter is not applied");
        }
        // chrono-tz also keeps the aliases of a zone and the zones its aliases point at (about a
        // hundred and thirty names, against some six hundred unfiltered): the point is that the
        // table stays small, so a build without the filter fails here.
        let compiled = chrono_tz::TZ_VARIANTS.len();
        assert!(compiled < 200, "{compiled} zones are compiled in: CHRONO_TZ_TIMEZONE_FILTER is not applied");
    }

    #[derive(Template)]
    #[template(
        source = "{{ n|digits(fmt) }}|{{ 8|month_name(fmt) }}|{{ d|school_date(fmt) }}|{{ t|school_time(fmt) }}|{{ t|school_datetime(fmt) }}",
        ext = "txt"
    )]
    struct Probe<'a> {
        fmt: &'a SchoolFormat,
        n: u32,
        d: NaiveDate,
        t: DateTime<Utc>,
    }

    use super::filters;

    #[test]
    fn the_askama_filters_apply_the_school_format() {
        let at = Utc.with_ymd_and_hms(2026, 1, 14, 23, 30, 0).unwrap();
        let nour = fmt("arab", "mashreq", "gregorian", "Europe/Paris", Lang::Ar);
        let out = Probe { fmt: &nour, n: 2026, d: day(), t: at }.render().unwrap();
        assert_eq!(out, "٢٠٢٦|آب|١٥ كانون الثاني ٢٠٢٦|٠٠:٣٠|الخميس ١٥ كانون الثاني ٠٠:٣٠");
        let sidr = fmt("latn", "maghreb", "gregorian", "Africa/Algiers", Lang::Ar);
        let out = Probe { fmt: &sidr, n: 2026, d: day(), t: at }.render().unwrap();
        assert_eq!(out, "2026|أوت|15 جانفي 2026|00:30|الخميس 15 جانفي 00:30");
    }
    #[test]
    fn amounts_use_the_school_digits_grouping_and_minor_units() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        assert_eq!(format_amount(1_200_050, 2, DigitSystem::Latn, "XYZ", &tr), "<bdi>12\u{202F}000.50\u{a0}XYZ</bdi>");
        assert_eq!(format_amount(1_234_567, 3, DigitSystem::Latn, "XYZ", &tr), "<bdi>1\u{202F}234.567\u{a0}XYZ</bdi>");
        assert_eq!(format_amount(-5, 2, DigitSystem::Latn, "XYZ", &tr), "<bdi>-0.05\u{a0}XYZ</bdi>");
        assert_eq!(format_amount(700, 0, DigitSystem::Latn, "XYZ", &tr), "<bdi>700\u{a0}XYZ</bdi>");
        let tr = Translator::new(Lang::Ar, DigitSystem::Arab);
        assert_eq!(format_amount(1_200_050, 2, DigitSystem::Arab, "XYZ", &tr), "<bdi>١٢\u{202F}٠٠٠٫٥٠\u{a0}XYZ</bdi>");
        // DZD has its localised symbol.
        let dzd = format_amount(100, 2, DigitSystem::Latn, "DZD", &Translator::new(Lang::Ar, DigitSystem::Latn));
        assert!(dzd.ends_with("\u{a0}د.ج</bdi>"), "{dzd}");
    }

}
