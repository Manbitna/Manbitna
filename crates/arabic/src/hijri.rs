//! Hijri display dates from Gregorian dates, using the Umm al-Qura calendar (display only: local
//! moon-sighting dates can differ by a day; research R10).
//!
//! Source: the Umm al-Qura calendar of Saudi Arabia (KACST / Umm al-Qura University), as shipped in
//! the ICU `islamic-umalqura` calendar data (ICU covers 1300-1600 AH). The month-length table below
//! was extracted from ICU 77 (Node 22 `Intl`, calendar `islamic-umalqura`) by walking every
//! Gregorian day from 1999-04-17 (1 Muharram 1420) to 2077-11-16 (30 Dhu al-Hijjah 1500) and
//! recording month lengths. Range: 1420-01-01 AH to 1500-12-30 AH
//! (1999-04-17 to 2077-11-16 Gregorian). Outside it, conversion returns `None`.

/// A Hijri date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hijri {
    pub year: i32,
    /// 1..=12
    pub month: u32,
    /// 1..=30
    pub day: u32,
}

pub const FIRST_YEAR: i32 = 1420;
pub const LAST_YEAR: i32 = 1500;

/// One entry per Hijri year from 1420. Bit `i` (0-based) set means month `i + 1` has 30 days,
/// clear means 29 days.
const YEARS: [u16; 81] = [
    0xbd2, 0xbc4, 0xb89, 0xa95, 0x52d, 0x5ad, 0xb6a, 0x6d4, 0xdc9, 0xd92, 0xaa6, 0x956, 0x2ae,
    0x56d, 0x36a, 0xb55, 0xaaa, 0x94d, 0x49d, 0x95d, 0x2ba, 0x5b5, 0x5aa, 0xd55, 0xa9a, 0x92e,
    0x26e, 0x55d, 0xada, 0x6d4, 0x6a5, 0xb27, 0xa4d, 0x4ad, 0x56d, 0xb5a, 0x754, 0xf49, 0xe92,
    0xd26, 0xa56, 0x356, 0x6b5, 0xbaa, 0xb92, 0xb25, 0x68b, 0xa9b, 0x55a, 0xada, 0x5b4, 0xda9,
    0xb52, 0xa9a, 0x536, 0x276, 0x575, 0xaf2, 0x6d4, 0x6a9, 0x555, 0x2ad, 0x4bd, 0x9ba, 0x574,
    0xb69, 0xb52, 0xa95, 0x52d, 0xa5d, 0x4da, 0xad9, 0x6b2, 0xe95, 0xe2a, 0xc96, 0x92e, 0xaad,
    0x56a, 0xd65, 0xd4a,
];

/// Days since 1970-01-01 of the proleptic Gregorian date (Howard Hinnant's algorithm).
fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Length (29 or 30) of a Hijri month inside the table range.
pub fn month_length(year: i32, month: u32) -> Option<u32> {
    if !(FIRST_YEAR..=LAST_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let bits = YEARS[usize::try_from(year - FIRST_YEAR).ok()?];
    Some(if bits >> (month - 1) & 1 == 1 { 30 } else { 29 })
}

/// Convert a Gregorian date to Hijri (Umm al-Qura). `None` when the Gregorian date is invalid or
/// outside 1999-04-17..=2077-11-16.
pub fn from_gregorian(year: i32, month: u32, day: u32) -> Option<Hijri> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let anchor = days_from_civil(1999, 4, 17);
    let mut offset = days_from_civil(year, month, day) - anchor;
    if offset < 0 {
        return None;
    }
    for y in FIRST_YEAR..=LAST_YEAR {
        for m in 1..=12 {
            let len = i64::from(month_length(y, m)?);
            if offset < len {
                let h = Hijri {
                    year: y,
                    month: m,
                    day: u32::try_from(offset + 1).ok()?,
                };
                // Reject Gregorian dates that do not exist (e.g. 31 June): round trip check.
                return valid_gregorian(year, month, day).then_some(h);
            }
            offset -= len;
        }
    }
    None
}

fn valid_gregorian(y: i32, m: u32, d: u32) -> bool {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=max).contains(&d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(y: i32, m: u32, d: u32) -> Option<Hijri> {
        Some(Hijri {
            year: y,
            month: m,
            day: d,
        })
    }

    #[test]
    fn known_conversions() {
        // 1 Muharram 1420 (range start) and 1 Muharram 1447.
        assert_eq!(from_gregorian(1999, 4, 17), h(1420, 1, 1));
        assert_eq!(from_gregorian(2025, 6, 26), h(1447, 1, 1));
        // 1 Shawwal 1445 (Eid al-Fitr 2024) and 1 Ramadan 1447.
        assert_eq!(from_gregorian(2024, 4, 10), h(1445, 10, 1));
        assert_eq!(from_gregorian(2026, 2, 18), h(1447, 9, 1));
        assert_eq!(from_gregorian(2026, 2, 19), h(1447, 9, 2));
        // Day before 1 Ramadan 1447 is the last of Shaban.
        assert_eq!(from_gregorian(2026, 2, 17).map(|x| x.month), Some(8));
        assert_eq!(from_gregorian(2000, 1, 1), h(1420, 9, 24));
        assert_eq!(from_gregorian(2026, 11, 30), h(1448, 6, 20));
        // Range end.
        assert_eq!(from_gregorian(2077, 11, 16), h(1500, 12, 30));
    }

    #[test]
    fn out_of_range_and_invalid() {
        assert_eq!(from_gregorian(1999, 4, 16), None);
        assert_eq!(from_gregorian(2077, 11, 17), None);
        assert_eq!(from_gregorian(2026, 6, 31), None);
        assert_eq!(from_gregorian(2026, 2, 29), None);
        assert_eq!(from_gregorian(2026, 13, 1), None);
    }

    #[test]
    fn table_is_plausible() {
        let mut total = 0;
        for y in FIRST_YEAR..=LAST_YEAR {
            let year_days: u32 = (1..=12).map(|m| month_length(y, m).unwrap()).sum();
            assert!((353..=355).contains(&year_days), "{y}: {year_days}");
            total += i64::from(year_days);
        }
        // 1999-04-17 .. 2077-11-16 inclusive.
        let span = days_from_civil(2077, 11, 16) - days_from_civil(1999, 4, 17) + 1;
        assert_eq!(total, span);
        assert_eq!(month_length(1419, 1), None);
    }

    #[test]
    fn consecutive_days_advance_by_one() {
        let mut prev = from_gregorian(2026, 1, 1).unwrap();
        let start = days_from_civil(2026, 1, 1);
        for n in 1..400 {
            let (y, m, d) = civil_from_days(start + n);
            let cur = from_gregorian(y, m, d).unwrap();
            let next_in_month =
                cur.year == prev.year && cur.month == prev.month && cur.day == prev.day + 1;
            let new_month =
                cur.day == 1 && prev.day == month_length(prev.year, prev.month).unwrap();
            assert!(next_in_month || new_month, "{prev:?} -> {cur:?}");
            prev = cur;
        }
    }

    // Test-only inverse of `days_from_civil`.
    fn civil_from_days(z: i64) -> (i32, u32, u32) {
        let z = z + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400 + i64::from(m <= 2)) as i32;
        (y, m, d)
    }
}
