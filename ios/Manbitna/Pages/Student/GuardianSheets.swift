import Observation
import SwiftUI

/// What the add-guardian sheet holds: one person, new or already of the school (Android `AddGuardianState`; 002
/// FR-006, FR-025).
@Observable @MainActor
final class AddGuardianModel {
    /// Any change withdraws the last answer: it was about what was typed before.
    var draft = StudentGuardianDraft() {
        didSet {
            guard draft != oldValue else { return }
            failure = nil
            fieldErrors = [:]
            confirmSharedPhone = false
        }
    }
    var confirmSharedPhone = false
    private(set) var failure: StudentFailure?
    private(set) var fieldErrors: [String: String] = [:]
    private(set) var refusal = MbRefusal()
    private(set) var busy = false
    private(set) var added: StudentSchemas.StudentDetail?
    /// What was sent when no answer came back: the school may have it already.
    private var lost: StudentGuardianDraft?

    private let service: any EnrolmentService
    private let studentId: String
    private let canEnterPhone: Bool

    init(service: any EnrolmentService, studentId: String, canEnterPhone: Bool) {
        self.service = service
        self.studentId = studentId
        self.canEnterPhone = canEnterPhone
    }

    static let fields = ["name_ar", "name_latin", "phone", "relationship", "verification", "conflict"]
    var needsSharedPhone: Bool { failure?.needs.contains("shared_phone") == true }

    func pick(_ candidate: StudentSchemas.GuardianCandidate) {
        var next = draft.keepingLink()
        next.existingGuardianId = candidate.guardianId
        next.existingPersonId = candidate.guardianId == nil ? candidate.personId : nil
        next.existingLabel = candidate.displayName
        draft = next
    }

    /// «هي نفس الشخص»: that guardian is linked, and what was typed about a new person goes.
    func link(_ match: StudentSchemas.ConflictMatch) async {
        guard let guardian = match.guardian else { return }
        var next = draft.keepingLink()
        next.existingGuardianId = guardian.guardianId
        next.existingLabel = guardian.displayName
        draft = next
        await submit()
    }

    private func trimmed(_ text: String) -> String? {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.isEmpty ? nil : text
    }

    private func refuse(_ errors: [String: String]) {
        fieldErrors = errors
        let first = Self.fields.first { errors[$0] != nil } ?? (needsSharedPhone ? "conflict" : nil)
        refusal = MbRefusal(field: first, attempt: refusal.attempt + 1)
    }

    func submit() async {
        guard !busy, added == nil else { return }
        let d = draft
        var missing: [String: String] = [:]
        if d.existingLabel == nil && trimmed(d.nameAr) == nil && trimmed(d.nameLatin) == nil { missing["name_ar"] = "validation_name_required" }
        if d.relationship == nil { missing["relationship"] = "validation_required" }
        guard missing.isEmpty, let relationship = d.relationship else { return refuse(missing) }
        busy = true
        let confirmations: StudentSchemas.Confirmations? = confirmSharedPhone ? .init(sharedPhone: true) : nil
        failure = nil
        fieldErrors = [:]
        defer { busy = false }
        if let lost, let there = await alreadyThere(lost) {
            added = there
            return
        }
        do {
            added = try await service.attachGuardian(studentId, .init(
                guardianId: d.existingGuardianId,
                newGuardian: d.existingGuardianId != nil ? nil : .init(
                    nameAr: trimmed(d.nameAr), nameLatin: trimmed(d.nameLatin), personId: d.existingPersonId,
                    phone: canEnterPhone ? trimmed(studentAscii(d.phone)) : nil
                ),
                link: .init(
                    relationship: relationship, receivesAttendance: d.receivesAttendance, canSeeCharges: d.canSeeCharges, isPayer: d.isPayer
                ),
                verificationDocument: d.verificationDocument, confirmations: confirmations
            ))
        } catch {
            failure = error
            lost = error.unanswered ? d : nil
            refuse(Dictionary(error.fieldErrors.map { ($0.key.replacingOccurrences(of: "guardians.0.", with: ""), $0.value) }) { first, _ in first })
        }
    }

    /// The pupil's record when the parent of an unanswered request is on it: sending again would create a second one.
    private func alreadyThere(_ sent: StudentGuardianDraft) async -> StudentSchemas.StudentDetail? {
        guard let record = try? await service.getStudent(studentId) else { return nil }
        let found = record.guardians.contains { link in
            if let id = sent.existingGuardianId { return link.guardianId == id }
            if let id = sent.existingPersonId { return link.personId == id }
            return (link.nameAr ?? "") == (trimmed(sent.nameAr) ?? "") && (link.nameLatin ?? "") == (trimmed(sent.nameLatin) ?? "")
        }
        return found ? record : nil
    }
}

/// Add-guardian sheet (Android `AddGuardianSheet`; 002 T045; US1-2, FR-006): looks among the existing
/// guardians and the school's people first, so a person is reused rather than duplicated, or creates one.
struct AddGuardianSheet: View {
    let page: StudentPageContext
    let canEnterPhone: Bool
    let onAdded: (StudentSchemas.StudentDetail) -> Void

