import Observation
import SwiftUI

// 040 behaviour notes US3/US5 (FR-019 to FR-023, FR-027 to FR-029): one note for the direction or its author.
// The director acknowledges, forwards, sets a follow-up, records a call and withdraws; the author corrects or
// withdraws while the school allows it (`canCorrect`, `canWithdraw`). Both talk in the staff thread. Every action
// is an event the school records; the app shows what the school answers.

@Observable @MainActor
final class NoteDetailModel {
    private(set) var detail: BehaviourWire.NoteDetail?
    private(set) var messages: [BehaviourWire.StaffMessage] = []
    private(set) var failure: APIError?
    private(set) var actionFailure: APIError?
    private(set) var busy = false
    /// The Fluent id of what the last action did, in its own words (FR-047).
    private(set) var notice: String?
    let noteId: String
    let service: BehaviourService

    init(service: BehaviourService, noteId: String) {
        self.service = service
        self.noteId = noteId
    }

    var note: BehaviourWire.Note? { detail?.value1 }
    var latest: BehaviourWire.Version? { detail?.value2.versions.max { $0.version < $1.version } }
    var withdrawn: Bool { note?.status == .withdrawn }

    /// Reads the note (the school records the staff read) and its staff thread.
    func load() async {
        do throws(APIError) {
            detail = try await service.note(noteId)
            messages = try await service.staffMessages(noteId)
            failure = nil
        } catch {
            failure = error
        }
    }

    /// One action; the school answers with the note as it now stands.
    func run(_ done: String, _ action: @escaping @MainActor () async throws(APIError) -> BehaviourWire.NoteDetail) async -> Bool {
        guard !busy else { return false }
        busy = true
        actionFailure = nil
        notice = nil
        defer { busy = false }
        do throws(APIError) {
            detail = try await action()
            notice = done
            return true
        } catch {
            actionFailure = error
            return false
        }
    }

    /// The outcome of a call was recorded on the note.
    func callSaved(_ detail: BehaviourWire.NoteDetail) {
        self.detail = detail
        notice = "behaviour-notice-call-saved"
    }

    func sendMessage(_ text: String, id: String) async -> Bool {
        guard !busy else { return false }
        busy = true
        actionFailure = nil
        notice = nil
        defer { busy = false }
        do throws(APIError) {
            let sent = try await service.sendStaffMessage(noteId, messageId: id, text: text)
            if !messages.contains(where: { $0.id == sent.id }) { messages.append(sent) }
            notice = "behaviour-notice-message-sent"
            return true
        } catch {
            actionFailure = error
            return false
        }
    }
}

struct NoteDetailView: View {
    let context: PageContext
    let director: Bool

    private enum Sheet: String, Identifiable {
        case forward, followUp, call, correct, withdraw
        var id: String { rawValue }
    }

    @State private var model: NoteDetailModel
    @State private var sheet: Sheet?
    @State private var cancellingFollowUp = false
    @WrittenDates private var dates
    @State private var message = ""
    /// One id per message being written: a retry is the same message.
    @State private var messageId = UUIDv7.string()
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n
    @Environment(\.schoolDigits) private var digits

    init(context: PageContext, service: BehaviourService, noteId: String, director: Bool) {
        self.context = context
        self.director = director
        _model = State(initialValue: NoteDetailModel(service: service, noteId: noteId))
    }

