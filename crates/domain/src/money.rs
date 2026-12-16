//! Money amounts as integers in the currency's minor unit (feature 006, research R11; constitution V).
//!
//! No floating point anywhere: an amount typed at the desk is parsed digit by digit into minor units,
//! and an amount is split into instalments by integer division.

/// Why a typed amount was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoneyError {
    /// Empty, or not a number.
    Invalid,
    /// More decimal places than the currency has.
    TooPrecise,
    /// Zero or below where a positive amount is required, or a minus sign.
    NotPositive,
    /// Does not fit in 64 bits.
    TooLarge,
}

/// Parses a positive amount typed in the currency's major unit (`"1250.5"`, `"١٢٥٠٫٥"`, `"12 000"`)
/// into minor units, for a currency with `minor_units` decimal places (0 to 4).
///
/// Accepts Western and Arabic-Indic digits, `.`, `,` (when it is the only separator and followed by
/// at most `minor_units` digits) or the Arabic decimal separator `٫` as the decimal point, and spaces,
/// non-breaking spaces and the Arabic thousands separator `٬` as grouping.
pub fn parse(input: &str, minor_units: u8) -> Result<i64, MoneyError> {
    let mut whole: Vec<u8> = Vec::new();
    let mut frac: Vec<u8> = Vec::new();
    let mut seen_point = false;
    for c in input.trim().chars() {
        let digit = match c {
            '0'..='9' => Some(c as u8 - b'0'),
            '\u{0660}'..='\u{0669}' => Some((c as u32 - 0x0660) as u8),
            '\u{06F0}'..='\u{06F9}' => Some((c as u32 - 0x06F0) as u8),
            _ => None,
        };
        match (digit, c) {
            (Some(d), _) if seen_point => frac.push(d),
            (Some(d), _) => whole.push(d),
            (None, '.' | '٫' | ',') if !seen_point => seen_point = true,
            (None, ' ' | '\u{00A0}' | '\u{202F}' | '٬') if !seen_point => {}
            (None, '-') => return Err(MoneyError::NotPositive),
            _ => return Err(MoneyError::Invalid),
        }
    }
    if whole.is_empty() && frac.is_empty() {
        return Err(MoneyError::Invalid);
    }
    if frac.len() > minor_units as usize {
        return Err(MoneyError::TooPrecise);
    }
    let mut value: i64 = 0;
    let digits = whole
        .iter()
        .chain(frac.iter())
        .copied()
        .chain(std::iter::repeat_n(0, minor_units as usize - frac.len()));
    for d in digits {
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(i64::from(d)))
            .ok_or(MoneyError::TooLarge)?;
    }
    if value <= 0 {
        return Err(MoneyError::NotPositive);
    }
    Ok(value)
}

/// Splits `amount` into `n` instalments that add up to it exactly: equal parts, the remainder on the
/// first ones. `n` of 0 gives no instalment.
pub fn split_even(amount: i64, n: u32) -> Vec<i64> {
    if n == 0 {
        return Vec::new();
    }
    let n64 = i64::from(n);
    let (base, rest) = (amount / n64, amount % n64);
    (0..n64).map(|i| base + i64::from(i < rest)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_by_the_currency_minor_units() {
        assert_eq!(parse("12000", 2), Ok(1_200_000));
        assert_eq!(parse("12 000.5", 2), Ok(1_200_050));
        assert_eq!(parse("1250.5", 3), Ok(1_250_500));
        assert_eq!(parse("1250", 0), Ok(1250));
        assert_eq!(parse("0.01", 2), Ok(1));
        assert_eq!(parse("12,5", 2), Ok(1250));
    }

    #[test]
    fn reads_arabic_indic_digits_and_separators() {
        assert_eq!(parse("١٢٬٠٠٠٫٥", 2), Ok(1_200_050));
        assert_eq!(parse("۴۰۰۰", 2), Ok(400_000));
    }

    #[test]
    fn refuses_what_is_not_a_positive_amount() {
        assert_eq!(parse("", 2), Err(MoneyError::Invalid));
        assert_eq!(parse("abc", 2), Err(MoneyError::Invalid));
        assert_eq!(parse("1.2.3", 2), Err(MoneyError::Invalid));
        assert_eq!(parse("1.234", 2), Err(MoneyError::TooPrecise));
        assert_eq!(parse("12.5", 0), Err(MoneyError::TooPrecise));
        assert_eq!(parse("-5", 2), Err(MoneyError::NotPositive));
        assert_eq!(parse("0", 2), Err(MoneyError::NotPositive));
        assert_eq!(parse("99999999999999999999", 2), Err(MoneyError::TooLarge));
    }

    #[test]
    fn splits_exactly() {
        assert_eq!(split_even(1000, 3), [334, 333, 333]);
        assert_eq!(split_even(1000, 3).iter().sum::<i64>(), 1000);
        assert_eq!(split_even(900, 3), [300, 300, 300]);
        assert!(split_even(900, 0).is_empty());
    }
}
