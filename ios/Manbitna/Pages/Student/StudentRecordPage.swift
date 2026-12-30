import SwiftUI

private struct StudentAddGuardianRequest: Sendable {}
private struct StudentAddToGroupRequest: Sendable {}

/// The student record (Android `StudentRecordScreen`; 002 T046, T103, T116; US1, US2, US4, US5): Overview,
/// Guardians (call sheet, link sheets, reorder, add), Groups and History tabs, and the status sheet.
struct StudentRecordPage: View {
    let page: StudentPageContext
    let studentId: String

    @State private var detail: StudentSchemas.StudentDetail?
    @State private var failure: StudentFailure?
    @State private var tab: String
    @State private var callTarget: StudentSchemas.GuardianLinkView?
    @State private var changeTarget: StudentSchemas.GuardianLinkView?
    @State private var endTarget: StudentSchemas.GuardianLinkView?
    @State private var adding: StudentAddGuardianRequest?
    @State private var grouping: StudentAddToGroupRequest?
    @State private var statusTarget: StudentSchemas.StudentStatus?
    @State private var moveFailure: StudentFailure?
    @State private var photoFailure: APIError?
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.insuranceMarker) private var marker
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.dismiss) private var dismiss
    @Environment(\.isPresented) private var isPushed

    init(page: StudentPageContext, studentId: String, initialTab: String = "overview") {
        self.page = page
        self.studentId = studentId
        _tab = State(initialValue: initialTab)
    }

    private var format: StudentFormat { StudentFormat(app: page.app, l10n: l10n, digits: digits) }
    /// 040 behaviour notes: the director reads every note, a teacher her own; nobody else has the tab.
    private var behaviourRole: Bool { ["director", "teacher"].contains(page.access.role) }

    var body: some View {
        MbRecordPage(
            title: detail?.displayName ?? l10n.t("students-directory-title"),
            onBack: isPushed ? { dismiss() } : nil
        ) {
            if let current = detail, current.permissions.canEdit {
                MbBandButton(icon: "pencil", label: l10n.t("students-edit-action")) { page.open(.EditStudent, id: studentId) }
                    .accessibilityIdentifier("student.edit")
                more(current)
            }
        } portrait: {
            if let current = detail { portrait(current) }
        } header: {
            header
        } tabs: {
            if detail != nil { tabs }
        } content: {
            if let failure, detail == nil { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
            if failure == nil && detail == nil { MbSkeleton().padding(Tokens.Space.s4) }
            if let current = detail {
                if let photoFailure {
                    MbBanner(kind: .error, text: photoFailure.userMessage(l10n)).padding([.horizontal, .top], Tokens.Space.s4)
                }
                content(current)
            }
        }
        // The history tab inside loads too: one pull runs both (028 FR-037).
        .mbRefreshScope()
        .mbPageTitle(detail?.displayName)
        .onChange(of: inviter?.revision) { Task { await load() } }
        .mbLoad(id: studentId) { await load(); return failure == nil }
        .studentSheet($callTarget, title: { _ in l10n.t("call-sheet-title") }) { link in
            if let detail, let contact = link.contact, let e164 = contact.phoneE164 {
                StudentCallSheet(
                    page: page, studentId: studentId, guardianId: link.guardianId, guardianName: link.displayName,
                    relationshipLabel: StudentLabels.relationship(link.relationship, sex: detail.sex, l10n),
                    phoneE164: e164, phoneDisplay: contact.phoneDisplay ?? e164, phoneVerified: contact.phoneVerified,
                    onClose: { callTarget = nil }
                )
            }
        }
        .studentSheet($changeTarget, title: { l10n.t("links-change-title", $0.displayName) }) { link in
            StudentChangeLinkSheet(page: page, studentId: studentId, link: link, all: detail?.guardians ?? []) { updated in
                detail = updated
                changeTarget = nil
            }
        }
        .studentSheet($endTarget, title: { l10n.t("links-end-title", $0.displayName) }) { link in
            StudentEndLinkSheet(page: page, studentId: studentId, link: link, all: detail?.guardians ?? []) { updated in
                detail = updated
                endTarget = nil
            }
        }
        .studentSheet($adding, title: { _ in l10n.t("guardians-add-title") }) { _ in
            if let detail {
                AddGuardianSheet(page: page, studentId: studentId, canEnterPhone: detail.permissions.canViewContacts) { updated in
                    self.detail = updated
                    adding = nil
                }
            }
        }
        .studentSheet($grouping, title: { _ in l10n.t("students-add-to-group") }) { _ in
            AddToGroupSheet(
                service: page.groups, who: detail?.displayName ?? "", count: 1, today: format.todayISO, studentIds: { [studentId] }
            ) { _, _ in
                grouping = nil
                inviter?.toast.show(l10n.t("students-grouped"))
                Task { await load() }
            }
        }
        .studentSheet(
            $statusTarget,
            title: { target in
                guard let detail else { return "" }
                let words = StudentStatusWording.keys(from: detail.status, to: target, female: detail.sex == .female)
                return l10n.t(words.title, detail.sex == .female ? "female" : "male", detail.displayName)
            }
        ) { target in
            if let detail {
                StudentStatusSheet(page: page, student: detail, target: target) { updated in
                    self.detail = updated
                    statusTarget = nil
                }
            }
        }
    }

    private func updatePhoto(_ photo: String?) async -> Bool {
        photoFailure = nil
        do {
            try await page.app.api.updateProfilePhoto(membershipId: page.membershipId, subject: .student, id: studentId, jpeg: photo)
            await load()
            return true
        } catch {
            photoFailure = error
            page.app.noteFailure(error)
            return false
        }
    }

    private func load() async {
        failure = nil
        do {
            detail = try await page.service.getStudent(studentId)
        } catch {
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }

    private func mark(_ insured: Bool) async {
        do throws(APIError) {
            try await marker.mark(.students, InsuranceMarker.one(studentId), insured)
            await load()
        } catch {
            page.report(StudentFailure(error))
        }
    }

    // MARK: Header

    /// Status changes are rare and one is destructive: behind «المزيد», each with its named confirmation (048 FR-005).
    private func more(_ current: StudentSchemas.StudentDetail) -> some View {
        Menu {
            ForEach(StudentStatusWording.targets(from: current.status), id: \.rawValue) { target in
                Button(l10n.t(StudentStatusWording.actionKey(from: current.status, to: target)), role: target == .withdrawn ? .destructive : nil) {
                    statusTarget = target
                }
            }
        } label: {
            MbIconImage(name: "ellipsis-vertical", color: theme.colors.onMain)
                .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                .background(theme.colors.onMain.opacity(0.08), in: RoundedRectangle(cornerRadius: 14))
                .contentShape(RoundedRectangle(cornerRadius: 14))
        }
        .accessibilityLabel(l10n.t("nav-more"))
        .accessibilityIdentifier("student.manage")
    }

    @ViewBuilder private func portrait(_ current: StudentSchemas.StudentDetail) -> some View {
        if current.permissions.canEdit {
            MbProfilePhotoEditor(name: current.displayName, photo: current.photo) { await updatePhoto($0) }
                .fixedSize()
        } else {
            MbProfilePortrait(name: current.displayName, photo: current.photo)
        }
    }

    /// The pupil once: name, status, group and number, then what the office opens a pupil for (028 M08), each
    /// only for who may (048 FR-004).
    private var header: some View {
        VStack(spacing: Tokens.Space.s2) {
            MbRecordName(name: detail?.displayName ?? l10n.t("students-directory-title"))
            if let current = detail {
                HStack(spacing: Tokens.Space.s2) {
                    MbRecordPill(text: StudentLabels.status(current.status, sex: current.sex, l10n))
                    if current.summary.adultLearner == true { MbRecordPill(text: l10n.t("students-adult-chip")) }
                }
                MbBandMeta(text: (current.groups.filter { $0.endsOn == nil }.compactMap(\.groupLabel)
                    + [studentIsolate(current.schoolNumber)]).joined(separator: " · "))
                HStack(spacing: Tokens.Space.s2) {
                    if page.access.allows(.PupilAttendance) {
                        MbRecordAction(icon: "clipboard-check", label: l10n.t("students-tile-attendance")) {
                            page.open(.PupilAttendance, id: current.studentId)
                        }
                        .accessibilityIdentifier("student.attendance")
                    }
                    if page.access.allows(.SubjectWeek) {
                        MbRecordAction(icon: "calendar", label: l10n.t("students-tile-timetable")) {
                            page.page.open(SubjectWeekRoute.route(.student, id: current.studentId))
                        }
                        .accessibilityIdentifier("student.timetable")
                    }
                    if page.access.allows(.StudentProgress) {
                        MbRecordAction(icon: "book-open", label: l10n.t("students-tile-progress")) {
                            page.open(.StudentProgress, id: current.studentId)
                        }
                        .accessibilityIdentifier("student.progress")
                    }
                    if page.access.allows(.PresenceCompose) {
                        MbRecordAction(icon: "bell", label: l10n.t("students-tile-presence")) {
                            page.page.open(SchoolRoute(.PresenceCompose, id: current.studentId))
                        }
                        .accessibilityIdentifier("student.presence")
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity)
        .multilineTextAlignment(.center)
        .padding(.top, Tokens.Space.s2)
    }

    private var tabs: some View {
        MbTabs(
            tabs: [
                MbTabItem(id: "overview", label: l10n.t("students-tab-brief")),
                MbTabItem(id: "guardians", label: l10n.t("students-tab-family")),
                MbTabItem(id: "groups", label: l10n.t("students-tab-groups")),
                MbTabItem(id: "history", label: l10n.t("students-tab-history")),
            ] + (behaviourRole ? [MbTabItem(id: "behaviour", label: l10n.t("behaviour-tab"))] : []), // 040 behaviour notes
            selectedId: tab
        ) { tab = $0 }
    }

    @ViewBuilder private func content(_ current: StudentSchemas.StudentDetail) -> some View {
        switch tab {
        case "overview": overview(current)
        case "guardians": guardians(current)
        case "groups": groups(current)
        case "behaviour": // 040 behaviour notes FR-025
            StudentBehaviourTab(context: page.page, studentId: current.studentId, director: page.access.role == "director")
        default: StudentHistoryList(page: page, studentId: current.studentId)
        }
    }

    // MARK: Overview

    /// What the header does not already say, side by side, after who to ring first (048 FR-017, FR-018, 2026-12-30 amendment).
    private func overview(_ current: StudentSchemas.StudentDetail) -> some View {
        var facts: [(String, String)] = []
        if let dob = current.summary.dateOfBirth {
            facts.append((l10n.t("students-detail-dob"), format.date(dob)))
            if let age = age(dob) {
                facts.append((l10n.t("students-detail-age"), l10n.t("students-detail-age-years", age, digits.format(age))))
            }
        }
        if let sex = current.sex { facts.append((l10n.t("students-detail-sex"), StudentLabels.sex(sex, l10n))) }
        if let since = current.value2.statusSince {
            let status = StudentLabels.status(current.status, sex: current.sex, l10n)
            facts.append((l10n.t("students-detail-since", status), format.date(since)))
        }
        let latin = current.summary.nameLatin
        let isApplicant = current.status == .applicant
        let showInvite = !isApplicant && inviter != nil && current.value2.account != nil
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            // Who to ring is why the office opens a pupil (002 FR-030).
            if let first = current.guardians.first { firstGuardian(current, first) }
            if current.guardians.isEmpty && current.permissions.canEdit {
                MbSectionHeader(text: l10n.t("students-first-guardian"))
                    .padding(.horizontal, -Tokens.Space.s4)
                HStack(spacing: Tokens.Space.s3) {
                    MbIconTile(icon: "users")
                    Text(verbatim: l10n.t("guardians-none"))
                        .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    MbButton(l10n.t("action-add"), variant: .tinted) { adding = StudentAddGuardianRequest() }
                        .fixedSize()
                }
                .padding(Tokens.Space.s3)
                .mbCard()
            }
            if !facts.isEmpty || latin != nil || current.summary.insured != nil || showInvite {
                VStack(alignment: .leading, spacing: 0) {
                    if !facts.isEmpty || latin != nil {
                        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                            Grid(alignment: .topLeading, horizontalSpacing: Tokens.Space.s3, verticalSpacing: Tokens.Space.s3) {
                                ForEach(Array(stride(from: 0, to: facts.count, by: 2)), id: \.self) { i in
                                    GridRow {
                                        VStack(alignment: .leading, spacing: 2) {
                                            Text(verbatim: facts[i].0).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                                            Text(verbatim: facts[i].1).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                                        }
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .accessibilityElement(children: .combine)
                                        if i + 1 < facts.count {
                                            VStack(alignment: .leading, spacing: 2) {
                                                Text(verbatim: facts[i + 1].0).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                                                Text(verbatim: facts[i + 1].1).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                                            }
                                            .frame(maxWidth: .infinity, alignment: .leading)
                                            .accessibilityElement(children: .combine)
                                        }
                                    }
                                }
                            }
                            if let latin {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(verbatim: l10n.t("students-detail-latin")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                                    Text(verbatim: "\u{2066}\(latin)\u{2069}").mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .accessibilityElement(children: .combine)
                            }
                        }
                        .padding(Tokens.Space.s4)
                    }
                    if let insured = current.summary.insured {
                        if !facts.isEmpty || latin != nil { MbHairline() }
                        InsuranceRow(insured: insured) { value in Task { await mark(value) } }
                    }
                    // 057 FR-005 / 048 amendment: hidden while applicant; inside facts card otherwise.
                    if showInvite, let account = current.value2.account.flatMap({ InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) }),
                       account.state != "account" {
                        MbHairline()
                        InviteRecordAction(personId: current.value1.personId, name: current.displayName, account: account, role: "student")
                    }
                }
                .mbCard()
            }
            // 006 FR-019 / 048 amendment: tuition hidden for applicants until enrolled.
            if !isApplicant && page.access.allows(.Tuition) {
                StudentBalanceBlock(
                    service: LiveTuitionService(client: page.app.api.tuition, membershipId: page.membershipId),
                    context: TuitionContext(page.app), studentId: current.studentId,
                    canRecord: page.access.allows(.RecordPayment), open: page.page.open
                )
            }
        }
        .padding(Tokens.Space.s4)
    }

    private func age(_ iso: String) -> Int? {
        let parts = iso.prefix(10).split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        let calendar = Calendar(identifier: .gregorian)
        guard let born = calendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2])),
              let years = calendar.dateComponents([.year], from: born, to: Date()).year, years >= 0 else { return nil }
        return years
    }

    @ViewBuilder private func firstGuardian(_ current: StudentSchemas.StudentDetail, _ link: StudentSchemas.GuardianLinkView) -> some View {
        let canDial = current.permissions.canCall && link.contact?.phoneE164 != nil
        let open: (() -> Void)? = page.access.office
            ? { page.open(.GuardianRecord, id: link.guardianId) } : (canDial ? { callTarget = link } : nil)
        let secondary = [
            StudentLabels.relationship(link.relationship, sex: current.sex, l10n),
            link.verification.map { l10n.t($0.verified ? "link-verified" : "link-unverified") },
        ].compactMap { $0 }
        MbSectionHeader(text: l10n.t("guardians-first"))
            .padding(.horizontal, -Tokens.Space.s4)
        HStack(spacing: Tokens.Space.s2) {
            Button { open?() } label: {
                HStack(spacing: Tokens.Space.s3) {
                    MbAvatar(name: link.displayName, size: Tokens.Size.touchTarget)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(verbatim: link.displayName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        Text(verbatim: secondary.joined(separator: " · ")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    }
                    .multilineTextAlignment(.leading)
                    Spacer(minLength: 0)
                    if !canDial && open != nil { MbIconImage(name: "chevron-right", size: Tokens.Size.iconSm, color: theme.colors.fg2) }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(open == nil)
            if canDial {
                MbIconButton(icon: "phone", label: l10n.t("call-action-aria", link.displayName)) { callTarget = link }
                    .background(theme.colors.mainTint, in: Circle())
            }
        }
        .padding(Tokens.Space.s3)
        .mbCard()
    }

    // MARK: Guardians

    @ViewBuilder private func guardians(_ current: StudentSchemas.StudentDetail) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if current.permissions.canEdit {
                MbButton(l10n.t("guardians-add-action"), variant: .tinted, icon: "plus", size: .wide) { adding = StudentAddGuardianRequest() }
                    .padding(Tokens.Space.s4)
            }
            if let moveFailure { MbBanner(kind: .error, text: moveFailure.message(l10n)).padding(.horizontal, Tokens.Space.s4) }
            if current.guardians.isEmpty {
                MbEmptyState(text: l10n.t("guardians-empty"), icon: "users").frame(maxWidth: .infinity)
            }
            ForEach(Array(current.guardians.enumerated()), id: \.element.linkId) { index, link in
                guardianRow(current, index: index, link: link)
            }
        }
    }

    private func guardianSecondary(_ current: StudentSchemas.StudentDetail, _ link: StudentSchemas.GuardianLinkView) -> String {
        var parts = [
            StudentLabels.relationship(link.relationship, sex: current.sex, l10n),
            l10n.t("guardians-priority-label", format.number(link.priority)),
        ]
        if link.flags?.isPayer == true { parts.append(l10n.t("guardians-flag-payer")) }
        if let link = link.verification { parts.append(l10n.t(link.verified ? "link-verified" : "link-unverified")) }
        return parts.joined(separator: " · ")
    }

    /// One card per guardian: who they are and «⋮», then ONE equal-width row of at most two actions (048 amendment 2026-12-30; 038 amendment).
    private func guardianRow(_ current: StudentSchemas.StudentDetail, index: Int, link: StudentSchemas.GuardianLinkView) -> some View {
        let canDial = current.permissions.canCall && link.contact?.phoneE164 != nil
        // 038 amendment 2026-12-30: hide presence request on adult-learner self-links.
        let canAsk = page.access.allows(.PresenceCompose) && link.relationship != ._self
        let inviteAccount = link.account.flatMap { InviteAccount(state: $0.state, invitationId: $0.invitationId, role: $0.role) }
        let inviteParts = inviter?.parts(link.personId, link.displayName, inviteAccount, role: "guardian", l10n)
        let inviteBtn = inviteParts?.button
        let open: (() -> Void)? = page.access.office
            ? { page.open(.GuardianRecord, id: link.guardianId) } : (canDial ? { callTarget = link } : nil)

        // Pick up to two visible primary actions: Call + Ask, else Invite + Ask/Call, else Invite alone.
        var rowActions: [(label: String, icon: String, a11y: String?, id: String?, run: () -> Void)] = []
        if canDial {
            rowActions.append((l10n.t("call-action"), "phone", l10n.t("call-action-aria", link.displayName), nil, { callTarget = link }))
        }
        if canAsk {
            rowActions.append((l10n.t("presence-web-ask"), "bell", nil, "student.guardian.presence", {
                page.page.open(SchoolRoute(.PresenceCompose, id: current.studentId, relatedId: link.guardianId))
            }))
        }
        var inviteOverflow = false
        if let inviteBtn {
            if rowActions.count < 2 {
                rowActions.append((l10n.t("invite-record-action"), inviteBtn.icon, nil, nil, inviteBtn.action))
            } else {
                inviteOverflow = true
            }
        }
        return VStack(spacing: 0) {
            HStack(spacing: Tokens.Space.s2) {
                Button { open?() } label: {
                    HStack(spacing: Tokens.Space.s3) {
                        MbAvatar(name: link.displayName, size: Tokens.Size.touchTarget)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: link.displayName).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                            Text(verbatim: guardianSecondary(current, link)).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                        .multilineTextAlignment(.leading)
                        Spacer(minLength: 0)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .allowsHitTesting(open != nil)
                if current.permissions.canEdit || inviteOverflow || !(inviteParts?.menu.isEmpty ?? true) {
                    guardianMenu(current, index: index, link: link, inviteAction: inviteOverflow ? inviteBtn : nil, inviteMenu: inviteParts?.menu ?? [])
                }
            }
            .padding(Tokens.Space.s3)
            if !rowActions.isEmpty {
                MbButtonRow {
                    ForEach(Array(rowActions.enumerated()), id: \.offset) { _, act in
                        MbButton(act.label, variant: .tinted, icon: act.icon, size: .wide, action: act.run)
                            .accessibilityLabel(act.a11y ?? act.label)
                            .accessibilityIdentifier(act.id ?? "")
                    }
                }
                .padding([.horizontal, .bottom], Tokens.Space.s3)
            }
        }
        .mbCard()
        .padding(.horizontal, Tokens.Space.s4)
        .padding(.bottom, Tokens.Space.s3)
    }

    private func guardianMenu(
        _ current: StudentSchemas.StudentDetail, index: Int, link: StudentSchemas.GuardianLinkView,
        inviteAction: MbDataAction? = nil, inviteMenu: [MbDataAction] = []
    ) -> some View {
        Menu {
            if let inviteAction { Button(l10n.t("invite-record-action"), action: inviteAction.action) }
            ForEach(Array(inviteMenu.enumerated()), id: \.offset) { _, item in
                Button(item.label, role: item.danger ? .destructive : nil, action: item.action)
            }
            if current.permissions.canEdit {
                if index > 0 { Button(l10n.t("links-move-up")) { Task { await move(current, index, -1) } } }
                if index < current.guardians.count - 1 { Button(l10n.t("links-move-down")) { Task { await move(current, index, 1) } } }
                Button(l10n.t("links-change-action")) { changeTarget = link }
                Button(l10n.t("links-end-action"), role: .destructive) { endTarget = link }
            }
        } label: {
            MbIconImage(name: "ellipsis-vertical", color: theme.colors.fg)
                .frame(width: Tokens.Size.touchTarget, height: Tokens.Size.touchTarget)
                .contentShape(Rectangle())
        }
        .accessibilityLabel(l10n.t("nav-more"))
    }

    private func move(_ current: StudentSchemas.StudentDetail, _ index: Int, _ delta: Int) async {
        let target = index + delta
        var ids = current.guardians.map(\.guardianId)
        guard ids.indices.contains(index), ids.indices.contains(target) else { return }
        ids.insert(ids.remove(at: index), at: target)
        moveFailure = nil
        do {
            detail = try await page.service.reorderLinks(current.studentId, guardianIds: ids)
        } catch {
            moveFailure = error
            page.report(error)
        }
    }

    // MARK: Groups

    @ViewBuilder private func groups(_ current: StudentSchemas.StudentDetail) -> some View {
        // A pupil who left the school joins no group (003).
        if current.permissions.canEdit && current.status == .enrolled {
            MbButton(l10n.t("students-add-to-group"), variant: .tinted, icon: "plus", size: .wide) { grouping = StudentAddToGroupRequest() }
                .padding(Tokens.Space.s4)
                .accessibilityIdentifier("student.add-to-group")
        }
        if current.groups.isEmpty {
            MbEmptyState(text: l10n.t("staff-no-groups"), icon: "users").frame(maxWidth: .infinity)
        } else {
            MbListCard {
                ForEach(Array(current.groups.enumerated()), id: \.offset) { index, group in
                    let programme = group.programmeName ?? ""
                    let starts = format.date(group.startsOn)
                    MbListRow(
                        primary: group.groupLabel ?? "",
                        secondary: group.endsOn.map { l10n.t("groups-membership-range", programme, starts, format.date($0)) }
                            ?? l10n.t("groups-membership-open", programme, starts),
                        showDivider: index < current.groups.count - 1
                    )
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
        }
    }
}

/// Readable history of a student (Android `HistoryTab`; 002 T103, FR-019): status, links, masked numbers,
/// verifications and group memberships, newest first, paged.
struct StudentHistoryList: View {
    let page: StudentPageContext
    let studentId: String

    @State private var events: [StudentSchemas.HistoryEvent] = []
    @State private var nextCursor: String?
    @State private var failure: StudentFailure?
    @State private var loaded = false
    @State private var loading = false
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        let format = StudentFormat(app: page.app, l10n: l10n, digits: digits)
        VStack(alignment: .leading, spacing: 0) {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
            if events.isEmpty && loaded && failure == nil {
                MbEmptyState(text: l10n.t("history-empty"), icon: "clock").frame(maxWidth: .infinity)
            }
            if !events.isEmpty {
                MbListCard {
                    ForEach(Array(events.enumerated()), id: \.offset) { index, event in
                        MbListRow(
                            primary: event.summary ?? event.action,
                            secondary: meta(event, format),
                            showDivider: index < events.count - 1
                        )
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
            }
            if nextCursor != nil {
                MbButton(l10n.t("history-more"), variant: .secondary, size: .wide, enabled: !loading) {
                    Task { await load(cursor: nextCursor) }
                }
                .padding(Tokens.Space.s4)
            }
        }
        .mbLoad(id: studentId) { await load(cursor: nil); return failure == nil }
    }

    private func meta(_ event: StudentSchemas.HistoryEvent, _ format: StudentFormat) -> String {
        var parts: [String] = []
        if let on = event.effectiveOn { parts.append(format.date(on)) }
        if let actor = event.actorName { parts.append(actor) }
        if let reason = event.reason { parts.append("\(l10n.t("history-reason")): \(reason)") }
        return parts.isEmpty ? format.moment(event.occurredAt) : parts.joined(separator: " · ")
    }

    private func load(cursor: String?) async {
        loading = true
        defer { loading = false }
        do {
            let result = try await page.service.history(studentId, cursor: cursor)
            events = cursor == nil ? result.items : events + result.items
            nextCursor = result.nextCursor
            failure = nil
            loaded = true
        } catch {
            if !error.cancelled { failure = error }
            page.report(error)
        }
    }
}
