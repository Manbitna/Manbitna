import SwiftUI

private func statusKey(_ status: String) -> String {
    switch status {
    case "published": "timetable-status-published"
    case "draft": "timetable-status-draft"
    case "superseded": "timetable-status-superseded"
    case "discarded": "timetable-status-discarded"
    default: "timetable-status-withdrawn"
    }
}

/// P29 Timetables. Port of Android `TimetableVersionsScreen`: every version with its status, and the form
/// that creates a draft (regular or a special period), empty or copied from another version.
struct TimetablesView: View {
    let source: any QueueSource
    @State private var model: TimetableEditorModel
    @State private var list = MbDataViewState()
    let monthNames: String?
    let onOpen: (String) -> Void

    @State private var showCreate: Bool
    @Environment(\.l10n) private var l10n

    /// `creating` opens on the form of a new draft.
    init(model: TimetableEditorModel, source: any QueueSource, monthNames: String?, creating: Bool = false, onOpen: @escaping (String) -> Void) {
        self.source = source
        _showCreate = State(initialValue: creating)
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onOpen = onOpen
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            LocalRowsView(
                source: source, printPath: "/timetables/print", title: l10n.t("timetable-title"), emptyText: l10n.t("timetable-no-draft"),
                rows: model.versions.map { version in
                    MbDataRow(
                        id: version.id, title: version.label,
                        second: format.period(
                            from: version.effectiveFrom, to: version.effectiveTo,
                            openKey: "timetable-dates-open", rangeKey: "timetable-dates-range"
                        ),
                        chip: MbDataChip(
                            kind: version.status == "published" ? .present : version.status == "draft" ? .late : .neutral,
                            label: l10n.t(statusKey(version.status))
                        )
                    )
                },
                phase: model.versionsAnswered || !model.versions.isEmpty ? .ready : model.failure == nil ? .loading : .failed,
                onRetry: { Task { await model.loadVersions() } },
                state: $list, onOpen: onOpen,
                header: {
                    FailureBanner(failure: model.failure) { model.clearFailure() }
                }
            )
            .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("timetable-new")) { showCreate = true } } }
            .mbBottomSheet(isPresented: $showCreate, title: l10n.t("timetable-new")) {
                VStack(alignment: .leading, spacing: Tokens.Space.s2) {
                    FailureBanner(failure: model.failure) { model.clearFailure() }
                    CreateTimetableForm(model: model, format: format) { id in
                        showCreate = false
                        onOpen(id)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .mbLoad(owner: model, name: "versions") { await model.loadVersions(); return model.failure == nil }
        }
    }
}

private struct CreateTimetableForm: View {
    let model: TimetableEditorModel
    let format: PageFormat
    let onCreated: (String) -> Void

    @State private var kind = "regular"
    @State private var label = ""
    @State private var from: LocalDate?
    @State private var to: LocalDate?
    @State private var source = ""
    @Environment(\.l10n) private var l10n

    var body: some View {
        let errors = model.fieldErrors
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbSegmented(
                options: [
                    MbOption(id: "regular", label: l10n.t("timetable-kind-regular")),
                    MbOption(id: "special", label: l10n.t("timetable-kind-special")),
                ],
                selectedId: kind
            ) { kind = $0 }
            MbTextField(label: l10n.t("timetable-field-label"), text: $label, error: errors["label"])
            SchedDateField(label: l10n.t("timetable-field-from"), value: $from, format: format, error: errors["effective_from"], startsToday: true)
            MbFieldMessage(text: l10n.t("timetable-field-from-help"))
            if kind == "special" {
                SchedDateField(label: l10n.t("timetable-field-to"), value: $to, format: format, error: errors["effective_to"])
                MbFieldMessage(text: l10n.t("timetable-field-to-help"))
            }
            MbSelect(
                label: l10n.t("timetable-field-source"),
                options: [MbOption(id: "", label: l10n.t("timetable-source-blank"))]
                    + model.versions.map { MbOption(id: $0.id, label: $0.label) },
                selectedId: source
            ) { source = $0 }
            MbButton(l10n.t("timetable-create"), loading: model.loading, enabled: from != nil && !label.schedTrimmed.isEmpty) {
                guard let from else { return }
                Task {
                    let created = await model.createDraft(
                        kind: kind, label: label.schedTrimmed, effectiveFrom: SchedDates.iso(from),
                        effectiveTo: kind == "special" ? to.map { SchedDates.iso($0) } : nil,
                        cloneFromId: source.isEmpty ? nil : source
                    )
                    if let created { onCreated(created.id) }
                }
            }
        }
    }
}

