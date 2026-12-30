import Foundation

/// Money as 006 sends it: whole numbers of the currency's minor unit (R11). Nothing here uses a floating point
/// number, so no amount is ever rounded: what a person types is parsed by digits, what the school sends is
/// printed by digits.
struct SchoolMoney: Equatable, Sendable {
    /// Decimal places of the currency (0 to 3).
    var minorUnits: Int
    /// ISO 4217 code, for the symbol (`currency-DZD`).
    var currency: String
    var digits: SchoolDigits

    init(minorUnits: Int, currency: String, digits: SchoolDigits) {
        self.minorUnits = min(max(minorUnits, 0), 3)
        self.currency = currency
        self.digits = digits
    }

    /// The school's money from its verified context. While the school does not send its decimals
    /// (`currency_minor_units`), the code's usual ones are used: 3 for the dinars of the Gulf and the Maghreb that
    /// have them, 0 for the yen and the won, 2 otherwise.
    init(school: VerifiedSchool?) {
        let code = school?.currency ?? "DZD"
        self.init(
            minorUnits: school?.currencyMinorUnits ?? Self.usualMinorUnits(code), currency: code,
            digits: SchoolDigits(digitSystem: school?.digitSystem)
        )
    }

    static func usualMinorUnits(_ currency: String) -> Int {
        switch currency.uppercased() {
        case "JPY", "KRW", "VND", "XOF", "XAF", "XPF", "CLP", "ISK", "UGX", "PYG", "RWF": 0
        case "KWD", "BHD", "OMR", "JOD", "TND", "LYD", "IQD": 3
        default: 2
        }
    }

    private var scale: Int64 {
        var value: Int64 = 1
        for _ in 0..<minorUnits { value *= 10 }
        return value
    }

    // MARK: - Display

    /// "1 250.50" without the symbol, grouped by thousands, in the school's digits. A bidi-neutral string: wrap it
    /// with `isolate` (or use `text`) inside a sentence.
    func number(_ minor: Int64) -> String {
        let magnitude = minor.magnitude
        let divisor = UInt64(scale)
        let whole = magnitude / divisor
        let fraction = magnitude % divisor
        var digitsText = String(whole)
        var grouped = ""
        for (index, character) in digitsText.reversed().enumerated() {
            if index > 0, index % 3 == 0 { grouped.append("\u{202F}") }
            grouped.append(character)
        }
        digitsText = String(grouped.reversed())
        var result = digitsText
        if minorUnits > 0 {
            let padded = String(fraction)
            let zeros = String(repeating: "0", count: max(0, minorUnits - padded.count))
            result += (digits.arabicIndic ? "٫" : ".") + zeros + padded
        }
        return (minor < 0 ? "-" : "") + digits.format(result)
    }

    /// "1 250.50 د.ج" as one isolated run, so the sign, the digits and the symbol keep their order in a right-to-left line.
    func text(_ minor: Int64, symbol: String) -> String {
        // Its own isolate keeps a minus at the left of its digits.
        isolate("\(minor < 0 ? mbLtr(number(minor)) : number(minor))\u{A0}\(symbol)")
    }

    // MARK: - Entry

    /// What a person typed in the major unit ("1250", "1250.5", "١٢٥٠٫٥٠") as minor units; nil when it is not an
    /// amount, has more decimals than the currency, or is not above zero. Integer arithmetic only.
    func parse(_ text: String) -> Int64? {
        let latin = normalizeArabicDigits(text)
            .replacingOccurrences(of: "٫", with: ".").replacingOccurrences(of: ",", with: ".")
            .replacingOccurrences(of: "\u{202F}", with: "").replacingOccurrences(of: "\u{A0}", with: "")
            .replacingOccurrences(of: " ", with: "")
        guard !latin.isEmpty, latin.allSatisfy({ $0.isASCII && ($0.isNumber || $0 == ".") }) else { return nil }
        let parts = latin.split(separator: ".", maxSplits: 1, omittingEmptySubsequences: false)
        let wholeText = String(parts[0])
        let fractionText = parts.count > 1 ? String(parts[1]) : ""
        guard parts.count <= 2, !wholeText.isEmpty || !fractionText.isEmpty, fractionText.count <= minorUnits,
              let whole = wholeText.isEmpty ? 0 : Int64(wholeText)
        else { return nil }
        let padded = fractionText + String(repeating: "0", count: minorUnits - fractionText.count)
        guard let fraction = padded.isEmpty ? 0 : Int64(padded) else { return nil }
        let (scaled, overflow) = whole.multipliedReportingOverflow(by: scale)
        guard !overflow else { return nil }
        let (sum, overflowSum) = scaled.addingReportingOverflow(fraction)
        guard !overflowSum, sum > 0 else { return nil }
        return sum
    }

    /// A minor amount as a field's text in Latin digits ("1250.50"), for a pre-filled field.
    func fieldText(_ minor: Int64) -> String {
        let divisor = UInt64(scale)
        let whole = minor.magnitude / divisor
        guard minorUnits > 0 else { return "\(whole)" }
        let fraction = String(minor.magnitude % divisor)
        return "\(whole)." + String(repeating: "0", count: minorUnits - fraction.count) + fraction
    }
}
