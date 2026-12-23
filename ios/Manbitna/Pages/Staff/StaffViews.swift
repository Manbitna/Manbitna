import SwiftUI

private func kindKey(_ kind: String) -> String {
    switch kind {
    case "occasional": "staff-kind-occasional"
    case "external": "staff-kind-external"
    default: "staff-kind-regular"
    }
}

/// P26 Staff (and the teacher picker of "report an absence for a teacher": `selectionOnly`). Port of
/// Android `StaffDirectoryScreen`: an Arabic search by name and, for the office, the add-staff form.
struct StaffDirectoryView: View {
    @State private var model: StaffModel
    let monthNames: String?
    var selectionOnly = false
    let onOpen: (String) -> Void

    @State private var text = ""
    @State private var showAdd = false
    var onOpenWeek: ((String) -> Void)?
    var onFailure: (Error) -> Void = { _ in }
    @Environment(\.l10n) private var l10n

    init(model: StaffModel, monthNames: String?, selectionOnly: Bool = false, onOpen: @escaping (String) -> Void) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.selectionOnly = selectionOnly
        self.onOpen = onOpen
    }

    var body: some View {
        if selectionOnly { oldList } else { directory }
    }

    /// The teachers or employees on the data view (046); choosing a teacher for an absence keeps the picker.
    @ViewBuilder private var directory: some View {
        if showAdd {
            oldList
        } else {
            VStack(spacing: 0) {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    FailureBanner(failure: model.failure) { model.failure = nil }
                    if model.canCreate {
                        MbButton(l10n.t(model.directoryFilter == .teachers ? "teachers-directory-add" : "staff-add"),
                                 variant: .secondary, icon: "user-plus") { showAdd = true }
                    }
                    if model.notice == .added {
                        MbBanner(kind: .info, text: l10n.t("staff-notice-added"))
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                MbDataListView(
                    list: model.data, rows: model.data.page.items.map(row), emptyText: l10n.t("staff-empty"), views: views,
                    searchLabel: l10n.t("staff-search-label"), filters: filters, onOpen: { onOpen($0.id) },
                    onFailure: onFailure, title: l10n.t(directoryTitleKey),
                    document: { [model] state throws(APIError) in try await model.document(state) }
                )
            }
        }
    }

    private var views: [MbViewTab] {
        model.data.page.views.map { view in
            let key = switch view.key {
            case "ending": "staff-view-ending"
            case "ended": "staff-view-ended"
            default: "staff-view-current"
            }
            return MbViewTab(key: view.key, label: l10n.t(key), count: view.count)
        }
    }

    private var filters: [MbDataFilter] {
        [
            MbDataFilter(name: "kind", label: l10n.t("staff-filter-kind"),
                         choices: ["regular", "occasional", "external"].map { MbOption(id: $0, label: l10n.t(kindKey($0))) }),
            MbDataFilter(name: "on", label: l10n.t("staff-filter-on"), date: true),
        ]
    }

    private func row(_ member: Sched.StaffMember) -> MbDataRow {
        let teachers = model.directoryFilter != .employees
        let view = model.data.state.view ?? "current"
        let detail = teachers ? member.groups.joined(separator: "، ") : member.title ?? ""
        var chip: MbDataChip?
        if view == "ending" { chip = MbDataChip(kind: .late, label: l10n.t("staff-leaving-chip")) }
        if view == "ended" { chip = MbDataChip(kind: .neutral, label: l10n.t("staff-ended-chip")) }
        var menu: [MbDataAction] = []
        if teachers, let onOpenWeek {
            menu.append(MbDataAction(label: l10n.t("staff-action-timetable"), icon: "calendar") { onOpenWeek(member.id) })
        }
        if model.canCreate && view != "ended" {
            menu.append(MbDataAction(label: l10n.t("staff-end-title"), icon: "log-out", danger: true) { onOpen(member.id) })
        }
        return MbDataRow(
            id: member.id, title: member.name,
            second: [l10n.t(kindKey(member.kind)), detail].filter { !$0.isEmpty }.joined(separator: " · "),
            chip: chip, menu: menu
        )
    }

    private var oldList: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage(padded: false) {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    if showAdd {
                        FailureBanner(failure: model.failure) { model.failure = nil }
                        MbButton(l10n.t("action-back"), variant: .quiet) {
                            model.failure = nil
                            showAdd = false
                        }
                        AddStaffForm(model: model, format: format) { id in
                            showAdd = false
                            onOpen(id)
                        }
                    } else {
                        FailureBanner(failure: model.failure, onRetry: {
                            Task { await model.search(text) }
                        }) { model.failure = nil }
                        NoticeBanner(text: noticeText(format), onClose: model.clearNotice)
                        MbSearchField(label: l10n.t("staff-search-label"), query: $text, loading: model.loading)
                    }
                }
                .padding(.horizontal, Tokens.Space.s4)
                if !showAdd { list(format) }
            }
            .mbLoad(id: text, owner: model, name: "directory") {
                guard selectionOnly else { return true }
                // Typing waits for a pause; the first load is at once.
                if !text.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
                guard !Task.isCancelled else { return false }
                await model.search(text)
                return model.failure == nil
            }
        }
    }

    private var directoryTitleKey: String {
        switch model.directoryFilter {
        case .teachers: "teachers-directory-title"
        case .employees: "employees-directory-title"
        case nil: "staff-title"
        }
    }

    private func noticeText(_ format: PageFormat) -> String? {
        model.notice == .added ? l10n.t("staff-notice-added") : nil
    }

    @ViewBuilder private func list(_ format: PageFormat) -> some View {
        if model.directory.isEmpty {
            if model.answered && !model.loading {
                MbEmptyState(text: l10n.t(directoryTitleKey), icon: "users")
            } else if model.failure == nil {
                MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
            }
        } else {
            LazyVStack(spacing: 0) {
                ForEach(model.directory) { member in
                    MbListRow(
                        primary: member.name,
                        secondary: [l10n.t(kindKey(member.kind)), member.title].compactMap { $0 }.joined(separator: " · "),
                        onTap: { onOpen(member.id) },
                        leading: { MbAvatar(name: member.name) },
                        trailing: {
                            if member.endsOn != nil { MbStatusChip(kind: .neutral, label: l10n.t("staff-leaving-chip")) }
                        }
                    )
                }
            }
            // Without .contain the label would replace every row's own label.
            .accessibilityElement(children: .contain)
            .accessibilityLabel(l10n.t("staff-list-label"))
        }
    }
}

