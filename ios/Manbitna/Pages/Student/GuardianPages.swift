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
        _data.wrappedValue.state.view = page.route.prefill["view"]
    }

    private var hasContactVisibility: Bool { page.access.contacts }

    var body: some View {
        MbDataListView(
            list: data, rows: data.page.items.map(row), emptyText: l10n.t("guardians-directory-empty"),
            views: data.page.views.map { view in
                MbViewTab(
                    key: view.key,
                    label: l10n.t(["unverified": "number-unverified", "identity": "guardians-view-identity"][view.key] ?? "guardians-view-all"),
                    count: view.count
                )
            },
            searchLabel: l10n.t(hasContactVisibility ? "guardians-directory-search-label-contact" : "guardians-directory-search-label"),
            onOpen: { open($0.id) }, bulk: bulk,
            onFailure: { page.report(StudentFailure($0)) }, title: l10n.t("guardians-directory-title"),
            document: { [service = page.service] state throws(APIError) in try await service.printGuardians(state) }
        )
        .background(theme.colors.bg)
        .toolbar {
            // 057 FR-003: everyone of the list without an account.
            if mayInvite {
                ToolbarItem(placement: .topBarTrailing) {
                    MbIconButton(icon: "mail", label: l10n.t("invite-missing-action")) {
                        let state = data.state.leaveSelection()
                        inviter?.inviteMany { .persons(try await persons(state) { ["none", "no_email"].contains($0.account?.state) }) }
                    }
                }
            }
        }
        .writable(data.page.items.map(\.guardianId), .guardian, into: $writable)
        .onChange(of: inviter?.revision) { Task { await data.load() } }
    }

    /// From the list of unverified identities the record knows who comes after it (FR-032).
    private func open(_ id: String) {
        guard data.state.view == "identity" else { return page.open(.GuardianRecord, id: id) }
        let ids = data.page.items.map(\.guardianId)
        page.open(.GuardianRecord, id: id, prefill: GuardianRecordPage.queue(Array(ids.drop { $0 != id }.dropFirst())))
    }

    /// The server sends the account only to someone who may invite.
    private var mayInvite: Bool { inviter != nil && data.page.items.contains { $0.account != nil } }

    private var bulk: [MbDataAction] {
        guard mayInvite else { return [] }
        let state = data.state
        let ticked = data.page.items.filter { state.ids.contains($0.guardianId) }.map(\.personId)
        return [MbDataAction(label: l10n.t("invite-action"), icon: "mail") {
            inviter?.inviteMany { .persons(state.all ? try await persons(state) { _ in true } : ticked) }
        }]
    }

    /// Everyone the state names, page by page: the invitation takes persons, the list guardians.
    private func persons(_ state: MbDataViewState, only: (StudentSchemas.GuardianSummary) -> Bool) async throws -> [String] {
        var found: [StudentSchemas.GuardianSummary] = []
        var cursor: String?
        repeat {
            let next = try await page.service.listGuardianDirectory(state.queryItems, cursor: cursor)
            found += next.items
            cursor = next.nextCursor
        } while cursor != nil
        return found.filter(only).map(\.personId)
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
                    open(guardian.guardianId)
                })
            }
        }
        var chip: MbDataChip?
        if numberUnverified {
            chip = MbDataChip(kind: .late, label: l10n.t("number-unverified"))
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

    static func queue(_ next: [String]) -> [String: String] { ["queue": next.joined(separator: ",")] }
    /// The guardians still to verify after this one; nil when the record was not opened from that list.
    private var next: [String]? { page.route.prefill["queue"].map { $0.split(separator: ",").map(String.init) } }

    /// Another guardian in place of this one: back leads where it led before.
    private func replace(_ id: String, prefill: [String: String] = [:]) {
        page.back()
        page.open(.GuardianRecord, id: id, prefill: prefill)
    }

    @State private var detail: StudentSchemas.GuardianDetail?
    @State private var failure: StudentFailure?
    @State private var numberSheet: GuardianSheetFlag?
    @State private var verifySheet: GuardianSheetFlag?
    @State private var callSheet: GuardianSheetFlag?
    @State private var mergeSheet: GuardianSheetFlag?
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
                GuardianVerifySheet(page: page, guardian: detail, canVerifyNumber: hasContactVisibility, next: next != nil) { updated in
                    self.detail = updated
                    verifySheet = nil
                    guard let next else { return }
                    if let id = next.first {
                        inviter?.toast.show(l10n.t("guardians-verified-next"))
                        replace(id, prefill: Self.queue(Array(next.dropFirst())))
                    } else {
                        page.back()
                    }
                }
            }
        }
        .studentSheet($mergeSheet, title: { _ in l10n.t("guardians-merge-title", detail?.displayName ?? "") }) { _ in
            if let detail {
                MergeGuardianSheet(page: page, duplicate: detail) { kept in
                    mergeSheet = nil
                    inviter?.toast.show(l10n.t("guardians-merged"))
                    replace(kept)
                }
            }
        }
        .onChange(of: detail != nil) { _, loaded in if loaded && next != nil { verifySheet = GuardianSheetFlag() } }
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
        if let kept = current.value2.mergedInto {
            MbBanner(kind: .info, text: l10n.t("problem-guardian-merged"), actionLabel: kept.name, onAction: { replace(kept.guardianId) })
                .padding(.horizontal, Tokens.Space.s4)
        }
        guardianFactsCard(current)
        WriteButton(id: current.guardianId, audience: .guardian).padding(.horizontal, Tokens.Space.s4)

        MbButtonRow {
            MbButton(l10n.t("guardians-verify-open"), variant: .secondary, size: .wide) { verifySheet = GuardianSheetFlag() }
            if hasContactVisibility {
                MbButton(l10n.t("guardians-number-change"), variant: .secondary, size: .wide) { numberSheet = GuardianSheetFlag() }
            }
        }
        .padding(.horizontal, Tokens.Space.s4)

        if hasContactVisibility { numberSection(current) }

        MbSectionHeader(text: l10n.t("guardians-section-children"))
        if current.value2.children.isEmpty {
            MbEmptyState(text: l10n.t("guardians-no-children"), icon: "users").frame(maxWidth: .infinity)
        } else {
            let children = current.value2.children
            MbListCard {
                ForEach(Array(children.enumerated()), id: \.element.linkId) { index, child in
                    MbListRow(
                        primary: child.student.displayName,
                        secondary: [
                            StudentLabels.relationship(child.relationship, l10n),
                            child.verification.map { l10n.t($0.verified ? "link-verified" : "link-unverified") },
                            studentIsolate(child.student.schoolNumber),
                        ].compactMap { $0 }.joined(separator: " · "),
                        showDivider: index < children.count - 1,
                        onTap: { page.open(.StudentRecord, id: child.student.studentId) }
                    )
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
        if current.value2.mergedInto == nil {
            MbSectionHeader(text: l10n.t("guardians-merge-section"))
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                MbFieldMessage(text: l10n.t("guardians-merge-hint"))
                MbButton(l10n.t("guardians-merge-action"), variant: .secondary, size: .wide) { mergeSheet = GuardianSheetFlag() }
                    .accessibilityIdentifier("guardian.merge")
            }
            .padding([.horizontal, .bottom], Tokens.Space.s4)
        }
    }

    @ViewBuilder private func guardianFactsCard(_ current: StudentSchemas.GuardianDetail) -> some View {
        let items = facts(current)
        let longItem = email
        let inviteAccount = current.value2.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) }
        let hasFacts = !items.isEmpty || longItem != nil
        let showInvite = inviteAccount != nil && inviteAccount?.state != "account"
        if hasFacts || showInvite {
            VStack(alignment: .leading, spacing: 0) {
                if hasFacts {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        Grid(alignment: .topLeading, horizontalSpacing: Tokens.Space.s3, verticalSpacing: Tokens.Space.s3) {
                            ForEach(Array(stride(from: 0, to: items.count, by: 2)), id: \.self) { i in
                                GridRow {
                                    guardianFactCell(items[i])
                                    if i + 1 < items.count { guardianFactCell(items[i + 1]) }
                                }
                            }
                        }
                        if let longItem { guardianFactCell(longItem) }
                    }
                    .padding(Tokens.Space.s4)
                }
                if showInvite {
                    if hasFacts { MbHairline() }
                    InviteRecordAction(
                        personId: current.value1.personId, name: current.displayName,
                        account: inviteAccount,
                        role: "guardian"
                    )
                }
            }
            .mbCard()
            .padding([.horizontal, .top], Tokens.Space.s4)
        }
    }

    private func guardianFactCell(_ fact: (String, String)) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: fact.0).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            Text(verbatim: fact.1).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    /// The name is in the bar above: here only what it does not say (048).
    private func facts(_ current: StudentSchemas.GuardianDetail) -> [(String, String)] {
        var out: [(String, String)] = []
        if let language = current.value2.contact?.contactLanguage {
            out.append((l10n.t("guardians-detail-language"), StudentLabels.language(language, l10n)))
        }
        if let latin = current.value1.nameLatin, current.displayName != latin { out.append((l10n.t("students-detail-latin"), studentIsolate(latin))) }
        return out
    }

    private var email: (String, String)? {
        guard hasContactVisibility else { return nil }
        return (l10n.t("guardians-detail-email"), detail?.value2.contact?.email.map(studentIsolate) ?? l10n.t("guardians-detail-none"))
    }

    @ViewBuilder private func numberSection(_ current: StudentSchemas.GuardianDetail) -> some View {
        MbSectionHeader(text: l10n.t("guardians-section-number"))
        if let contact = current.value2.contact, let e164 = contact.phoneE164 {
            MbListCard {
                MbListRow(
                    primary: studentIsolate(contact.phoneDisplay ?? e164),
                    showDivider: false,
                    onTap: current.value2.children.isEmpty ? nil : { callSheet = GuardianSheetFlag() },
                    trailing: {
                        MbStatusChip(kind: .neutral, label: l10n.t(contact.phoneVerified ? "number-verified" : "number-unverified"))
                    }
                )
            }
            .padding(.horizontal, Tokens.Space.s4)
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
            MbListCard {
                ForEach(Array(history.enumerated()), id: \.offset) { index, entry in
                    MbListRow(primary: numberLine(entry), secondary: entry.endedReason, showDivider: index < history.count - 1)
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }

    private func numberLine(_ entry: StudentSchemas.GuardianDetail.Value2Payload.NumberHistoryPayloadPayload) -> String {
        let starts = format.date(entry.startsOn)
        guard let ends = entry.endsOn else { return l10n.t("guardians-number-open", entry.phoneMasked, starts) }
        if ends == entry.startsOn { return l10n.t("guardians-number-empty", entry.phoneMasked, starts) }
        return l10n.t("guardians-number-range", entry.phoneMasked, starts, format.date(ends))
    }
}
