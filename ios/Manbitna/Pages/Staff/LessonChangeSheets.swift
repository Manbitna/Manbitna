import SwiftUI

extension View {
    /// The one sheet of a lesson's changes; its content follows the model's step.
    func lessonChangeSheet(
        model: LessonChangeModel, format: PageFormat, l10n: L10n, canReportAbsence: Bool, open: @escaping (SchoolRoute) -> Void
    ) -> some View {
        mbBottomSheet(
            isPresented: Binding(get: { model.step != nil }, set: { if !$0 { model.close() } }),
            title: LessonChangeSheet.title(model, l10n)
        ) {
            LessonChangeSheet(model: model, format: format, canReportAbsence: canReportAbsence, open: open)
        }
    }
}

/// Android `LessonChangeSheets`: the four choices, the lists to pick from, the typed time and the confirmation.
private struct LessonChangeSheet: View {
    @Bindable var model: LessonChangeModel
    let format: PageFormat
    let canReportAbsence: Bool
    let open: (SchoolRoute) -> Void

    @Environment(\.l10n) private var l10n

    static func title(_ model: LessonChangeModel, _ l10n: L10n) -> String? {
        switch model.step {
        case .menu, .confirm, nil: model.lesson?.group.name
        case .times: l10n.t("change-time")
        case .teachers: l10n.t("change-teacher")
        case .rooms: l10n.t("change-room")
        case .typed: l10n.t("change-other-time")
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            FailureBanner(failure: model.sheetFailure) { model.back(to: model.step ?? .menu) }
            if let lesson = model.lesson {
                switch model.step {
                case .menu: menu(lesson)
                case .times: times(lesson)
                case .teachers: teachers(lesson)
                case .rooms: rooms
                case .typed: typed
                case .confirm: confirm
                case nil: EmptyView()
                }
            }
        }
        .padding(Tokens.Space.s4)
    }

    private func line(_ date: String, _ start: String, _ end: String, _ rest: String?...) -> String {
        ([format.day(date), format.time(start, end)] + rest.compactMap { $0 }).joined(separator: " · ")
    }

    // MARK: The four choices (FR-007)

    @ViewBuilder private func menu(_ lesson: LessonWire.Lesson) -> some View {
        SchedBody(text: line(lesson.date, lesson.start, lesson.end, lesson.teacher?.name, lesson.room?.name))
        MbListCard {
            if lesson.status == .cancelled {
                row("undo-2", l10n.t("session-restore-action")) { leave(SchoolRoute(.SessionCancellation, id: lesson.sessionId)) }
            } else if lesson.canChange {
                row("clock", l10n.t("change-time"), now(format.time(lesson.start, lesson.end))) { Task { await model.choose(.times) } }
                row("user", l10n.t("change-teacher"), now(lesson.teacher?.name)) { Task { await model.choose(.teachers) } }
                row("house", l10n.t("change-room"), now(lesson.room?.name)) { Task { await model.choose(.rooms) } }
                row("circle-x", l10n.t("change-cancel"), danger: true) { Task { await model.cancelLesson() } }
            }
            row("clipboard-check", l10n.t("change-open-lesson")) {
                leave(SchoolRoute(.Register, id: lesson.sessionId, relatedId: lesson.group.id, date: lesson.date))
            }
        }
        .environment(\.mbRowWraps, true)
    }

    private func now(_ value: String?) -> String? { value.map { l10n.t("change-now", $0) } }

    private func leave(_ route: SchoolRoute) {
        model.close()
        open(route)
    }

    private func row(_ icon: String, _ text: String, _ secondary: String? = nil, danger: Bool = false, action: @escaping () -> Void) -> some View {
        MbListRow(
            primary: text, secondary: secondary, danger: danger, onTap: action,
            leading: { MbIconTile(icon: icon, danger: danger) }, trailing: { MbChevron() }
        )
    }

    // MARK: Times

    @ViewBuilder private func times(_ lesson: LessonWire.Lesson) -> some View {
        if let options = model.options {
            if options.times.isEmpty { SchedBody(text: l10n.t("change-times-empty")) }
            ForEach(LessonChangeModel.timeDays(options.times, first: lesson.date), id: \.date) { day in
                MbSectionHeader(text: format.day(day.date)).padding(.horizontal, -Tokens.Space.s4)
                MbListCard {
                    ForEach(Array(day.places.enumerated()), id: \.offset) { _, place in
                        let notes = (place.warnings ?? []).map(\.text)
                            + (place.roomChanged == true ? [place.room.map { l10n.t("change-moved-room", $0.name) }].compactMap { $0 } : [])
                        MbListRow(
                            primary: format.time(place.start, place.end), secondary: notes.isEmpty ? nil : notes.joined(separator: " · "),
                            onTap: { Task { await model.pick(place) } }, trailing: { MbChevron() }
                        )
                    }
                }
                .environment(\.mbRowWraps, true)
            }
            if !options.swaps.isEmpty {
                MbSectionHeader(text: l10n.t("change-swaps-title")).padding(.horizontal, -Tokens.Space.s4)
                MbListCard {
                    ForEach(Array(options.swaps.enumerated()), id: \.offset) { _, place in
                        if let other = place.swapWith {
                            MbListRow(
                                primary: l10n.t("change-swap-with", other.group.name),
                                secondary: line(place.date, place.start, place.end, other.teacher?.name),
                                onTap: { Task { await model.pick(place) } },
                                leading: { MbIconTile(icon: "arrow-up-down") }, trailing: { MbChevron() }
                            )
                        }
                    }
                }
                .environment(\.mbRowWraps, true)
            }
            MbButton(l10n.t("change-other-time"), variant: .secondary, icon: "clock", size: .wide) { model.openTyped() }
        } else if model.sheetFailure == nil {
            MbSkeleton(rows: 4)
        }
    }

