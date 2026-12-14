import SwiftUI

/// Add-guardian sheet (Android `AddGuardianSheet`; 002 T045; US1-2, FR-006): looks among the existing
/// guardians and the school's people first, so a person is reused rather than duplicated, or creates one.
struct AddGuardianSheet: View {
    let page: StudentPageContext
    let studentId: String
    let canEnterPhone: Bool
    let onAdded: (StudentSchemas.StudentDetail) -> Void

    @State private var query = ""
    @State private var candidates: [StudentSchemas.GuardianCandidate] = []
    @State private var picked: StudentSchemas.GuardianCandidate?
    @State private var nameAr = ""
    @State private var nameLatin = ""
    @State private var phone = ""
    @State private var relationship = StudentSchemas.Relationship.mother
    @State private var receivesAttendance = true
    @State private var canSeeCharges = false
    @State private var isPayer = false
    @State private var document: StudentSchemas.VerificationDocument?
    @State private var needsSharedPhone = false
    @State private var confirmSharedPhone = false
    @State private var failure: StudentFailure?
    @State private var adding = false
    @Environment(\.l10n) private var l10n

    var body: some View {
        StudentSheetBody {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            MbSearchField(label: l10n.t("guardians-search-label"), query: $query, clearLabel: l10n.t("action-close"))
            ForEach(candidates, id: \.personId) { candidate in
                MbListRow(
                    primary: candidate.displayName, secondary: candidate.roles.flatMap { $0.isEmpty ? nil : $0.joined(separator: " · ") },
                    selected: picked?.personId == candidate.personId, onTap: { picked = candidate }
                )
            }
            if let picked {
                MbBanner(kind: .info, text: picked.displayName)
            } else {
                MbTextField(label: l10n.t("field-name-ar"), text: $nameAr)
                MbTextField(label: l10n.t("field-name-latin"), text: $nameLatin, kind: .ltr)
                if canEnterPhone { MbTextField(label: l10n.t("guardians-field-phone"), text: $phone, kind: .ltr) }
            }
            StudentLinkSettingsFields(
                relationship: $relationship, receivesAttendance: $receivesAttendance, canSeeCharges: $canSeeCharges,
                isPayer: $isPayer, document: $document
            )
            if needsSharedPhone {
                MbCheckbox(label: l10n.t("students-confirm-phone"), isOn: $confirmSharedPhone)
            }
            MbButton(l10n.t("guardians-add-submit"), size: .wide, loading: adding) { Task { await add() } }
        }
        .task(id: query) {
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
            let found = text.isEmpty ? [] : ((try? await page.service.guardianCandidates(query: text)) ?? [])
            guard !Task.isCancelled else { return }
            candidates = found
        }
    }

    private func add() async {
        let link = StudentSchemas.LinkSettings(
            relationship: relationship, receivesAttendance: receivesAttendance, canSeeCharges: canSeeCharges, isPayer: isPayer
        )
        let confirmations: StudentSchemas.Confirmations? = confirmSharedPhone ? .init(sharedPhone: true) : nil
        func nonEmpty(_ text: String) -> String? {
            let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
            return trimmed.isEmpty ? nil : trimmed
        }
        let request: StudentSchemas.GuardianAttach
        if let existing = picked?.guardianId {
            request = .init(guardianId: existing, link: link, verificationDocument: document)
        } else {
            request = .init(
                newGuardian: .init(
                    nameAr: picked == nil ? nonEmpty(nameAr) : nil, nameLatin: picked == nil ? nonEmpty(nameLatin) : nil,
                    personId: picked?.personId, phone: canEnterPhone ? nonEmpty(studentAscii(phone)) : nil
                ),
                link: link, verificationDocument: document, confirmations: confirmations
            )
        }
        adding = true
        failure = nil
        defer { adding = false }
        do {
            onAdded(try await page.service.attachGuardian(studentId, request))
        } catch {
            needsSharedPhone = error.needs.contains("shared_phone")
            failure = error
            page.report(error)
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
            MbButton(
                l10n.t("guardians-number-change-confirm"), size: .wide, loading: busy,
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
    let onUpdated: (StudentSchemas.GuardianDetail) -> Void

    @State private var document = StudentSchemas.VerificationDocument.idCard
    @State private var verifyNumber: Bool
    @State private var busy = false
    @State private var failure: StudentFailure?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        page: StudentPageContext, guardian: StudentSchemas.GuardianDetail, canVerifyNumber: Bool,
        onUpdated: @escaping (StudentSchemas.GuardianDetail) -> Void
    ) {
        self.page = page
        self.guardian = guardian
        self.canVerifyNumber = canVerifyNumber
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
            MbButton(l10n.t("guardians-verify-confirm"), size: .wide, loading: busy) { Task { await submit() } }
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
