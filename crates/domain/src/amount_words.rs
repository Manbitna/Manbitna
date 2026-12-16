//! An amount in Arabic words, for the line «المبلغ بالحروف» of a receipt (feature 006 receipts
//! milestone, research R18).
//!
//! Integer arithmetic only, 0 to 999,999,999 whole units. The currency names come from a small table:
//! a currency that is not in it gives `None` and the receipt leaves the line out rather than guess.
//! The wording is for the Arabic review of `checklists/arabic-review.md` to confirm.

/// The four forms of a counted noun: one, two, three to ten, and eleven or more.
struct Forms {
    one: &'static str,
    two: &'static str,
    few: &'static str,
    many: &'static str,
}

struct Currency {
    code: &'static str,
    major: Forms,
    minor: Forms,
}

const fn forms(
    one: &'static str,
    two: &'static str,
    few: &'static str,
    many: &'static str,
) -> Forms {
    Forms {
        one,
        two,
        few,
        many,
    }
}

const CURRENCIES: [Currency; 7] = [
    Currency {
        code: "DZD",
        major: forms(
            "دينار جزائري",
            "ديناران جزائريان",
            "دنانير جزائرية",
            "دينار جزائري",
        ),
        minor: forms("سنتيم", "سنتيمان", "سنتيمات", "سنتيم"),
    },
    Currency {
        code: "MAD",
        major: forms("درهم مغربي", "درهمان مغربيان", "دراهم مغربية", "درهم مغربي"),
        minor: forms("سنتيم", "سنتيمان", "سنتيمات", "سنتيم"),
    },
    Currency {
        code: "TND",
        major: forms(
            "دينار تونسي",
            "ديناران تونسيان",
            "دنانير تونسية",
            "دينار تونسي",
        ),
        minor: forms("مليم", "مليمان", "مليمات", "مليم"),
    },
    Currency {
        code: "EGP",
        major: forms("جنيه مصري", "جنيهان مصريان", "جنيهات مصرية", "جنيه مصري"),
        minor: forms("قرش", "قرشان", "قروش", "قرش"),
    },
    Currency {
        code: "AED",
        major: forms(
            "درهم إماراتي",
            "درهمان إماراتيان",
            "دراهم إماراتية",
            "درهم إماراتي",
        ),
        minor: forms("فلس", "فلسان", "فلوس", "فلس"),
    },
    Currency {
        code: "EUR",
        major: forms("يورو", "يورو", "يورو", "يورو"),
        minor: forms("سنت", "سنتان", "سنتات", "سنت"),
    },
    Currency {
        code: "USD",
        major: forms(
            "دولار أمريكي",
            "دولاران أمريكيان",
            "دولارات أمريكية",
            "دولار أمريكي",
        ),
        minor: forms("سنت", "سنتان", "سنتات", "سنت"),
    },
];

const ONES: [&str; 20] = [
    "",
    "واحد",
    "اثنان",
    "ثلاثة",
    "أربعة",
    "خمسة",
    "ستة",
    "سبعة",
    "ثمانية",
    "تسعة",
    "عشرة",
    "أحد عشر",
    "اثنا عشر",
    "ثلاثة عشر",
    "أربعة عشر",
    "خمسة عشر",
    "ستة عشر",
    "سبعة عشر",
    "ثمانية عشر",
    "تسعة عشر",
];
const TENS: [&str; 10] = [
    "",
    "",
    "عشرون",
    "ثلاثون",
    "أربعون",
    "خمسون",
    "ستون",
    "سبعون",
    "ثمانون",
    "تسعون",
];
const HUNDREDS: [&str; 10] = [
    "",
    "مائة",
    "مائتان",
    "ثلاثمائة",
    "أربعمائة",
    "خمسمائة",
    "ستمائة",
    "سبعمائة",
    "ثمانمائة",
    "تسعمائة",
];

/// 1 to 999 in words, joined with «و».
fn below_thousand(n: u32) -> String {
    debug_assert!((1..1000).contains(&n));
    let mut parts: Vec<String> = Vec::new();
    if n >= 100 {
        parts.push(HUNDREDS[(n / 100) as usize].to_string());
    }
    let rest = n % 100;
    if rest > 0 {
        if rest < 20 {
            parts.push(ONES[rest as usize].to_string());
        } else {
            let (t, u) = (rest / 10, rest % 10);
            if u > 0 {
                parts.push(ONES[u as usize].to_string());
            }
            parts.push(TENS[t as usize].to_string());
        }
    }
    parts.join(" و")
}

/// A group of thousands or millions with its scale word: «ألف», «ألفان», «ثلاثة آلاف», «أحد عشر ألف».
fn scaled(n: u32, one: &str, two: &str, few: &str, many: &str) -> String {
    match n {
        1 => one.to_string(),
        2 => two.to_string(),
        3..=10 => format!("{} {few}", below_thousand(n)),
        _ => format!("{} {many}", below_thousand(n)),
    }
}

/// A whole number in words, `0..=999_999_999`. When `before_noun` is true, a bare dual scale
/// word directly preceding the counted noun drops its final «ن» («ألفا دينار», «مليونا دينار»).
fn number(n: u64, before_noun: bool) -> String {
    if n == 0 {
        return "صفر".to_string();
    }
    let millions = (n / 1_000_000) as u32;
    let thousands = ((n / 1000) % 1000) as u32;
    let rest = (n % 1000) as u32;
    let mut parts: Vec<String> = Vec::new();
    if millions > 0 {
        let two = if before_noun && thousands == 0 && rest == 0 {
            "مليونا"
        } else {
            "مليونان"
        };
        parts.push(scaled(millions, "مليون", two, "ملايين", "مليون"));
    }
    if thousands > 0 {
        let two = if before_noun && rest == 0 {
            "ألفا"
        } else {
            "ألفان"
        };
        parts.push(scaled(thousands, "ألف", two, "آلاف", "ألف"));
    }
    if rest > 0 {
        parts.push(below_thousand(rest));
    }
    parts.join(" و")
}

