import SwiftUI

/// P28 Groups. Port of Android `GroupsListScreen`: the office sees every group, a teacher only their own.
struct GroupsListView: View {
    @State private var model: GroupsModel
    let teacherMode: Bool
    let monthNames: String?
    let onOpen: (String) -> Void
    var onOpenWeek: ((String) -> Void)?
    var onAddMissing: (Needs) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        model: GroupsModel, teacherMode: Bool, monthNames: String?, onOpenWeek: ((String) -> Void)? = nil,
        onAddMissing: @escaping (Needs) -> Void = { _ in },
        onOpen: @escaping (String) -> Void
    ) {
        self.onOpenWeek = onOpenWeek
        self.onAddMissing = onAddMissing
        _model = State(initialValue: model)
        self.teacherMode = teacherMode
        self.monthNames = monthNames
        self.onOpen = onOpen
    }

    var body: some View {
        // 046: a teacher's classes are one data view.
        if teacherMode {
            MyGroupsList(model: model, onOpen: onOpen)
        } else {
            office
        }
    }

    private var office: some View {
        let needs = model.data.state.view == nil ? model.needs : nil
        return PageFormatReader(monthNames: monthNames) { format in
            VStack(spacing: 0) {
                FailureBanner(failure: model.failure) { model.clearProblem() }
                    .padding(.horizontal, Tokens.Space.s4)
                MbDataListView(
                    list: model.data, rows: model.data.page.items.map { row($0, format) },
                    emptyText: l10n.t(needs?.textKey ?? "groups-no-match"),
                    emptyAction: needs.map { needs in
                        let add = l10n.t(needs.addKey)
                        return MbDataAction(label: needs == .group ? "\(add) (\(l10n.t("setup-web-only")))" : add, icon: "plus") { onAddMissing(needs) }
                    },
                    views: views,
                    searchLabel: l10n.t("groups-search-label"), filters: filters,
                    onOpen: { onOpen($0.id) },
                    onFailure: { if let failure = $0 as? APIError { model.failure = failure } },
                    title: l10n.t(teacherMode ? "groups-teacher-title" : "groups-title"),
                    document: { [model] state throws(APIError) in try await model.document(state) }
                )
            }
            .background(theme.colors.bg)
            .task { await model.loadFilters() }
        }
    }

    private var views: [MbViewTab] {
        model.data.page.views.map {
            MbViewTab(key: $0.key, label: l10n.t($0.key == "archived" ? "groups-archived-chip" : "groups-view-active"), count: $0.count)
        }
    }

    private var filters: [MbDataFilter] {
        var out: [MbDataFilter] = []
        if !model.programmes.isEmpty { out.append(MbDataFilter(name: "programme", label: l10n.t("groups-filter-programme"), choices: model.programmes)) }
        if !model.years.isEmpty { out.append(MbDataFilter(name: "year", label: l10n.t("groups-field-year"), choices: model.years)) }
        return out
    }

    private func row(_ group: Sched.Group, _ format: PageFormat) -> MbDataRow {
        let size = group.capacity.map { "\(format.number(group.studentCount))/\(format.number($0))" } ?? format.number(group.studentCount)
        var chip: MbDataChip?
        if group.archived {
            chip = MbDataChip(kind: .neutral, label: l10n.t("groups-archived-chip"))
        } else if let capacity = group.capacity, group.studentCount >= capacity {
            chip = MbDataChip(kind: .late, label: l10n.t("groups-full-chip"))
        }
        var menu: [MbDataAction] = []
        if let onOpenWeek {
            menu.append(MbDataAction(label: l10n.t("staff-action-timetable"), icon: "calendar") { onOpenWeek(group.id) })
        }
        return MbDataRow(
            id: group.id, title: group.label,
            second: [group.programmeName, group.teachers, size].filter { !$0.isEmpty }.joined(separator: " · "),
            chip: chip, menu: menu
        )
    }
}

/// P28 GroupDetail. Port of Android `GroupDetailScreen`: the facts, the roster by date (names only, 003
/// FR-010) and, for the office, teachers, adding a student, moving one and the membership history.
struct GroupDetailView: View {
    @State private var model: GroupsModel
    let groupId: String
    let teacherMode: Bool
    let monthNames: String?
    let onOpenStudent: (String) -> Void
    var zone: TimeZone = .current
    var onOpenWeek: (() -> Void)?
    var onOpenLesson: ((SchoolRoute) -> Void)?
    /// 039 FR-006: «إضافة حصة إضافية» with this group prefilled and locked.
    var onAddExtra: (() -> Void)?
    /// 054 FR-014: a notice to this class; nil for whoever may not write one.
    var onNotice: (() -> Void)?
    /// 029 FR-032: the class recitation sheet; nil for whoever does not teach.
    var onRecite: (() -> Void)?
    /// 040 behaviour notes: present when this person may note the group's pupils (US4).
    var noteService: BehaviourService?

