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
    @State private var writable: [String: String] = [:]
    @Environment(\.inviter) private var inviter
    @Environment(\.writer) private var writer
    @State private var model: StaffModel
    let monthNames: String?
    var selectionOnly = false
    let onOpen: (String) -> Void

    @State private var text = ""
    @State private var showAdd = false
    var onOpenWeek: ((String) -> Void)?
    /// Opens the add form once (the setup checklist, 008 FR-011).
    var adding = false
    @State private var addOpened = false
    var onFailure: (Error) -> Void = { _ in }
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolWeekendDays) private var weekendDays
    @Environment(\.insuranceMarker) private var marker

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
    private var directory: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                FailureBanner(failure: model.failure) { model.failure = nil }
                if model.notice == .added {
                    MbBanner(kind: .info, text: l10n.t("staff-notice-added"))
                }
            }
            .padding(.horizontal, Tokens.Space.s4)
            MbDataListView(
                list: model.data, rows: model.data.page.items.map(row), emptyText: l10n.t("staff-empty"), views: views,
                searchLabel: l10n.t("staff-search-label"), filters: filters, onOpen: { onOpen($0.id) },
                bulk: model.canCreate ? l10n.insuranceBulk { mark(model.data.state, $0) } : [],
                fields: fields, choiceList: model.directoryFilter != .employees ? "teachers" : "employees",
                onFailure: onFailure, title: l10n.t(directoryTitleKey),
                document: { [model] state throws(APIError) in try await model.document(state) }
            )
        }
        .writable(model.data.page.items.map(\.id), .staff, into: $writable)
        .toolbar { if model.canCreate { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t(model.directoryFilter == .teachers ? "teachers-directory-add" : "staff-add")) { showAdd = true } } } }
        // A page of its own, with the bar's back; the form used to replace the list in place.
        .navigationDestination(isPresented: $showAdd) { addPage }
        .task {
            guard adding, !addOpened, model.canCreate else { return }
            addOpened = true
            showAdd = true
        }
    }

    private var addPage: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                FailureBanner(failure: model.failure) { model.failure = nil }
                AddStaffForm(model: model, format: format) { id in
                    showAdd = false
                    onOpen(id)
                }
            }
        }
        // Pushed outside the shell's routes: it takes none of the list's environment or bar colours.
        .environment(\.schoolWeekendDays, weekendDays)
        .background(theme.colors.bg)
        .navigationTitle(l10n.t(model.directoryFilter == .teachers ? "teachers-directory-add" : "staff-add-title"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbarBackground(theme.colors.raised, for: .navigationBar)
        .toolbarBackground(.visible, for: .navigationBar)
        .onDisappear { model.failure = nil }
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

    private func mark(_ state: MbDataViewState, _ insured: Bool) {
        Task {
            do throws(APIError) {
                try await marker.mark(.staff(directory: model.directoryFilter?.rawValue), state, insured)
                await model.data.load()
            } catch {
                model.failure = error
            }
        }
    }

    private var fields: [MbColumn] {
        var out = [
            MbColumn(key: "name", label: l10n.t("ui-col-name"), kind: .fixed),
            MbColumn(key: "kind", label: l10n.t("staff-kind-label")),
            MbColumn(key: "with", label: l10n.t(model.directoryFilter != .employees ? "ui-col-group" : "staff-title-label")),
        ]
        if model.canCreate { out.append(MbColumn(key: "insurance", label: l10n.t("insurance-col"), kind: .additional)) }
        out.append(MbColumn(key: "status", label: l10n.t("ui-col-status"), kind: .fixed))
        return out
    }

    private var filters: [MbDataFilter] {
        (model.canCreate ? [l10n.insuranceFilter] : []) + [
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
        if let person = writable[member.id] {
            menu.append(MbDataAction(label: l10n.t("conversations-write"), icon: "message-circle") { writer?.write(person, .staff) })
        }
        if teachers, let onOpenWeek {
            menu.append(MbDataAction(label: l10n.t("staff-action-timetable"), icon: "calendar") { onOpenWeek(member.id) })
        }
        if model.canCreate && view != "ended" {
            menu.append(MbDataAction(label: l10n.t("staff-end-title"), icon: "log-out", danger: true) { onOpen(member.id) })
        }
        if let insured = member.insured {
            menu.append(l10n.insuranceAction(insured) { mark(InsuranceMarker.one(member.id), $0) })
        }
        let invite = view == "ended" ? InviteParts()
            : inviter?.parts(member.personId, member.name, member.account, role: teachers ? "teacher" : nil, l10n) ?? InviteParts()
        menu += invite.menu
        return MbDataRow(
            id: member.id, title: member.name,
            second: [l10n.t(kindKey(member.kind)), detail].filter { !$0.isEmpty }.joined(separator: " · "),
            chip: chip ?? invite.chip, button: invite.button, menu: menu,
            details: ["kind": l10n.t(kindKey(member.kind)), "with": detail, "insurance": member.insured.map(l10n.insurance) ?? ""]
        )
    }

    private var oldList: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage(padded: false) {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    FailureBanner(failure: model.failure, onRetry: {
                        Task { await model.search(text) }
                    }) { model.failure = nil }
                    NoticeBanner(text: noticeText(format), onClose: model.clearNotice)
                    MbSearchField(label: l10n.t("staff-search-label"), query: $text, loading: model.loading)
                }
                .padding(.horizontal, Tokens.Space.s4)
                list(format)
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
                SchedDateField(label: l10n.t("staff-starts-label"), value: $startsOn, format: format, error: errors["starts_on"], startsToday: true)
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
    /// 061: how a teacher works, for the office.
    var paper: (any QueueSource)?
    /// This teacher's sheets alone (061 FR-009).
    var onPrintSheets: (() -> Void)?
    @State private var onPaper: Bool?
    /// «تسجيل غياب» of a teacher at work (004 FR-041).
    var onRecordAbsence: (() -> Void)?
    /// The lessons a departed teacher leaves, from a day on (003 FR-027).
    var onOpenLeftSessions: ((_ from: String) -> Void)?

    /// The list of lessons left without a teacher covers this many days (the API answers 31 at a time).
    static let leftSessionsDays = 31

    @State private var endOpen = false
    @State private var editOpen = false
    @State private var menuOpen = false
    /// The end sheet waits for the menu to leave the screen: two sheets cannot swap in one step.
    @State private var endAfterMenu = false
    @Environment(\.inviter) private var inviter
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme
    @Environment(\.schoolDigits) private var digits
    @Environment(\.insuranceMarker) private var marker
    @Environment(\.schoolCalendar) private var calendar
    @Environment(\.dismiss) private var dismiss
    @Environment(\.isPresented) private var isPushed

    init(model: StaffModel, staffId: String?, selfView: Bool, monthNames: String?, onOpenWeek: (() -> Void)? = nil,
         onSavePhoto: ((String, String?) async throws(APIError) -> Void)? = nil, onRecordAbsence: (() -> Void)? = nil,
         onOpenLeftSessions: ((_ from: String) -> Void)? = nil) {
        _model = State(initialValue: model)
        self.staffId = staffId
        self.selfView = selfView
        self.monthNames = monthNames
        self.onOpenWeek = onOpenWeek
        self.onSavePhoto = onSavePhoto
        self.onRecordAbsence = onRecordAbsence
        self.onOpenLeftSessions = onOpenLeftSessions
    }

    private func paperState() async throws -> Bool? {
        guard let paper else { return nil }
        return try await PaperCalls(source: paper).list().teachers.first { $0.staff_id == staffId }?.on_paper
    }

    private var back: (() -> Void)? {
        isPushed ? { dismiss() } : nil
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            let title = model.detail?.name ?? l10n.t(selfView ? "staff-me-title" : "staff-title")
            MbRecordPage(title: title, onBack: back) {
                if let onOpenWeek {
                    MbBandButton(icon: "calendar", label: l10n.t("subject-timetable-action"), action: onOpenWeek)
                        .accessibilityIdentifier("staff.timetable")
                }
                if !selfView && model.detail != nil {
                    MbBandButton(icon: "pencil", label: l10n.t("staff-change")) { editOpen = true }
                        .accessibilityIdentifier("staff.edit")
                    if model.detail?.endsOn == nil {
                        MbBandButton(icon: "ellipsis-vertical", label: l10n.t("nav-more")) { menuOpen = true }
                            .accessibilityIdentifier("staff.more")
                    }
                }
            } portrait: {
                if let detail = model.detail { portrait(detail) }
            } header: {
                header(title)
            } tabs: {
                EmptyView()
            } content: {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    FailureBanner(failure: editOpen || endOpen ? nil : model.failure, onRetry: { Task { await load() } }) {
                        model.failure = nil
                    }
                    NoticeBanner(text: noticeText(format), onClose: model.clearNotice)
                    if case .ended(let count) = model.notice, count > 0 { leftSessions(count, format) }
                    if let detail = model.detail {
                        facts(format)
                        if !selfView { WriteButton(id: detail.id, audience: .staff) }
                        if !selfView && detail.endsOn == nil && detail.account == nil && !detail.hasAccount {
                            // The office without the right to invite learns who has it (057 FR-018: no invitation state).
                            MbFieldMessage(text: l10n.t("guardians-invitation-ask"))
                        }
                        availability(format)
                    } else if model.failure == nil {
                        MbSkeleton(rows: 4)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .mbPageTitle(selfView ? l10n.t("staff-me-title") : model.detail?.name)
            .onChange(of: inviter?.revision) { Task { await load() } }
            // An unsaved week is unsent input: a pull would replace it with the school's (028 FR-037).
            .task(id: staffId) { onPaper = try? await paperState() }
            .mbLoad(id: staffId ?? "me", owner: model, name: "detail") {
                if model.hasUnsavedAvailability { return true }
                await load()
                return model.failure == nil
            }
            .mbBottomSheet(isPresented: $editOpen, title: l10n.t("staff-change")) {
                if let detail = model.detail {
                    StaffEditSheet(model: model, detail: detail, format: format) { editOpen = false }
                }
            }
            .onChange(of: editOpen) { if !editOpen { model.failure = nil } }
            .mbBottomSheet(isPresented: $menuOpen, title: l10n.t("nav-more")) {
                MbRowMenu(row: MbDataRow(id: "staff", title: "", menu: menu)) { menuOpen = false }
            }
            .onChange(of: menuOpen) {
                guard !menuOpen, endAfterMenu else { return }
                endAfterMenu = false
                Task {
                    try? await Task.sleep(for: .milliseconds(450))
                    endOpen = true
                }
            }
            .mbBottomSheet(isPresented: $endOpen, title: l10n.t("staff-end-title")) {
                EndStaffSheet(model: model, format: format) { endOpen = false }
            }
        }
    }

    private var menu: [MbDataAction] {
        let record = model.detail?.teaches == true ? onRecordAbsence : nil
        return (record.map { [MbDataAction(label: l10n.t("absence-record"), icon: "calendar", action: $0)] } ?? [])
            + [MbDataAction(label: l10n.t("staff-end"), icon: "log-out", danger: true) { endAfterMenu = true }]
    }

    /// How many of this person's lessons still need a teacher, and where they are listed.
    private func leftSessions(_ count: Int, _ format: PageFormat) -> some View {
        let today = SchedDates.iso(calendar.today)
        let from = max(model.detail?.endsOn ?? today, today)
        let last = SchedDates.addingDays(Self.leftSessionsDays - 1, to: from) ?? from
        return MbBanner(
            kind: .warning, text: format.t("staff-left-sessions", count, format.date(from), format.date(last)),
            actionLabel: onOpenLeftSessions == nil ? nil : l10n.t("staff-left-sessions-show"), onAction: onOpenLeftSessions.map { open in { open(from) } }
        )
    }

    private func mark(_ id: String, _ insured: Bool) async {
        do throws(APIError) {
            try await marker.mark(.staff(directory: nil), InsuranceMarker.one(id), insured)
            await load()
        } catch {
            model.failure = error
        }
    }

    private func load() async {
        if selfView { await model.loadMyRecord() } else if let staffId { await model.loadDetail(id: staffId) }
    }

    private func noticeText(_ format: PageFormat) -> String? {
        switch model.notice {
        case .availabilitySaved: l10n.t("staff-notice-availability")
        default: nil
        }
    }

    @ViewBuilder private func portrait(_ detail: Sched.StaffRecord) -> some View {
        if let onSavePhoto, !selfView {
            MbProfilePhotoEditor(name: detail.name, photo: detail.photo) { photo in
                do throws(APIError) {
                    try await onSavePhoto(detail.id, photo)
                    await load()
                    return true
                } catch {
                    model.failure = error
                    return false
                }
            }
            .fixedSize()
        } else {
            MbProfilePortrait(name: detail.name, photo: detail.photo)
        }
    }

    private func header(_ title: String) -> some View {
        VStack(spacing: Tokens.Space.s1) {
            MbRecordName(name: title)
            if let detail = model.detail {
                if let role = detail.title, !role.isEmpty { MbBandMeta(text: role) }
            }
        }
        .frame(maxWidth: .infinity)
        .multilineTextAlignment(.center)
        .padding(.top, Tokens.Space.s2)
    }

    /// Type and phone side by side in one card and, once the work has ended, its dates under them (048 FR-002).
    @ViewBuilder private func facts(_ format: PageFormat) -> some View {
        if let detail = model.detail {
            let shape = RoundedRectangle(cornerRadius: theme.radius.panel)
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    fact(l10n.t("staff-detail-kind"), l10n.t(kindKey(detail.kind)))
                    // Present only when the school returned the number (003 FR-005).
                    if let phone = detail.phone {
                        Rectangle().fill(theme.colors.line).frame(width: Tokens.Size.hair)
                        fact(l10n.t("staff-contact-field"), phone, number: true)
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                if detail.endsOn != nil {
                    MbHairline()
                    fact(l10n.t("staff-detail-dates"), format.period(
                        from: detail.startsOn, to: detail.endsOn, openKey: "staff-dates-open", rangeKey: "staff-dates-range"
                    ))
                }
                if let insured = detail.insured, !selfView {
                    MbHairline()
                    InsuranceRow(insured: insured) { value in Task { await mark(detail.id, value) } }
                }
                if !selfView && detail.endsOn == nil, let account = detail.account, account.state != "account" {
                    MbHairline()
                    InviteRecordAction(personId: detail.personId, name: detail.name, account: account)
                }
            }
            .background(theme.colors.surface, in: shape)
            .overlay(shape.strokeBorder(theme.colors.line, lineWidth: Tokens.Size.hair))
        }
    }

    private func fact(_ label: String, _ value: String, number: Bool = false) -> some View {
        VStack(spacing: Tokens.Space.s1) {
            Text(verbatim: label).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            if number {
                BidiTimeText(text: value, color: theme.colors.fg)
            } else {
                Text(verbatim: value).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            }
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(Tokens.Space.s3)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private func availability(_ format: PageFormat) -> some View {
        if let onPaper, let paper {
            MbSwitch(label: l10n.t("paper-on-paper"), isOn: Binding(get: { onPaper }, set: { next in
                Task {
                    guard (try? await PaperCalls(source: paper).setWork(staffId ?? "", next)) != nil else { return }
                    self.onPaper = next
                }
            }))
            if let onPrintSheets {
                MbButton(l10n.t("paper-print-title"), variant: .secondary, icon: "printer", size: .wide, action: onPrintSheets)
                    .accessibilityIdentifier("staff.print-sheets")
            }
        }
        MbSectionHeader(text: l10n.t("staff-availability")).padding(.horizontal, -Tokens.Space.s4)
        MbWeekAvailability(windows: model.draftAvailability, editable: !selfView, format: format) {
            model.setAvailability($0)
        }
        if model.hasUnsavedAvailability {
            MbFieldMessage(text: l10n.t("staff-availability-unsaved"))
            MbButtonRow {
                MbButton(l10n.t("staff-availability-discard"), variant: .secondary, size: .wide) { model.discardAvailability() }
                MbButton(l10n.t("staff-availability-save"), size: .wide, loading: model.loading) {
                    Task { await model.saveAvailability() }
                }
                .accessibilityIdentifier("week.save")
            }
        }
    }
}

/// Type, title, start date while ahead, and phone with its reason (048 FR-006, FR-007).
private struct StaffEditSheet: View {
    let model: StaffModel
    let detail: Sched.StaffRecord
    let format: PageFormat
    let onDone: () -> Void

    @State private var kind: String
    @State private var title: String
    @State private var startsOn: LocalDate?
    @State private var phone: String
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    init(model: StaffModel, detail: Sched.StaffRecord, format: PageFormat, onDone: @escaping () -> Void) {
        self.model = model
        self.detail = detail
        self.format = format
        self.onDone = onDone
        _kind = State(initialValue: detail.kind)
        _title = State(initialValue: detail.title ?? "")
        _startsOn = State(initialValue: LocalDate(iso: detail.startsOn))
        _phone = State(initialValue: detail.phone ?? "")
    }

    private var replaced: Bool {
        detail.phone != nil && !phone.schedTrimmed.isEmpty && phone.schedTrimmed != detail.phone
    }

    private var ahead: Bool { detail.startsOn > SchedDates.iso(MbCalendarLogic.today()) }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbSegmented(
                options: ["regular", "occasional", "external"].map { MbOption(id: $0, label: l10n.t(kindKey($0))) },
                selectedId: kind
            ) { kind = $0 }
            MbTextField(label: l10n.t("staff-detail-title"), text: $title)
            if detail.phone != nil {
                MbTextField(label: l10n.t("staff-contact-field"), text: $phone, kind: .ltr, help: l10n.t("staff-contact-help"))
                if replaced { MbTextField(label: l10n.t("staff-contact-reason"), text: $reason) }
            }
            if ahead {
                SchedDateField(label: l10n.t("staff-starts-label"), value: $startsOn, format: format)
            } else {
                MbDetails(rows: [MbDetailRow(label: l10n.t("staff-starts-label"), value: format.date(detail.startsOn))])
            }
            FailureBanner(failure: model.failure) { model.failure = nil }
            MbSheetButtons(
                confirm: l10n.t("action-save"), loading: model.loading,
                // A number is replaced, never cleared.
                enabled: (detail.phone == nil || !phone.schedTrimmed.isEmpty)
                    && (!replaced || reason.schedTrimmed.count >= MbDialog.minimumReasonLength)
            ) {
                Task {
                    let start = startsOn.map(SchedDates.iso)
                    if await model.updateRecord(
                        kind: kind, title: title.schedTrimmed, startsOn: start == detail.startsOn ? nil : start,
                        phone: replaced ? phone.schedTrimmed : nil, reason: reason.schedTrimmed
                    ) { onDone() }
                }
            }
            .accessibilityIdentifier("staff.edit.save")
        }
        .padding(Tokens.Space.s4)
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
            MbSheetButtons(
                confirm: l10n.t("staff-end"), loading: model.loading,
                enabled: date != nil && reason.schedTrimmed.count >= MbDialog.minimumReasonLength,
                danger: true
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