private struct AddStaffForm: View {
    let model: StaffModel
    let format: PageFormat
    let onCreated: (String) -> Void

    @State private var submissionId = UUID().uuidString
    @State private var personId: String?
    @State private var email = ""
    @State private var sendInvitation = true
    @State private var accessRole = ""
    @State private var matches: [Sched.StaffPersonCandidate] = []
    @State private var created: Sched.StaffRecord?
    @State private var nameAr = ""
    @State private var photo = ProfilePhotoDraft()
    @State private var kind = "regular"
    @State private var title = ""
    @State private var startsOn: LocalDate?
    @State private var endsOn: LocalDate?
    @Environment(\.l10n) private var l10n

    private var teaching: Bool { model.directoryFilter == .teachers }
    private var canShowInvitation: Bool { model.canInvite && (personId != nil || !email.schedTrimmed.isEmpty) }
    private var inviting: Bool { canShowInvitation && sendInvitation }

    private func invitationNotice(_ status: String?) -> String {
        switch status {
        case "submitted": "staff-invite-submitted"
        case "held": "staff-invite-held"
        case "replayed": "staff-invite-replayed"
        default: "staff-invite-unconfirmed"
        }
    }

    var body: some View {
        let errors = model.fieldErrors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t(teaching ? "teachers-directory-add" : "staff-add-title"))
            if let created {
                MbBanner(kind: .info, text: l10n.t(invitationNotice(created.invitationStatus)))
                MbButton(l10n.t("action-continue")) { onCreated(created.id) }
            } else {
                MbTextField(
                    label: l10n.t("field-name-ar"),
                    text: Binding(get: { nameAr }, set: {
                        if personId != nil { sendInvitation = true }
                        nameAr = $0
                        personId = nil
                    }),
                    error: errors["person_id"] ?? errors["name_ar"]
                )
                ForEach(matches) { person in
                    MbListRow(primary: person.name, onTap: {
                        personId = person.id
                        nameAr = person.name
                        sendInvitation = false
                        matches = []
                    })
                }
                if personId == nil {
                    MbTextField(label: l10n.t("field-email"), text: $email, kind: .ltr, error: errors["email"])
                }
                if canShowInvitation {
                    MbCheckbox(label: l10n.t(teaching ? "creation-invite-teacher" : "creation-invite-staff"), isOn: $sendInvitation)
                }
                if inviting && !teaching {
                    MbSelect(
                        label: l10n.t("staff-access-role"),
                        options: [
                            MbOption(id: "administrator", label: l10n.t("role-administrator")),
                            MbOption(id: "finance_officer", label: l10n.t("role-finance-officer")),
                            MbOption(id: "director", label: l10n.t("role-director")),
                        ],
                        selectedId: accessRole, error: errors["access_role"]
                    ) { accessRole = $0 }
                }
                MbProfilePhotoPicker(draft: photo)
                MbSegmented(
                    options: ["regular", "occasional", "external"].map { MbOption(id: $0, label: l10n.t(kindKey($0))) },
                    selectedId: kind
                ) { kind = $0 }
                MbTextField(label: l10n.t("staff-title-label"), text: $title)
                SchedDateField(label: l10n.t("staff-starts-label"), value: $startsOn, format: format, error: errors["starts_on"])
                SchedDateField(
                    label: l10n.t("staff-ends-label"), value: $endsOn, format: format, error: errors["ends_on"], optional: true
                )
                MbFieldMessage(text: l10n.t("staff-ends-help"))
                MbButton(l10n.t("action-save"), loading: model.loading, enabled: startsOn != nil && !nameAr.schedTrimmed.isEmpty && !photo.loading && (!inviting || teaching || !accessRole.isEmpty)) {
                    Task {
                        let trimmedTitle = title.schedTrimmed
                        let created = await model.create(
                            nameAr: nameAr.schedTrimmed, kind: kind, title: trimmedTitle.isEmpty ? nil : trimmedTitle,
                            startsOn: SchedDates.iso(startsOn), endsOn: endsOn.map { SchedDates.iso($0) }, photo: photo.jpeg,
                            options: .init(submissionId: submissionId, personId: personId, email: email.schedTrimmed,
                                           sendInvitation: inviting, accessRole: accessRole.isEmpty ? nil : accessRole)
                        )
                        if let created {
                            if let record = model.detail, record.invitationStatus != nil {
                                self.created = record
                            } else {
                                onCreated(created)
                            }
                        }
                    }
                }
            }
        }
        // A form: its search follows the typing only (028 FR-036, FR-037).
        .mbLoad(id: nameAr, refreshable: false) { () async -> Void in
            matches = []
            let query = nameAr.schedTrimmed
            guard personId == nil, query.count >= 2 else { return }
            try? await Task.sleep(for: .milliseconds(300))
            guard !Task.isCancelled else { return }
            let found = await model.findPeople(query)
            guard !Task.isCancelled, personId == nil, nameAr.schedTrimmed == query else { return }
            matches = found
        }
    }
}

