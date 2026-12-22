import SwiftUI

/// Guardian search and directory (Android `GuardianListScreen`; 002 T066; FR-009, FR-012).
struct GuardianListPage: View {
    let page: StudentPageContext

    @State private var query = ""
    @State private var items: [StudentSchemas.GuardianSummary] = []
    @State private var nextCursor: String?
    @State private var loading = false
    @State private var loaded = false
    @State private var failure: StudentFailure?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    private var hasContactVisibility: Bool { page.access.contacts }

    var body: some View {
        VStack(spacing: 0) {
            MbSearchField(
                label: l10n.t(hasContactVisibility ? "guardians-directory-search-label-contact" : "guardians-directory-search-label"),
                query: $query, loading: loading, clearLabel: l10n.t("action-close")
            )
            .padding(.horizontal, Tokens.Space.s4).padding(.vertical, Tokens.Space.s2)
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
            ScrollView {
                if items.isEmpty && loaded && failure == nil {
                    MbEmptyState(text: l10n.t("guardians-directory-empty"), icon: "users").frame(maxWidth: .infinity, minHeight: 320)
                } else {
                    LazyVStack(spacing: 0) {
                        ForEach(items, id: \.guardianId) { guardian in row(guardian) }
                        if nextCursor != nil {
                            MbButton(l10n.t("students-more"), variant: .secondary, size: .wide, enabled: !loading) {
                                Task { await load(cursor: nextCursor) }
                            }
                            .padding(Tokens.Space.s4)
                        }
                    }
                }
            }
        }
        .background(theme.colors.bg)
        .mbLoad(id: query) {
            if loaded { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return false }
            await load(cursor: nil)
            return failure == nil
        }
    }

    private func row(_ guardian: StudentSchemas.GuardianSummary) -> some View {
        var parts = [digits.format(l10n.t("guardians-children-count", guardian.childrenCount ?? 0))]
        if hasContactVisibility, let phone = guardian.phoneDisplay, !phone.isEmpty { parts.append(studentIsolate(phone)) }
        return MbListRow(
            primary: guardian.displayName, secondary: parts.joined(separator: " · "),
            onTap: { page.open(.GuardianRecord, id: guardian.guardianId) },
            trailing: {
                MbStatusChip(
                    kind: .neutral,
                    label: l10n.t(guardian.identityVerified ? "guardians-identity-verified" : "guardians-identity-unverified")
                )
            }
        )
    }

    private func load(cursor: String?) async {
        let asked = query
        loading = true
        failure = nil
        defer { loading = false }
        let text = asked.trimmingCharacters(in: .whitespacesAndNewlines)
        do {
            let result = try await page.service.listGuardians(query: text.isEmpty ? nil : text, cursor: cursor)
            guard asked == query else { return }
            items = cursor == nil ? result.items : items + result.items
            nextCursor = result.nextCursor
            loaded = true
        } catch {
            guard asked == query else { return }
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }
}

private struct GuardianSheetFlag: Sendable {}

/// A guardian's record (Android `GuardianRecordScreen`; 002 T103; US4, FR-007, FR-008): details, linked
/// children, the number and its masked history (only with `contact_visibility`), the shared-number
/// notice, and the desk verification, number change and call sheets.
struct GuardianRecordPage: View {
    let page: StudentPageContext
    let guardianId: String

    @State private var detail: StudentSchemas.GuardianDetail?
    @State private var failure: StudentFailure?
    @State private var numberSheet: GuardianSheetFlag?
    @State private var verifySheet: GuardianSheetFlag?
    @State private var callSheet: GuardianSheetFlag?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    private var hasContactVisibility: Bool { page.access.contacts }
    private var format: StudentFormat { StudentFormat(app: page.app, l10n: l10n, digits: digits) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                Text(verbatim: detail?.displayName ?? l10n.t("guardians-directory-title"))
                    .mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                    .padding(.horizontal, Tokens.Space.s4).padding(.top, Tokens.Space.s2)
                    .accessibilityAddTraits(.isHeader)
                if let failure, detail == nil { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
                if failure == nil && detail == nil { MbSkeleton().padding(Tokens.Space.s4) }
                if let current = detail { content(current) }
            }
        }
        .background(theme.colors.bg)
        // Back from a child's page reloads only after a change the app sent (028 FR-036).
        .mbLoad(id: guardianId) { await load(); return failure == nil }
        .studentSheet($numberSheet, title: { _ in l10n.t("guardians-number-change") }) { _ in
            if let detail {
                GuardianNumberSheet(page: page, guardianId: detail.guardianId) { updated in
                    self.detail = updated
                    numberSheet = nil
                }
            }
        }
        .studentSheet($verifySheet, title: { _ in l10n.t("guardians-section-verify") }) { _ in
            if let detail {
                GuardianVerifySheet(page: page, guardian: detail, canVerifyNumber: hasContactVisibility) { updated in
                    self.detail = updated
                    verifySheet = nil
                }
            }
        }
        .studentSheet($callSheet, title: { _ in l10n.t("call-sheet-title") }) { _ in
            if let detail, let contact = detail.value2.contact, let e164 = contact.phoneE164, let child = detail.value2.children.first {
                StudentCallSheet(
                    page: page, studentId: child.student.studentId, guardianId: detail.guardianId, guardianName: detail.displayName,
                    relationshipLabel: StudentLabels.relationship(child.relationship, l10n),
                    phoneE164: e164, phoneDisplay: contact.phoneDisplay ?? e164, phoneVerified: contact.phoneVerified,
                    onClose: { callSheet = nil }
                )
            }
        }
    }