    @ViewBuilder private var typed: some View {
        SchedDateField(
            label: l10n.t("change-field-date"),
            value: Binding(get: { LocalDate(iso: model.typedDate) }, set: { model.typedDate = SchedDates.iso($0) }),
            format: format, fromToday: true
        )
        MbTimePicker(label: l10n.t("change-field-start"), time: $model.typedStart)
        MbTimePicker(label: l10n.t("change-field-end"), time: $model.typedEnd)
        MbButtonRow {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { model.back(to: .times) }
            MbButton(l10n.t("change-continue"), size: .wide, loading: model.busy, enabled: model.typedValid) {
                Task { await model.pickTyped() }
            }
        }
    }

    // MARK: Teachers and rooms (FR-014, FR-015)

    @ViewBuilder private func teachers(_ lesson: LessonWire.Lesson) -> some View {
        if let options = model.options {
            choiceList(
                options.teachers, order: [.free, .outsideHours, .busy, .otherStaff], icon: "user", busyWord: "change-section-busy",
                heading: { section in
                    switch section {
                    case .free: "change-section-free"
                    case .outsideHours: "change-section-outside"
                    case .busy: "change-section-busy"
                    case .otherStaff: "change-section-other"
                    }
                },
                pick: { choice in Task { await model.pickTeacher(choice) } }
            )
            if canReportAbsence, let teacher = lesson.teacher {
                MbListCard {
                    row("calendar", l10n.t("absence-record"), teacher.name) { leave(SchoolRoute(.ReportTeacherAbsence, id: teacher.id)) }
                }
            }
        } else if model.sheetFailure == nil {
            MbSkeleton(rows: 4)
        }
    }

    @ViewBuilder private var rooms: some View {
        if let options = model.options {
            choiceList(
                options.rooms, order: [.free, .outsideHours, .otherStaff, .busy], icon: "house", busyWord: "change-room-busy",
                heading: { $0 == .busy ? "change-room-busy" : "change-room-free" },
                pick: { choice in Task { await model.pickRoom(choice) } }
            )
        } else if model.sheetFailure == nil {
            MbSkeleton(rows: 4)
        }
    }

    @ViewBuilder private func choiceList(
        _ all: [LessonWire.Choice], order: [LessonWire.Choice.Value2Payload.SectionPayload], icon: String, busyWord: String,
        heading: @escaping (LessonWire.Choice.Value2Payload.SectionPayload) -> String,
        pick: @escaping (LessonWire.Choice) -> Void
    ) -> some View {
        MbSearchField(label: l10n.t("action-search"), query: $model.query)
        ForEach(LessonChangeModel.sections(all, query: model.query, order: order), id: \.section) { group in
            let taken = group.section == .busy
            MbSectionHeader(text: l10n.t(heading(group.section))).padding(.horizontal, -Tokens.Space.s4)
            MbListCard {
                ForEach(group.choices, id: \.value1.id) { choice in
                    let busy = choice.value2.busyWith.map { who in
                        choice.value2.busyUntil.map { l10n.t("change-busy-until", who, format.digits.format($0)) } ?? who
                    }
                    MbListRow(
                        primary: choice.value1.name, secondary: taken ? busy : choice.value2.subject, enabled: !taken,
                        showDivider: choice.value1.id != group.choices.last?.value1.id,
                        onTap: taken ? nil : { pick(choice) },
                        leading: { MbIconTile(icon: taken ? "lock" : icon) },
                        trailing: {
                            if taken {
                                MbStatusChip(kind: .neutral, label: l10n.t(busyWord), showsIcon: false)
                            } else {
                                MbChevron()
                            }
                        }
                    )
                }
            }
            .environment(\.mbRowWraps, true)
        }
    }

    // MARK: Confirmation (FR-010)