/// The number followed by its counted noun, in the form the number asks for. The form follows the last
/// two digits: 1 and 2 stand alone («دينار واحد», «ديناران»), 3 to 10 take the plural, others the singular.
fn counted(n: u64, f: &Forms) -> String {
    match n {
        1 => format!("{} واحد", f.one),
        2 => f.two.to_string(),
        _ => {
            let noun = match n % 100 {
                3..=10 => f.few,
                _ => f.many,
            };
            format!("{} {noun}", number(n, true))
        }
    }
}

/// `minor` is an amount in the currency's minor unit, `minor_units` its decimal places (0 to 4), and
/// `currency` the ISO code. `None` when the currency is not in the table, the amount is negative or
/// above 999,999,999 whole units, or the currency has fractions but `minor_units` is 0 and the amount
/// has none (that case is fine: it gives the whole amount).
pub fn amount_in_words(minor: i64, minor_units: u8, currency: &str) -> Option<String> {
    if minor < 0 || minor_units > 4 {
        return None;
    }
    let c = CURRENCIES.iter().find(|c| c.code == currency)?;
    let scale = 10u64.pow(u32::from(minor_units));
    let (whole, frac) = (minor as u64 / scale, minor as u64 % scale);
    if whole > 999_999_999 {
        return None;
    }
    if whole == 0 && frac == 0 {
        return Some(format!("صفر {}", c.major.one));
    }
    let mut parts: Vec<String> = Vec::new();
    if whole > 0 {
        parts.push(counted(whole, &c.major));
    }
    if frac > 0 {
        parts.push(counted(frac, &c.minor));
    }
    Some(parts.join(" و"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dzd(minor: i64) -> String {
        amount_in_words(minor, 2, "DZD").unwrap()
    }

    #[test]
    fn the_amounts_of_the_receipt_scenarios() {
        // US2 scenario 5: 8,500 DA. Scenario 6: 9,000 DA, with 5,000 and 3,500 on the lines.
        assert_eq!(dzd(850_000), "ثمانية آلاف وخمسمائة دينار جزائري");
        assert_eq!(dzd(900_000), "تسعة آلاف دينار جزائري");
        assert_eq!(dzd(500_000), "خمسة آلاف دينار جزائري");
        assert_eq!(dzd(350_000), "ثلاثة آلاف وخمسمائة دينار جزائري");
        assert_eq!(dzd(50_000), "خمسمائة دينار جزائري");
    }

    #[test]
    fn agreement_of_the_scale_words_and_the_counted_noun() {
        assert_eq!(dzd(1_000_100), "عشرة آلاف وواحد دينار جزائري");
        assert_eq!(dzd(200_000), "ألفا دينار جزائري");
        assert_eq!(dzd(250_000), "ألفان وخمسمائة دينار جزائري");
        assert_eq!(dzd(100_000), "ألف دينار جزائري");
        assert_eq!(dzd(1_200_000), "اثنا عشر ألف دينار جزائري");
        assert_eq!(dzd(100), "دينار جزائري واحد");
        assert_eq!(dzd(200), "ديناران جزائريان");
        assert_eq!(dzd(300), "ثلاثة دنانير جزائرية");
        assert_eq!(dzd(1100), "أحد عشر دينار جزائري");
        assert_eq!(dzd(10_100_000), "مائة وواحد ألف دينار جزائري");
        assert_eq!(dzd(100_000_000), "مليون دينار جزائري");
        assert_eq!(dzd(200_000_000), "مليونا دينار جزائري");
    }

    #[test]
    fn minor_units_are_spoken_after_the_whole_amount() {
        assert_eq!(dzd(125_050), "ألف ومائتان وخمسون دينار جزائري وخمسون سنتيم");
        assert_eq!(dzd(50), "خمسون سنتيم");
        assert_eq!(dzd(0), "صفر دينار جزائري");
        // Three minor units (TND): 1,250.500.
        assert_eq!(
            amount_in_words(1_250_500, 3, "TND").unwrap(),
            "ألف ومائتان وخمسون دينار تونسي وخمسمائة مليم"
        );
        // No minor unit at all.
        assert_eq!(
            amount_in_words(8500, 0, "DZD").unwrap(),
            "ثمانية آلاف وخمسمائة دينار جزائري"
        );
    }

    #[test]
    fn tens_put_the_unit_first() {
        assert_eq!(dzd(2_100), "واحد وعشرون دينار جزائري");
        assert_eq!(dzd(9_900), "تسعة وتسعون دينار جزائري");
        assert_eq!(dzd(1_500), "خمسة عشر دينار جزائري");
    }

    #[test]
    fn what_cannot_be_said_gives_none() {
        assert_eq!(amount_in_words(100, 2, "XXX"), None);
        assert_eq!(amount_in_words(-1, 2, "DZD"), None);
        assert_eq!(amount_in_words(100_000_000_000, 2, "DZD"), None);
        assert_eq!(amount_in_words(1, 5, "DZD"), None);
        // The upper bound itself is fine.
        assert!(amount_in_words(99_999_999_900, 2, "DZD").is_some());
    }
}
