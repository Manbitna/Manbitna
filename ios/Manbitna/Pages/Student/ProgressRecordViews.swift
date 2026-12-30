import SwiftUI

/// Records, corrects, voids or practises one lesson of the pupil on screen (029 FR-031). Port of Android `RecordSheet`.
struct ProgressRecordSheet: ViewModifier {
    let model: StudentProgressModel
    let toasts: MbToastState
    @Environment(\.l10n) private var l10n

    func body(content: Content) -> some View {
        content.mbBottomSheet(
            isPresented: Binding(get: { model.task != nil }, set: { if !$0, model.task != nil { Task { await model.closeTask() } } }),
            title: model.task.map(title)
        ) {
            if let task = model.task {
                RecordForm(model: model, task: task)
            }
        } footer: {
            if let task = model.task { footer(task) }
        }
    }

    private func title(_ task: RecordTask) -> String {
        switch task.kind {
        case .record: l10n.t("progress-add")
        case .correct: l10n.t("progress-correct")
        case .void: l10n.t("progress-void")
        case .practise: l10n.t("progress-add-practice")
        }
    }

    private func footer(_ task: RecordTask) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            SaveMessage(draft: task.draft) { save(task) }
            buttons(task)
        }
    }

    private func buttons(_ task: RecordTask) -> some View {
        MbButtonRow(more: more(task)) {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { Task { await model.closeTask() } }
            MbButton(
                task.kind == .void ? l10n.t("progress-void") : l10n.t("progress-save"),
                variant: task.kind == .void ? .dangerFill : .primary, size: .wide,
                loading: task.draft.saving, enabled: !task.writesLesson || task.options != nil
            ) { save(task) }
                .accessibilityIdentifier("record.save")
        }
    }

    private func more(_ task: RecordTask) -> [MbDataAction] {
        guard task.kind == .correct, let lesson = task.lesson else { return [] }
        var actions: [MbDataAction] = []
        if task.assigned {
            actions.append(MbDataAction(label: l10n.t("progress-add-practice"), icon: "refresh-cw") {
                model.practise(lesson, about: task.about, today: task.options?.today ?? task.draft.date)
            })
        }
        actions.append(MbDataAction(label: l10n.t("progress-void"), icon: "circle-x", danger: true) { model.void(lesson, about: task.about) })
        return actions
    }

    private func save(_ task: RecordTask) {
        Task {
            guard await model.save(task) else { return }
            let notice = switch task.kind {
            case .record: "progress-notice-recorded"
            case .correct: "progress-notice-corrected"
            case .void: "progress-notice-voided"
            case .practise: "progress-notice-practised"
            }
            toasts.show(l10n.t(notice))
        }
    }
}

