import SwiftUI

private func changeKindKey(_ kind: String) -> String {
    switch kind {
    case "room": "changes-kind-room"
    case "time": "changes-kind-time"
    case "teacher": "changes-kind-teacher"
    case "cancel": "changes-kind-cancel"
    case "restore": "changes-kind-restore"
    default: "changes-kind-add"
    }
}

/// P30 Changes ("Drafts to publish"). Port of Android `ChangesScreen`: the sessions of a week, each one
/// open to a one-off change; the extra session; the drafts waiting (changes and holidays), and previewing
/// and publishing the chosen ones together. A draft changes nothing until it is published.
struct ChangesView: View {
    private enum Target: Equatable {
        case new
        case session(String)
    }

    @State private var model: ChangesModel
    let from: String
    let to: String
    let initialSessionId: String?
    let monthNames: String?
    var onCancelSession: ((String) -> Void)?

    @State private var target: Target?
    @Environment(\.l10n) private var l10n

    init(model: ChangesModel, from: String, to: String, initialSessionId: String?, monthNames: String?, onCancelSession: ((String) -> Void)? = nil) {
        _model = State(initialValue: model)
        self.from = from
        self.to = to
        self.initialSessionId = initialSessionId
        self.monthNames = monthNames
        self.onCancelSession = onCancelSession
    }

    var body: some View {
        PageFormatReader(monthNames: monthNames) { format in
            SchedPage {
                FailureBanner(failure: model.failure, onRetry: { Task { await load() } }) { model.clearFailure() }
                NoticeBanner(text: noticeText, onClose: model.clearNotice)
                sessionsSection(format)
                draftsSection(format)
                previewSection(format)
            }
            .mbLoad(id: "\(from)/\(to)", owner: model) { await load(); return model.failure == nil }
            .toolbar { ToolbarItem(placement: .topBarTrailing) { MbIconButton(icon: "plus", label: l10n.t("changes-new-session")) { target = .new } } }
            .mbBottomSheet(
                isPresented: Binding(get: { target != nil }, set: { if !$0 { target = nil } }),
                title: l10n.t(session == nil ? "changes-new-title" : "changes-change-title")
            ) {
                ChangeDraftSheet(model: model, session: session, format: format) { target = nil }
                    .id(session?.id ?? "new")
                // 038 FR-047: cancelling has its own confirmation, applied at once.
                if let session, let onCancelSession {
                    MbButton(l10n.t("session-cancel-action"), variant: .danger, size: .wide) {
                        target = nil
                        onCancelSession(session.id)
                    }
                    .padding(.horizontal, Tokens.Space.s4)
                    .padding(.bottom, Tokens.Space.s4)
                }
            }
        }
    }

    private var session: Sched.Session? {
        if case .session(let id) = target { model.sessions.first { $0.id == id } } else { nil }
    }

    private var noticeText: String? {
        switch model.notice {
        case .drafted: l10n.t("changes-notice-drafted")
        case .discarded: l10n.t("changes-notice-discarded")
        case .published: l10n.t("changes-notice-published")
        case nil: nil
        }
    }

    private func load() async {
        await model.load(from: from, to: to)
        if let initialSessionId, target == nil, model.sessions.contains(where: { $0.id == initialSessionId }) {
            target = .session(initialSessionId)
        }
    }

    @ViewBuilder private func sessionsSection(_ format: PageFormat) -> some View {
        MbSectionHeader(text: l10n.t("changes-section-sessions")).padding(.horizontal, -Tokens.Space.s4)
        if model.sessions.isEmpty {
            if model.answered && !model.loading { MbEmptyState(text: l10n.t("schedule-family-empty"), icon: "calendar-days") }
        } else {
            LazyVStack(spacing: 0) {
                ForEach(model.sessions) { item in
                    MbListRow(
                        primary: item.groupLabel,
                        secondary: [format.date(item.date), item.roomName, item.teacherName].compactMap { $0 }.joined(separator: " · "),
                        onTap: { target = .session(item.id) },
                        trailing: { BidiTimeText(text: "\(item.startTime)–\(item.endTime)") }
                    )
                }
            }
            .padding(.horizontal, -Tokens.Space.s4)
        }
    }

    @ViewBuilder private func draftsSection(_ format: PageFormat) -> some View {
        let count = model.draftChanges.count + model.draftExceptions.count
        MbSectionHeader(text: l10n.t("changes-drafts-link"), count: count > 0 ? format.number(count) : nil)
            .padding(.horizontal, -Tokens.Space.s4)
        if count > 0 { MbFieldMessage(text: format.t("changes-drafts-waiting", count)) }
        ForEach(model.draftChanges) { change in
            HStack(spacing: Tokens.Space.s2) {
                MbCheckbox(
                    label: "\(l10n.t(changeKindKey(change.kind))) · \(change.reason)",
                    isOn: Binding(get: { model.selectedChangeIds.contains(change.id) }, set: { _ in model.toggleChange(change.id) })
                )
                MbButton(l10n.t("changes-discard"), variant: .quiet) { Task { await model.discard(change.id) } }
            }
        }
        if !model.draftExceptions.isEmpty {
            MbSectionHeader(text: l10n.t("changes-section-exceptions")).padding(.horizontal, -Tokens.Space.s4)
            ForEach(model.draftExceptions) { exception in
                MbCheckbox(
                    label: "\(exception.label) (\(format.t("calendar-range", format.date(exception.startsOn), format.date(exception.endsOn))))",
                    isOn: Binding(get: { model.selectedExceptionIds.contains(exception.id) }, set: { _ in model.toggleException(exception.id) })
                )
            }
            MbFieldMessage(text: l10n.t("changes-exceptions-edit"))
        }
        if model.hasSelection {
            HStack(spacing: Tokens.Space.s2) {
                MbButton(l10n.t("changes-preview-action"), variant: .secondary, loading: model.loading) {
                    Task { await model.previewPublish() }
                }
                MbButton(l10n.t("changes-publish-action"), loading: model.loading) { Task { await model.publishSelected() } }
            }
        }
    }

