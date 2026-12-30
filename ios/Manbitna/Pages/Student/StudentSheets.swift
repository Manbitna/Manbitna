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
    /// Every move needs a reason but the approval of an applicant (FR-029).
    static func reasonAccepted(from: StudentSchemas.StudentStatus, to: StudentSchemas.StudentStatus, _ reason: String) -> Bool {
        studentReasonValid(reason) || (from == .applicant && to == .enrolled && reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
    }

    let page: StudentPageContext
    let student: StudentSchemas.StudentDetail
    let target: StudentSchemas.StudentStatus
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var effectiveOn = ""
    @State private var reason = ""
    @State private var group = GroupPick()
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let words = StudentStatusWording.keys(from: student.status, to: target, female: student.sex == .female)
        let approving = student.status == .applicant && target == .enrolled
        StudentSheetBody {
            Text(verbatim: l10n.t(words.body)).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbDateField(
                label: l10n.t("status-field-effective-on"), iso: $effectiveOn,
                help: l10n.t("status-effective-help"), error: studentFieldError(fieldErrors["effective_on"], l10n), required: true
            )
            if target == .enrolled { GroupField(service: page.groups, pick: $group, errors: fieldErrors) }
            MbTextArea(
                label: l10n.t(approving ? "status-reason-optional" : "field-reason-required"), text: $reason,
                error: studentFieldError(fieldErrors["reason"], l10n), required: !approving
            )
        } footer: {
            MbSheetButtons(
                confirm: l10n.t(words.confirm), loading: busy,
                enabled: Self.reasonAccepted(from: student.status, to: target, reason), danger: target == .withdrawn
            ) { Task { await submit() } }
        }
        .onAppear {
            if effectiveOn.isEmpty {
                effectiveOn = StudentFormat(app: page.app, l10n: l10n, digits: digits).todayISO
            }
        }
    }

    static func change(to: StudentSchemas.StudentStatus, on date: String, reason: String, group: GroupPick) -> StudentSchemas.StatusChange {
        let text = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        return .init(
            to: to, effectiveOn: date, reason: text.isEmpty ? nil : text, groupId: to == .enrolled ? group.id : nil,
            capacityOverrideReason: to == .enrolled ? group.overrideReason : nil
        )
    }

    private func submit() async {
        let date = effectiveOn
        var errors: [String: String] = [:]
        if date.isEmpty { errors["effective_on"] = "validation_required" }
        if !Self.reasonAccepted(from: student.status, to: target, reason) { errors["reason"] = "validation_reason_required" }
        fieldErrors = errors
        guard errors.isEmpty, !busy else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            let updated = try await page.service.changeStatus(
                student.studentId,
                Self.change(to: target, on: date, reason: reason, group: group)
            )
            onUpdated(updated)
        } catch {
            failure = error
            fieldErrors = error.problem?.canOverride == true ? ["capacity_override_reason": error.problem?.title ?? ""] : error.fieldErrors
            page.report(error)
        }
    }
}

/// Effective-dated guardian link change sheet (Android `ChangeLinkSheet`; 002 T103, FR-007, US4-2).
struct StudentChangeLinkSheet: View {
    let page: StudentPageContext
    let studentId: String
    let link: StudentSchemas.GuardianLinkView
    /// Every current guardian: who may pay next (FR-028).
    let all: [StudentSchemas.GuardianLinkView]
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var effectiveOn = ""
    @State private var relationship: StudentSchemas.Relationship
    @State private var receivesAttendance: Bool
    @State private var canSeeCharges: Bool
    @State private var isPayer: Bool
    @State private var reason = ""
    @State private var payer = PayerChoice()
    @State private var needsPayer = false
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(
        page: StudentPageContext, studentId: String, link: StudentSchemas.GuardianLinkView, all: [StudentSchemas.GuardianLinkView],
        onUpdated: @escaping (StudentSchemas.StudentDetail) -> Void
    ) {
        self.page = page
        self.studentId = studentId
        self.link = link
        self.all = all
        self.onUpdated = onUpdated
        _relationship = State(initialValue: link.relationship)
        _receivesAttendance = State(initialValue: link.flags?.receivesAttendance ?? true)
        _canSeeCharges = State(initialValue: link.flags?.canSeeCharges ?? false)
        _isPayer = State(initialValue: link.flags?.isPayer ?? false)
    }

