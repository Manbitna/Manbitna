import Behaviour040
import Foundation
import OpenAPIRuntime

// 040 behaviour notes FR-003: a note written from a register row is kept in that register's file on the phone and
// sent after the register's marks, with the same `clientNoteId` on every try, so it arrives once and never before
// the marks. A refusal keeps the note with the school's reason until the teacher dismisses it.

/// One note waiting in a register's file (one pupil, as the school stores it).
struct QueuedNote: Codable, Equatable, Sendable {
    enum State: String, Codable, Sendable {
        /// Waiting to reach the school; retried.
        case queued
        /// Refused for good (an ended assignment, a closed group): kept with the reason until dismissed.
        case blocked
        /// The school has it: kept only for the row's count on this phone.
        case sent
    }

    var clientNoteId: String
    var studentId: String
    var kind: BehaviourWire.Kind
    var motives: [String]
    var text: String?
    var audience: BehaviourWire.Audience
    var groupId: String?
    var createdAt: Date
    var state: State = .queued
    /// The school's words for a refusal (already in the person's language).
    var problem: String?

    /// The 040 request for this note, with the register's session as the lesson (`sessionRef`).
    func request(sessionId: String) -> BehaviourWire.NewNotes {
        BehaviourWire.NewNotes(
            notes: [.init(clientNoteId: clientNoteId, studentId: studentId)], kind: kind, motives: motives, text: text,
            audience: audience, groupId: groupId, sessionRef: sessionId
        )
    }
}

extension OfflineRegister {
    /// Notes the school has not taken yet (queued or refused).
    var waitingNotes: [QueuedNote] { (notes ?? []).filter { $0.state != .sent } }

    /// Notes written on this phone for a pupil of this lesson (the row's count), refused ones aside.
    func noteCount(_ studentId: String) -> Int {
        (notes ?? []).filter { $0.studentId == studentId && $0.state != .blocked }.count
    }

    /// Notes may leave once no mark of the register waits (FR-003: after the marks).
    var notesMayLeave: Bool {
        openBatch.isEmpty && !sealedBatches.contains { $0.state == .queued || $0.state == .needsSignIn }
    }

    mutating func setNote(_ clientNoteId: String, _ state: QueuedNote.State, problem: String? = nil) {
        guard let i = notes?.firstIndex(where: { $0.clientNoteId == clientNoteId }) else { return }
        notes?[i].state = state
        notes?[i].problem = problem
    }
}

extension RegisterStore {
    /// Stores a note for the register in one atomic write. The same `clientNoteId` is never stored twice.
    func queueNote(_ owner: OfflineScope, _ sessionId: String, _ note: QueuedNote) throws {
        try mutate(owner, sessionId) { register, _, _ in
            var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
            guard !(r.notes ?? []).contains(where: { $0.clientNoteId == note.clientNoteId }) else { return }
            r.notes = (r.notes ?? []) + [note]
            register = r
        }
    }

    /// The teacher read the refusal: the note leaves the phone.
    func dismissNote(_ owner: OfflineScope, _ sessionId: String, clientNoteId: String) throws {
        try mutate(owner, sessionId) { register, _, _ in
            guard var r = register else { return }
            r.notes?.removeAll { $0.clientNoteId == clientNoteId && $0.state == .blocked }
            // A file that only held this refusal goes with it.
            register = r.hasUnsent || r.roster != nil || r.listing != nil ? r : nil
        }
    }
}

/// The 040 call the offline registers make, with the token the school verified. `LiveRegisterAPI` has it; a sync
/// API without it (older test stubs) simply never sends notes.
protocol BehaviourNoteSyncAPI: Sendable {
    func sendBehaviourNote(membershipId: String, sessionId: String, note: QueuedNote, token: String) async throws(APIError)
}

extension SyncEngine {
    /// Sends the register's queued notes, oldest first, once its marks have left (called from `flushLocked`).
    /// No answer keeps the note as is; an expired sign-in keeps it for the same account; a refusal keeps it with
    /// the school's reason.
    func sendNotes(_ owner: OfflineScope, _ sessionId: String, token: String) async {
        guard let api = noteAPI, let register = await store.register(owner, sessionId), register.notesMayLeave else { return }
        for note in register.waitingNotes where note.state == .queued {
            if Task.isCancelled { return }
            do throws(APIError) {
                try await api.sendBehaviourNote(membershipId: owner.membershipId, sessionId: sessionId, note: note, token: token)
                _ = try? await store.mutate(owner, sessionId) { r, _, _ in r?.setNote(note.clientNoteId, .sent) }
            } catch {
                guard case .problem(let p) = error, !error.isRetryable else { return }
                let reason = p.errors?.values.sorted().first ?? p.title
                _ = try? await store.mutate(owner, sessionId) { r, _, _ in r?.setNote(note.clientNoteId, .blocked, problem: reason) }
            }
        }
    }
}

extension LiveRegisterAPI: BehaviourNoteSyncAPI {
    func sendBehaviourNote(membershipId: String, sessionId: String, note: QueuedNote, token: String) async throws(APIError) {
        let client = Behaviour040.Client(
            serverURL: baseURL, configuration: Configuration(dateTranscoder: LenientISO8601()), transport: transport,
            middlewares: [ManbitnaMiddleware(credentials: PinnedCredentials(token: token, base: credentials))]
        )
        _ = try await API.run {
            try await client.sendBehaviourNotes(path: .init(membershipId: membershipId), body: .json(note.request(sessionId: sessionId))).created
        }
    }
}
