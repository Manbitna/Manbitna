import SwiftUI

/// Guardian search and directory on the data view (Android `GuardianListScreen`; 002 T066; 046; FR-009, FR-012).
struct GuardianListPage: View {
    @State private var writable: [String: String] = [:]
    @Environment(\.inviter) private var inviter
    @Environment(\.writer) private var writer
    let page: StudentPageContext

    @State private var data: MbDataList<StudentSchemas.GuardianSummary>
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.openURL) private var openURL

    init(page: StudentPageContext) {
        self.page = page
        _data = State(initialValue: MbDataList { [service = page.service] query, cursor in
            let result = try await service.listGuardianDirectory(query, cursor: cursor)
            return MbDataPage(
                items: result.items, nextCursor: result.nextCursor,
                views: (result.views ?? []).map { ($0.key, $0.count) }, total: result.total ?? result.items.count
            )
        })
    }

    private var hasContactVisibility: Bool { page.access.contacts }

    var body: some View {
        MbDataListView(
            list: data, rows: data.page.items.map(row), emptyText: l10n.t("guardians-directory-empty"),
            views: data.page.views.map { view in
                MbViewTab(
                    key: view.key, label: l10n.t(view.key == "unverified" ? "guardians-view-unverified" : "guardians-view-all"),
                    count: view.count
                )
            },
            searchLabel: l10n.t(hasContactVisibility ? "guardians-directory-search-label-contact" : "guardians-directory-search-label"),
            onOpen: { page.open(.GuardianRecord, id: $0.id) },
            onFailure: { page.report(StudentFailure($0)) }, title: l10n.t("guardians-directory-title"),
            document: { [service = page.service] state throws(APIError) in try await service.printGuardians(state) }
        )
        .background(theme.colors.bg)
        .writable(data.page.items.map(\.guardianId), .guardian, into: $writable)
        .onChange(of: inviter?.revision) { Task { await data.load() } }
    }

    private func row(_ guardian: StudentSchemas.GuardianSummary) -> MbDataRow {
        let phone = hasContactVisibility ? guardian.phoneDisplay.flatMap { $0.isEmpty ? nil : $0 } : nil
        let numberUnverified = phone != nil && guardian.phoneVerified != true
        var parts = [digits.format(l10n.t("guardians-children-count", guardian.childrenCount ?? 0))]
        // The number first: a long line is cut at its end.
        if let phone { parts.insert(studentIsolate(phone), at: 0) }
        var menu: [MbDataAction] = []
        if let person = writable[guardian.guardianId] {
            menu.append(MbDataAction(label: l10n.t("conversations-write"), icon: "message-circle") { writer?.write(person, .guardian) })
        }
        if let phone {
            menu.append(MbDataAction(label: l10n.t("students-action-call"), icon: "phone") {
                if let url = URL(string: "tel:" + phone.filter { $0.isNumber || $0 == "+" }) { openURL(url) }
            })
            if numberUnverified {
                menu.append(MbDataAction(label: l10n.t("guardians-action-verify"), icon: "shield-check") {
                    page.open(.GuardianRecord, id: guardian.guardianId)
                })
            }
        }
        var chip: MbDataChip?
        if numberUnverified {
            chip = MbDataChip(kind: .late, label: l10n.t("guardians-view-unverified"))
        } else if !guardian.identityVerified {
            chip = MbDataChip(kind: .neutral, label: l10n.t("guardians-identity-unverified"))
        }
        let invite = inviter?.parts(
            guardian.personId, guardian.displayName,
            guardian.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) },
            role: "guardian", l10n
        ) ?? InviteParts()
        menu += invite.menu
        return MbDataRow(
            id: guardian.guardianId, title: guardian.displayName, second: parts.joined(separator: " · "), chip: chip ?? invite.chip, button: invite.button, menu: menu
        )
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
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    private var hasContactVisibility: Bool { page.access.contacts }
    private var format: StudentFormat { StudentFormat(app: page.app, l10n: l10n, digits: digits) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure, detail == nil { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
                if failure == nil && detail == nil { MbSkeleton().padding(Tokens.Space.s4) }
                if let current = detail { content(current) }
            }
        }
        .background(theme.colors.bg)
        .mbPageTitle(detail?.displayName ?? l10n.t("guardians-directory-title"))
        // Back from a child's page reloads only after a change the app sent (028 FR-036).
        .mbLoad(id: guardianId) { await load(); return failure == nil }
        .onChange(of: inviter?.revision) { Task { await load() } }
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
        WriteButton(id: current.guardianId, audience: .guardian).padding(.horizontal, Tokens.Space.s4)
        InviteRecordAction(
            personId: current.value1.personId, name: current.displayName,
            account: current.value2.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) },
            role: "guardian"
        )
        .padding(.horizontal, Tokens.Space.s4)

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