/// P29 Timetable. Every timetable is a seven-day week table, weekends included, with a day switcher on a
/// phone (013 FR-001..FR-007; 015 FR-005, FR-033). A draft adds the editor of Android's
/// `TimetableEditorScreen`: the day tabs, the time-ordered list with its gaps, the slot sheet, the check
/// and the publish preview.
struct TimetableEditorView: View {
    @State private var model: TimetableEditorModel
    let timetableId: String
    let monthNames: String?

    var onAddGroup: () -> Void

    @State private var confirmOrphans = false
    /// Until its sheet has opened once.
    @State private var newForGroup: String?
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    /// `newForGroup` opens on a new lesson of that group (from its empty week).
    init(model: TimetableEditorModel, timetableId: String, monthNames: String?, newForGroup: String? = nil, onAddGroup: @escaping () -> Void = {}) {
        _newForGroup = State(initialValue: newForGroup)
        self.onAddGroup = onAddGroup
        _model = State(initialValue: model)
        self.timetableId = timetableId
        self.monthNames = monthNames
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                header(format)
                publicationBanner(format)
                FailureBanner(failure: model.failure, onRetry: { Task { await reload() } }) { model.clearFailure() }
                if let detail = model.detail, detail.summary.id == timetableId {
                    weekTable(detail, format)
                    if model.isDraft { dayEditor(format) }
                    checkSection(format)
                    if model.isDraft { publishSection(format) }
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .mbPageTitle(model.detail?.summary.id == timetableId ? model.detail?.summary.label : nil)
            .mbLoad(id: timetableId, owner: model, name: "timetable") { await reload(); return model.failure == nil }
            .task(id: model.publication?.id) { await model.watchPublication() }
            .mbBottomSheet(
                isPresented: Binding(get: { model.slotSheetOpen }, set: { if !$0 { model.closeSlotSheet() } }),
                title: l10n.t(model.editingSlot == nil ? "timetable-slot-add" : "timetable-slot-change")
            ) {
                if model.choicesLoaded, model.groups.isEmpty {
                    MbMissing(needs: .group) { model.closeSlotSheet(); onAddGroup() }
                } else {
                    SlotEditorSheet(model: model, format: format).id(model.editingSlot?.id ?? "new")
                }
            }
        }
    }

    private func reload() async {
        await model.loadChoices()
        await model.open(id: timetableId)
        if let group = newForGroup, model.isDraft {
            newForGroup = nil
            model.openNewSlotSheet(group: group)
        }
    }

    /// The lessons a warning is about (003 FR-028); a draft's open from here.
    private func lessons(of warning: Sched.Warning, _ format: PageFormat) -> some View {
        VStack(spacing: 0) {
            ForEach((model.detail?.slots ?? []).filter { warning.slotIds.contains($0.id) }) { slot in
                MbListRow(
                    primary: slot.groupLabel,
                    secondary: [format.weekday(slot.weekday), format.time(slot.startTime, slot.endTime), slot.teacherName]
                        .compactMap { $0 }.joined(separator: " · "),
                    onTap: model.isDraft ? { model.selectWeekday(slot.weekday); model.openEditSlotSheet(slot) } : nil
                )
            }
        }
        .padding(.horizontal, -Tokens.Space.s4)
    }

    // MARK: Header and publication

    @ViewBuilder private func header(_ format: PageFormat) -> some View {
        if let summary = model.detail?.summary, summary.id == timetableId {
            HStack(spacing: Tokens.Space.s2) {
                MbStatusChip(
                    kind: summary.status == "published" ? .present : summary.status == "draft" ? .late : .neutral,
                    label: l10n.t(statusKey(summary.status))
                )
                SchedBody(text: format.period(
                    from: summary.effectiveFrom, to: summary.effectiveTo, openKey: "timetable-dates-open", rangeKey: "timetable-dates-range"
                ))
            }
        }
    }

