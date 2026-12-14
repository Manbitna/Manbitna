import SwiftUI
import Students002

/// Words for the 002 domain values (port of Android `StudentLabels`, Arabic grammatical gender per FR-002).
/// Every string is a Fluent id of the shared catalog.
enum StudentLabels {
    static func status(_ status: StudentSchemas.StudentStatus, sex: StudentSchemas.Sex? = nil, _ l10n: L10n) -> String {
        let suffix = sex == .female ? "female" : "male"
        return switch status {
        case .applicant: l10n.t("student-status-applicant")
        case .enrolled: l10n.t("student-status-enrolled-\(suffix)")
        case .withdrawn: l10n.t("student-status-withdrawn-\(suffix)")
        case .graduated: l10n.t("student-status-graduated-\(suffix)")
        }
    }

    static func relationship(_ relationship: StudentSchemas.Relationship, sex: StudentSchemas.Sex? = nil, _ l10n: L10n) -> String {
        switch relationship {
        case .mother: l10n.t("relationship-mother")
        case .father: l10n.t("relationship-father")
        case .grandmother: l10n.t("relationship-grandmother")
        case .grandfather: l10n.t("relationship-grandfather")
        case .aunt: l10n.t("relationship-aunt")
        case .uncle: l10n.t("relationship-uncle")
        case .sibling: l10n.t("relationship-sibling")
        case .legalGuardian: l10n.t("relationship-legal-guardian")
        case .other: l10n.t("relationship-other")
        case ._self: l10n.t(sex == .female ? "relationship-self-female" : "relationship-self-male")
        }
    }

    /// Android `Relationship.assignable`: every relationship a link can be given, except `self`.
    static let assignable: [StudentSchemas.Relationship] = StudentSchemas.Relationship.allCases.filter { $0 != ._self }

    static func attention(_ attention: StudentSchemas.Attention, _ l10n: L10n) -> String {
        switch attention {
        case .noGuardian: l10n.t("attention-no-guardian")
        case .noPhone: l10n.t("attention-no-phone")
        case .unverifiedPhone: l10n.t("attention-unverified-phone")
        case .unverifiedLink: l10n.t("attention-unverified-link")
        case .noPayer: l10n.t("attention-no-payer")
        }
    }

    static func sex(_ sex: StudentSchemas.Sex, _ l10n: L10n) -> String {
        l10n.t(sex == .male ? "sex-male" : "sex-female")
    }

    static func document(_ document: StudentSchemas.VerificationDocument, _ l10n: L10n) -> String {
        switch document {
        case .idCard: l10n.t("verification-document-id-card")
        case .familyBooklet: l10n.t("verification-document-family-booklet")
        }
    }

    static func language(_ language: StudentSchemas.ContactLanguage, _ l10n: L10n) -> String {
        l10n.t("contact-language-\(language.rawValue)")
    }

    static func dateFormat(_ format: StudentSchemas.ImportBatchCreate.DateFormatPayload, _ l10n: L10n) -> String {
        l10n.t("import-date-format-\(format.rawValue)")
    }
}

/// The name Android's models call `displayName`: the Arabic name, else the Latin one.
protocol StudentNamed {
    var nameAr: String? { get }
    var nameLatin: String? { get }
}

extension StudentNamed {
    var displayName: String {
        if let nameAr, !nameAr.trimmingCharacters(in: .whitespaces).isEmpty { return nameAr }
        return nameLatin ?? ""
    }
}

extension StudentSchemas.StudentSummary: StudentNamed {}
extension StudentSchemas.GuardianSummary: StudentNamed {}
extension StudentSchemas.GuardianLinkView: StudentNamed {}
extension StudentSchemas.GuardianCandidate: StudentNamed {}
extension StudentSchemas.DuplicateSide: StudentNamed {}

extension StudentSchemas.StudentDetail {
    var summary: StudentSchemas.StudentSummary { value1 }
    var studentId: String { value1.studentId }
    var schoolNumber: String { value1.schoolNumber }
    var status: StudentSchemas.StudentStatus { value1.status }
    var displayName: String { value1.displayName }
    var sex: StudentSchemas.Sex? { value2.sex }
    var guardians: [StudentSchemas.GuardianLinkView] { value2.guardians }
    var groups: [StudentSchemas.GroupEnrolmentSummary] { value2.groups ?? [] }
    var permissions: StudentSchemas.StudentPermissions { value2.permissions }
    var photo: String? { value2.photo }
}

extension StudentSchemas.GuardianDetail {
    var guardianId: String { value1.guardianId }
    var displayName: String { value1.displayName }
}

/// Numbers, dates and today's date as the school writes them (015 FR-037): its digits, its month names,
/// its time zone. A date that is not `YYYY-MM-DD` is shown as received.
struct StudentFormat: Sendable {
    let l10n: L10n
    let digits: SchoolDigits
    let monthNames: String?
    let timezone: String?

    @MainActor
    init(app: AppModel, l10n: L10n, digits: SchoolDigits) {
        self.init(l10n: l10n, digits: digits, monthNames: app.context?.school.monthNames, timezone: app.context?.school.timezone)
    }

    init(l10n: L10n, digits: SchoolDigits, monthNames: String?, timezone: String?) {
        self.l10n = l10n
        self.digits = digits
        self.monthNames = monthNames
        self.timezone = timezone
    }

    func number(_ value: Int) -> String { digits.format(value) }

    /// "12 ماي 2014".
    func date(_ iso: String?) -> String {
        guard let iso, !iso.isEmpty else { return "" }
        guard let date = LocalDate(iso: iso) else { return iso }
        let month = monthName(date.month, language: l10n.language.rawValue, monthNames: monthNames)
        return "\(digits.format(date.day)) \(month) \(digits.format(date.year))"
    }

    /// A server timestamp as the school's local date and time.
    func moment(_ date: Date) -> String {
        let zone = timezone.flatMap(TimeZone.init(identifier:)) ?? .current
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone
        let parts = calendar.dateComponents([.year, .month, .day, .hour, .minute], from: date)
        guard let year = parts.year, let month = parts.month, let day = parts.day,
              let hour = parts.hour, let minute = parts.minute,
              let local = LocalDate(year: year, month: month, day: day)
        else { return "" }
        return "\(self.date(String(format: "%04d-%02d-%02d", local.year, local.month, local.day))) \(isolate(digits.format(String(format: "%02d:%02d", hour, minute))))"
    }

    /// Today in the school's zone as `YYYY-MM-DD`, the default of an effective date.
    var todayISO: String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timezone.flatMap(TimeZone.init(identifier:)) ?? .current
        let parts = calendar.dateComponents([.year, .month, .day], from: Date())
        return String(format: "%04d-%02d-%02d", parts.year ?? 1970, parts.month ?? 1, parts.day ?? 1)
    }
}

/// A figure, an ID or a phone number inside a sentence, isolated so it reads left to right.
func studentIsolate(_ value: String) -> String { "\u{2066}\(value)\u{2069}" }

/// The 2 to 3 character minimum of a reason (Android `reason.trim().length < 3`).
func studentReasonValid(_ reason: String) -> Bool {
    reason.trimmingCharacters(in: .whitespacesAndNewlines).count >= 3
}