    private var school: BehaviourSchool { context.behaviourSchool }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Tokens.Space.s3) {
                if let failure = model.failure, model.detail == nil {
                    MbBanner(kind: .error, text: failure.userMessage(l10n), actionLabel: l10n.t("sync-retry"),
                             onAction: { Task { await model.load() } })
                }
                if let note = model.note {
                    card(note)
                    if let failure = model.actionFailure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
                    if let notice = model.notice {
                        MbBanner(kind: .success, text: l10n.t(notice)).accessibilityIdentifier("behaviour.detail.notice")
                    }
                    actions(note)
                    if director && !model.withdrawn, let day = note.followUpOn { followUp(day) }
                    history
                    staffThread
                } else if model.failure == nil {
                    MbSkeleton(rows: 4)
                }
            }
            .padding(Tokens.Space.s4)
        }
        .background(theme.colors.bg)
        .navigationTitle(model.note.map { l10n.t("behaviour-detail-title", $0.studentName) } ?? "")
        .mbLoad(owner: model) { await model.load(); return model.failure == nil }
        .sheet(item: $sheet) { which in
            NavigationStack {
                ScrollView { sheetContent(which) }
                    .background(theme.colors.raised)
                    .navigationTitle(sheetTitle(which))
                    .navigationBarTitleDisplayMode(.inline)
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) { Button(l10n.t("action-close")) { sheet = nil } }
                    }
            }
            .environment(\.mbTheme, theme)
            .environment(\.l10n, l10n)
            .environment(\.schoolDigits, digits)
            .mbSheetRoot()
            .presentationDetents([.large])
        }
        .mbDialog(
            isPresented: $cancellingFollowUp, title: l10n.t("behaviour-action-follow-up-clear"),
            message: l10n.t("behaviour-follow-up-clear-warning"), confirmLabel: l10n.t("behaviour-action-follow-up-clear"),
            cancelLabel: l10n.t("action-back"),
            onConfirm: { Task { await closeFollowUp(done: false) } }
        )
        .accessibilityIdentifier("behaviour.detail")
    }

    // MARK: The note

    private func card(_ note: BehaviourWire.Note) -> some View {
        let colors = theme.colors
        let latest = model.latest
        return VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            HStack(spacing: Tokens.Space.s2) {
                Text(verbatim: note.studentName).mbText(theme.type.heading).foregroundStyle(colors.fg)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
                MbStatusChip(kind: .neutral, label: BehaviourWords.status(
                    note.status, l10n,
                    directorGender: model.detail?.value2.events.last { $0.kind == .directionAcknowledged }?.actorGender?.rawValue
                ), showsIcon: false)
                    .accessibilityIdentifier("behaviour.detail.status")
            }
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                BehaviourKindChip(kind: latest?.kind ?? note.kind)
                ForEach(Array((latest?.motiveLabels ?? note.motiveLabels).enumerated()), id: \.offset) { _, label in
                    MbStatusChip(kind: .neutral, label: label, showsIcon: false)
                }
            }
            if let text = latest?.text, !text.isEmpty {
                Text(verbatim: text).mbText(theme.type.body).foregroundStyle(colors.fg)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            Text(verbatim: [
                note.authorName, BehaviourWords.audience(note.audience, l10n),
                BehaviourWords.day(note.sentAt, zone: school.zone, monthNames: school.monthNames, l10n: l10n, digits: digits),
                director && !model.withdrawn ? nil : note.followUpOn.map { l10n.t("behaviour-state-follow-up", dates.day($0)) },
            ].compactMap { $0 }.joined(separator: " · "))
                .mbText(theme.type.small).foregroundStyle(colors.fg2)
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    // MARK: Actions

    /// FR-047: two buttons whose places never change; the rest behind «⋮», withdraw last.
    @ViewBuilder private func actions(_ note: BehaviourWire.Note) -> some View {
        let canCorrect = model.detail?.value2.canCorrect == true
        let withdraw = model.detail?.value2.canWithdraw == true
            ? MbDataAction(label: l10n.t("behaviour-action-withdraw"), icon: "trash-2", danger: true) { sheet = .withdraw } : nil
        let correct = canCorrect ? MbDataAction(label: l10n.t("behaviour-action-correct"), icon: "pencil") { sheet = .correct } : nil
        if director && !model.withdrawn {
            let acknowledged = happened(.directionAcknowledged)
            // Forward is for a note still with the direction only; the school refuses a second copy.
            let forward = note.audience == .direction && !happened(.forwarded)
                ? MbDataAction(label: l10n.t("behaviour-action-forward"), icon: "send") { sheet = .forward } : nil
            let followUp = note.followUpOn == nil
                ? MbDataAction(label: l10n.t("behaviour-action-follow-up"), icon: "calendar") { sheet = .followUp } : nil
            MbButtonRow(more: [acknowledged ? nil : forward, followUp, correct, withdraw].compactMap { $0 }) {
                if context.app.access?.contacts == true {
                    MbButton(l10n.t("presence-app-call"), variant: .secondary, icon: "phone", size: .wide) { sheet = .call }
                }
                if acknowledged, let forward {
                    MbButton(forward.label, icon: forward.icon, size: .wide, action: forward.action)
                } else {
                    MbButton(l10n.t("behaviour-action-acknowledge"), icon: "check", size: .wide, loading: model.busy, enabled: !acknowledged) {
                        Task {
                            _ = await model.run("behaviour-event-direction-acknowledged") { [model] () throws(APIError) in
                                try await model.service.acknowledge(model.noteId)
                            }
                        }
                    }
                }
            }
        } else if let correct {
            MbButtonRow(more: [withdraw].compactMap { $0 }) {
                MbButton(correct.label, variant: .secondary, icon: correct.icon, size: .wide, action: correct.action)
            }
        } else if let withdraw {
            MbButton(withdraw.label, variant: .danger, icon: withdraw.icon, size: .wide, action: withdraw.action)
        }
    }

    /// The date set for the direction, closed as done or moved; cancelling it asks first (FR-045).
    private func followUp(_ day: String) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s2) {
            Text(verbatim: l10n.t("behaviour-state-follow-up", dates.day(day))).mbText(theme.type.bodyStrong).foregroundStyle(theme.colors.fg)
            Text(verbatim: l10n.t("behaviour-follow-up-hint")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbButtonRow(more: [
                MbDataAction(label: l10n.t("behaviour-action-follow-up-clear"), icon: "x") { cancellingFollowUp = true },
            ]) {
                MbButton(l10n.t("behaviour-action-follow-up-change"), variant: .secondary, size: .wide) { sheet = .followUp }
                MbButton(l10n.t("behaviour-action-follow-up-done"), size: .wide, loading: model.busy) { Task { await closeFollowUp(done: true) } }
                    .accessibilityIdentifier("behaviour.follow-up.done")
            }
        }
        .padding(Tokens.Space.s4)
        .frame(maxWidth: .infinity, alignment: .leading)
        .mbCard()
    }

    private func closeFollowUp(done: Bool) async {
        _ = await model.run(done ? "behaviour-event-follow-up-done" : "behaviour-event-follow-up-cleared") { [model] () throws(APIError) in
            try await model.service.followUp(model.noteId, on: nil, done: done)
        }
    }

    private func happened(_ kind: BehaviourWire.Event.KindPayload) -> Bool {
        model.detail?.value2.events.contains { $0.kind == kind } ?? false
    }

    // MARK: History and staff thread

    @ViewBuilder private var history: some View {
        if let events = model.detail?.value2.events, !events.isEmpty {
            MbSectionHeader(text: l10n.t("behaviour-detail-history")).padding(.horizontal, -Tokens.Space.s4)
            ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                Text(verbatim: "\(BehaviourWords.event(event, l10n)) · \(event.actorName) · \(registerClockDay(event.at))")
                    .mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }

    private func registerClockDay(_ date: Date) -> String {
        BehaviourWords.day(date, zone: school.zone, monthNames: school.monthNames, l10n: l10n, digits: digits)
    }

    @ViewBuilder private var staffThread: some View {
        MbSectionHeader(text: l10n.t("behaviour-detail-staff-thread")).padding(.horizontal, -Tokens.Space.s4)
        ForEach(model.messages, id: \.id) { m in
            VStack(alignment: .leading, spacing: 2) {
                Text(verbatim: "\(m.senderName) · \(registerClockDay(m.at))").mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
                Text(verbatim: m.text).mbText(theme.type.body).foregroundStyle(theme.colors.fg)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        if !model.withdrawn {
            MbTextArea(label: l10n.t("behaviour-detail-staff-placeholder"), text: $message, maxChars: 1000, enabled: !model.busy)
                .accessibilityIdentifier("behaviour.detail.message")
            MbButton(
                l10n.t("behaviour-detail-send"), variant: .secondary, icon: "send",
                enabled: !model.busy && !message.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            ) {
                let text = message.trimmingCharacters(in: .whitespacesAndNewlines)
                Task {
                    if await model.sendMessage(text, id: messageId) {
                        message = ""
                        messageId = UUIDv7.string()
                    }
                }
            }
        }
    }

    // MARK: Sheets

    private func sheetTitle(_ which: Sheet) -> String {
        switch which {
        case .forward: l10n.t("behaviour-forward-title")
        case .followUp: l10n.t("behaviour-follow-up-title")
        case .call: l10n.t("behaviour-action-call")
        case .correct: l10n.t("behaviour-correct-title")
        case .withdraw: l10n.t("behaviour-withdraw-title")
        }
    }

    @ViewBuilder private func sheetContent(_ which: Sheet) -> some View {
        switch which {
        case .forward:
            ForwardSheet(model: model) { sheet = nil }
        case .followUp:
            FollowUpSheet(model: model, school: context.app.context?.school) { sheet = nil }
        case .call:
            if let note = model.note, let page = StudentPageContext(context) {
                BehaviourCallSheet(page: page, model: model, studentId: note.studentId) {
                    sheet = nil
                }
            }
        case .correct:
            if let note = model.note, let latest = model.latest {
                CorrectSheet(model: model, studentId: note.studentId, latest: latest) { sheet = nil }
            }
        case .withdraw:
            WithdrawSheet(model: model) { sheet = nil }
        }
    }
}

// MARK: - Follow-up (FR-023)

/// A date for the direction only; nobody is notified.
private struct FollowUpSheet: View {
    let model: NoteDetailModel
    let school: VerifiedSchool?
    let onDone: () -> Void

    @State private var day: LocalDate?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    private var saved: LocalDate? { model.note?.followUpOn.flatMap(LocalDate.init(iso:)) }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("behaviour-follow-up-hint")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbDatePicker(label: l10n.t("behaviour-follow-up-title"), value: day ?? saved) { day = $0 }
            if let failure = model.actionFailure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
            MbButton(l10n.t("action-save"), size: .wide, loading: model.busy, enabled: day != nil && day != saved) {
                guard let day else { return }
                let iso = String(format: "%04d-%02d-%02d", day.year, day.month, day.day)
                Task {
                    if await model.run("behaviour-notice-follow-up-set", { [model] () throws(APIError) in
                        try await model.service.followUp(model.noteId, on: iso)
                    }) { onDone() }
                }
            }
        }
        .padding(Tokens.Space.s4)
    }
}