/// P26 StaffDetail and P27 OwnStaff. Port of Android `StaffDetailScreen`: the phone block only when the
/// school returned it (003 FR-005), the weekly availability editor (not on one's own record) and the
/// end-of-work sheet.
struct StaffDetailView: View {
    @State private var model: StaffModel
    let staffId: String?
    let selfView: Bool
    let monthNames: String?
    var onOpenWeek: (() -> Void)?
    var onSavePhoto: ((String, String?) async throws(APIError) -> Void)?

    @State private var endOpen = false
    @Environment(\.l10n) private var l10n

    init(model: StaffModel, staffId: String?, selfView: Bool, monthNames: String?, onOpenWeek: (() -> Void)? = nil,
         onSavePhoto: ((String, String?) async throws(APIError) -> Void)? = nil) {
        _model = State(initialValue: model)
        self.staffId = staffId
        self.selfView = selfView
        self.monthNames = monthNames
        self.onOpenWeek = onOpenWeek
        self.onSavePhoto = onSavePhoto
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                FailureBanner(failure: model.failure, onRetry: { Task { await load() } }) { model.failure = nil }
                NoticeBanner(text: noticeText(format), onClose: model.clearNotice)
                if let detail = model.detail {
                    SchedHeading(text: selfView ? l10n.t("staff-me-title") : detail.name)
                    MbProfilePortrait(name: detail.name, photo: detail.photo)
                    if let onSavePhoto {
                        MbProfilePhotoEditor(hasPhoto: detail.photo != nil) { photo in
                            do throws(APIError) {
                                try await onSavePhoto(detail.id, photo)
                                await load()
                                return true
                            } catch {
                                model.failure = error
                                return false
                            }
                        }
                    }
                    if selfView { MbFieldMessage(text: l10n.t("staff-me-help")) }
                    if let onOpenWeek {
                        MbButton(l10n.t("subject-timetable-action"), variant: .secondary, action: onOpenWeek)
                    }
                    facts(detail, format)
                    // One label for the number: the section header and the field label read the same.
                    if let phone = detail.phone {
                        MbDetails(rows: [MbDetailRow(label: l10n.t("staff-contact-field"), value: phone, ltrValue: true)])
                    }
                    availability(format)
                    if !selfView {
                        MbButton(l10n.t("staff-end"), variant: .danger) { endOpen = true }
                    }
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .mbLoad(owner: model, name: "detail") { await load(); return model.failure == nil }
            .mbBottomSheet(isPresented: $endOpen, title: l10n.t("staff-end-title")) {
                EndStaffSheet(model: model, format: format) { endOpen = false }
            }
        }
    }

