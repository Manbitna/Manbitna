import SwiftUI

/// The three words of a status sheet (title, body, confirm button) for a move from `student.status` to `target`.
enum StudentStatusWording {
    static func keys(from current: StudentSchemas.StudentStatus, to target: StudentSchemas.StudentStatus, female: Bool) -> (title: String, body: String, confirm: String) {
        let gender = female ? "female" : "male"
        let stem: String
        switch (current, target) {
        case (.applicant, .enrolled): stem = "activate"
        case (.applicant, .withdrawn): stem = "decline"
        case (_, .withdrawn): stem = "withdraw"
        case (_, .graduated): stem = "graduate"
        default: stem = "reenrol"
        }
        return ("status-\(stem)-title-\(gender)", "status-\(stem)-body-\(gender)", "status-\(stem)-confirm")
    }

    /// The button on the record that opens the sheet.
    static func actionKey(from current: StudentSchemas.StudentStatus, to target: StudentSchemas.StudentStatus) -> String {
        switch (current, target) {
        case (.applicant, .enrolled): "status-activate"
        case (.applicant, .withdrawn): "status-decline"
        case (_, .withdrawn): "status-withdraw"
        case (_, .graduated): "status-graduate"
        default: "status-reenrol"
        }
    }

    /// Android `StatusSheetViewModel.allowedTargets`.
    static func targets(from current: StudentSchemas.StudentStatus) -> [StudentSchemas.StudentStatus] {
        switch current {
        case .applicant: [.enrolled, .withdrawn]
        case .enrolled: [.withdrawn, .graduated]
        case .withdrawn, .graduated: [.enrolled]
        }
    }
}

/// Lifecycle status sheet (Android `StatusSheet`; 002 T116, US5, FR-017, FR-018): activate, withdraw,
/// graduate, re-enrol, with the effective date and a reason.
struct StudentStatusSheet: View {
    let page: StudentPageContext
    let student: StudentSchemas.StudentDetail
    let target: StudentSchemas.StudentStatus
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var effectiveOn = ""
    @State private var reason = ""
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let words = StudentStatusWording.keys(from: student.status, to: target, female: student.sex == .female)
        StudentSheetBody {
            Text(verbatim: l10n.t(words.body)).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbTextField(
                label: l10n.t("status-field-effective-on"), text: $effectiveOn, kind: .ltr,
                help: l10n.t("status-effective-help"), error: studentFieldError(fieldErrors["effective_on"], l10n), required: true
            )
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
            MbButton(
                l10n.t(words.confirm), variant: target == .withdrawn ? .dangerFill : .primary, size: .wide, loading: busy,
                enabled: studentReasonValid(reason)
            ) { Task { await submit() } }
        }
        .onAppear {
            if effectiveOn.isEmpty {
                effectiveOn = StudentFormat(app: page.app, l10n: l10n, digits: digits).todayISO
            }
        }
    }

    private func submit() async {
        let date = studentAscii(effectiveOn)
        var errors: [String: String] = [:]
        if date.isEmpty { errors["effective_on"] = "validation_required" }
        if !studentReasonValid(reason) { errors["reason"] = "validation_reason_required" }
        fieldErrors = errors
        guard errors.isEmpty else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            let updated = try await page.service.changeStatus(
                student.studentId,
                .init(to: target, effectiveOn: date, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines))
            )
            onUpdated(updated)
        } catch {
            failure = error
            fieldErrors = error.fieldErrors
            page.report(error)
        }
    }
}