// MARK: - Correct and withdraw (FR-027 to FR-029)

/// A correction is a new version with a reason; the family sees «تصحيح مهم» and acknowledges again.
private struct CorrectSheet: View {
    let model: NoteDetailModel
    let studentId: String
    let latest: BehaviourWire.Version
    let onDone: () -> Void

    @State private var compose: BehaviourComposeModel
    @State private var reason = ""
    @State private var tried = false
    @State private var prefilled = false
    @Environment(\.mbTheme) private var theme
    @Environment(\.l10n) private var l10n

    init(model: NoteDetailModel, studentId: String, latest: BehaviourWire.Version, onDone: @escaping () -> Void) {
        self.model = model
        self.studentId = studentId
        self.latest = latest
        self.onDone = onDone
        _compose = State(initialValue: BehaviourComposeModel.live(model.service, studentIds: [studentId], groupId: nil))
    }

    private var reasonInvalid: Bool { reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || reason.count > 280 }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            Text(verbatim: l10n.t("behaviour-correct-original")).mbText(theme.type.small).foregroundStyle(theme.colors.fg2)
            MbChipFlowLayout(spacing: 6, lineSpacing: 6) {
                BehaviourKindChip(kind: latest.kind)
                ForEach(Array(latest.motiveLabels.enumerated()), id: \.offset) { _, label in
                    MbStatusChip(kind: .neutral, label: label, showsIcon: false)
                }
            }
            if let text = latest.text { Text(verbatim: text).mbText(theme.type.body).foregroundStyle(theme.colors.fg) }
            MbBanner(kind: .warning, text: l10n.t("behaviour-correct-warning"))
            if compose.compose != nil {
                CorrectChoices(compose: compose, tried: tried)
            } else if compose.needsConnection {
                MbBanner(kind: .warning, text: l10n.t("offline-issue-offline"))
            } else {
                MbSkeleton(rows: 2)
            }
            MbTextField(
                label: l10n.t("behaviour-correct-reason"), text: $reason,
                error: tried && reasonInvalid ? l10n.t("behaviour-error-reason") : nil, required: true
            )
            if let failure = model.actionFailure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
            MbButton(l10n.t("behaviour-action-correct"), size: .wide, loading: model.busy) {
                tried = true
                guard !reasonInvalid, compose.canGoOn, let kind = compose.kind else { return }
                let text = compose.text.trimmingCharacters(in: .whitespacesAndNewlines)
                let motives = compose.motives
                let why = reason.trimmingCharacters(in: .whitespacesAndNewlines)
                let version = latest.version
                Task {
                    let done = await model.run("behaviour-state-corrected") { [model] () throws(APIError) in
                        try await model.service.correct(
                            model.noteId, kind: kind, motives: motives, text: text.isEmpty ? nil : text, reason: why, expectedVersion: version
                        )
                    }
                    if done { onDone() }
                }
            }
            .accessibilityIdentifier("behaviour.correct.save")
        }
        .padding(Tokens.Space.s4)
        .task {
            await compose.start()
            guard !prefilled else { return }
            prefilled = true
            // The current version, chosen again: its motives by their words for this pupil.
            compose.choose(latest.kind)
            for motive in compose.motiveChoices where latest.motiveLabels.contains(motive.label) { compose.toggle(motive.key) }
            compose.text = latest.text ?? ""
        }
    }
}