    private func load() async {
        if selfView { await model.loadMyRecord() } else if let staffId { await model.loadDetail(id: staffId) }
    }

    private func noticeText(_ format: PageFormat) -> String? {
        switch model.notice {
        case .availabilitySaved: l10n.t("staff-notice-availability")
        case .ended(let count): format.t("staff-notice-ended", count)
        default: nil
        }
    }

    private func facts(_ detail: Sched.StaffRecord, _ format: PageFormat) -> some View {
        var rows = [MbDetailRow(label: l10n.t("staff-detail-kind"), value: l10n.t(kindKey(detail.kind)))]
        if let title = detail.title, !title.isEmpty { rows.append(MbDetailRow(label: l10n.t("staff-detail-title"), value: title)) }
        rows.append(MbDetailRow(
            label: l10n.t("staff-detail-dates"),
            value: format.period(from: detail.startsOn, to: detail.endsOn, openKey: "staff-dates-open", rangeKey: "staff-dates-range")
        ))
        return MbDetails(rows: rows)
    }

    @ViewBuilder private func availability(_ format: PageFormat) -> some View {
        MbSectionHeader(text: l10n.t("staff-availability")).padding(.horizontal, -Tokens.Space.s4)
        if model.draftAvailability.isEmpty {
            SchedBody(text: l10n.t("staff-availability-none"))
        } else {
            VStack(spacing: 0) {
                ForEach(Array(model.draftAvailability.enumerated()), id: \.offset) { index, window in
                    MbListRow(
                        primary: format.weekday(window.weekday), trailingIsAction: true,
                        trailing: {
                            HStack(spacing: Tokens.Space.s2) {
                                BidiTimeText(text: "\(window.startTime)–\(window.endTime)")
                                if !selfView {
                                    MbButton(l10n.t("action-close"), variant: .quiet) { model.removeWindow(at: index) }
                                }
                            }
                        }
                    )
                }
            }
            .padding(.horizontal, -Tokens.Space.s4)
        }
        if !selfView { AvailabilityEditor(model: model, format: format) }
    }
}

private struct AvailabilityEditor: View {
    let model: StaffModel
    let format: PageFormat

    @State private var day = "7"
    @State private var start = "08:00"
    @State private var end = "12:00"
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbFieldMessage(text: l10n.t("staff-availability-help"))
            MbSelect(
                label: l10n.t("staff-availability-day"),
                options: scheduleFormWeekdays.map { MbOption(id: String($0), label: format.weekday($0)) }, selectedId: day
            ) { day = $0 }
            HStack(alignment: .top, spacing: Tokens.Space.s2) {
                MbTextField(label: l10n.t("staff-availability-from"), text: $start, kind: .time)
                MbTextField(label: l10n.t("staff-availability-to"), text: $end, kind: .time)
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("action-add"), variant: .secondary) {
                    model.addWindow(Sched.Window(weekday: Int(day) ?? 7, startTime: start, endTime: end))
                }
                MbButton(l10n.t("staff-availability-save"), loading: model.loading) { Task { await model.saveAvailability() } }
            }
        }
    }
}

private struct EndStaffSheet: View {
    let model: StaffModel
    let format: PageFormat
    let onDone: () -> Void

    @State private var date: LocalDate?
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbListRow(primary: model.detail?.name ?? "", secondary: l10n.t("staff-end-body"), showDivider: false)
            SchedDateField(label: l10n.t("staff-end-date"), value: $date, format: format)
            MbTextArea(label: l10n.t("field-reason-required"), text: $reason)
            FailureBanner(failure: model.failure) { model.failure = nil }
            MbButton(
                l10n.t("staff-end"), variant: .danger, loading: model.loading,
                enabled: date != nil && reason.schedTrimmed.count >= MbDialog.minimumReasonLength
            ) {
                guard let date else { return }
                Task {
                    if await model.endStint(effectiveOn: SchedDates.iso(date), reason: reason.schedTrimmed) { onDone() }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }
}
