import SwiftUI

/// The school's digit preference (`DisplaySettings.digit_system`: `arab` or `latn`), applied to
/// every figure the app composes itself (counts, times, dates). Figures that arrive inside a
/// server string keep what the server sent. Provided once, at the root, through
/// `\.schoolDigits` (015 FR-037). Port of Android `MbDigits`.
struct SchoolDigits: Equatable, Hashable, Sendable {
    var arabicIndic: Bool

    init(arabicIndic: Bool = false) {
        self.arabicIndic = arabicIndic
    }

    /// `arab` is the only value that switches the digits; anything else keeps Western digits.
    init(digitSystem: String?) {
        self.init(arabicIndic: digitSystem == "arab")
    }

    /// Rewrites every decimal digit of any script to the school's digits. A device-localized clock
    /// can already contain Arabic-Indic or Persian digits.
    func format(_ text: String) -> String {
        let zero: UInt32 = arabicIndic ? 0x0660 : 0x30
        var result = String.UnicodeScalarView()
        for scalar in text.unicodeScalars {
            if scalar.properties.generalCategory == .decimalNumber,
               let value = scalar.properties.numericValue,
               let mapped = Unicode.Scalar(zero + UInt32(value)) {
                result.append(mapped)
            } else {
                result.append(scalar)
            }
        }
        return String(result)
    }

    func format(_ number: Int) -> String {
        format(String(number))
    }
}

extension EnvironmentValues {
    @Entry var schoolDigits = SchoolDigits()
}