    @ViewBuilder private var confirm: some View {
        if let preview = model.preview, let request = model.request {
            MbSectionHeader(text: l10n.t("change-before")).padding(.horizontal, -Tokens.Space.s4)
            ForEach(preview.before, id: \.sessionId) { lesson in
                SchedBody(text: line(lesson.date, lesson.start, lesson.end, lesson.group.name, lesson.teacher?.name, lesson.room?.name))
            }
            if request.action != .cancel {
                MbSectionHeader(text: l10n.t("change-after")).padding(.horizontal, -Tokens.Space.s4)
                ForEach(Array(preview.after.enumerated()), id: \.offset) { index, place in
                    let was = index < preview.before.count ? preview.before[index] : nil
                    SchedHeading(text: line(
                        place.date, place.start, place.end, was?.group.name, model.newTeacher ?? was?.teacher?.name,
                        place.room?.name ?? was?.room?.name
                    ))
                }
            }
            when(preview, request)
            if !model.cancelsOnce { consequences(preview) }
            MbSheetButtons(
                confirm: l10n.t(model.cancelsOnce ? "change-continue" : (model.scopeLocked || model.scope == .weekly) ? "change-confirm-weekly" : "change-confirm-once"),
                loading: model.busy, enabled: model.canConfirm, danger: request.action == .cancel
            ) {
                Task {
                    if let session = await model.confirm() { open(SchoolRoute(.SessionCancellation, id: session)) }
                }
            }
        }
    }

    @ViewBuilder private func when(_ preview: LessonWire.Preview, _ request: LessonWire.ChangeRequest) -> some View {
        let from = format.day(preview.weekly.from)
        let weekly = "\(l10n.t("change-weekly")) · " + (preview.weekly.until.map { l10n.t("change-weekly-until", from, format.date($0)) }
            ?? l10n.t("change-weekly-from", from))
        if model.scopeLocked {
            MbBanner(kind: .info, text: l10n.t("wg-regular-scope-note"))
            MbRadioGroup(
                legend: l10n.t("change-when"),
                options: [MbOption(id: "weekly", label: weekly)],
                selectedId: "weekly"
            ) { _ in model.scope = .weekly }
        } else {
            let once = "\(l10n.t("change-once")) · \(l10n.t("change-once-date", format.day(preview.once.from)))"
            // A lesson that does not repeat has no weekly answer.
            let repeats = model.lesson?.weekly != false
            MbRadioGroup(
                legend: l10n.t("change-when"),
                options: [MbOption(id: "once", label: once)] + (repeats ? [MbOption(id: "weekly", label: weekly)] : []),
                selectedId: model.scope.rawValue
            ) { model.scope = LessonChangeModel.Scope(rawValue: $0) ?? .once }
        }
    }

    @ViewBuilder private func consequences(_ preview: LessonWire.Preview) -> some View {
        let weekly = model.scopeLocked || model.scope == .weekly
        if let scope = model.scopePreview {
            ForEach(Array(scope.findings.enumerated()), id: \.offset) { _, finding in
                MbBanner(
                    kind: finding.severity == .block ? .error : .warning,
                    text: [finding.text, scope.clashWeek.map { format.day($0) }].compactMap { $0 }.joined(separator: " · ")
                )
            }
            if preview.after.contains(where: { $0.roomChanged == true }), let room = preview.after.compactMap(\.room).first {
                MbBanner(kind: .info, text: l10n.t("change-moved-room", room.name))
            }
            if weekly {
                if scope.teacherJoinsGroup == true { SchedBody(text: l10n.t("change-teacher-joins", format.day(scope.from))) }
                if scope.prepared == .alsoChanged { SchedBody(text: l10n.t("change-prepared-also")) }
                if scope.prepared == .keptItsOwn { SchedBody(text: l10n.t("change-prepared-kept")) }
                if let changed = scope.singleChanges, !changed.isEmpty { singleChanges(changed) }
            }
        }
        let audience = preview.audience
        if let teachers = audience.teachers, !teachers.isEmpty {
            SchedBody(text: l10n.t("change-teachers-told", teachers.map(\.name).joined(separator: l10n.language == .ar ? "، " : ", ")))
        }
        if let groups = audience.groups, !groups.isEmpty {
            MbCheckbox(
                label: format.digits.format(l10n.t(
                    "change-notify-families", groups.map(\.name).joined(separator: l10n.language == .ar ? "، " : ", "), audience.pupils ?? 0
                )),
                isOn: $model.notifyFamilies
            )
        }
        SchedBody(text: l10n.t(audience.leavesAtOnce == true ? "change-notice-now" : "change-notice-delay"))
        if model.notSaved { MbBanner(kind: .error, text: l10n.t("change-not-saved")) }
    }

    @ViewBuilder private func singleChanges(_ changed: [LessonWire.Lesson]) -> some View {
        MbSectionHeader(text: l10n.t("change-single-title")).padding(.horizontal, -Tokens.Space.s4)
        ForEach(changed, id: \.sessionId) { lesson in
            SchedBody(text: line(lesson.date, lesson.start, lesson.end, lesson.group.name))
        }
        MbSegmented(
            options: [
                MbOption(id: "keep", label: l10n.t("change-single-keep")),
                MbOption(id: "replace", label: l10n.t("change-single-replace")),
            ],
            selectedId: model.replaceSingleChanges ? "replace" : "keep"
        ) { model.replaceSingleChanges = $0 == "replace" }
    }
}