    /// Unticking «الدافع» of the only payer: somebody else pays, or nobody on purpose.
    private var payers: [StudentSchemas.GuardianLinkView]? {
        isPayer ? nil : PayerChoice.after(link, all) ?? (needsPayer ? all.filter { $0.guardianId != link.guardianId } : nil)
    }

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbDateField(
                label: l10n.t("links-field-effective-on"), iso: $effectiveOn,
                help: l10n.t("links-effective-help"), required: true
            )
            MbSelect(
                label: l10n.t("links-field-relationship"),
                options: StudentLabels.assignable.map { MbOption(id: $0.rawValue, label: StudentLabels.relationship($0, l10n)) },
                selectedId: relationship.rawValue
            ) { if let value = StudentSchemas.Relationship(rawValue: $0) { relationship = value } }
            MbCheckbox(label: l10n.t("guardians-flag-attendance"), isOn: $receivesAttendance)
            MbCheckbox(label: l10n.t("guardians-flag-charges"), isOn: $canSeeCharges)
            MbCheckbox(label: l10n.t("guardians-flag-payer"), isOn: Binding(get: { isPayer }, set: { on in
                isPayer = on
                if on { canSeeCharges = true }
            }))
            if let payers { PayerField(others: payers, choice: $payer, error: fieldErrors["new_payer_id"]) }
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
        } footer: {
            MbSheetButtons(
                confirm: l10n.t("links-change-confirm"), loading: busy, enabled: studentReasonValid(reason) && (payers == nil || payer.said)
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
                    effectiveOn: effectiveOn, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
                    relationship: relationship, receivesAttendance: receivesAttendance, canSeeCharges: canSeeCharges,
                    isPayer: isPayer, newPayerId: payers == nil ? nil : payer.guardianId,
                    confirmations: payers != nil && payer.nobody ? .init(leaveWithoutPayer: true) : nil
                )
            )
            onUpdated(updated)
        } catch {
            if error.code == "no_payer_left" { needsPayer = true }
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
    /// Every current guardian: who may pay next (FR-028).
    let all: [StudentSchemas.GuardianLinkView]
    let onUpdated: (StudentSchemas.StudentDetail) -> Void

    @State private var endsOn = ""
    @State private var reason = ""
    @State private var confirmLast = false
    @State private var needsLastGuardianConfirmation = false
    @State private var payer = PayerChoice()
    @State private var needsPayer = false
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    /// The last guardian has nobody to hand it to: that question is asked instead.
    private var payers: [StudentSchemas.GuardianLinkView]? {
        let others = all.filter { $0.guardianId != link.guardianId }
        return others.isEmpty ? nil : PayerChoice.after(link, all) ?? (needsPayer ? others : nil)
    }

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbDateField(
                label: l10n.t("links-field-ends-on"), iso: $endsOn, help: l10n.t("links-ends-help"), required: true
            )
            if let payers { PayerField(others: payers, choice: $payer, error: fieldErrors["new_payer_id"]) }
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
            if needsLastGuardianConfirmation {
                MbBanner(kind: .warning, text: l10n.t("links-last-guardian-warning"))
                MbCheckbox(label: l10n.t("links-last-guardian-confirm"), isOn: $confirmLast)
            }
        } footer: {
            MbSheetButtons(
                confirm: l10n.t("links-end-confirm"), loading: busy,
                enabled: studentReasonValid(reason) && (!needsLastGuardianConfirmation || confirmLast) && (payers == nil || payer.said),
                danger: true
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
                    endsOn: endsOn, reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
                    newPayerId: payers == nil ? nil : payer.guardianId,
                    confirmations: confirmLast || (payers != nil && payer.nobody) ? .init(
                        leaveWithoutGuardian: confirmLast ? true : nil, leaveWithoutPayer: payers != nil && payer.nobody ? true : nil
                    ) : nil
                )
            )
            needsLastGuardianConfirmation = false
            onUpdated(updated)
        } catch {
            needsLastGuardianConfirmation = error.needs.contains("leave_without_guardian")
            if error.code == "no_payer_left" { needsPayer = true }
            failure = error
            fieldErrors = error.fieldErrors
            page.report(error)
        }
    }
}

/// Who pays once the only payer stops (FR-028): another guardian, nobody on purpose, or not said yet.
struct PayerChoice: Equatable {
    var guardianId: String?
    var nobody = false
    var said: Bool { guardianId != nil || nobody }

    /// The guardians who could pay instead when `link` is the only payer; nil when somebody else pays already.
    static func after(_ link: StudentSchemas.GuardianLinkView, _ all: [StudentSchemas.GuardianLinkView]) -> [StudentSchemas.GuardianLinkView]? {
        let others = all.filter { $0.guardianId != link.guardianId }
        return link.flags?.isPayer == true && !others.contains { $0.flags?.isPayer == true } ? others : nil
    }
}

/// «من يدفع بعدها؟»: the guardians who stay, then nobody, as an explicit choice.
private struct PayerField: View {
    let others: [StudentSchemas.GuardianLinkView]
    @Binding var choice: PayerChoice
    var error: String?
    @Environment(\.l10n) private var l10n

    private static let nobody = "none"

    var body: some View {
        MbSelect(
            label: l10n.t("links-field-new-payer"),
            options: others.map { MbOption(id: $0.guardianId, label: "\($0.displayName) · \(StudentLabels.relationship($0.relationship, l10n))") }
                + [MbOption(id: Self.nobody, label: l10n.t("links-payer-none"))],
            selectedId: choice.nobody ? Self.nobody : choice.guardianId, error: error
        ) { choice = $0 == Self.nobody ? PayerChoice(nobody: true) : PayerChoice(guardianId: $0) }
        MbFieldMessage(text: l10n.t("links-new-payer-help"))
    }
}
