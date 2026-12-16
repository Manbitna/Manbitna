//! Month names per school setting (`month_names`) and date formatting.

use crate::digits::{DigitSystem, format_int};
use crate::hijri::Hijri;

/// Naming style for Gregorian months.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonthNames {
    /// جانفي … ديسمبر (Algeria, Tunisia, Morocco).
    Maghreb,
    /// كانون الثاني … كانون الأول (Levant, Iraq).
    Mashreq,
    /// يناير … ديسمبر (Egypt, Gulf).
    Egyptian,
}

impl MonthNames {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "maghreb" => Some(Self::Maghreb),
            "mashreq" => Some(Self::Mashreq),
            "egyptian" => Some(Self::Egyptian),
            _ => None,
        }
    }
}

const MAGHREB: [&str; 12] = [
    "جانفي",
    "فيفري",
    "مارس",
    "أفريل",
    "ماي",
    "جوان",
    "جويلية",
    "أوت",
    "سبتمبر",
    "أكتوبر",
    "نوفمبر",
    "ديسمبر",
];
const MASHREQ: [&str; 12] = [
    "كانون الثاني",
    "شباط",
    "آذار",
    "نيسان",
    "أيار",
    "حزيران",
    "تموز",
    "آب",
    "أيلول",
    "تشرين الأول",
    "تشرين الثاني",
    "كانون الأول",
];
const EGYPTIAN: [&str; 12] = [
    "يناير",
    "فبراير",
    "مارس",
    "أبريل",
    "مايو",
    "يونيو",
    "يوليو",
    "أغسطس",
    "سبتمبر",
    "أكتوبر",
    "نوفمبر",
    "ديسمبر",
];
const HIJRI: [&str; 12] = [
    "محرم",
    "صفر",
    "ربيع الأول",
    "ربيع الآخر",
    "جمادى الأولى",
    "جمادى الآخرة",
    "رجب",
    "شعبان",
    "رمضان",
    "شوال",
    "ذو القعدة",
    "ذو الحجة",
];

/// Gregorian month name, `month` in 1..=12.
pub fn month_name(style: MonthNames, month: u32) -> Option<&'static str> {
    let i = usize::try_from(month.checked_sub(1)?).ok()?;
    match style {
        MonthNames::Maghreb => MAGHREB.get(i),
        MonthNames::Mashreq => MASHREQ.get(i),
        MonthNames::Egyptian => EGYPTIAN.get(i),
    }
    .copied()
}

/// Hijri month name, `month` in 1..=12.
pub fn hijri_month_name(month: u32) -> Option<&'static str> {
    HIJRI
        .get(usize::try_from(month.checked_sub(1)?).ok()?)
        .copied()
}

/// "30 نوفمبر 2026" (digits per setting). `None` for an invalid month.
pub fn format_gregorian(
    year: i32,
    month: u32,
    day: u32,
    style: MonthNames,
    digits: DigitSystem,
) -> Option<String> {
    let name = month_name(style, month)?;
    Some(format!(
        "{} {} {}",
        format_int(day.into(), digits),
        name,
        format_int(year.into(), digits)
    ))
}

/// "20 جمادى الآخرة 1448", without an era suffix; the caller adds "هـ" from the catalog.
pub fn format_hijri(h: Hijri, digits: DigitSystem) -> String {
    format!(
        "{} {} {}",
        format_int(h.day.into(), digits),
        hijri_month_name(h.month).unwrap_or(""),
        format_int(h.year.into(), digits)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for s in [
            MonthNames::Maghreb,
            MonthNames::Mashreq,
            MonthNames::Egyptian,
        ] {
            let mut names: Vec<_> = (1..=12).map(|m| month_name(s, m).unwrap()).collect();
            names.sort();
            names.dedup();
            // Mashreq and Maghreb/Egyptian all have 12 distinct names.
            assert_eq!(names.len(), 12);
            assert!(month_name(s, 0).is_none() && month_name(s, 13).is_none());
        }
        assert_eq!(month_name(MonthNames::Maghreb, 1), Some("جانفي"));
        assert_eq!(month_name(MonthNames::Maghreb, 8), Some("أوت"));
        assert_eq!(month_name(MonthNames::Mashreq, 1), Some("كانون الثاني"));
        assert_eq!(month_name(MonthNames::Mashreq, 12), Some("كانون الأول"));
        assert_eq!(month_name(MonthNames::Egyptian, 1), Some("يناير"));
        assert_eq!(hijri_month_name(9), Some("رمضان"));
        assert_eq!(MonthNames::from_code("maghreb"), Some(MonthNames::Maghreb));
    }

    #[test]
    fn formats_dates() {
        assert_eq!(
            format_gregorian(2026, 11, 30, MonthNames::Maghreb, DigitSystem::Latn).unwrap(),
            "30 نوفمبر 2026"
        );
        assert_eq!(
            format_gregorian(2026, 1, 5, MonthNames::Mashreq, DigitSystem::Arab).unwrap(),
            "٥ كانون الثاني ٢٠٢٦"
        );
        assert!(format_gregorian(2026, 13, 1, MonthNames::Maghreb, DigitSystem::Latn).is_none());
    }
}
