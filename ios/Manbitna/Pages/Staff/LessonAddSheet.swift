import Observation
import SwiftUI

/// «+» on the office day (066 story 3; Android `LessonAddSheet`). The fields, the check, the teachers and rooms and the
/// once case are 039's own form; «كل أسبوع» is a 066 change: previewed, then confirmed.
@Observable @MainActor
final class LessonAddModel {
    let form: ExtraFormModel
    let regular: Bool
    var weekly = false
    var notifyFamilies = true
    private(set) var preview: LessonWire.Preview?
    private(set) var busy = false
    private(set) var failure: APIError?
    private(set) var notSaved = false

    private var clientId = ""
    private let service: any LessonChangeService
    private let subject: LessonSubject
    private let teacher: Sched.Ref?

    /// The day shown, the lesson hour the school starts with, and what the timetable shows (FR-026).
    init(
        service: any LessonChangeService, extra: any ExtraSessionsService, day: String, hours: LessonWire.Hours?,
        subject: LessonSubject, teacherName: String? = nil, start: String? = nil, regular: Bool = false
    ) {
        self.service = service
        self.subject = subject
        self.regular = regular
        self.weekly = regular
        form = ExtraFormModel(service: extra, office: true, date: LocalDate(iso: day))
        form.pickStart(start ?? hours?.start ?? "08:00")
        if let end = hours?.end { form.pickEnd(end) }
        if case .teacher(let id) = subject { teacher = .init(id: id, name: teacherName ?? "") } else { teacher = nil }
    }

    func load() async {
        await form.load()
        if case .group(let id) = subject { form.groupId = id }
        if case .room(let id) = subject { form.pickRoom(id) }
        if let teacher { form.pickTeacher(.init(id: teacher.id, name: teacher.name, free: true)) }
    }

    private var request: LessonWire.ChangeRequest? {
        guard !form.groupId.isEmpty, let date = form.date, form.timesValid else { return nil }
        return .init(
            action: .add, groupId: form.groupId, date: SchedDates.iso(date), start: form.start, end: form.end,
            teacherId: (form.teacherId ?? "").isEmpty ? nil : form.teacherId, roomId: form.roomId.isEmpty ? nil : form.roomId
        )
    }

    var canContinue: Bool { !busy && (weekly ? request != nil : form.canSubmit) }
    var canConfirm: Bool { !busy && preview?.weekly.allowed == true }

    /// Back to the fields.
    func edit() {
        preview = nil
        failure = nil
        notSaved = false
    }

    /// Once: saved at once, as an extra session, whose families are always told. True when done.
    func addOnce() async -> Bool {
        busy = true
        defer { busy = false }
        await form.submit()
        return form.outcome != nil
    }

    func showPreview() async {
        guard let request, !busy else { return }
        busy = true
        defer { busy = false }
        failure = nil
        do {
            preview = try await service.preview(request, regular: regular)
            clientId = UUID().uuidString.lowercased()
        } catch {
            failure = APIError.from(error)
        }
    }

    /// The change made, to offer its undo.
    func confirm() async -> String? {
        guard let request, let preview, canConfirm else { return nil }
        busy = true
        defer { busy = false }
        failure = nil
        notSaved = false
        do {
            return try await service.apply(.init(
                value1: request,
                value2: .init(
                    clientId: clientId, scope: .weekly, notifyFamilies: notifyFamilies,
                    fingerprints: .init(additionalProperties: preview.fingerprints.additionalProperties)
                )
            ), regular: regular).id
        } catch {
            let refusal = APIError.from(error)
            if case .transport = refusal { notSaved = true } else { failure = refusal }
            return nil
        }
    }
}

struct LessonAddSheet: View {
    @Bindable var model: LessonAddModel
    /// Every teacher, until the check says who is free.
    let teachers: [Sched.Ref]
    let format: PageFormat
    /// Done; the change to undo, when it was a weekly one.
    let done: (String?) -> Void