    @State private var onDate: LocalDate?
    @State private var selected: Set<String> = [] // 040 behaviour notes
    @State private var composing: BehaviourComposeModel? // 040 behaviour notes
    @State private var toasts = MbToastState() // 040 behaviour notes
    @State private var overrideReason = ""
    /// The office's roster is its own list (046); the teacher's stays on this page.
    @State private var roster: MbDataList<Sched.RosterRow>?
    @State private var rosterOpen = false
    @State private var transferStudent: String?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        model: GroupsModel, groupId: String, teacherMode: Bool, monthNames: String?, zone: TimeZone = .current,
        onOpenWeek: (() -> Void)? = nil, onOpenLesson: ((SchoolRoute) -> Void)? = nil, onAddExtra: (() -> Void)? = nil,
        onNotice: (() -> Void)? = nil, onRecite: (() -> Void)? = nil,
        noteService: BehaviourService? = nil, // 040 behaviour notes
        onOpenStudent: @escaping (String) -> Void
    ) {
        self.noteService = noteService
        self.zone = zone
        self.onAddExtra = onAddExtra
        self.onNotice = onNotice
        self.onRecite = onRecite
        self.onOpenLesson = onOpenLesson
        _model = State(initialValue: model)
        self.groupId = groupId
        self.teacherMode = teacherMode
        self.monthNames = monthNames
        self.onOpenWeek = onOpenWeek
        self.onOpenStudent = onOpenStudent
    }

    var body: some View {
        // 046: a teacher's class is one data view.
        if teacherMode {
            ClassRosterView(
                model: model, groupId: groupId, onOpenWeek: onOpenWeek, onAddExtra: onAddExtra, onNotice: onNotice, onRecite: onRecite,
                noteService: noteService, onOpenStudent: onOpenStudent
            )
        } else {
            office
        }
    }

    private var office: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                FailureBanner(failure: model.failure, onRetry: { Task { await load() } }) { model.clearProblem() }
                NoticeBanner(text: noticeText, onClose: model.clearNotice)
                if let group = model.current {
                    HStack(spacing: Tokens.Space.s2) {
                        Text(verbatim: facts(group, format))
                            .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if let onOpenWeek {
                            MbButton(l10n.t("subject-timetable-action"), variant: .secondary, action: onOpenWeek)
                        }
                    }
                    if !group.archived, onAddExtra != nil || onNotice != nil {
                        MbButtonRow {
                            if let onAddExtra {
                                MbButton(l10n.t("extra-add-action"), variant: .secondary, icon: "plus", size: .wide, action: onAddExtra)
                                    .accessibilityIdentifier("group.extra.add")
                            }
                            if let onNotice {
                                MbButton(l10n.t("inbox-notice-to-class"), variant: .secondary, icon: "pencil", size: .wide, action: onNotice)
                                    .accessibilityIdentifier("group.notice")
                            }
                        }
                    }
                } else if model.failure == nil {
                    MbSkeleton(rows: 3)
                }
                if let onOpenLesson, !model.lessons.isEmpty {
                    MbSectionHeader(text: l10n.t("group-next-lessons")).padding(.horizontal, -Tokens.Space.s4)
                    LessonBlocks(
                        lessons: model.lessons.prefix(8).map { var lesson = $0; lesson.notes = [format.day($0.date)]; return lesson },
                        tag: { _ in nil }
                    ) { onOpenLesson($0.route) }
                }
                if teacherMode {
                    rosterSection(format)
                } else {
                    MbListCard {
                        MbListRow(
                            primary: l10n.t("groups-roster-title"), showDivider: false, onTap: { rosterOpen = true }, trailing: { MbChevron() }
                        )
                        .accessibilityIdentifier("group.roster")
                    }
                    officeSections(format)
                }
            }
            .mbPageTitle(model.current?.label)
            .mbLoad(id: groupId, owner: model, name: "group") { await load(); return model.failure == nil }
        }
        // 040 behaviour notes: the selection's compose sheet and its toast.
        .mbBottomSheet(
            isPresented: Binding(get: { composing != nil }, set: { if !$0 { composing = nil } }), title: l10n.t("behaviour-compose-title")
        ) {
            if let composing {
                ComposeSheet(model: composing) { outcome in
                    self.composing = nil
                    if outcome == .sent {
                        selected = []
                        toasts.show(l10n.t("behaviour-compose-sent"))
                    }
                }
            }
        }
        .fullScreenCover(isPresented: $rosterOpen) {
            if let roster {
                GroupRosterList(
                    model: model, list: roster, groupId: groupId, title: model.current?.label ?? l10n.t("groups-roster-title"),
                    monthNames: monthNames, noteService: noteService, onClose: { rosterOpen = false },
                    onOpenStudent: { id in
                        rosterOpen = false
                        onOpenStudent(id)
                    },
                    onTransfer: { id in
                        transferStudent = id
                        rosterOpen = false
                    }
                )
            }
        }
        .onAppear { if roster == nil, !teacherMode { roster = model.rosterList(groupId: groupId) } }
        .overlay(alignment: .bottom) { MbToastHost(state: toasts).padding(.bottom, Tokens.Space.s6) }
    }

    /// Programme, year and capacity on one line: "الأقسام الكاملة · 2026/2027 · الفصل الأول · السعة 20".
    private func facts(_ group: Sched.Group, _ format: PageFormat) -> String {
        [group.programmeName, group.periodLabel, group.capacity.map { l10n.t("groups-fact-capacity") + " " + format.number($0) }]
            .compactMap { $0 }.joined(separator: " · ")
    }

    private var noticeText: String? {
        switch model.notice {
        case .added: l10n.t("groups-notice-added")
        case .transferred: l10n.t("groups-notice-transferred")
        case nil: nil
        }
    }

    private func load() async {
        await model.loadGroup(id: groupId, on: onDate.map { SchedDates.iso($0) }, office: !teacherMode)
        if !teacherMode, model.failure == nil { await model.loadGroups() }
        let today = schoolClock(zone).date
        let end = SchedDates.addingDays(14, to: today) ?? today
        await model.loadLessons(groupId: groupId, from: today, to: end)
    }

    // MARK: Roster

    @ViewBuilder private func rosterSection(_ format: PageFormat) -> some View {
        MbSectionHeader(text: l10n.t("groups-roster-title")).padding(.horizontal, -Tokens.Space.s4)
        // Picking a day shows its list at once; no picked day is today's.
        SchedDateField(label: l10n.t("groups-roster-on"), value: $onDate, format: format, optional: true)
            .onChange(of: onDate) {
                Task { await model.loadRoster(groupId: groupId, on: onDate.map { SchedDates.iso($0) }) }
            }
        if let roster = model.roster {
            VStack(spacing: 0) {
                ForEach(roster.entries) { entry in
                    if noteService != nil {
                        // 040 behaviour notes FR-004: a tick per pupil for one note to several.
                        MbListRow(
                            primary: entry.name, trailingIsAction: true, onTap: { onOpenStudent(entry.id) },
                            trailing: { selectToggle(entry.id, name: entry.name) }
                        )
                    } else {
                        MbListRow(primary: entry.name, onTap: { onOpenStudent(entry.id) })
                    }
                }
            }
            .padding(.horizontal, -Tokens.Space.s4)
            if let noteService, !selected.isEmpty {
                MbButton(l10n.t("behaviour-note-selected", selected.count), icon: "pencil", size: .wide) {
                    let ids = roster.entries.map(\.id).filter(selected.contains)
                    composing = BehaviourComposeModel.live(noteService, studentIds: ids, groupId: groupId)
                }
                .accessibilityIdentifier("groups.note-selected")
            }
        }
    }

    /// 040 behaviour notes: the pupil's tick, apart from opening the record.
    private func selectToggle(_ id: String, name: String) -> some View {
        let on = selected.contains(id)
        return Button {
            if on { selected.remove(id) } else { selected.insert(id) }
        } label: {
            MbIconImage(name: on ? "circle-check" : "circle-dashed", size: 22, color: on ? theme.colors.main : theme.colors.fg2)
                .frame(minWidth: Tokens.Size.touchTarget, minHeight: Tokens.Size.touchTarget)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
        .accessibilityIdentifier("groups.select")
    }

    // MARK: Office

    @ViewBuilder private func officeSections(_ format: PageFormat) -> some View {
        MbSectionHeader(text: l10n.t("groups-teachers-section")).padding(.horizontal, -Tokens.Space.s4)
        VStack(spacing: 0) {
            ForEach(model.assignments) { assignment in
                MbListRow(
                    primary: namedPeriod(
                        assignment.staffName, assignment.startsOn, assignment.endsOn,
                        openKey: "groups-assignment-open", rangeKey: "groups-assignment-range", format
                    ),
                    trailing: { WriteButton(id: assignment.staffId, audience: .staff).fixedSize() }
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
        if let warning = model.capacityWarning {
            MbBanner(kind: .warning, text: warning.title.isEmpty ? l10n.t("problem-capacity-exceeded") : warning.title)
        }
        AddStudentSection(model: model, groupId: groupId, format: format, overrideReason: $overrideReason)
        TransferSection(model: model, groupId: groupId, format: format, overrideReason: $overrideReason, preselected: transferStudent)
    }
}

/// The office's roster of one group on the data view (046): current, joining later and left, on a chosen day.
private struct GroupRosterList: View {
    let model: GroupsModel
    let list: MbDataList<Sched.RosterRow>
    let groupId: String
    let title: String
    let monthNames: String?
    let noteService: BehaviourService?
    let onClose: () -> Void
    let onOpenStudent: (String) -> Void
    let onTransfer: (String) -> Void

    @State private var ending: Sched.RosterRow?
    @State private var endOn: LocalDate?
    @State private var reason = ""
    @State private var composing: BehaviourComposeModel?
    @State private var toasts = MbToastState()
    @State private var writable: [String: String] = [:]
    @Environment(\.writer) private var writer
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var current: Bool { (list.state.view ?? "current") == "current" }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            VStack(spacing: 0) {
                MbTopBar(title: title, onBack: onClose)
                FailureBanner(failure: model.failure) { model.clearProblem() }.padding(.horizontal, Tokens.Space.s4)
                MbDataListView(
                    list: list, rows: list.page.items.map { row($0, format) }, emptyText: l10n.t("sched-empty-roster"),
                    views: list.page.views.map { MbViewTab(key: $0.key, label: l10n.t("groups-roster-view-\($0.key)"), count: $0.count) },
                    searchLabel: l10n.t("groups-roster-search"),
                    filters: [MbDataFilter(name: "on", label: l10n.t("groups-roster-on"), date: true)],
                    onOpen: { picked in if let entry = entry(picked.id) { onOpenStudent(entry.studentId) } },
                    bulk: bulk,
                    onFailure: { if let failure = $0 as? APIError { model.failure = failure } },
                    title: title,
                    document: { [model, groupId] state throws(APIError) in try await model.rosterDocument(groupId: groupId, state) }
                )
            }
            .background(theme.colors.bg)
            .writable(list.page.items.compactMap(\.guardianId), .guardian, into: $writable)
            .mbBottomSheet(
                isPresented: Binding(get: { ending != nil }, set: { if !$0 { ending = nil } }), title: l10n.t("groups-membership-end")
            ) {
                if let ending {
                    VStack(spacing: Tokens.Space.s2) {
                        Text(verbatim: ending.name).mbText(theme.type.body).frame(maxWidth: .infinity, alignment: .leading)
                        SchedDateField(label: l10n.t("groups-end-from"), value: $endOn, format: format, startsToday: true)
                        MbTextField(label: l10n.t("groups-membership-reason"), text: $reason, required: true)
                        MbButton(l10n.t("groups-membership-end"), variant: .danger, size: .wide) {
                            Task {
                                guard let id = ending.enrolmentId, let day = endOn else { return }
                                if await model.endMembership(groupId: groupId, enrolmentId: id, on: SchedDates.iso(day), reason: reason) {
                                    self.ending = nil
                                    await list.load()
                                }
                            }
                        }
                        .disabled(endOn == nil || reason.trimmingCharacters(in: .whitespacesAndNewlines).count < 3)
                    }
                }
            }
            .mbBottomSheet(
                isPresented: Binding(get: { composing != nil }, set: { if !$0 { composing = nil } }),
                title: l10n.t("behaviour-compose-title")
            ) {
                if let composing {
                    ComposeSheet(model: composing) { outcome in
                        self.composing = nil
                        if outcome == .sent {
                            list.state.ids = []
                            list.state.all = false
                            list.state.selecting = false
                            toasts.show(l10n.t("behaviour-compose-sent"))
                        }
                    }
                }
            }
            .overlay(alignment: .bottom) { MbToastHost(state: toasts).padding(.bottom, Tokens.Space.s6) }
        }
    }

    /// Current rows are one per pupil; a pupil may have left twice, so the others go by membership.
    private func rowId(_ entry: Sched.RosterRow) -> String { current ? entry.studentId : entry.enrolmentId ?? entry.studentId }

    private func entry(_ id: String) -> Sched.RosterRow? { list.page.items.first { rowId($0) == id } }

    private var bulk: [MbDataAction] {
        guard let noteService else { return [] }
        return [MbDataAction(label: l10n.t("behaviour-note-button"), icon: "pencil") {
            let ids = list.page.items.filter { list.state.all || list.state.ids.contains(rowId($0)) }.map(\.studentId)
            composing = BehaviourComposeModel.live(noteService, studentIds: ids, groupId: groupId)
        }]
    }

    private func row(_ entry: Sched.RosterRow, _ format: PageFormat) -> MbDataRow {
        let guardian = entry.guardianName.map { name in
            let word = entry.relationship.flatMap(StudentSchemas.Relationship.init(rawValue:)).map { StudentLabels.relationship($0, l10n) } ?? ""
            return l10n.t("students-row-guardian", word, name).trimmingCharacters(in: .whitespaces)
        }
        let second = [entry.dateOfBirth.map { format.date($0) }, guardian].compactMap { $0 }.joined(separator: " · ")
        let chip = entry.status.flatMap(StudentSchemas.StudentStatus.init(rawValue:)).map {
            MbDataChip(kind: $0 == .enrolled ? .present : .neutral, label: StudentLabels.status($0, l10n))
        }
        var menu: [MbDataAction] = []
        if let person = entry.guardianId.flatMap({ writable[$0] }) {
            menu.append(MbDataAction(label: l10n.t("conversations-write-guardian"), icon: "message-circle") {
                onClose()
                writer?.write(person, .guardian)
            })
        }
        if entry.enrolmentId != nil, current || entry.endsOn == nil {
            menu += [
                MbDataAction(label: l10n.t("groups-transfer"), icon: "arrow-right") { onTransfer(entry.studentId) },
                MbDataAction(label: l10n.t("groups-membership-end"), icon: "circle-minus", danger: true) {
                    (endOn, reason, ending) = (nil, "", entry)
                },
            ]
        }
        return MbDataRow(id: rowId(entry), title: entry.name, second: second, chip: chip, menu: menu)
    }
}

/// "Name: since 3 December" or "Name: from 3 December to 9 December".
private func namedPeriod(
    _ name: String, _ from: String, _ to: String?, openKey: String, rangeKey: String, _ format: PageFormat
) -> String {
    to.map { format.t(rangeKey, name, format.date(from), format.date($0)) } ?? format.t(openKey, name, format.date(from))
}

/// The reason a full group asks for, beside the action that needs it.
private struct OverrideField: View {
    let model: GroupsModel
    @Binding var reason: String
    @Environment(\.l10n) private var l10n

    var body: some View {
        MbTextField(
            label: l10n.t("groups-override-reason"), text: $reason, help: l10n.t("groups-override-help"),
            error: model.capacityWarning?.title, required: true
        )
    }
}

/// Several pupils in one action (003 FR-010a): the ticks stay while the search changes.
private struct AddStudentSection: View {
    let model: GroupsModel
    let groupId: String
    let format: PageFormat
    @Binding var overrideReason: String

    @State private var query = ""
    @State private var chosen: [Sched.Ref] = []
    @State private var startsOn: LocalDate?
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    private var members: Set<String> { Set(model.enrolments.filter { $0.endsOn == nil }.map(\.studentId)) }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("groups-add-student-title")).padding(.horizontal, -Tokens.Space.s4)
            MbSearchField(
                label: l10n.t("students-directory-search-label"), query: $query, loading: model.searching,
                clearLabel: l10n.t("action-close")
            )
            if model.studentSearchWorked == false {
                MbBanner(kind: .error, text: l10n.t("android-school-work-unavailable"))
            } else if !model.studentChoices.isEmpty && !model.searching {
                ForEach(model.studentChoices, id: \.id, content: choice)
            } else if !query.schedTrimmed.isEmpty && !model.searching && model.studentSearchWorked == true {
                MbEmptyState(text: l10n.t("students-empty-query", query.schedTrimmed))
            } else if chosen.isEmpty {
                MbFieldMessage(text: l10n.t("groups-add-search-hint"))
            }
            if !chosen.isEmpty {
                MbFieldMessage(
                    text: digits.format(l10n.t("students-selected-count", chosen.count)) + ": "
                        + chosen.map { $0.name.components(separatedBy: " · ").first ?? $0.name }.joined(separator: "، ")
                )
            }
            SchedDateField(label: l10n.t("groups-add-from"), value: $startsOn, format: format, startsToday: true)
            MbFieldMessage(text: l10n.t("groups-add-from-help"))
            if !chosen.isEmpty, model.capacityWarning != nil
                || GroupChoices.needsReason([model.current].compactMap { $0 }, groupId, adding: chosen.count) {
                OverrideField(model: model, reason: $overrideReason)
            }
            MbButton(
                l10n.t("groups-add-button"), size: .wide, loading: model.loading, enabled: startsOn != nil && !chosen.isEmpty
            ) {
                guard let startsOn else { return }
                Task {
                    let reason = overrideReason.schedTrimmed
                    if await model.addStudents(
                        groupId: groupId, studentIds: chosen.map(\.id), startsOn: SchedDates.iso(startsOn),
                        overrideReason: reason.isEmpty ? nil : reason
                    ) {
                        query = ""
                        chosen = []
                        overrideReason = ""
                    }
                }
            }
        }
        // Part of an enrolment form: no pull (028 FR-037).
        .mbLoad(id: query, owner: model, name: "enrol-search", refreshable: false) { () async -> Void in
            if !query.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return }
            await model.searchStudents(query)
        }
    }

    private func choice(_ student: Sched.Ref) -> some View {
        let inside = members.contains(student.id)
        return MbCheckbox(
            label: inside ? "\(student.name) · \(l10n.t("groups-already-member"))" : student.name,
            isOn: Binding(
                get: { inside || chosen.contains { $0.id == student.id } },
                set: { on in if on { chosen.append(student) } else { chosen.removeAll { $0.id == student.id } } }
            )
        )
        .disabled(inside)
    }
}