    @ViewBuilder private func publicationBanner(_ format: PageFormat) -> some View {
        if let publication = model.publication {
            MbBanner(
                kind: publication.done ? .success : .info,
                text: publication.done
                    ? l10n.t("timetable-notice-published")
                    : (publication.materialisedUntil ?? publication.affectedFrom).map(format.date) ?? l10n.t("loading"),
                actionLabel: publication.done ? nil : l10n.t("action-continue"),
                onAction: publication.done ? nil : { Task { await model.pollPublication() } }
            )
        }
    }

    // MARK: Week table

    private func weekTable(_ detail: Sched.TimetableDetail, _ format: PageFormat) -> some View {
        let days = detail.weekOrder.map {
            MbWeekTableDay(label: format.weekday($0), dateLabel: nil, isToday: false, restDay: model.weekendDays.contains($0))
        }
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            MbWeekTable(
                days: days, lessons: TimetableEditorModel.lessons(slots: detail.slots, weekOrder: detail.weekOrder, digits: digits),
                weekKey: detail.summary.id
            )
            SchedBody(text: l10n.t("tt-reference-week"))
        }
    }

    // MARK: Draft editor

    @ViewBuilder private func dayEditor(_ format: PageFormat) -> some View {
        MbButton(l10n.t("timetable-slot-add"), variant: .secondary, icon: "plus") { model.openNewSlotSheet() }
        if !model.weekOrder.isEmpty {
            MbTabs(
                tabs: model.weekOrder.map { MbTabItem(id: String($0), label: format.weekday($0)) },
                selectedId: String(model.selectedWeekday)
            ) { id in Int(id).map(model.selectWeekday) }
                .padding(.horizontal, -Tokens.Space.s4)
        }
        let slots = model.slotsForSelectedDay
        if slots.isEmpty {
            MbEmptyState(text: l10n.t("wg-day-empty"))
        } else {
            VStack(spacing: 0) {
                ForEach(Array(slots.enumerated()), id: \.element.id) { index, slot in
                    if index > 0, slots[index - 1].endTime < slot.startTime {
                        MbListRow(
                            primary: format.time(slots[index - 1].endTime, slot.startTime),
                            secondary: l10n.t("wg-day-empty"), enabled: false
                        )
                    }
                    MbListRow(
                        primary: slot.groupLabel,
                        secondary: [slot.teacherName, slot.roomName].compactMap { $0 }.joined(separator: " · "),
                        onTap: { model.openEditSlotSheet(slot) },
                        trailing: { BidiTimeText(text: timeRange(slot.startTime, slot.endTime)) }
                    )
                }
            }
            .padding(.horizontal, -Tokens.Space.s4)
        }
    }

    // MARK: Check and publish

    @ViewBuilder private func checkSection(_ format: PageFormat) -> some View {
        if let check = model.check {
            if !check.blocking.isEmpty {
                MbSectionHeader(text: l10n.t("timetable-blocking-title")).padding(.horizontal, -Tokens.Space.s4)
                MbFieldMessage(text: l10n.t("timetable-blocking-help"))
                ForEach(Array(check.blocking.enumerated()), id: \.offset) { _, clash in
                    MbBanner(kind: .error, text: clashText(clash, format))
                }
            }
            if !check.warnings.isEmpty {
                MbSectionHeader(text: l10n.t("timetable-warnings-title")).padding(.horizontal, -Tokens.Space.s4)
                MbFieldMessage(text: l10n.t("timetable-warnings-help"))
                ForEach(Array(check.warnings.enumerated()), id: \.offset) { _, warning in
                    MbBanner(kind: .warning, text: warning.message)
                    lessons(of: warning, format)
                }
            }
        }
    }

    @ViewBuilder private func publishSection(_ format: PageFormat) -> some View {
        MbButton(l10n.t("timetable-preview-publish"), variant: .secondary, loading: model.loading) {
            confirmOrphans = false
            Task { await model.loadPreview() }
        }
        if let preview = model.preview {
            MbSectionHeader(text: l10n.t("timetable-preview-title")).padding(.horizontal, -Tokens.Space.s4)
            VStack(spacing: 0) {
                MbListRow(
                    primary: l10n.t("timetable-preview-students"),
                    trailing: { BidiTimeText(text: format.number(preview.studentCount)) }
                )
                MbListRow(
                    primary: l10n.t("timetable-preview-guardians"),
                    trailing: { BidiTimeText(text: format.number(preview.guardianCount)) }
                )
            }
            .padding(.horizontal, -Tokens.Space.s4)
            ForEach(Array(preview.blocking.enumerated()), id: \.offset) { _, clash in
                MbBanner(kind: .error, text: clashText(clash, format))
            }
            ForEach(Array(preview.warnings.enumerated()), id: \.offset) { _, warning in
                MbBanner(kind: .warning, text: warning.message)
                lessons(of: warning, format)
            }
            if preview.orphanedOneOffs > 0 {
                MbCheckbox(label: l10n.t("timetable-preview-confirm-one-offs"), isOn: $confirmOrphans)
            }
            MbButton(
                l10n.t("timetable-publish"), loading: model.loading,
                enabled: preview.blocking.isEmpty && (preview.orphanedOneOffs == 0 || confirmOrphans)
            ) {
                Task { await model.publish(confirmWithdrawnOneOffs: confirmOrphans) }
            }
        }
    }
}