/// The kind, motive and text choices of the compose sheet's first step, for a correction.
private struct CorrectChoices: View {
    let compose: BehaviourComposeModel
    let tried: Bool

    @Environment(\.l10n) private var l10n

    var body: some View {
        MbRadioGroup(
            legend: l10n.t("behaviour-compose-kind"),
            options: compose.kindChoices.map { MbOption(id: $0.kind.rawValue, label: $0.label) },
            selectedId: compose.kind?.rawValue
        ) { id in if let kind = BehaviourWire.Kind(rawValue: id) { compose.choose(kind) } }
        ForEach(compose.motiveChoices, id: \.key) { motive in
            MbCheckbox(
                label: motive.label,
                isOn: Binding(get: { compose.motives.contains(motive.key) }, set: { _ in compose.toggle(motive.key) })
            )
        }
        if tried && compose.motivesMissing { MbFieldMessage(text: l10n.t("behaviour-error-motives"), isError: true) }
        MbTextArea(
            label: l10n.t(compose.needsText ? "behaviour-compose-text-required" : "behaviour-compose-text"),
            text: Binding(get: { compose.text }, set: { compose.text = $0 }), maxChars: BehaviourComposeModel.maxText,
            error: tried && compose.textInvalid ? l10n.t("behaviour-error-body") : nil, required: compose.needsText
        )
    }
}

