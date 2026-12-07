import Foundation

/// The school's own office number as the family home dials it (port of Android `home/family/SchoolContact.kt`,
/// 015 FR-040). A person's own number is never passed here: the home only ever has the school's.
enum SchoolContact {
    /// The number as the school entered it, trimmed; nil when there is none.
    static func cleaned(_ phone: String?) -> String? {
        guard let text = phone?.trimmingCharacters(in: .whitespacesAndNewlines), !text.isEmpty else { return nil }
        return text
    }

    /// The `tel:` target for the number, or nil when there is nothing safe to dial. Digits are normalised
    /// from Arabic-Indic forms, separators are dropped and only a leading plus is kept; fewer than five
    /// digits is not a phone number.
    static func dialTarget(_ phone: String?) -> String? {
        guard let text = cleaned(phone) else { return nil }
        var ascii = ""
        for scalar in text.unicodeScalars {
            switch scalar.value {
            case 0x30...0x39: ascii.unicodeScalars.append(scalar)
            case 0x0660...0x0669: ascii.append(Character(UnicodeScalar(0x30 + scalar.value - 0x0660)!))
            case 0x06F0...0x06F9: ascii.append(Character(UnicodeScalar(0x30 + scalar.value - 0x06F0)!))
            case 0x2B where ascii.isEmpty: ascii.append("+")
            default: break
            }
        }
        return ascii.filter(\.isNumber).count >= 5 ? ascii : nil
    }

    /// The URL that opens the phone's dialler with the number filled in; it never places the call itself.
    static func dialURL(_ phone: String?) -> URL? {
        dialTarget(phone).flatMap { URL(string: "tel:\($0)") }
    }
}