    @State private var model: AddGuardianModel
    @State private var query = ""
    @State private var candidates: [StudentSchemas.GuardianCandidate] = []
    @Environment(\.l10n) private var l10n

    init(page: StudentPageContext, studentId: String, canEnterPhone: Bool, onAdded: @escaping (StudentSchemas.StudentDetail) -> Void) {
        self.page = page
        self.canEnterPhone = canEnterPhone
        self.onAdded = onAdded
        _model = State(initialValue: AddGuardianModel(service: page.service, studentId: studentId, canEnterPhone: canEnterPhone))
    }

    /// The search field and the typed name look for the same thing: is this person already here? (FR-025)
    private var asked: String { (query.isEmpty ? model.draft.nameAr : query).trimmingCharacters(in: .whitespacesAndNewlines) }

    private func error(_ key: String) -> String? { studentFieldError(model.fieldErrors[key], l10n) }

    var body: some View {
        StudentSheetBody(refusal: model.refusal) {
            MbSearchField(label: l10n.t("guardians-search-label"), query: $query, clearLabel: l10n.t("action-close"))
            if let label = model.draft.existingLabel {
                MbBanner(kind: .info, text: l10n.t(model.draft.existingGuardianId == nil ? "guardians-person-note" : "guardians-existing-note", label))
            } else {
                if !query.isEmpty { found }
                MbTextField(label: l10n.t("field-name-ar"), text: $model.draft.nameAr, error: error("name_ar"))
                    .mbField("name_ar", model.refusal)
                if query.isEmpty { found }
                MbTextField(label: l10n.t("field-name-latin"), text: $model.draft.nameLatin, kind: .ltr, error: error("name_latin"))
                    .mbField("name_latin", model.refusal)
                if canEnterPhone {
                    MbTextField(label: l10n.t("guardians-field-phone"), text: $model.draft.phone, kind: .ltr, error: error("phone"))
                        .mbField("phone", model.refusal)
                }
            }
            if model.needsSharedPhone, let failure = model.failure {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    MbBanner(kind: .warning, text: failure.message(l10n))
                    ForEach(Array(failure.matches.enumerated().filter { $1.guardian != nil }), id: \.offset) { _, match in
                        GuardianMatchRow(match: match, relationship: model.draft.relationship, loading: model.busy) { Task { await model.link(match) } }
                    }
                    MbCheckbox(label: l10n.t("students-confirm-phone"), isOn: $model.confirmSharedPhone)
                }
                .mbField("conflict", model.refusal)
            }
            StudentLinkSettingsFields(
                relationship: $model.draft.relationship, receivesAttendance: $model.draft.receivesAttendance,
                canSeeCharges: $model.draft.canSeeCharges, isPayer: $model.draft.isPayer, document: $model.draft.verificationDocument,
                relationshipError: error("relationship"), documentError: error("verification")
            )
            .mbField("relationship", model.refusal)
        } footer: {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure = model.failure, !model.needsSharedPhone {
                    let hidden = model.fieldErrors.filter { !AddGuardianModel.fields.contains($0.key) }.map(\.value)
                    MbBanner(kind: .error, text: ([failure.message(l10n)] + hidden).joined(separator: " "))
                }
                MbSheetButtons(confirm: l10n.t("guardians-add-submit"), loading: model.busy) { Task { await model.submit() } }
            }
        }
        .task(id: asked) {
            let text = asked
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            let people = text.count < 2 ? [] : ((try? await page.service.guardianCandidates(query: text)) ?? [])
            guard !Task.isCancelled else { return }
            candidates = people
        }
        .onChange(of: model.added) { _, added in if let added { onAdded(added) } }
        .onChange(of: model.failure) { _, failure in if let failure { page.report(failure) } }
    }

    private var found: some View {
        ForEach(candidates, id: \.personId) { candidate in
            GuardianCandidateRow(candidate: candidate) {
                model.pick(candidate)
                query = ""
            }
        }
    }
}

/// Guardian registered number change (Android `NumberSheet` and `NumberSheetViewModel`; 002 T103, US4-3,
/// FR-007, FR-008): a reason is required, and a number another guardian already uses asks for a confirmation.
struct GuardianNumberSheet: View {
    let page: StudentPageContext
    let guardianId: String
    let onUpdated: (StudentSchemas.GuardianDetail) -> Void