/// A withdrawal sends no push; a family that opened the note keeps one line with the reason.
private struct WithdrawSheet: View {
    let model: NoteDetailModel
    let onDone: () -> Void

    @State private var reason = ""
    @State private var tried = false
    @Environment(\.l10n) private var l10n

    private var invalid: Bool { reason.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || reason.count > 280 }

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            MbBanner(kind: .warning, text: l10n.t("behaviour-withdraw-warning"))
            MbTextField(
                label: l10n.t("behaviour-withdraw-reason"), text: $reason,
                error: tried && invalid ? l10n.t("behaviour-error-reason") : nil, required: true
            )
            .accessibilityIdentifier("behaviour.withdraw.reason")
            if let failure = model.actionFailure { MbBanner(kind: .error, text: BehaviourWords.failure(failure, l10n)) }
            MbButton(l10n.t("behaviour-action-withdraw"), size: .wide, loading: model.busy) {
                tried = true
                guard !invalid else { return }
                let why = reason.trimmingCharacters(in: .whitespacesAndNewlines)
                Task { if await model.run("behaviour-state-withdrawn", { [model] () throws(APIError) in try await model.service.withdraw(model.noteId, reason: why) }) { onDone() } }
            }
            .accessibilityIdentifier("behaviour.withdraw.save")
        }
        .padding(Tokens.Space.s4)
    }
}