    @ViewBuilder private func previewSection(_ format: PageFormat) -> some View {
        if let preview = model.preview {
            MbSectionHeader(text: l10n.t("changes-preview-title")).padding(.horizontal, -Tokens.Space.s4)
            VStack(spacing: 0) {
                row("timetable-preview-students", preview.studentCount, format)
                row("timetable-preview-guardians", preview.guardianCount, format)
                row("changes-preview-created", preview.created, format)
                row("changes-preview-updated", preview.updated, format)
                row("changes-preview-cancelled", preview.cancelled, format)
                MbListRow(
                    primary: l10n.t("changes-preview-period"),
                    secondary: format.t("calendar-range", format.date(preview.affectedFrom), format.date(preview.affectedTo))
                )
            }
            .padding(.horizontal, -Tokens.Space.s4)
        }
    }

    private func row(_ key: String, _ value: Int, _ format: PageFormat) -> some View {
        MbListRow(primary: l10n.t(key), trailing: { BidiTimeText(text: format.number(value)) })
    }
}

/// The sheet that drafts one change: for a session, its room, time, teacher, cancellation or restoration;
/// without one, an extra session. A written reason of at least three characters is required.
private struct ChangeDraftSheet: View {
    let model: ChangesModel
    let session: Sched.Session?
    let format: PageFormat
    let onDone: () -> Void

    @State private var kind: String
    @State private var reason = ""
    @State private var roomId: String
    @State private var teacherId: String
    @State private var start: String
    @State private var end: String
    @State private var groupId: String
    @State private var date: LocalDate?
    @Environment(\.l10n) private var l10n

    init(model: ChangesModel, session: Sched.Session?, format: PageFormat, onDone: @escaping () -> Void) {
        self.model = model
        self.session = session
        self.format = format
        self.onDone = onDone
        _kind = State(initialValue: session == nil ? "add" : "room")
        _roomId = State(initialValue: session?.roomId ?? "")
        _teacherId = State(initialValue: session?.teacherId ?? "")
        _start = State(initialValue: session?.startTime ?? "08:00")
        _end = State(initialValue: session?.endTime ?? "09:00")
        _groupId = State(initialValue: session?.groupId ?? model.groups.first?.id ?? "")
        _date = State(initialValue: session.flatMap { LocalDate(iso: $0.date) })
    }

    private var kinds: [String] { session == nil ? ["add"] : ["room", "time", "teacher"] }
    private var usesRoom: Bool { kind == "room" || kind == "add" }
    private var usesTeacher: Bool { kind == "teacher" || kind == "add" }
    private var usesTime: Bool { kind == "time" || kind == "add" }

    var body: some View {
        let errors = model.fieldErrors
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            FailureBanner(failure: model.failure) { model.clearFailure() }
            if let session {
                SchedBody(text: "\(session.groupLabel) · \(format.date(session.date)) · \(format.time(session.startTime, session.endTime))")
            }
            MbSelect(
                label: l10n.t("changes-field-kind"), options: kinds.map { MbOption(id: $0, label: l10n.t(changeKindKey($0))) },
                selectedId: kind
            ) { kind = $0 }
            if usesRoom {
                MbSelect(
                    label: l10n.t("changes-field-room"),
                    options: [MbOption(id: "", label: l10n.t("changes-no-room"))] + model.rooms.map { MbOption(id: $0.id, label: $0.name) },
                    selectedId: roomId
                ) { roomId = $0 }
            }
            if usesTeacher {
                MbSelect(
                    label: l10n.t("changes-field-teacher"),
                    options: [MbOption(id: "", label: l10n.t("changes-no-teacher"))] + model.teachers.map { MbOption(id: $0.id, label: $0.name) },
                    selectedId: teacherId
                ) { teacherId = $0 }
            }
            if usesTime {
                MbTextField(label: l10n.t("changes-field-start"), text: $start, kind: .time, error: errors["start_time"])
                MbTextField(label: l10n.t("changes-field-end"), text: $end, kind: .time, error: errors["end_time"])
            }
            if kind == "add" {
                if !model.groups.isEmpty {
                    MbSelect(
                        label: l10n.t("changes-field-group"), options: model.groups.map { MbOption(id: $0.id, label: $0.name) },
                        selectedId: groupId.isEmpty ? nil : groupId
                    ) { groupId = $0 }
                }
                SchedDateField(label: l10n.t("changes-field-date"), value: $date, format: format, error: errors["session_date"])
            }
            MbTextArea(label: l10n.t("changes-form-title"), text: $reason, error: errors["reason"], required: true)
            MbButton(
                l10n.t("changes-draft-action"), loading: model.loading,
                enabled: ChangesModel.isReasonValid(reason) && (kind != "add" || (date != nil && !groupId.isEmpty))
            ) {
                Task {
                    let ok = await model.draft(Sched.ChangeDraft(
                        kind: kind, sessionId: session?.id, reason: reason.schedTrimmed, roomId: usesRoom ? roomId : nil,
                        startTime: usesTime ? start : nil, endTime: usesTime ? end : nil, teacherId: usesTeacher ? teacherId : nil,
                        groupId: kind == "add" ? groupId : nil, sessionDate: kind == "add" ? date.map { SchedDates.iso($0) } : nil
                    ))
                    if ok { onDone() }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }
}