/// Effective-dated guardian link change sheet (Android `ChangeLinkSheet`; 002 T103, FR-007, US4-2).
struct StudentChangeLinkSheet: View {
    let page: StudentPageContext
    let studentId: String
    let link: StudentSchemas.GuardianLinkView
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var effectiveOn = ""
    @State private var relationship: StudentSchemas.Relationship
    @State private var receivesAttendance: Bool
    @State private var canSeeCharges: Bool
    @State private var isPayer: Bool
    @State private var reason = ""
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        page: StudentPageContext, studentId: String, link: StudentSchemas.GuardianLinkView,
        onUpdated: @escaping (StudentSchemas.StudentDetail) -> Void
    ) {
        self.page = page
        self.studentId = studentId
        self.link = link
        self.onUpdated = onUpdated
        _relationship = State(initialValue: link.relationship)
        _receivesAttendance = State(initialValue: link.flags?.receivesAttendance ?? true)
        _canSeeCharges = State(initialValue: link.flags?.canSeeCharges ?? false)
        _isPayer = State(initialValue: link.flags?.isPayer ?? false)
    }

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbTextField(
                label: l10n.t("links-field-effective-on"), text: $effectiveOn, kind: .ltr,
                help: l10n.t("links-effective-help"), required: true
            )
            MbSelect(
                label: l10n.t("links-field-relationship"),
                options: StudentLabels.assignable.map { MbOption(id: $0.rawValue, label: StudentLabels.relationship($0, l10n)) },
                selectedId: relationship.rawValue
            ) { if let value = StudentSchemas.Relationship(rawValue: $0) { relationship = value } }
            MbCheckbox(label: l10n.t("guardians-flag-attendance"), isOn: $receivesAttendance)
            MbCheckbox(label: l10n.t("guardians-flag-charges"), isOn: $canSeeCharges)
            MbCheckbox(label: l10n.t("guardians-flag-payer"), isOn: $isPayer)
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
            MbButton(
                l10n.t("links-change-confirm"), size: .wide, loading: busy, enabled: studentReasonValid(reason)
            ) { Task { await submit() } }
        }
        .onAppear {
            if effectiveOn.isEmpty {
                effectiveOn = StudentFormat(app: page.app, l10n: l10n, digits: digits).todayISO
            }
        }
    }

    private func submit() async {
        guard studentReasonValid(reason) else {
            fieldErrors = ["reason": "validation_reason_required"]
            return
        }
        busy = true
        failure = nil
        fieldErrors = [:]
        defer { busy = false }
        do {
            let updated = try await page.service.changeLink(
                studentId, guardianId: link.guardianId,
                .init(
                    effectiveOn: studentAscii(effectiveOn), reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
                    relationship: relationship, receivesAttendance: receivesAttendance, canSeeCharges: canSeeCharges,
                    isPayer: isPayer
                )
            )
            onUpdated(updated)
        } catch {
            failure = error
            fieldErrors = error.fieldErrors
            page.report(error)
        }
    }
}

/// Effective-dated guardian link end sheet (Android `EndLinkSheet`; 002 T103, US4-1): the last guardian
/// of a minor asks for a confirmation first (`leave_without_guardian`).
struct StudentEndLinkSheet: View {
    let page: StudentPageContext
    let studentId: String
    let link: StudentSchemas.GuardianLinkView
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var endsOn = ""
    @State private var reason = ""
    @State private var confirmLast = false
    @State private var needsLastGuardianConfirmation = false
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbTextField(
                label: l10n.t("links-field-ends-on"), text: $endsOn, kind: .ltr, help: l10n.t("links-ends-help"), required: true
            )
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
            if needsLastGuardianConfirmation {
                MbBanner(kind: .warning, text: l10n.t("links-last-guardian-warning"))
                MbCheckbox(label: l10n.t("links-last-guardian-confirm"), isOn: $confirmLast)
            }
            MbButton(
                l10n.t("links-end-confirm"), variant: .dangerFill, size: .wide, loading: busy,
                enabled: studentReasonValid(reason) && (!needsLastGuardianConfirmation || confirmLast)
            ) { Task { await submit() } }
        }
        .onAppear {
            if endsOn.isEmpty {
                endsOn = StudentFormat(app: page.app, l10n: l10n, digits: digits).todayISO
            }
        }
    }

    private func submit() async {
        guard studentReasonValid(reason) else {
            fieldErrors = ["reason": "validation_reason_required"]
            return
        }
        busy = true
        failure = nil
        fieldErrors = [:]
        defer { busy = false }
        do {
            let updated = try await page.service.endLink(
                studentId, guardianId: link.guardianId,
                .init(
                    endsOn: studentAscii(endsOn), reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
                    confirmations: confirmLast ? .init(leaveWithoutGuardian: true) : nil
                )
            )
            needsLastGuardianConfirmation = false
            onUpdated(updated)
        } catch {
            needsLastGuardianConfirmation = error.needs.contains("leave_without_guardian")
            failure = error
            fieldErrors = error.fieldErrors
            page.report(error)
        }
    }
}