    @Environment(\.l10n) private var l10n
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        @Bindable var form = model.form
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            FailureBanner(failure: model.failure ?? form.failure, onRetry: form.loaded ? nil : { Task { await model.load() } }) {
                model.edit()
                form.clearFailure()
            }
            if let preview = model.preview {
                confirm(preview)
            } else if form.loaded {
                fields(form)
            } else if form.failure == nil {
                MbSkeleton(rows: 4)
            }
        }
        .padding(Tokens.Space.s4)
        .task { await model.load() }
        .task(id: form.checkKey) {
            if !form.checkKey.isEmpty { try? await Task.sleep(for: .milliseconds(300)) }
            guard !Task.isCancelled else { return }
            await form.runCheck()
        }
    }

    @ViewBuilder private func fields(_ form: ExtraFormModel) -> some View {
        @Bindable var form = form
        MbSelect(
            label: l10n.t("timetable-field-group"), options: form.groups.map { MbOption(id: $0.id, label: $0.name) },
            selectedId: form.groupId.isEmpty ? nil : form.groupId
        ) { form.groupId = $0 }
        let free = form.check?.freeTeachers?.map { Sched.Ref(id: $0.id, name: $0.name) } ?? teachers
        MbSelect(
            label: l10n.t("timetable-field-teacher"), options: form.check == nil && teachers.isEmpty ? [] : free.map { MbOption(id: $0.id, label: $0.name) },
            selectedId: form.teacherId
        ) { id in form.pickTeacher(.init(id: id, name: free.first { $0.id == id }?.name ?? "", free: true)) }
        MbSelect(
            label: l10n.t("timetable-field-room"),
            options: [MbOption(id: "", label: l10n.t("timetable-none"))] + form.rooms.map { MbOption(id: $0.id, label: $0.name) },
            selectedId: form.roomId
        ) { form.pickRoom($0) }
        SchedDateField(label: l10n.t("change-field-date"), value: $form.date, format: format)
        MbTimePicker(label: l10n.t("change-field-start"), time: Binding(get: { form.start }, set: { form.pickStart($0) }))
        MbTimePicker(label: l10n.t("change-field-end"), time: Binding(get: { form.end }, set: { form.pickEnd($0) }))
        if model.regular {
            MbBanner(kind: .info, text: l10n.t("wg-regular-scope-note"))
            MbRadioGroup(
                legend: l10n.t("change-when"),
                options: [MbOption(id: "weekly", label: l10n.t("change-weekly"))],
                selectedId: "weekly"
            ) { _ in model.weekly = true }
        } else {
            MbRadioGroup(
                legend: l10n.t("change-when"),
                options: [MbOption(id: "once", label: l10n.t("change-once")), MbOption(id: "weekly", label: l10n.t("change-weekly"))],
                selectedId: model.weekly ? "weekly" : "once"
            ) { model.weekly = $0 == "weekly" }
        }
        if !model.weekly {
            ForEach(Array((form.check?.findings ?? []).enumerated()), id: \.offset) { _, finding in
                MbBanner(kind: finding.blocks ? .error : .warning, text: finding.text)
            }
            SchedBody(text: l10n.t("change-add-once-hint"))
            MbSelect(
                label: l10n.t("extra-field-type"), options: form.types.map { MbOption(id: $0.id, label: $0.label) },
                selectedId: form.typeId
            ) { form.typeId = $0 }
            MbTextArea(
                label: l10n.t("extra-field-note"), text: $form.note, maxChars: ExtraFormModel.noteLimit,
                help: l10n.t("extra-field-note-hint"), error: form.noteTooLong ? l10n.t("extra-error-note-length") : nil
            )
        }
        MbButtonRow {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { dismiss() }
            MbButton(
                l10n.t(model.weekly ? "change-continue" : "change-add-confirm-once"), size: .wide, loading: model.busy,
                enabled: model.canContinue
            ) {
                Task {
                    if model.weekly { await model.showPreview() }
                    else if await model.addOnce() { done(nil) }
                }
            }
        }
    }

    @ViewBuilder private func confirm(_ preview: LessonWire.Preview) -> some View {
        ForEach(Array(preview.after.enumerated()), id: \.offset) { _, place in
            SchedHeading(text: [format.day(place.date), format.time(place.start, place.end), place.room?.name]
                .compactMap { $0 }.joined(separator: " · "))
        }
        let from = format.day(preview.weekly.from)
        SchedBody(text: preview.weekly.until.map { l10n.t("change-weekly-until", from, format.date($0)) }
            ?? l10n.t("change-weekly-from", from))
        ForEach(Array(preview.weekly.findings.enumerated()), id: \.offset) { _, finding in
            MbBanner(
                kind: finding.severity == .block ? .error : .warning,
                text: [finding.text, preview.weekly.clashWeek.map { format.day($0) }].compactMap { $0 }.joined(separator: " · ")
            )
        }
        if preview.weekly.teacherJoinsGroup == true { SchedBody(text: l10n.t("change-teacher-joins", from)) }
        if preview.weekly.prepared == .alsoChanged { SchedBody(text: l10n.t("change-prepared-also")) }
        if preview.weekly.prepared == .keptItsOwn { SchedBody(text: l10n.t("change-prepared-kept")) }
        let separator = l10n.language == .ar ? "، " : ", "
        if let told = preview.audience.teachers, !told.isEmpty {
            SchedBody(text: l10n.t("change-teachers-told", told.map(\.name).joined(separator: separator)))
        }
        if let groups = preview.audience.groups, !groups.isEmpty {
            MbCheckbox(
                label: format.digits.format(l10n.t(
                    "change-notify-families", groups.map(\.name).joined(separator: separator), preview.audience.pupils ?? 0
                )),
                isOn: $model.notifyFamilies
            )
        }
        if model.notSaved { MbBanner(kind: .error, text: l10n.t("change-not-saved")) }
        MbButtonRow {
            MbButton(l10n.t("action-cancel"), variant: .secondary, size: .wide) { model.edit() }
            MbButton(l10n.t("change-add-confirm-weekly"), size: .wide, loading: model.busy, enabled: model.canConfirm) {
                Task { if let change = await model.confirm() { done(change) } }
            }
        }
    }
}