private struct RecordForm: View {
    let model: StudentProgressModel
    let task: RecordTask
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        @Bindable var draft = task.draft
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if !task.about.isEmpty { ProgressLine(text: task.about, strong: true) }
            if task.writesLesson {
                if let options = task.options {
                    MbDateField(label: l10n.t("progress-date"), iso: $draft.date, error: draft.refused["date"])
                    LessonFields(draft: draft, kinds: options.kinds, surahs: options.surahs) { next in
                        Task { await draft.step(to: next, studentId: model.studentId, service: model.service) }
                    }
                } else if let failure = task.failure {
                    MbBanner(kind: .error, text: failure.message(l10n), actionLabel: l10n.t("sync-retry"), onAction: { Task { await model.prepare(task) } })
                } else {
                    MbSkeleton(rows: 4)
                }
            }
            if task.kind == .void {
                Text(verbatim: l10n.t("progress-void-effect")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if task.kind == .practise {
                MbTextField(
                    label: l10n.t("progress-count"), text: $draft.count, kind: .number, help: l10n.t("progress-count-help"),
                    error: draft.refused["count"], required: true, keyboard: .numbersAndPunctuation
                )
                MbDateField(label: l10n.t("progress-date"), iso: $draft.date, error: draft.refused["date"])
            }
            if task.kind != .record, !task.writesLesson || task.options != nil {
                MbTextField(label: l10n.t("progress-reason"), text: $draft.reason, error: draft.refused["reason"], required: task.kind != .practise)
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Why the last save did not go through. Without a connection the values stay and are sent again (029 FR-036).
private struct SaveMessage: View {
    let draft: LessonDraft
    var dateHere = false
    let onResend: () -> Void
    @Environment(\.l10n) private var l10n

    var body: some View {
        switch draft.problem {
        case nil: EmptyView()
        case .notSaved:
            MbBanner(kind: .error, text: l10n.t("recitation-not-saved"), actionLabel: l10n.t("recitation-resend"), onAction: onResend)
        case .reused: MbBanner(kind: .warning, text: l10n.t("recitation-reused"))
        case .refused(let failure): MbBanner(kind: .error, text: failure.message(l10n))
        }
        if dateHere, let error = draft.refused["date"] { MbFieldMessage(text: error, isError: true) }
    }
}

/// The passage and the figures of one lesson, the same on the class sheet and on a pupil's page (029 FR-032, FR-034).
private struct LessonFields: View {
    @Bindable var draft: LessonDraft
    let kinds: [ProgressWire.Kind]
    let surahs: [ProgressWire.Surah]
    /// A save led to this pupil: the mark takes the keyboard, or the page when no passage is proposed.
    var takesKeyboard = false
    let onStep: (ProgressWire.PassageRef) -> Void

    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if !draft.typedPassage, draft.choice != nil || !draft.choosing { stepper }
            if draft.choosing {
                MbTextField(label: l10n.t("progress-page"), text: $draft.page, kind: .number, autofocus: takesKeyboard && draft.choice == nil)
                MbSelect(
                    label: l10n.t("progress-surah"),
                    options: [MbOption(id: "", label: l10n.t("progress-surah-none"))]
                        + surahs.map { MbOption(id: String($0.number), label: "\(digits.format($0.number)) · \($0.name)") },
                    selectedId: draft.surah
                ) { draft.surah = $0 }
                pair {
                    MbTextField(label: l10n.t("progress-from"), text: $draft.from, kind: .number)
                } _: {
                    MbTextField(label: l10n.t("progress-to"), text: $draft.to, kind: .number)
                }
            }
            if let error = draft.refused["passage"] { MbFieldMessage(text: error, isError: true) }
            pair {
                MbTextField(
                    label: l10n.t("progress-mark-short"), text: $draft.mark, kind: .number, error: draft.refused["mark"], autofocus: takesKeyboard && draft.choice != nil
                )
                .accessibilityIdentifier("record.mark")
            } _: {
                MbTextField(label: l10n.t("recitation-errors"), text: $draft.errors, kind: .number, error: draft.refused["errors"])
            }
            pair {
                MbTextField(label: l10n.t("recitation-prompts"), text: $draft.prompts, kind: .number, error: draft.refused["prompts"])
            } _: {
                MbTextField(label: l10n.t("progress-repetition"), text: $draft.target, kind: .number, error: draft.refused["target"])
            }
            MbSelect(
                label: l10n.t("progress-kind"), options: kinds.map { MbOption(id: $0.key, label: $0.label) },
                selectedId: draft.kind, error: draft.refused["kind"]
            ) { draft.kind = $0 }
        }
    }

    /// Short fields side by side.
    private func pair(@ViewBuilder _ first: () -> some View, @ViewBuilder _ second: () -> some View) -> some View {
        HStack(alignment: .top, spacing: Tokens.Space.s3) {
            first()
            second()
        }
    }

    /// The passage between its neighbours in the pupil's learning unit, and the way to any other.
    private var stepper: some View {
        VStack(spacing: 0) {
            HStack(spacing: Tokens.Space.s2) {
                ProgressStepButton(icon: "chevron-left", label: l10n.t("recitation-previous"), enabled: draft.choice?.previous != nil) {
                    if let previous = draft.choice?.previous { onStep(previous) }
                }
                Text(verbatim: draft.choice?.label ?? l10n.t("recitation-no-passage"))
                    .mbText(theme.type.bodyStrong).foregroundStyle(draft.choice == nil ? theme.colors.fg2 : theme.colors.fg)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity)
                    .accessibilityIdentifier("record.passage")
                ProgressStepButton(icon: "chevron-right", label: l10n.t("recitation-next"), enabled: draft.choice?.next != nil) {
                    if let next = draft.choice?.next { onStep(next) }
                }
            }
            if !draft.choosing {
                MbButton(l10n.t("progress-passage-other"), variant: .quiet) { draft.choosing = true }
            }
        }
    }
}

/// تسميع المجموعة (029 FR-032 to FR-036): one pupil after the other, each saved on their own. Port of Android
/// `RecitationScreen`.
struct RecitationPage: View {
    let page: StudentPageContext
    @State private var model: RecitationModel
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(page: StudentPageContext, groupId: String) {
        self.page = page
        _model = State(initialValue: RecitationModel(
            service: StudentProgressService(client: page.app.api.progress, membershipId: page.membershipId), groupId: groupId,
            onFailure: { page.report($0) }
        ))
    }

