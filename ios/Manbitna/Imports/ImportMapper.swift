import Foundation

/// A canonical import row as the server takes it (`ImportRowInput` of the 002 contract): every value
/// is text as read and mapped by the client; empty values are nil. Kept free of the generated module
/// so the golden file decodes straight into it; the wizard maps it to the generated type.
struct CanonicalImportRow: Codable, Equatable, Sendable {
    var rowNo: Int
    var student: CanonicalStudent
    var guardians: [CanonicalGuardian]

    enum CodingKeys: String, CodingKey {
        case rowNo = "row_no"
        case student
        case guardians
    }
}

struct CanonicalStudent: Codable, Equatable, Sendable {
    var nameAr: String?
    var nameLatin: String?
    var dateOfBirth: String?
    var sex: String?
    var schoolNumber: String?
    var enrolledOn: String?
    var adultLearner: String?
    var group: String?

    enum CodingKeys: String, CodingKey {
        case nameAr = "name_ar"
        case nameLatin = "name_latin"
        case dateOfBirth = "date_of_birth"
        case sex
        case schoolNumber = "school_number"
        case enrolledOn = "enrolled_on"
        case adultLearner = "adult_learner"
        case group
    }
}

struct CanonicalGuardian: Codable, Equatable, Sendable {
    var nameAr: String?
    var nameLatin: String?
    var relationship: String?
    var phone: String?
    var email: String?
    var priority: String?
    var receivesAttendance: String?
    var canSeeCharges: String?
    var isPayer: String?

    enum CodingKeys: String, CodingKey {
        case nameAr = "name_ar"
        case nameLatin = "name_latin"
        case relationship
        case phone
        case email
        case priority
        case receivesAttendance = "receives_attendance"
        case canSeeCharges = "can_see_charges"
        case isPayer = "is_payer"
    }
}

/// Header synonym matching and canonical row builder: exact mirror of Android `ImportMapper` and of
/// `suggest()` and `toRows()` in `static/js/import.js`.
enum ImportMapper {
    private static let keys: [(key: String, words: Set<String>)] = [
        ("g.phone", "هاتف الهاتف جوال الجوال موبايل tel telephone phone mobile portable gsm whatsapp واتساب"),
        ("g.email", "بريد البريد ايميل الايميل email mail courriel"),
        ("g.relationship", "صله القرابه قرابه علاقه relation relationship lien parente"),
        ("g.is_payer", "دافع الدافع payer payeur"),
        ("s.adult_learner", "بالغ بالغون adult adulte"),
        ("s.school_number", "رقم الرقم num numero no id matricule n"),
        ("s.date_of_birth", "الميلاد ميلاد birth birthdate dob naissance ne nee birthday"),
        ("s.sex", "الجنس جنس sex sexe gender genre"),
        ("s.enrolled_on", "التسجيل تسجيل الالتحاق enrolment enrollment inscription enrolled"),
        ("s.group", "المجموعه مجموعه الفوج فوج القسم قسم الصف صف الحلقه حلقه group groupe class classe"),
        ("*.name", "اسم الاسم name nom prenom الطالب التلميذ student eleve"),
    ].map { ($0.0, Set($0.1.split(separator: " ", omittingEmptySubsequences: false).map(String.init))) }

    private static let guardianWords = wordSet("ولي الولي اولياء الاب الام اب ام parent parents guardian tuteur pere mere father mother")
    private static let latinWords = wordSet("اللاتيني لاتيني latin latine")
    private static let nthWords: [(words: Set<String>, slot: Int)] = [
        (wordSet("ثاني الثاني ثانيه الثانيه second deuxieme 2eme"), 2),
        (wordSet("ثالث الثالث ثالثه الثالثه third troisieme 3eme"), 3),
    ]

    private static func wordSet(_ list: String) -> Set<String> {
        Set(list.split(separator: " ", omittingEmptySubsequences: false).map(String.init))
    }

    /// Arabic-Indic and Persian digits to ASCII.
    static func foldDigits(_ input: String) -> String {
        var out = String.UnicodeScalarView()
        for scalar in input.unicodeScalars {
            switch scalar.value {
            case 0x0660...0x0669: out.append(Unicode.Scalar(UInt8(0x30 + scalar.value - 0x0660)))
            case 0x06F0...0x06F9: out.append(Unicode.Scalar(UInt8(0x30 + scalar.value - 0x06F0)))
            default: out.append(scalar)
            }
        }
        return String(out)
    }