private struct TransferSection: View {
    let model: GroupsModel
    let groupId: String
    let format: PageFormat
    @Binding var overrideReason: String
    /// The pupil whose roster row asked for the transfer.
    var preselected: String?

    @State private var studentId: String?
    @State private var targetId: String?
    @State private var date: LocalDate?
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    @Environment(\.schoolDigits) private var digits

    private var otherGroups: [Sched.Group] { model.groups.filter { $0.id != groupId && !$0.archived } }

    private var eligible: [Sched.Enrolment] {
        var seen = Set<String>()
        return model.enrolments.filter { $0.endsOn == nil && seen.insert($0.studentId).inserted }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("groups-transfer-title")).padding(.horizontal, -Tokens.Space.s4)
                .onChange(of: preselected, initial: true) { if let preselected { studentId = preselected } }
            if !otherGroups.isEmpty && !eligible.isEmpty {
                MbSelect(
                    label: l10n.t("groups-student-field"),
                    options: eligible.map { MbOption(id: $0.studentId, label: $0.studentName) }, selectedId: studentId
                ) { studentId = $0 }
                MbSelect(
                    label: l10n.t("groups-transfer-to"), options: GroupChoices.options(otherGroups, l10n, digits),
                    selectedId: targetId
                ) { targetId = $0 }
                if let targetId, GroupChoices.needsReason(otherGroups, targetId, adding: 1) || model.capacityWarning != nil {
                    OverrideField(model: model, reason: $overrideReason)
                }
                SchedDateField(label: l10n.t("groups-transfer-date"), value: $date, format: format, startsToday: true)
                MbTextField(label: l10n.t("groups-membership-reason"), text: $reason)
                MbButton(
                    l10n.t("groups-transfer-button"), variant: .secondary, size: .wide, loading: model.loading,
                    enabled: studentId != nil && targetId != nil && date != nil && reason.schedTrimmed.count >= 3
                ) {
                    guard let studentId, let targetId, let date else { return }
                    Task {
                        let override = overrideReason.schedTrimmed
                        if await model.transferStudent(
                            studentId: studentId, from: groupId, to: targetId, effectiveOn: SchedDates.iso(date),
                            reason: reason.schedTrimmed, overrideReason: override.isEmpty ? nil : override
                        ) {
                            self.studentId = nil
                            overrideReason = ""
                        }
                    }
                }
            }
        }
    }
}