    /// One unit for the pupils nobody chose one for (061 FR-032).
    private func groupUnit(_ sheet: ProgressWire.RecitationSheet) -> some View {
        @Bindable var model = model
        return VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: sheet.missing ?? "").mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            MbSelect(
                label: l10n.t("progress-unit"),
                options: (sheet.unitChoices ?? []).map { MbOption(id: $0.value, label: $0.label) },
                selectedId: model.groupUnit
            ) { model.groupUnit = $0 }
            if model.groupUnit == "verses" {
                MbTextField(label: l10n.t("progress-unit-size"), text: $model.groupSize, kind: .number, help: l10n.t("progress-unit-size-help"))
            }
            MbButton(l10n.t("progress-group-apply"), loading: model.groupSaving) { Task { await model.applyGroupUnit() } }
                .disabled(model.groupUnit.isEmpty || (model.groupUnit == "verses" && model.groupSize.isEmpty))
        }
        .padding(Tokens.Space.s4)
        .background(theme.colors.surface, in: RoundedRectangle(cornerRadius: Tokens.Radius.panel))
        .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.panel).stroke(theme.colors.line, lineWidth: Tokens.Size.hair))
    }

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                    if let failure = model.failure {
                        MbBanner(kind: .error, text: failure.message(l10n), actionLabel: l10n.t("sync-retry"), onAction: { Task { await model.load() } })
                    }
                    if let sheet = model.sheet {
                        Text(verbatim: sheet.groupLabel).mbText(theme.type.body).foregroundStyle(theme.colors.fg2)
                        if sheet.pupils.isEmpty {
                            MbEmptyState(text: l10n.t("sched-empty-roster"))
                        } else {
                            MbDateField(label: l10n.t("progress-date"), iso: Binding(get: { sheet.date }, set: { day in Task { await model.setDate(day) } }))
                        }
                        if !(sheet.missing ?? "").isEmpty { groupUnit(sheet) }
                        ForEach(sheet.pupils, id: \.studentId) { PupilCard(model: model, sheet: sheet, pupil: $0).id($0.studentId) }
                    } else if model.failure == nil {
                        MbSkeleton(rows: 5)
                    }
                }
                .padding(Tokens.Space.s4)
            }
            .scrollDismissesKeyboard(.interactively)
            // Saving leads to the next pupil: on screen, with the keyboard in their mark (FR-033).
            .onChange(of: model.advancedTo) { _, next in
                guard let next else { return }
                withAnimation(reduceMotion ? nil : .snappy(duration: 0.2)) { proxy.scrollTo(next, anchor: .top) }
            }
        }
        .background(theme.colors.bg)
        // The number pad has no return key and covers the card's own button.
        .toolbar {
            ToolbarItemGroup(placement: .keyboard) {
                Spacer()
                if let open = model.open {
                    Button(l10n.t("recitation-save")) { Task { await model.save(open) } }
                        .fontWeight(.semibold)
                        .disabled(model.drafts[open]?.saving == true)
                        .accessibilityIdentifier("record.keyboard.save")
                }
            }
        }
        .mbLoad(owner: model, name: "recitation") { await model.load(); return model.failure == nil }
    }
}

/// One pupil: who, what the date already holds, and the fields when it is their turn.
private struct PupilCard: View {
    let model: RecitationModel
    let sheet: ProgressWire.RecitationSheet
    let pupil: ProgressWire.RecitationPupil
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    var body: some View {
        let writable = model.writable(pupil)
        let open = writable && model.open == pupil.studentId
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if writable {
                Button { model.toggle(pupil.studentId) } label: { head(writable: true, open: open) }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(open ? [.isButton, .isSelected] : .isButton)
            } else {
                head(writable: false, open: false).accessibilityElement(children: .combine)
            }
            if open, let draft = model.drafts[pupil.studentId] {
                LessonFields(draft: draft, kinds: sheet.kinds, surahs: sheet.surahs, takesKeyboard: model.advancedTo == pupil.studentId) { next in
                    Task { await draft.step(to: next, studentId: pupil.studentId, service: model.service) }
                }
                // Beside the button that was tapped: the top of a tall form is off the screen by then.
                SaveMessage(draft: draft, dateHere: true, onResend: save)
                MbButton(l10n.t("recitation-save"), size: .wide, loading: draft.saving, action: save)
                    .accessibilityIdentifier("record.save")
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .progressPanel()
    }

    private func save() { Task { await model.save(pupil.studentId) } }

    private func head(writable: Bool, open: Bool) -> some View {
        HStack(spacing: Tokens.Space.s2) {
            VStack(alignment: .leading, spacing: Tokens.Space.s1) {
                Text(verbatim: pupil.name).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
                if !pupil.absent { line(pupil.unitLabel) }
                ForEach(pupil.recorded, id: \.lessonId) { lesson in
                    HStack(spacing: Tokens.Space.s2) {
                        MbStatusChip(kind: .present, label: l10n.t("recitation-recorded"))
                        Text(verbatim: [lesson.label, lesson.mark ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
                            .mbText(theme.type.body).foregroundStyle(theme.colors.fg)
                    }
                }
                if writable, !open, !pupil.recorded.isEmpty { line(l10n.t("recitation-again")) }
            }
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
            if pupil.absent { MbStatusChip(kind: .absent, label: sheet.absentLabel) }
            if writable { MbIconImage(name: open ? "chevron-up" : "chevron-down", size: Tokens.Size.iconSm, color: theme.colors.fg2) }
        }
        .contentShape(Rectangle())
    }

    private func line(_ text: String) -> some View {
        Text(verbatim: text).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
    }
}