// MARK: - Call (FR-022)

/// The pupil's guardians the director may call (002 record, with the contact permission), then the shared call
/// sheet. The number is dialled from the record; the outcome is recorded on the note, which logs the 004 attempt.
private struct BehaviourCallSheet: View {
    let page: StudentPageContext
    let model: NoteDetailModel
    let studentId: String
    let onDone: () -> Void

    @State private var detail: StudentSchemas.StudentDetail?
    @State private var failure: StudentFailure?
    @State private var target: StudentSchemas.GuardianLinkView?
    @Environment(\.l10n) private var l10n
    @Environment(\.mbTheme) private var theme

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s3) {
            if let failure { MbBanner(kind: .error, text: failure.message(l10n)) }
            if let detail, let target, let contact = target.contact, let e164 = contact.phoneE164 {
                StudentCallSheet(
                    page: page, studentId: studentId, guardianId: target.guardianId, guardianName: target.displayName,
                    relationshipLabel: StudentLabels.relationship(target.relationship, sex: detail.sex, l10n),
                    phoneE164: e164, phoneDisplay: contact.phoneDisplay ?? e164, phoneVerified: contact.phoneVerified,
                    model: callModel(guardianId: target.guardianId, e164: e164), onClose: onDone
                )
            } else if let detail {
                let callable = detail.guardians.filter { detail.permissions.canCall && $0.contact?.phoneE164 != nil }
                if callable.isEmpty { MbEmptyState(text: l10n.t("guardians-empty"), icon: "phone") }
                ForEach(callable, id: \.linkId) { link in
                    MbListRow(
                        primary: link.displayName, secondary: StudentLabels.relationship(link.relationship, sex: detail.sex, l10n),
                        onTap: { target = link }, trailing: { MbIconImage(name: "phone", size: 18, color: theme.colors.mainText) }
                    )
                }
            } else if failure == nil {
                MbSkeleton(rows: 2)
            }
        }
        .padding(Tokens.Space.s4)
        .task {
            do throws(StudentFailure) { detail = try await page.service.getStudent(studentId) } catch { failure = error }
        }
    }

    private func callModel(guardianId: String, e164: String) -> StudentCallModel {
        let (model, service, noteId) = (model, model.service, model.noteId)
        // One id per call: the sheet's retries of the outcome carry it, so the school records the call once.
        let callId = UUIDv7.string()
        return StudentCallModel(
            start: { _ in (attemptId: callId, tel: "tel:\(e164)") },
            record: { callId, outcome throws(StudentFailure) in
                do throws(APIError) {
                    let detail = try await service.contactOutcome(noteId, guardianId: guardianId, outcome: outcome, callId: callId)
                    await model.callSaved(detail)
                } catch { throw StudentFailure(api: error) }
            }
        )
    }
}