    @State private var phone = ""
    @State private var reason = ""
    @State private var confirmShared = false
    @State private var needsSharedConfirmation = false
    @State private var sharedMatches: [StudentSchemas.GuardianSummary] = []
    @State private var busy = false
    @State private var failure: StudentFailure?
    @State private var fieldErrors: [String: String] = [:]
    @Environment(\.l10n) private var l10n

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbTextField(
                label: l10n.t("guardians-field-phone"), text: $phone, kind: .ltr, help: l10n.t("guardians-number-unverified-help"),
                error: studentFieldError(fieldErrors["phone"], l10n), required: true
            )
            MbTextArea(
                label: l10n.t("field-reason-required"), text: $reason, error: studentFieldError(fieldErrors["reason"], l10n),
                required: true
            )
            if needsSharedConfirmation {
                MbBanner(kind: .warning, text: l10n.t("guardians-number-conflict"))
                ForEach(sharedMatches, id: \.guardianId) { match in MbListRow(primary: match.displayName) }
                MbCheckbox(label: l10n.t("guardians-number-confirm-shared"), isOn: $confirmShared)
            }
        } footer: {
            MbSheetButtons(
                confirm: l10n.t("guardians-number-change-confirm"), loading: busy,
                enabled: !phone.trimmingCharacters(in: .whitespaces).isEmpty && studentReasonValid(reason)
                    && (!needsSharedConfirmation || confirmShared)
            ) { Task { await submit() } }
        }
        .onChange(of: phone) { _, _ in clearAdvisory() }
        .onChange(of: reason) { _, _ in clearAdvisory() }
    }

    /// Editing after a refusal starts over: the advisory belonged to the number as it was.
    private func clearAdvisory() {
        needsSharedConfirmation = false
        sharedMatches = []
        failure = nil
        fieldErrors = [:]
    }

    private func submit() async {
        var errors: [String: String] = [:]
        if phone.trimmingCharacters(in: .whitespaces).isEmpty { errors["phone"] = "validation_required" }
        if !studentReasonValid(reason) { errors["reason"] = "validation_reason_required" }
        fieldErrors = errors
        guard errors.isEmpty else { return }
        busy = true
        failure = nil
        defer { busy = false }
        do {
            let updated = try await page.service.changeNumber(
                guardianId,
                .init(
                    phone: studentAscii(phone), reason: reason.trimmingCharacters(in: .whitespacesAndNewlines),
                    confirmations: confirmShared ? .init(sharedPhone: true) : nil
                )
            )
            onUpdated(updated)
        } catch {
            let shared = error.problem?.status == 409 && error.needs.contains("shared_phone")
            failure = error
            fieldErrors = error.fieldErrors
            needsSharedConfirmation = shared
            sharedMatches = shared ? error.matches.compactMap(\.guardian) : []
            page.report(error)
        }
    }
}

/// Desk verification (Android `VerifySheet`; 002 T103; FR-008): who, when and which kind of document was
/// seen. The document's number is never asked. Stamping the number is offered only with `contact_visibility`.
struct GuardianVerifySheet: View {
    let page: StudentPageContext
    let guardian: StudentSchemas.GuardianDetail
    let canVerifyNumber: Bool
    /// Opened from the list of unverified identities: the button also goes to the next one (FR-032).
    let next: Bool
    let onUpdated: (StudentSchemas.GuardianDetail) -> Void

    @State private var document = StudentSchemas.VerificationDocument.idCard
    @State private var verifyNumber: Bool
    @State private var busy = false
    @State private var failure: StudentFailure?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        page: StudentPageContext, guardian: StudentSchemas.GuardianDetail, canVerifyNumber: Bool, next: Bool = false,
        onUpdated: @escaping (StudentSchemas.GuardianDetail) -> Void
    ) {
        self.page = page
        self.guardian = guardian
        self.canVerifyNumber = canVerifyNumber
        self.next = next
        self.onUpdated = onUpdated
        _verifyNumber = State(initialValue: canVerifyNumber)
    }

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            Text(verbatim: l10n.t("guardians-verify-covers")).mbText(theme.type.caption).foregroundStyle(theme.colors.fg2)
            Text(verbatim: bullet(l10n.t("guardians-verify-identity"))).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            Text(verbatim: bullet(l10n.t("guardians-verify-link"))).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            MbRadioGroup(
                legend: l10n.t("guardians-verify-document"),
                options: StudentSchemas.VerificationDocument.allCases.map { MbOption(id: $0.rawValue, label: StudentLabels.document($0, l10n)) },
                selectedId: document.rawValue
            ) { if let value = StudentSchemas.VerificationDocument(rawValue: $0) { document = value } }
            if canVerifyNumber { MbCheckbox(label: l10n.t("guardians-verify-number"), isOn: $verifyNumber) }
        } footer: {
            MbSheetButtons(confirm: l10n.t(next ? "guardians-verify-next" : "guardians-verify-confirm"), loading: busy) { Task { await submit() } }
        }
    }

    private func bullet(_ text: String) -> String { "• " + text }

    private func submit() async {
        busy = true
        failure = nil
        defer { busy = false }
        do {
            onUpdated(try await page.service.verifyGuardian(
                guardian.guardianId, .init(document: document, verifyNumber: verifyNumber && canVerifyNumber)
            ))
        } catch {
            failure = error
            page.report(error)
        }
    }
}
