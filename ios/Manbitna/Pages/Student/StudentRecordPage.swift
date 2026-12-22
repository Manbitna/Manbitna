import SwiftUI

private struct StudentAddGuardianRequest: Sendable {}

/// The student record (Android `StudentRecordScreen`; 002 T046, T103, T116; US1, US2, US4, US5): Overview,
/// Guardians (call sheet, link sheets, reorder, add), Groups and History tabs, and the status sheet.
struct StudentRecordPage: View {
    let page: StudentPageContext
    let studentId: String

    @State private var detail: StudentSchemas.StudentDetail?
    @State private var failure: StudentFailure?
    @State private var tab = "overview"
    @State private var callTarget: StudentSchemas.GuardianLinkView?
    @State private var changeTarget: StudentSchemas.GuardianLinkView?
    @State private var endTarget: StudentSchemas.GuardianLinkView?
    @State private var adding: StudentAddGuardianRequest?
    @State private var statusTarget: StudentSchemas.StudentStatus?
    @State private var moveFailure: StudentFailure?
    @State private var photoFailure: APIError?
    @State private var editingPhoto = false
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits

    private var format: StudentFormat { StudentFormat(app: page.app, l10n: l10n, digits: digits) }
    /// 040 behaviour notes: the director reads every note, a teacher her own; nobody else has the tab.
    private var behaviourRole: Bool { ["director", "teacher"].contains(page.access.role) }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                if let failure, detail == nil { MbBanner(kind: .error, text: failure.message(l10n)).padding(Tokens.Space.s4) }
                if failure == nil && detail == nil { MbSkeleton().padding(Tokens.Space.s4) }
                if let current = detail {
                    if let photoFailure {
                        MbBanner(kind: .error, text: photoFailure.userMessage(l10n)).padding(.horizontal, Tokens.Space.s4)
                    }
                    content(current)
                }
            }
        }
        // The history tab inside loads too: one pull runs both (028 FR-037).
        .mbRefreshScope()
        .background(theme.colors.bg)
        .mbLoad(id: studentId) { await load(); return failure == nil }
        .toolbar {
            if let current = detail, current.permissions.canEdit {
                ToolbarItem(placement: .topBarTrailing) { manage(current) }
            }
        }
        .mbBottomSheet(isPresented: $editingPhoto, title: l10n.t("students-photo-action")) {
            if let detail {
                MbProfilePhotoEditor(hasPhoto: detail.photo != nil) { photo in
                    let saved = await updatePhoto(photo)
                    if saved { editingPhoto = false }
                    return saved
                }
                .padding(Tokens.Space.s4)
            }
        }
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
            StudentChangeLinkSheet(page: page, studentId: studentId, link: link) { updated in
                detail = updated
                changeTarget = nil
            }
        }
        .studentSheet($endTarget, title: { l10n.t("links-end-title", $0.displayName) }) { link in
            StudentEndLinkSheet(page: page, studentId: studentId, link: link) { updated in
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

    // MARK: Header

    /// إدارة: editing and the photo, then, apart, graduation and withdrawal (each asks its named confirmation).
    private func manage(_ current: StudentSchemas.StudentDetail) -> some View {
        Menu {
            Button(l10n.t("students-edit-action")) { page.open(.EditStudent, id: studentId) }
            Button(l10n.t("students-photo-action")) { editingPhoto = true }
            Divider()
            ForEach(StudentStatusWording.targets(from: current.status), id: \.rawValue) { target in
                Button(l10n.t(StudentStatusWording.actionKey(from: current.status, to: target)), role: target == .withdrawn ? .destructive : nil) {
                    statusTarget = target
                }
            }
        } label: {
            Text(verbatim: l10n.t("students-tab-manage"))
        }
        .accessibilityIdentifier("student.manage")
    }

    /// The pupil once: initial, name, number and status, then the two things the office opens first.
    @ViewBuilder private func content(_ current: StudentSchemas.StudentDetail) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbListCard {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    HStack(spacing: Tokens.Space.s3) {
                        MbAvatar(name: current.displayName, size: 56)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(verbatim: current.displayName).mbText(theme.type.title).foregroundStyle(theme.colors.fg)
                                .accessibilityAddTraits(.isHeader)
                            Text(verbatim: [l10n.t("students-detail-school-number"), studentIsolate(current.schoolNumber)].joined(separator: " "))
                                .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        MbStatusChip(kind: .neutral, label: StudentLabels.status(current.status, sex: current.sex, l10n), showsIcon: false)
                    }
                    if current.summary.adultLearner == true {
                        MbStatusChip(kind: .neutral, label: l10n.t("students-adult-chip"), showsIcon: false)
                    }
                    HStack(spacing: Tokens.Space.s2) {
                        if page.access.allows(.PupilAttendance) {
                            MbButton(l10n.t("students-attendance-register"), size: .wide) {
                                page.open(.PupilAttendance, id: current.studentId)
                            }
                            .accessibilityIdentifier("student.attendance")
                        }
                        if page.access.allows(.SubjectWeek) {
                            MbButton(l10n.t("subject-timetable-action-pupil"), variant: .secondary, size: .wide) {
                                page.page.open(SubjectWeekRoute.route(.student, id: current.studentId))
                            }
                            .accessibilityIdentifier("student.timetable")
                        }
                    }
                    if page.access.allows(.StudentProgress) {
                        MbButton(l10n.t("progress-open"), variant: .secondary, icon: "chart-bar", size: .wide) {
                            page.open(.StudentProgress, id: current.studentId)
                        }
                        .accessibilityIdentifier("student.progress")
                    }
                }
                .padding(Tokens.Space.s4)
            }
        }
        .padding(Tokens.Space.s4)

        MbTabs(
            tabs: [
                MbTabItem(id: "overview", label: l10n.t("students-tab-brief")),
                MbTabItem(id: "guardians", label: l10n.t("students-tab-family")),
                MbTabItem(id: "groups", label: l10n.t("students-tab-groups")),
                MbTabItem(id: "history", label: l10n.t("students-tab-history")),
            ] + (behaviourRole ? [MbTabItem(id: "behaviour", label: l10n.t("behaviour-tab"))] : []), // 040 behaviour notes
            selectedId: tab
        ) { tab = $0 }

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

    private func overview(_ current: StudentSchemas.StudentDetail) -> some View {
        var rows = [MbDetailRow(label: l10n.t("students-detail-school-number"), value: current.schoolNumber, ltrValue: true)]
        if let name = current.summary.nameAr { rows.append(MbDetailRow(label: l10n.t("students-detail-name"), value: name)) }
        if let latin = current.summary.nameLatin {
            rows.append(MbDetailRow(label: l10n.t("students-detail-latin"), value: latin, ltrValue: true))
        }
        if let sex = current.sex {
            rows.append(MbDetailRow(label: l10n.t("students-detail-sex"), value: StudentLabels.sex(sex, l10n)))
        }
        if let dob = current.summary.dateOfBirth {
            rows.append(MbDetailRow(label: l10n.t("students-detail-dob"), value: format.date(dob)))
        }
        let since = current.value2.statusSince.map { " · " + l10n.t("students-status-since", format.date($0)) } ?? ""
        rows.append(MbDetailRow(
            label: l10n.t("students-detail-status"), value: StudentLabels.status(current.status, sex: current.sex, l10n) + since
        ))
        return VStack(alignment: .leading, spacing: Tokens.Space.s4) {
            MbDetails(rows: rows)
        }
        .padding(Tokens.Space.s4)
    }

    // MARK: Guardians

    @ViewBuilder private func guardians(_ current: StudentSchemas.StudentDetail) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            // 038 FR-022: the office asks the guardians to come («طلب حضور وليّ الأمر»).
            if page.access.allows(.PresenceCompose) {
                MbButton(l10n.t("presence-app-compose-title"), variant: .tinted, icon: "triangle-alert", size: .wide) {
                    page.page.open(SchoolRoute(.PresenceCompose, id: current.studentId))
                }
                .padding([.horizontal, .top], Tokens.Space.s4)
                .accessibilityIdentifier("student.presence")
            }
            if current.permissions.canEdit {
                MbButton(l10n.t("guardians-add-action"), variant: .secondary) { adding = StudentAddGuardianRequest() }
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
        if link.verification?.verified == true { parts.append(l10n.t("verified-chip-verified")) }
        return parts.joined(separator: " · ")
    }

    @ViewBuilder private func guardianRow(_ current: StudentSchemas.StudentDetail, index: Int, link: StudentSchemas.GuardianLinkView) -> some View {
        let canDial = current.permissions.canCall && link.contact?.phoneE164 != nil
        let opensGuardian = page.access.office
        MbListRow(
            primary: link.displayName, secondary: guardianSecondary(current, link), showDivider: false,
            onTap: opensGuardian ? { page.open(.GuardianRecord, id: link.guardianId) } : (canDial ? { callTarget = link } : nil)
        )
        HStack(spacing: Tokens.Space.s1) {
            Spacer(minLength: 0)
            // 038 FR-022: «اطلب الحضور» beside the call, with this guardian selected.
            if page.access.allows(.PresenceCompose) {
                MbButton(l10n.t("presence-web-ask"), variant: .quiet) {
                    page.page.open(SchoolRoute(.PresenceCompose, id: current.studentId, relatedId: link.guardianId))
                }
                .accessibilityIdentifier("student.guardian.presence")
            }
            if canDial {
                MbIconButton(icon: "phone", label: l10n.t("call-action-aria", link.displayName)) { callTarget = link }
            }
            if current.permissions.canEdit {
                if index > 0 {
                    MbIconButton(icon: "arrow-up", label: l10n.t("links-move-up")) { Task { await move(current, index, -1) } }
                }
                if index < current.guardians.count - 1 {
                    MbIconButton(icon: "arrow-down", label: l10n.t("links-move-down")) { Task { await move(current, index, 1) } }
                }
                MbIconButton(icon: "pencil", label: l10n.t("links-change-action")) { changeTarget = link }
                MbIconButton(icon: "x", label: l10n.t("links-end-action")) { endTarget = link }
            }
        }
        .padding(.horizontal, Tokens.Space.s2)
        MbHairline(inset: Tokens.Space.s4)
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
        if current.groups.isEmpty {
            MbEmptyState(text: l10n.t("staff-no-groups"), icon: "users").frame(maxWidth: .infinity)
        } else {
            VStack(spacing: 0) {
                ForEach(Array(current.groups.enumerated()), id: \.offset) { _, group in
                    let programme = group.programmeName ?? ""
                    let starts = format.date(group.startsOn)
                    MbListRow(
                        primary: group.groupLabel ?? "",
                        secondary: group.endsOn.map { l10n.t("groups-membership-range", programme, starts, format.date($0)) }
                            ?? l10n.t("groups-membership-open", programme, starts)
                    )
                }
            }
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
            ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                MbListRow(
                    primary: event.summary ?? event.action,
                    secondary: meta(event, format)
                )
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