    private static func words(_ header: String) -> [String] {
        var folded = String.UnicodeScalarView()
        for scalar in foldDigits(header).lowercased().unicodeScalars {
            switch scalar {
            case "أ", "إ", "آ": folded.append("ا")
            case "ى": folded.append("ي")
            case "ة": folded.append("ه")
            default: folded.append(scalar)
            }
        }
        // NFD, then marks out (Latin accents, Arabic harakat and tatweel), then runs of anything but
        // [a-z0-9] and the Arabic block become one space.
        var out = String.UnicodeScalarView()
        var pendingSpace = false
        for scalar in String(folded).decomposedStringWithCanonicalMapping.unicodeScalars {
            switch scalar.value {
            case 0x0300...0x036F, 0x0610...0x061A, 0x064B...0x065F, 0x0640: continue
            case 0x61...0x7A, 0x30...0x39, 0x0600...0x06FF:
                if pendingSpace, !out.isEmpty { out.append(" ") }
                pendingSpace = false
                out.append(scalar)
            default:
                pendingSpace = true
            }
        }
        // Leading and trailing separators never produce a space, so there is nothing left to trim.
        return String(out).split(separator: " ", omittingEmptySubsequences: false).map(String.init)
    }

    /// Column index to target key (`s.name_ar`, `g1.phone`, ...). Each key is claimed once, by the
    /// first column that matches it.
    static func suggest(_ header: [String]) -> [Int: String] {
        var map: [Int: String] = [:]
        var taken = Set<String>()
        for (index, h) in header.enumerated() {
            let w = words(h)
            guard let hit = keys.first(where: { entry in w.contains { entry.words.contains($0) } }) else { continue }
            var key = hit.key
            if key == "*.name" {
                let isGuardian = w.contains { guardianWords.contains($0) }
                let hasLatin = h.unicodeScalars.contains { ($0.value >= 0x41 && $0.value <= 0x5A) || ($0.value >= 0x61 && $0.value <= 0x7A) }
                let hasArabic = h.unicodeScalars.contains { $0.value >= 0x0600 && $0.value <= 0x06FF }
                let isLatin = w.contains { latinWords.contains($0) } || (hasLatin && !hasArabic)
                key = "\(isGuardian ? "g" : "s").name_\(isLatin ? "latin" : "ar")"
            }
            if key.hasPrefix("g.") {
                let nth = nthWords.first { entry in w.contains { entry.words.contains($0) } }?.slot
                let digit = foldDigits(h).unicodeScalars.first { $0 == "1" || $0 == "2" || $0 == "3" }
                    .flatMap { Int(String($0)) }
                key = "g\(nth ?? digit ?? 1).\(key.dropFirst(2))"
            }
            if taken.insert(key).inserted {
                map[index] = key
            }
        }
        return map
    }

    static func toCanonicalRows(_ rows: [RawGridRow], mapping: [Int: String]) -> [CanonicalImportRow] {
        let ordered = mapping.sorted { $0.key < $1.key }
        return rows.map { row in
            var student = CanonicalStudent()
            // Slots sort by key ("g1" < "g2" < "g3"), like Android's `sortedMapOf`.
            var slots: [String: [String: String]] = [:]

            for (column, key) in ordered {
                guard column >= 0, column < row.cells.count else { continue }
                let value = row.cells[column].kotlinTrimmed
                if value.isEmpty { continue }
                guard let dot = key.firstIndex(of: ".") else { continue }
                let who = String(key[..<dot])
                let field = String(key[key.index(after: dot)...])
                if who == "s" {
                    switch field {
                    case "name_ar": student.nameAr = value
                    case "name_latin": student.nameLatin = value
                    case "date_of_birth": student.dateOfBirth = value
                    case "sex": student.sex = value
                    case "school_number": student.schoolNumber = value
                    case "enrolled_on": student.enrolledOn = value
                    case "adult_learner": student.adultLearner = value
                    case "group": student.group = value
                    default: break
                    }
                } else {
                    slots[who, default: [:]][field] = value
                }
            }

            let guardians = slots.keys.sorted().map { who -> CanonicalGuardian in
                let g = slots[who] ?? [:]
                return CanonicalGuardian(
                    nameAr: g["name_ar"],
                    nameLatin: g["name_latin"],
                    relationship: g["relationship"],
                    phone: g["phone"],
                    email: g["email"],
                    priority: g["priority"],
                    receivesAttendance: g["receives_attendance"],
                    canSeeCharges: g["can_see_charges"],
                    isPayer: g["is_payer"]
                )
            }
            return CanonicalImportRow(rowNo: row.rowNo, student: student, guardians: guardians)
        }
    }
}