    private func load() async {
        failure = nil
        do {
            detail = try await page.service.getGuardian(guardianId)
        } catch {
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }

    @ViewBuilder private func content(_ current: StudentSchemas.GuardianDetail) -> some View {
        MbSectionHeader(text: l10n.t("guardians-section-details"))
        MbDetails(rows: detailRows(current)).padding(.horizontal, Tokens.Space.s4)

        MbChipFlowLayout {
            MbButton(l10n.t("guardians-verify-open"), variant: .secondary) { verifySheet = GuardianSheetFlag() }
            if hasContactVisibility {
                MbButton(l10n.t("guardians-number-change"), variant: .secondary) { numberSheet = GuardianSheetFlag() }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)

        if hasContactVisibility { numberSection(current) }

        MbSectionHeader(text: l10n.t("guardians-section-children"))
        if current.value2.children.isEmpty {
            MbEmptyState(text: l10n.t("guardians-no-children"), icon: "users").frame(maxWidth: .infinity)
        } else {
            ForEach(current.value2.children, id: \.linkId) { child in
                MbListRow(
                    primary: child.student.displayName,
                    secondary: "\(StudentLabels.relationship(child.relationship, l10n)) · \(studentIsolate(child.student.schoolNumber))",
                    onTap: { page.open(.StudentRecord, id: child.student.studentId) }
                )
            }
        }
    }

    private func detailRows(_ current: StudentSchemas.GuardianDetail) -> [MbDetailRow] {
        var rows: [MbDetailRow] = []
        if let name = current.value1.nameAr { rows.append(MbDetailRow(label: l10n.t("students-detail-name"), value: name)) }
        if let latin = current.value1.nameLatin {
            rows.append(MbDetailRow(label: l10n.t("students-detail-latin"), value: latin, ltrValue: true))
        }
        if let language = current.value2.contact?.contactLanguage {
            rows.append(MbDetailRow(label: l10n.t("guardians-detail-language"), value: StudentLabels.language(language, l10n)))
        }
        if hasContactVisibility {
            let email = current.value2.contact?.email
            rows.append(MbDetailRow(
                label: l10n.t("guardians-detail-email"), value: email ?? l10n.t("guardians-detail-none"), ltrValue: email != nil
            ))
        }
        return rows
    }

    @ViewBuilder private func numberSection(_ current: StudentSchemas.GuardianDetail) -> some View {
        MbSectionHeader(text: l10n.t("guardians-section-number"))
        if let contact = current.value2.contact, let e164 = contact.phoneE164 {
            MbListRow(
                primary: studentIsolate(contact.phoneDisplay ?? e164),
                onTap: current.value2.children.isEmpty ? nil : { callSheet = GuardianSheetFlag() },
                trailing: {
                    MbStatusChip(kind: .neutral, label: l10n.t(contact.phoneVerified ? "verified-chip-verified" : "verified-chip-unverified"))
                }
            )
        } else {
            MbEmptyState(text: l10n.t("call-no-number"), icon: "phone").frame(maxWidth: .infinity)
        }
        if let others = current.value2.otherGuardiansOnNumber, !others.isEmpty {
            MbBanner(
                kind: .info, text: l10n.t("guardians-shared-notice") + " " + others.map(\.name).joined(separator: "، ")
            )
            .padding(.horizontal, Tokens.Space.s4)
        }
        if let history = current.value2.numberHistory, !history.isEmpty {
            MbSectionHeader(text: l10n.t("guardians-number-history"))
            ForEach(Array(history.enumerated()), id: \.offset) { _, entry in
                MbListRow(primary: numberLine(entry), secondary: entry.endedReason)
            }
        }
    }

    private func numberLine(_ entry: StudentSchemas.GuardianDetail.Value2Payload.NumberHistoryPayloadPayload) -> String {
        let starts = format.date(entry.startsOn)
        guard let ends = entry.endsOn else { return l10n.t("guardians-number-open", entry.phoneMasked, starts) }
        if ends == entry.startsOn { return l10n.t("guardians-number-empty", entry.phoneMasked, starts) }
        return l10n.t("guardians-number-range", entry.phoneMasked, starts, format.date(ends))
    }
}
