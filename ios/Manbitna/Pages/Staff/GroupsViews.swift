import SwiftUI

/// P28 Groups. Port of Android `GroupsListScreen`: the office sees every group, a teacher only their own.
struct GroupsListView: View {
    @State private var model: GroupsModel
    let teacherMode: Bool
    let monthNames: String?
    let onOpen: (String) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(model: GroupsModel, teacherMode: Bool, monthNames: String?, onOpen: @escaping (String) -> Void) {
        _model = State(initialValue: model)
        self.teacherMode = teacherMode
        self.monthNames = monthNames
        self.onOpen = onOpen
    }

    @State private var query = ""

    /// Group and teacher names are matched the Arabic-tolerant way (FR-028).
    private var shown: [Sched.Group] {
        model.groups.filter { ArabicSearch.matches("\($0.label) \($0.programmeName)", query) }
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
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage(padded: false) {
                FailureBanner(failure: model.failure, onRetry: { Task { await model.loadGroups() } }) { model.clearProblem() }
                    .padding(.horizontal, Tokens.Space.s4)
                if model.groups.isEmpty {
                    if model.answered && !model.loading {
                        MbEmptyState(text: l10n.t(teacherMode ? "groups-teacher-empty" : "groups-title"), icon: "users")
                    } else if model.failure == nil {
                        MbSkeleton(rows: 4).padding(.horizontal, Tokens.Space.s4)
                    }
                } else {
                    VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                        Text(verbatim: format.t("groups-totals", format.number(model.groups.count), format.number(model.groups.reduce(0) { $0 + $1.studentCount })))
                            .mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                        MbSearchField(
                            label: l10n.t("groups-search-or-teacher"), query: $query, clearLabel: l10n.t("action-close"),
                            showsLabel: false
                        )
                        if shown.isEmpty {
                            MbEmptyState(
                                text: l10n.t("more-no-results"), icon: "search",
                                actionLabel: l10n.t("more-clear-search"), onAction: { query = "" }
                            )
                        } else {
                            MbListCard {
                                ForEach(shown) { group in
                                    MbListRow(
                                        primary: group.label, secondary: "\(group.programmeName) · \(group.periodLabel)",
                                        showDivider: group.id != shown.last?.id, onTap: { onOpen(group.id) },
                                        leading: { MbIconTile(icon: "users") },
                                        trailing: {
                                            HStack(spacing: Tokens.Space.s2) {
                                                MbStatusChip(kind: .neutral, label: countLabel(group, format), showsIcon: false)
                                                MbChevron()
                                            }
                                        }
                                    )
                                }
                            }
                            // Without .contain the label would replace every row's own label.
                            .accessibilityElement(children: .contain)
                            .accessibilityLabel(l10n.t("groups-list-label"))
                        }
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                }
            }
            .mbLoad(owner: model, name: "groups") { await model.loadGroups(); return model.failure == nil }
        }
    }

    private func countLabel(_ group: Sched.Group, _ format: PageFormat) -> String {
        if let capacity = group.capacity {
            return format.t("groups-count-of", group.studentCount, format.number(capacity))
        }
        return format.t("groups-count-plain", group.studentCount)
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
    /// 040 behaviour notes: present when this person may note the group's pupils (US4).
    var noteService: BehaviourService?

    @State private var onDate: LocalDate?
    @State private var selected: Set<String> = [] // 040 behaviour notes
    @State private var composing: BehaviourComposeModel? // 040 behaviour notes
    @State private var toasts = MbToastState() // 040 behaviour notes
    @State private var overrideReason = ""
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    init(
        model: GroupsModel, groupId: String, teacherMode: Bool, monthNames: String?, zone: TimeZone = .current,
        onOpenWeek: (() -> Void)? = nil, onOpenLesson: ((SchoolRoute) -> Void)? = nil, onAddExtra: (() -> Void)? = nil,
        noteService: BehaviourService? = nil, // 040 behaviour notes
        onOpenStudent: @escaping (String) -> Void
    ) {
        self.noteService = noteService
        self.zone = zone
        self.onAddExtra = onAddExtra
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
                model: model, groupId: groupId, onOpenWeek: onOpenWeek, onAddExtra: onAddExtra,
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
                    // The office's bar names its service, so the group names itself in the page; a teacher's bar does.
                    if !teacherMode { SchedHeading(text: group.label) }
                    HStack(spacing: Tokens.Space.s2) {
                        Text(verbatim: facts(group, format))
                            .mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if let onOpenWeek {
                            MbButton(l10n.t("subject-timetable-action"), variant: .secondary, action: onOpenWeek)
                        }
                    }
                    .schedTitle(teacherMode ? group.label : nil)
                    if let onAddExtra, !group.archived {
                        MbButton(l10n.t("extra-add-action"), variant: .secondary, icon: "plus", size: .wide, action: onAddExtra)
                            .accessibilityIdentifier("group.extra.add")
                    }
                } else if model.failure == nil {
                    MbSkeleton(rows: 3)
                }
                if let onOpenLesson, !model.lessons.isEmpty {
                    MbSectionHeader(text: l10n.t("group-next-lessons")).padding(.horizontal, -Tokens.Space.s4)
                    LessonBlocks(
                        lessons: model.lessons.prefix(8).map { var lesson = $0; lesson.notes = [format.date($0.date)]; return lesson },
                        tag: { _ in nil }
                    ) { onOpenLesson($0.route) }
                }
                rosterSection(format)
                if !teacherMode { officeSections(format) }
            }
            .mbLoad(owner: model, name: "group") { await load(); return model.failure == nil }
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
                    )
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
        if let warning = model.capacityWarning {
            MbBanner(kind: .warning, text: warning.title.isEmpty ? l10n.t("problem-capacity-exceeded") : warning.title)
            MbTextField(label: l10n.t("groups-override-reason"), text: $overrideReason, required: true)
        }
        AddStudentSection(model: model, groupId: groupId, format: format, overrideReason: $overrideReason)
        TransferSection(model: model, groupId: groupId, format: format, overrideReason: $overrideReason)
        MbSectionHeader(text: l10n.t("groups-history-title")).padding(.horizontal, -Tokens.Space.s4)
        VStack(spacing: 0) {
            ForEach(model.enrolments) { enrolment in
                MbListRow(
                    primary: namedPeriod(
                        enrolment.studentName, enrolment.startsOn, enrolment.endsOn,
                        openKey: "groups-membership-open", rangeKey: "groups-membership-range", format
                    )
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
    }
}

/// "Name: since 3 December" or "Name: from 3 December to 9 December".
private func namedPeriod(
    _ name: String, _ from: String, _ to: String?, openKey: String, rangeKey: String, _ format: PageFormat
) -> String {
    to.map { format.t(rangeKey, name, format.date(from), format.date($0)) } ?? format.t(openKey, name, format.date(from))
}

private struct AddStudentSection: View {
    let model: GroupsModel
    let groupId: String
    let format: PageFormat
    @Binding var overrideReason: String

    @State private var query = ""
    @State private var selectedId: String?
    @State private var startsOn: LocalDate?
    @Environment(\.l10n) private var l10n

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
                MbSelect(
                    label: l10n.t("groups-student-field"),
                    options: model.studentChoices.map { MbOption(id: $0.id, label: $0.name) }, selectedId: selectedId
                ) { selectedId = $0 }
            } else if !query.schedTrimmed.isEmpty && !model.searching && model.studentSearchWorked == true {
                MbEmptyState(text: l10n.t("students-empty-query", query.schedTrimmed))
            }
            SchedDateField(label: l10n.t("groups-add-from"), value: $startsOn, format: format)
            MbButton(
                l10n.t("groups-add-button"), loading: model.loading,
                enabled: !model.searching && startsOn != nil && model.studentChoices.contains { $0.id == selectedId }
            ) {
                guard let selectedId, let startsOn else { return }
                Task {
                    let reason = overrideReason.schedTrimmed
                    if await model.addStudent(
                        groupId: groupId, studentId: selectedId, startsOn: SchedDates.iso(startsOn),
                        overrideReason: reason.isEmpty ? nil : reason
                    ) {
                        query = ""
                        self.selectedId = nil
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
        .onChange(of: query) { _, _ in selectedId = nil }
    }
}

private struct TransferSection: View {
    let model: GroupsModel
    let groupId: String
    let format: PageFormat
    @Binding var overrideReason: String

    @State private var studentId: String?
    @State private var targetId: String?
    @State private var date: LocalDate?
    @State private var reason = ""
    @Environment(\.l10n) private var l10n

    private var otherGroups: [Sched.Group] { model.groups.filter { $0.id != groupId && !$0.archived } }

    private var eligible: [Sched.Enrolment] {
        var seen = Set<String>()
        return model.enrolments.filter { $0.endsOn == nil && seen.insert($0.studentId).inserted }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSectionHeader(text: l10n.t("groups-transfer-title")).padding(.horizontal, -Tokens.Space.s4)
            if !otherGroups.isEmpty && !eligible.isEmpty {
                MbSelect(
                    label: l10n.t("groups-student-field"),
                    options: eligible.map { MbOption(id: $0.studentId, label: $0.studentName) }, selectedId: studentId
                ) { studentId = $0 }
                MbSelect(
                    label: l10n.t("groups-transfer-to"), options: otherGroups.map { MbOption(id: $0.id, label: $0.label) },
                    selectedId: targetId
                ) { targetId = $0 }
                SchedDateField(label: l10n.t("groups-transfer-date"), value: $date, format: format)
                MbTextField(label: l10n.t("groups-membership-reason"), text: $reason)
                MbButton(
                    l10n.t("groups-transfer-button"), variant: .secondary, loading: model.loading,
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
