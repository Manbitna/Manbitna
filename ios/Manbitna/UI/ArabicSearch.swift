import Foundation

/// The one Arabic-tolerant comparison of the app (028 FR-028): More, the pickers, the groups list and the fee list
/// match the typed text against a name ignoring case, vowel marks, tatweel, hamza and alef forms, ya and alef maqsura,
/// ta marbuta, and Arabic-Indic digits.
enum ArabicSearch {
    private static let folds: [Character: Character] = [
        "أ": "ا", "إ": "ا", "آ": "ا", "ٱ": "ا", "ى": "ي", "ئ": "ي", "ة": "ه", "ؤ": "و",
        "٠": "0", "١": "1", "٢": "2", "٣": "3", "٤": "4", "٥": "5", "٦": "6", "٧": "7", "٨": "8", "٩": "9",
        "۰": "0", "۱": "1", "۲": "2", "۳": "3", "۴": "4", "۵": "5", "۶": "6", "۷": "7", "۸": "8", "۹": "9",
    ]

    static func key(_ text: String) -> String {
        var out = String.UnicodeScalarView()
        for scalar in text.lowercased().decomposedStringWithCanonicalMapping.unicodeScalars where scalar != "\u{0640}" && scalar.properties.generalCategory != .nonspacingMark {
            out.append(folds[Character(scalar)].map { Unicode.Scalar(String($0))! } ?? scalar)
        }
        return String(out).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Whether `name` holds everything typed in `query`; an empty query matches all.
    static func matches(_ name: String, _ query: String) -> Bool {
        let wanted = key(query)
        return wanted.isEmpty || key(name).contains(wanted)
    }
}
