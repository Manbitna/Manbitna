import SwiftUI

/// «إضافة حصة إضافية» and its edit (039 US1, US4, US5; mockups 1.2, 2.4): step 1 when and where with the live
/// check under the room and the free-room chips, then step 2 type, optional reason and optional note. The
/// direction also picks the teacher (free teachers first) and may save a draft instead of applying at once.
struct ExtraFormView: View {
    @State private var model: ExtraFormModel
    let monthNames: String?
    let onBack: () -> Void
    let onOpen: (SchoolRoute) -> Void

    @State private var pickingTeacher = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(model: ExtraFormModel, monthNames: String?, onBack: @escaping () -> Void, onOpen: @escaping (SchoolRoute) -> Void) {
        _model = State(initialValue: model)
        self.monthNames = monthNames
        self.onBack = onBack
        self.onOpen = onOpen
    }

    private var editing: Bool { model.editingId != nil }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                if let outcome = model.outcome {
                    done(outcome, format)
                } else {
                    SchedBody(text: l10n.t("extra-form-lead"))
                    FailureBanner(failure: model.failure, onRetry: model.loaded ? nil : { Task { await model.load() } }) { model.clearFailure() }
                    if !model.editable { MbBanner(kind: .info, text: l10n.t("extra-error-not-editable")) }
                    if !model.loaded && model.failure == nil {
                        MbSkeleton(rows: 4)
                    } else if model.loaded {
                        switch model.step {
                        case .when: whenStep(format)
                        case .why: whyStep
                        }
                    }
                }
            }
            .mbPageTitle(l10n.t(editing ? "extra-edit-title" : "extra-add-action"))
            // A form: no pull (028 FR-037).
            .mbLoad(owner: model, refreshable: false) { await model.load() }
            .mbLoad(id: model.checkKey, owner: model, name: "check", refreshable: false) { () async -> Void in
                guard !model.checkKey.isEmpty else { return await model.runCheck() }
                try? await Task.sleep(for: .milliseconds(300))
                guard !Task.isCancelled else { return }
                await model.runCheck()
            }
            .mbBottomSheet(isPresented: $pickingTeacher, title: l10n.t("extra-picker-title")) { teacherPicker }
        }
    }

    // MARK: Step 1

    @ViewBuilder private func whenStep(_ format: PageFormat) -> some View {
        stepHeader(1, "extra-step-when")
        MbSelect(
            label: l10n.t("extra-field-group"), options: model.groups.map { MbOption(id: $0.id, label: $0.name) },
            selectedId: model.groupId.isEmpty ? nil : model.groupId, enabled: !model.groupLocked && model.editable
        ) { model.groupId = $0 }
        if !model.office { MbFieldMessage(text: l10n.t("extra-field-group-hint")) }
        SchedDateField(label: l10n.t("extra-field-date"), value: $model.date, format: format)
            .disabled(!model.editable)
        MbFieldMessage(text: l10n.t("extra-field-date-hint"))
        HStack(alignment: .top, spacing: Tokens.Space.s3) {
            MbTextField(label: l10n.t("extra-field-start"), text: $model.start, kind: .time, enabled: model.editable)
            MbTextField(label: l10n.t("extra-field-end"), text: $model.end, kind: .time, enabled: model.editable)
        }
        if !model.start.isEmpty && !model.end.isEmpty && !model.timesValid {
            MbFieldMessage(text: l10n.t("timetable-error-time-order"), isError: true)
        }
        if model.office { teacherField }
        MbSelect(
            label: l10n.t("extra-field-room"),
            options: [MbOption(id: "", label: l10n.t("extra-room-none"))] + model.rooms.map { MbOption(id: $0.id, label: $0.name) },
            selectedId: model.roomId, enabled: model.editable
        ) { model.pickRoom($0) }
        if let free = model.check?.freeRooms, !free.isEmpty {
            Text(verbatim: l10n.t("extra-free-rooms")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                ForEach(free) { room in
                    ExtraChoiceChip(label: room.name, selected: model.roomId == room.id) { model.pickRoom(room.id) }
                }
            }
        }
        if let check = model.check { ExtraCheckBlock(check: check) }
        HStack(spacing: Tokens.Space.s2) {
            MbButton(l10n.t("extra-form-cancel"), variant: .secondary, action: onBack)
            MbButton(l10n.t("extra-step-next"), size: .wide, enabled: model.canContinue) { model.next() }
                .accessibilityIdentifier("extra.next")
        }
    }

    private var teacherField: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s1) {
            Text(verbatim: l10n.t("extra-field-teacher")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbListCard {
                MbListRow(
                    primary: model.teacherName ?? l10n.t("extra-picker-title"), showDivider: false,
                    onTap: model.check?.freeTeachers == nil || !model.editable ? nil : { pickingTeacher = true },
                    leading: { MbIconTile(icon: "user") }, trailing: { MbChevron() }
                )
            }
        }
    }

    private var teacherPicker: some View {
        let all = model.check?.teachersFreeFirst ?? []
        let free = all.filter(\.free), busy = all.filter { !$0.free }
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if !free.isEmpty {
                MbSectionHeader(text: l10n.t("extra-teachers-free"))
                MbListCard {
                    ForEach(free) { teacher in pickerRow(teacher, last: teacher.id == free.last?.id) }
                }
            }
            if !busy.isEmpty {
                MbSectionHeader(text: l10n.t("extra-teachers-busy"))
                MbListCard {
                    ForEach(busy) { teacher in pickerRow(teacher, last: teacher.id == busy.last?.id) }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }

    private func pickerRow(_ teacher: Extra.TeacherChoice, last: Bool) -> some View {
        MbListRow(
            primary: teacher.name, secondary: teacher.free ? nil : teacher.whyNot, showDivider: !last,
            onTap: {
                model.pickTeacher(teacher)
                pickingTeacher = false
            },
            trailing: { if model.teacherId == teacher.id { MbIconImage(name: "check", color: theme.colors.mainText) } }
        )
    }

    // MARK: Step 2

    @ViewBuilder private var whyStep: some View {
        stepHeader(2, "extra-step-why")
        Text(verbatim: l10n.t("extra-field-type")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
        MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
            ForEach(model.types) { type in
                ExtraChoiceChip(label: type.label, selected: model.typeId == type.id) { model.typeId = type.id }
            }
        }
        MbTextArea(
            label: l10n.t("extra-field-reason"), text: $model.reason, maxChars: ExtraFormModel.reasonLimit,
            help: l10n.t("extra-field-reason-hint"), error: model.reasonTooLong ? l10n.t("extra-error-reason-length") : nil
        )
        MbTextArea(
            label: l10n.t("extra-field-note"), text: $model.note, maxChars: ExtraFormModel.noteLimit,
            help: l10n.t("extra-field-note-hint"), error: model.noteTooLong ? l10n.t("extra-error-note-length") : nil
        )
        if editing {
            MbFieldMessage(text: l10n.t("extra-edit-families-hint"))
        } else {
            MbFieldMessage(text: l10n.t(model.office ? "extra-form-footer-office" : "extra-form-footer-teacher"))
        }
        if editing {
            MbButton(l10n.t("extra-edit-submit"), size: .wide, loading: model.submitting, enabled: model.canSubmit) {
                Task { await model.submit() }
            }
        } else if model.office {
            MbButton(l10n.t("extra-apply-now"), size: .wide, loading: model.submitting, enabled: model.canSubmit) {
                Task { await model.submit() }
            }
            MbButton(l10n.t("extra-save-draft"), variant: .secondary, size: .wide, enabled: model.canSubmit) {
                Task { await model.submit(draft: true) }
            }
        } else {
            MbButton(l10n.t("extra-submit"), size: .wide, loading: model.submitting, enabled: model.canSubmit) {
                Task { await model.submit() }
            }
            .accessibilityIdentifier("extra.submit")
        }
        MbButton(l10n.t("extra-step-when"), variant: .quiet, icon: "arrow-right") { model.step = .when }
    }

    private func stepHeader(_ number: Int, _ key: String) -> some View {
        Text(verbatim: "\(number). \(l10n.t(key))").mbText(theme.type.heading).foregroundStyle(theme.colors.fg)
            .accessibilityAddTraits(.isHeader)
    }

    // MARK: Done

    @ViewBuilder private func done(_ outcome: ExtraFormModel.Outcome, _ format: PageFormat) -> some View {
        switch outcome {
        case .added(let session):
            MbBanner(kind: .success, text: l10n.t(model.office ? "extra-added-banner-office" : "extra-added-banner"))
            summary(session, format)
        case .updated(let session):
            MbBanner(kind: .success, text: l10n.t("extra-updated-banner"))
            summary(session, format)
        case .draft:
            MbBanner(kind: .success, text: l10n.t("extra-draft-banner"))
        }
        MbButton(l10n.t(model.office ? "extra-form-back-list" : "extra-form-back"), variant: .secondary, size: .wide, action: onBack)
    }

    private func summary(_ session: Extra.Session, _ format: PageFormat) -> some View {
        MbListCard {
            MbListRow(
                primary: session.group.name,
                secondary: [format.date(session.date), format.time(session.from, session.to), session.room?.name, session.type.label]
                    .compactMap { $0 }.joined(separator: " · "),
                showDivider: false, onTap: { onOpen(session.route) },
                leading: { MbIconTile(icon: "plus") }, trailing: { MbChevron() }
            )
        }
    }
}