/// The slot sheet of the draft editor: group, start and end in five-minute steps, teacher and room.
private struct SlotEditorSheet: View {
    let model: TimetableEditorModel
    let format: PageFormat

    @State private var groupId: String
    @State private var teacherId: String
    @State private var roomId: String
    @State private var start: String
    @State private var end: String
    @Environment(\.l10n) private var l10n

    init(model: TimetableEditorModel, format: PageFormat) {
        self.model = model
        self.format = format
        let slot = model.editingSlot
        _groupId = State(initialValue: slot?.groupId ?? model.presetGroup ?? model.groups.first?.id ?? "")
        _teacherId = State(initialValue: slot?.teacherId ?? "")
        _roomId = State(initialValue: slot?.roomId ?? "")
        _start = State(initialValue: slot?.startTime ?? "08:00")
        _end = State(initialValue: slot?.endTime ?? "09:00")
    }

    var body: some View {
        let errors = model.slotFailure.flatMap { failure -> [String: String]? in
            if case .problem(let problem) = failure { problem.errors } else { nil }
        } ?? [:]
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            FailureBanner(failure: model.slotFailure) { model.clearSlotFailure() }
            if case .problem(let problem) = model.slotFailure {
                ForEach(Array((problem.clashes ?? []).enumerated()), id: \.offset) { _, clash in
                    MbBanner(kind: .error, text: clashText(clash, format))
                }
            }
            SchedBody(text: format.weekday(model.selectedWeekday))
            if !model.groups.isEmpty {
                MbSelect(
                    label: l10n.t("timetable-field-group"), options: model.groups.map { MbOption(id: $0.id, label: $0.name) },
                    selectedId: groupId.isEmpty ? nil : groupId, error: errors["group_id"]
                ) { groupId = $0 }
            }
            MbTimePicker(label: l10n.t("timetable-field-start"), time: $start, error: errors["start_time"])
            MbTimePicker(label: l10n.t("timetable-field-end"), time: $end, error: errors["end_time"])
            let slot = model.editingSlot
            let teachers = model.choices.teacherOptions(currentId: slot?.teacherId, currentName: slot?.teacherName, l10n)
            let rooms = model.choices.roomOptions(currentId: slot?.roomId, currentName: slot?.roomName, l10n)
            if !teachers.isEmpty {
                MbSelect(
                    label: l10n.t("timetable-field-teacher"),
                    options: [MbOption(id: "", label: l10n.t("timetable-none"))] + teachers,
                    selectedId: teacherId, error: errors["teacher_id"]
                ) { teacherId = $0 }
            }
            if !rooms.isEmpty {
                MbSelect(
                    label: l10n.t("timetable-field-room"),
                    options: [MbOption(id: "", label: l10n.t("timetable-none"))] + rooms,
                    selectedId: roomId, error: errors["room_id"]
                ) { roomId = $0 }
            }
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("action-save"), loading: model.loading, enabled: !groupId.isEmpty) {
                    Task {
                        await model.saveSlot(
                            groupId: groupId, startTime: start, endTime: end,
                            teacherId: teacherId.isEmpty ? nil : teacherId, roomId: roomId.isEmpty ? nil : roomId
                        )
                    }
                }
                if model.editingSlot != nil {
                    MbButton(l10n.t("timetable-slot-remove"), variant: .danger, loading: model.loading) {
                        Task { await model.removeEditingSlot() }
                    }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }
}
