import Observation
import SwiftUI

// 040 behaviour notes US1 (FR-002, FR-003): the register's side of notes. A note from a row goes into the
// register's file on the phone first, then leaves with the register's next send, after its marks; the marks on
// screen are never touched. Each pupil's compose words are prefetched while the register is open online.

@Observable @MainActor
final class RegisterNotes {
    /// Notes this phone wrote per pupil for this lesson (the row's count), refused ones aside.
    private(set) var counts: [String: Int] = [:]
    /// Notes the school refused, with its reason, until the teacher dismisses them.
    private(set) var refused: [QueuedNote] = []
    var composing: BehaviourComposeModel?
    let toasts = MbToastState()

    let service: BehaviourService
    private let store: RegisterStore
    private let owner: OfflineScope
    private let sessionId: String
    private let groupId: String?
    private let deliver: @MainActor () async -> Void

    init(
        service: BehaviourService, store: RegisterStore, owner: OfflineScope, sessionId: String, groupId: String?,
        deliver: @escaping @MainActor () async -> Void
    ) {
        self.service = service
        self.store = store
        self.owner = owner
        self.sessionId = sessionId
        self.groupId = groupId
        self.deliver = deliver
    }

    /// The school's count per pupil for this lesson, when it answered (every author's notes for the director).
    private var schoolCounts: [String: Int]?

    /// Reads the phone's notes; with `fromSchool`, the school's counts first (kept when it cannot answer).
    func refresh(fromSchool: Bool = false) async {
        if fromSchool, let read = try? await service.lessonCounts(sessionId: sessionId) { schoolCounts = read }
        let notes = await store.register(owner, sessionId)?.notes ?? []
        counts = Self.counts(school: schoolCounts, phone: notes)
        refused = notes.filter { $0.state == .blocked }
    }

    /// The school's count plus the notes still waiting on this phone; offline, the phone's own notes.
    static func counts(school: [String: Int]?, phone: [QueuedNote]) -> [String: Int] {
        guard let school else {
            return Dictionary(grouping: phone.filter { $0.state != .blocked }, by: \.studentId).mapValues(\.count)
        }
        return phone.filter { $0.state == .queued }.reduce(into: school) { $0[$1.studentId, default: 0] += 1 }
    }

    func prefetch(_ studentIds: [String]) async {
        await BehaviourComposeCache.shared.prefetch(service, studentIds: studentIds)
    }

    /// Opens the sheet for one pupil of the row.
    func open(_ studentId: String) {
        let service = service
        composing = BehaviourComposeModel(
            studentIds: [studentId], groupId: groupId,
            load: { id throws(APIError) in try await BehaviourComposeCache.shared.load(service, studentId: id) },
            preview: { request throws(APIError) in try await service.preview(request) },
            submit: { [weak self] request in await self?.queue(request) ?? .queued }
        )
    }

    /// Stores the note, sends the register (marks first, then notes) and reads back where the note stands.
    func queue(_ request: BehaviourWire.NewNotes) async -> ComposeOutcome {
        guard let pupil = request.notes.first else { return .queued }
        let note = QueuedNote(
            clientNoteId: pupil.clientNoteId, studentId: pupil.studentId, kind: request.kind, motives: request.motives,
            text: request.text, audience: request.audience, groupId: request.groupId, createdAt: Date()
        )
        do {
            try await store.queueNote(owner, sessionId, note)
        } catch {
            return .failed(.transport(.unrecognized))
        }
        await deliver()
        await refresh(fromSchool: true)
        let stored = await store.register(owner, sessionId)?.notes?.first { $0.clientNoteId == note.clientNoteId }
        switch stored?.state {
        case .sent: return .sent
        case .blocked:
            return .failed(.problem(APIProblem(status: 422, code: "behaviour_note_refused", title: stored?.problem ?? "")))
        default: return .queued
        }
    }

    /// The sheet closed after a send: back to the same row with a toast.
    func finished(_ outcome: ComposeOutcome, _ l10n: L10n) {
        composing = nil
        switch outcome {
        case .sent: toasts.show(l10n.t("behaviour-compose-sent"))
        case .queued: toasts.show(l10n.t("behaviour-compose-queued"))
        case .failed: break
        }
    }

    func dismiss(_ note: QueuedNote) async {
        try? await store.dismissNote(owner, sessionId, clientNoteId: note.clientNoteId)
        await refresh()
    }
}

/// The refusals of notes kept on this phone, one banner each, closed by the teacher.
struct RegisterNoteRefusals: View {
    let notes: RegisterNotes

    @Environment(\.l10n) private var l10n

    var body: some View {
        ForEach(notes.refused, id: \.clientNoteId) { note in
            MbBanner(
                kind: .error, text: l10n.t("behaviour-compose-refused", note.problem ?? ""),
                onClose: { Task { await notes.dismiss(note) } }, closeLabel: l10n.t("action-close")
            )
            .padding(.horizontal, Tokens.Space.s4)
            .padding(.top, Tokens.Space.s3)
            .accessibilityIdentifier("register-note-refused")
        }
    }
}

extension View {
    /// The compose sheet and the toast of a register's notes.
    func registerNotes(_ notes: RegisterNotes?) -> some View {
        modifier(RegisterNotesModifier(notes: notes))
    }
}

private struct RegisterNotesModifier: ViewModifier {
    let notes: RegisterNotes?

    @Environment(\.l10n) private var l10n

    func body(content: Content) -> some View {
        content
            .mbBottomSheet(
                isPresented: Binding(get: { notes?.composing != nil }, set: { if !$0 { notes?.composing = nil } }),
                title: l10n.t("behaviour-compose-title")
            ) {
                if let notes, let model = notes.composing {
                    ComposeSheet(model: model) { notes.finished($0, l10n) }
                }
            }
            .overlay(alignment: .bottom) {
                if let notes { MbToastHost(state: notes.toasts).padding(.bottom, Tokens.Space.s6) }
            }
    }
}
