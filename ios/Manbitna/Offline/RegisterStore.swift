import Foundation
import os

// The on-phone register store (feature 017 research R5, data-model.md `OfflineRegister`): one
// JSON file per owner and register, rewritten whole and atomically on every change, so a tap and
// its place in the 004 R3 queue are one write. Ported from Android `attendance/local/*`, the state
// transitions of `attendance/sync/SyncEngine.kt` and `attendance/sync/OfflineHousekeeping.kt`.

/// The owner of offline work (data-model.md "Owner") is `OfflineScope` (Context/VerifiedContextStore.swift):
/// account, school, membership and role. Every register file stores it.
extension OfflineScope: Codable {
    private enum CodingKeys: String, CodingKey { case accountKey, schoolId, membershipId, role }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            accountKey: try c.decode(String.self, forKey: .accountKey),
            schoolId: try c.decode(String.self, forKey: .schoolId),
            membershipId: try c.decode(String.self, forKey: .membershipId),
            role: try c.decode(String.self, forKey: .role)
        )
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(accountKey, forKey: .accountKey)
        try c.encode(schoolId, forKey: .schoolId)
        try c.encode(membershipId, forKey: .membershipId)
        try c.encode(role, forKey: .role)
    }
}

/// RFC 3339 instants as the wire carries them (004 `date-time`).
enum WireTime {
    static func string(_ date: Date) -> String {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return f.string(from: date)
    }

    static func date(_ value: String?) -> Date? {
        guard let value else { return nil }
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let d = f.date(from: value) { return d }
        f.formatOptions = [.withInternetDateTime]
        return f.date(from: value)
    }

    /// Midnight UTC of a `yyyy-MM-dd` date.
    static func day(_ value: String) -> Date? {
        let parts = value.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "UTC")!
        return calendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }
}

// MARK: - Wire models (004 contract)

/// 004 `Mark`.
enum RegisterMark: String, Codable, Sendable, CaseIterable {
    case present, absent, late, excused
}

/// 004 `MarkOp`. `mark` is always encoded, `null` included: the server reads a missing `mark` as
/// "clear the pupil".
struct MarkOp: Codable, Equatable, Sendable {
    var opId: String
    var studentId: String
    var mark: RegisterMark?
    var markedAt: String
    /// The mark the phone showed when the person acted (004 FR-026); nil when the pupil was unmarked.
    var fromMark: RegisterMark?

    enum CodingKeys: String, CodingKey {
        case opId = "op_id", studentId = "student_id", mark, markedAt = "marked_at", fromMark = "from_mark"
    }

    func encode(to encoder: any Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(opId, forKey: .opId)
        try c.encode(studentId, forKey: .studentId)
        try c.encode(mark, forKey: .mark)
        try c.encode(markedAt, forKey: .markedAt)
        try c.encodeIfPresent(fromMark, forKey: .fromMark)
    }
}

/// 004 `SubmitIntent`.
struct SubmitIntent: Codable, Equatable, Sendable {
    var submittedAt: String
    var studentIds: [String]
    var lateReason: String?

    enum CodingKeys: String, CodingKey {
        case submittedAt = "submitted_at", studentIds = "student_ids", lateReason = "late_reason"
    }
}

/// 004 `SyncRequest`: a sealed batch's body, never changed after sealing (004 R3).
struct SyncBody: Codable, Equatable, Sendable {
    var batchId: String
    var baseRevision: Int?
    var ops: [MarkOp]
    var submit: SubmitIntent?

    enum CodingKeys: String, CodingKey {
        case batchId = "batch_id", baseRevision = "base_revision", ops, submit
    }
}

/// 004 `RosterEntry` as kept on the phone: identifier, name, the school's mark. The order is the
/// array order (the school's roster order).
struct RosterPupil: Codable, Equatable, Hashable, Sendable {
    var studentId: String
    var name: String
    var mark: RegisterMark?
    /// `teacher`, `check_in_phone` or `check_in_print` (feature 020).
    var source: String?
    /// Takes part in a school activity overlapping the session (047 FR-025). Optional: older copies have none.
    var activity: Bool?
    /// The family announced an absence for the session's day (059 FR-007): no mark, and never the reason. Optional as above.
    var announced: Bool?

    enum CodingKeys: String, CodingKey {
        case studentId = "student_id", name, mark, source, activity, announced
    }
}

struct RegisterGroup: Codable, Equatable, Sendable {
    var id: String
    var label: String
}

/// 004 `SessionRef` (the fields the phone uses).
struct RegisterSession: Codable, Equatable, Sendable {
    var id: String
    var group: RegisterGroup
    var sessionDate: String
    var startTime: String
    var endTime: String

    enum CodingKeys: String, CodingKey {
        case id, group, sessionDate = "session_date", startTime = "start_time", endTime = "end_time"
    }
}

struct RegisterLabels: Codable, Equatable, Sendable {
    var present: String
    var absent: String
    var late: String
    var excused: String
}

struct RegisterCan: Codable, Equatable, Sendable {
    var write: Bool
    var submit: Bool
    var correct: Bool
    var release: Bool
    var submitLate: Bool
    /// May change an absence into an excused one (004 FR-029). Optional: older copies have none.
    var excuse: Bool?

    enum CodingKeys: String, CodingKey {
        case write, submit, correct, release, submitLate = "submit_late", excuse
    }
}

struct TeacherOfRecord: Codable, Equatable, Sendable {
    /// Null when the session has no teacher of record.
    var staffId: String?
    var name: String
    /// `regular` or `cover`.
    var source: String

    enum CodingKeys: String, CodingKey {
        case staffId = "staff_id", name, source
    }
}

/// 004 `RegisterView`, as the school last answered it.
struct RegisterSnapshot: Codable, Equatable, Sendable {
    var session: RegisterSession
    var scope: String
    var status: String
    var revision: Int
    var teacherOfRecord: TeacherOfRecord
    var labels: RegisterLabels
    var roster: [RosterPupil]
    var submittedAt: String?
    var correctionWindowEndsAt: String
    var can: RegisterCan
    var dueAt: String?
    var serverTime: String?
    var canScanCards: Bool?
    /// The scan window's close plus 30 minutes: a scan after it records the mark with no arrival alert (028 R2).
    var arrivalAlertUntil: String?

    enum CodingKeys: String, CodingKey {
        case session, scope, status, revision, teacherOfRecord = "teacher_of_record", labels, roster
        case submittedAt = "submitted_at", correctionWindowEndsAt = "correction_window_ends_at", can
        case dueAt = "due_at", serverTime = "server_time", canScanCards = "can_scan_cards"
        case arrivalAlertUntil = "arrival_alert_until"
    }
}

/// One item of 004 `MyRegisters` (no names).
struct RegisterListing: Codable, Equatable, Sendable {
    var session: RegisterSession
    var scope: String
    var status: String
    var dueAt: String
    var cover: Bool
    var rosterSize: Int
    var canWrite: Bool
    /// `todo`, `upcoming`, `closed` or `sent`, as the school sorts it (004 FR-028). Optional: older copies have none.
    var view: String?

    enum CodingKeys: String, CodingKey {
        case session, scope, status, dueAt = "due_at", cover, rosterSize = "roster_size", canWrite = "can_write", view
    }

    /// The list the register belongs to.
    var listView: String {
        if status == "submitted" { return "sent" }
        return view ?? (canWrite ? "todo" : "closed")
    }

    /// A row saved earlier, as it reads at `now` (school time, `yyyy-MM-dd HH:mm`): a session that has started since
    /// is no longer upcoming.
    func at(_ now: String) -> RegisterListing {
        guard view == "upcoming", canWrite, "\(session.sessionDate) \(session.startTime.prefix(5))" <= now else { return self }
        var item = self
        item.view = "todo"
        return item
    }
}

/// 004 `RegisterSummary`.
struct RegisterSummary: Codable, Equatable, Sendable {
    var sessionId: String
    var status: String
    var revision: Int
    var submittedAt: String?

    enum CodingKeys: String, CodingKey {
        case sessionId = "session_id", status, revision, submittedAt = "submitted_at"
    }
}

/// One op the school refused, for a newer mark or one the phone did not name: the phone adopts `serverMark` (004 R3).
struct SyncConflict: Codable, Equatable, Sendable {
    var studentId: String
    var serverMark: RegisterMark?
    var setByName: String?
    var setAt: String

    enum CodingKeys: String, CodingKey {
        case studentId = "student_id", serverMark = "server_mark", setByName = "set_by_name", setAt = "set_at"
    }
}

/// 004 `SyncResult`: the school's receipt for one `batch_id`.
struct SyncReceipt: Codable, Equatable, Sendable {
    var register: RegisterSummary
    var applied: [String]
    var conflicts: [SyncConflict]
    var roster: [RosterPupil]?
    var receivedAt: String
    var replayed: Bool

    enum CodingKeys: String, CodingKey {
        case register, applied, conflicts, roster, receivedAt = "received_at", replayed
    }

    init(register: RegisterSummary, applied: [String], conflicts: [SyncConflict] = [],
         roster: [RosterPupil]? = nil, receivedAt: String, replayed: Bool = false) {
        self.register = register
        self.applied = applied
        self.conflicts = conflicts
        self.roster = roster
        self.receivedAt = receivedAt
        self.replayed = replayed
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        register = try c.decode(RegisterSummary.self, forKey: .register)
        applied = try c.decodeIfPresent([String].self, forKey: .applied) ?? []
        conflicts = try c.decodeIfPresent([SyncConflict].self, forKey: .conflicts) ?? []
        roster = try c.decodeIfPresent([RosterPupil].self, forKey: .roster)
        receivedAt = try c.decode(String.self, forKey: .receivedAt)
        replayed = try c.decodeIfPresent(Bool.self, forKey: .replayed) ?? false
    }
}

// MARK: - The register file

/// States of a sealed batch (Android `BatchState`). Only `queued` is sent.
enum BatchState: String, Codable, Sendable {
    /// Waiting to reach the school; retried.
    case queued
    /// The sign-in expired (401): sent again after the same account is verified.
    case needsSignIn
    /// Refused for good (403, cancelled session, closed window): kept until the owner discards it.
    case blocked
    /// Someone else submitted the register first (409): the marks become proposed corrections.
    case superseded
}

/// `OfflineRegister.sealedBatches[]`: the body never changes once sealed; retries resend it as is.
struct SealedBatch: Codable, Equatable, Sendable {
    var body: SyncBody
    var createdAt: Date
    var attempts: Int
    var state: BatchState
    /// The school's problem code for a refused batch.
    var problemCode: String?

    var batchId: String { body.batchId }
    var isSubmit: Bool { body.submit != nil }
}

/// A mark this phone holds that the school has not acknowledged (Android `LocalMarkEntity`).
/// `batchId` is nil while it waits in the open batch and names the sealed batch carrying it after.
struct PupilMark: Codable, Equatable, Sendable {
    var mark: RegisterMark?
    var markedAt: String
    var opId: String
    var batchId: String?
    /// The mark this tap replaces, nil when the pupil was unmarked (004 FR-026).
    var fromMark: RegisterMark?
}

/// The roster as last fetched, with its clock: never shown after `usableUntil`.
struct CachedRoster: Codable, Equatable, Sendable {
    var view: RegisterSnapshot
    var fetchedAt: Date
    var usableUntil: Date
}

/// A "my registers" row as last fetched; shown for 72 hours.
struct CachedListing: Codable, Equatable, Sendable {
    var item: RegisterListing
    var usableUntil: Date
}

/// `OfflineRegister.state` (015 FR-024).
enum RegisterState: String, Codable, Sendable {
    /// Nothing on this phone for the school yet, and no receipt.
    case nothingSaved
    case savedLocal
    case sending
    case receivedDraft
    case acceptedFinal
    case needsSignIn
}

/// Where the register's marks stand, for the register screen (Android `SyncIndicatorState`).
enum SyncIndicator: String, Sendable {
    case savedLocal, submittedLocal, sending, sent, failed, needsSignIn, needsDiscardConfirm
}

/// A mark the school does not have, for a register sent elsewhere (004 FR-030); nil: the phone had cleared the pupil.
struct ProposedCorrection: Equatable, Sendable {
    var studentId: String
    var proposedMark: RegisterMark?
}

/// Android `FlushOutcome`: read back from the file, so it is the same after a restart.
struct FlushOutcome: Equatable, Sendable {
    var indicator: SyncIndicator
    var receivedAt: String?
    /// Changes the school refused, kept until the person marks the pupil again or sends the register (FR-026).
    var conflicts: [SyncConflict] = []
    var proposedCorrections: [ProposedCorrection] = []
    /// Unsent work older than 72 hours: the screen asks to send or discard it.
    var hasStaleUnsent = false
    /// Pupils the school still needs before it accepts a submission.
    var missing: [String] = []
    var problemCode: String?
    /// The background sender should try again later.
    var retryable = false
    var unsentMarks = 0
    /// The school's refusal in this send; nil after a success or no answer.
    var lastProblem: APIError?
    /// The register's status at the school when it last answered this phone. With `.sent`,
    /// `submitted` is the final register; anything else is a received draft (015 FR-024).
    var schoolStatus: String?
}

/// Unsent work of one register, for the sign-out confirmation and ended roles (Android `UnsentWork`).
struct UnsentWork: Equatable, Sendable {
    var owner: OfflineScope
    var sessionId: String
    var groupLabel: String
    var sessionDate: String
    var marks: Int
    /// Of those, marks that differ from a register already sent: nothing can send them any more (004 FR-030).
    var differing = 0
}

/// A register with work to send, by owner.
struct RegisterRef: Hashable, Sendable {
    var owner: OfflineScope
    var sessionId: String
}

/// `OfflineRegister` (data-model.md). Names live only inside `roster`.
struct OfflineRegister: Codable, Equatable, Sendable {
    var owner: OfflineScope
    var sessionId: String
    /// The register's date (`yyyy-MM-dd`, school-local); empty when the phone never saw it.
    var date: String
    var groupLabel = ""
    var startTime = ""
    /// Roster clock: shown until 72 hours after `date` (and 72 hours after fetching, never past
    /// the correction window); removed at explicit sign-out and when the membership ends.
    var roster: CachedRoster?
    var listing: CachedListing?
    /// The unacknowledged mark per pupil (its latest tap). A tap and its queue entry are this row.
    var marks: [String: PupilMark] = [:]
    var sealedBatches: [SealedBatch] = []
    var state: RegisterState = .nothingSaved
    /// Unsent clock: never purged silently; older than 72 hours the owner sends or discards it.
    var oldestUnsentAt: Date?
    /// The register's status in the school's last receipt for this phone.
    var schoolStatus: String?
    /// The school's `received_at` for that receipt.
    var receivedAt: String?
    /// 040 behaviour notes: notes written from this register, sent after its marks. Optional so files written
    /// before 040 still decode.
    var notes: [QueuedNote]?
    /// Changes the school refused that the person has not dealt with yet: they stop a submission (004 FR-026).
    var conflicts: [SyncConflict]?

    init(owner: OfflineScope, sessionId: String, date: String = "") {
        self.owner = owner
        self.sessionId = sessionId
        self.date = date
    }

    /// `OfflineRegister.openBatch`: taps not yet sealed, in tap order. Derived from `marks`, so a
    /// tap and its queue entry cannot get out of step.
    var openBatch: [MarkOp] {
        marks.filter { $0.value.batchId == nil }
            .map { MarkOp(opId: $0.value.opId, studentId: $0.key, mark: $0.value.mark, markedAt: $0.value.markedAt, fromMark: $0.value.fromMark) }
            .sorted { ($0.markedAt, $0.studentId) < ($1.markedAt, $1.studentId) }
    }

    var hasUnsent: Bool { !marks.isEmpty || !sealedBatches.isEmpty || !waitingNotes.isEmpty } // 040 behaviour notes

    /// Recomputes `state` and `oldestUnsentAt`; called before every write.
    mutating func refreshDerived(sending: Bool) {
        let times = marks.values.compactMap { WireTime.date($0.markedAt) } + sealedBatches.map(\.createdAt)
        oldestUnsentAt = times.min()
        if sealedBatches.contains(where: { $0.state == .needsSignIn }) {
            state = .needsSignIn
        } else if sending {
            state = .sending
        } else if hasUnsent {
            state = .savedLocal
        } else if receivedAt != nil {
            state = schoolStatus == "submitted" ? .acceptedFinal : .receivedDraft
        } else {
            state = .nothingSaved
        }
    }

    // MARK: Transitions (004 R3; Android `SyncEngine`)

    /// Stores taps: a pupil's row is replaced by the new tap (new op id, open); a batch already
    /// sealed keeps the earlier op. Each tap names the mark it replaces (FR-026): what the school was
    /// last told or, when nothing is on its way, what the screen showed (`shown`, unmarked when absent).
    mutating func record(_ taps: [String: RegisterMark?], shown: [String: RegisterMark] = [:], at markedAt: String, newId: () -> String) {
        let live = liveBatches
        for (student, mark) in taps.sorted(by: { $0.key < $1.key }) {
            let from: RegisterMark? = if let row = marks[student], row.batchId.map({ live.contains($0) }) ?? true {
                row.batchId == nil ? row.fromMark : row.mark
            } else {
                shown[student]
            }
            marks[student] = PupilMark(mark: mark, markedAt: markedAt, opId: newId(), batchId: nil, fromMark: from)
        }
        // Marked again: the person has dealt with what the school kept for these pupils.
        setConflicts((conflicts ?? []).filter { !taps.keys.contains($0.studentId) })
    }

    /// Batches still on their way to the school.
    private var liveBatches: Set<String> {
        Set(sealedBatches.filter { $0.state == .queued || $0.state == .needsSignIn }.map(\.batchId))
    }

    private mutating func setConflicts(_ list: [SyncConflict]) { conflicts = list.isEmpty ? nil : list }

    /// Seals the submission, unless the school refused a change the person has not been shown (`seen`):
    /// false then, and nothing is submitted (FR-026).
    mutating func sealSubmission(_ rosterIds: [String], baseRevision: Int?, lateReason: String?, seen: [SyncConflict],
                                 now: Date, newId: () -> String) -> Bool {
        guard (conflicts ?? []).allSatisfy(seen.contains) else { return false }
        conflicts = nil
        _ = seal(submit: rosterIds, baseRevision: baseRevision, lateReason: lateReason, now: now, newId: newId)
        return true
    }

    /// Seals the open batch (and the submission, if any) into one batch; nil when nothing waits.
    mutating func seal(submit: [String]?, baseRevision: Int?, lateReason: String?, now: Date, newId: () -> String) -> SealedBatch? {
        let waiting = openBatch
        if waiting.isEmpty && submit == nil { return nil }
        let body = SyncBody(
            batchId: newId(),
            baseRevision: baseRevision,
            ops: waiting,
            submit: submit.map { SubmitIntent(submittedAt: WireTime.string(now), studentIds: $0, lateReason: lateReason) }
        )
        // Strictly after every batch already sealed for the register, even within one instant.
        let after = sealedBatches.map(\.createdAt).max()
        let createdAt = after.map { max(now, $0.addingTimeInterval(0.001)) } ?? now
        let batch = SealedBatch(body: body, createdAt: createdAt, attempts: 0, state: .queued)
        sealedBatches.append(batch)
        for op in waiting { marks[op.studentId]?.batchId = body.batchId }
        return batch
    }

    /// The marks still on their way: they override the school's marks when the register opens.
    var pendingMarks: [String: RegisterMark?] {
        let live = liveBatches
        var result: [String: RegisterMark?] = [:]
        for (student, row) in marks where row.batchId.map({ live.contains($0) }) ?? true {
            result.updateValue(row.mark, forKey: student)
        }
        return result
    }

    /// The school answered for `batchId`: its marks leave the phone and the copy takes the result.
    mutating func acknowledge(_ batchId: String, receipt: SyncReceipt) {
        let sent = sealedBatches.first { $0.batchId == batchId }?.body
        sealedBatches.removeAll { $0.batchId == batchId }
        marks = marks.filter { $0.value.batchId != batchId }
        let status = receipt.register.status
        if var cached = roster {
            var view = cached.view
            let applied = Set(receipt.applied)
            var mine: [String: RegisterMark?] = [:]
            for op in sent?.ops ?? [] where applied.contains(op.opId) { mine.updateValue(op.mark, forKey: op.studentId) }
            var theirs: [String: RegisterMark?] = [:]
            for c in receipt.conflicts { theirs.updateValue(c.serverMark, forKey: c.studentId) }
            view.roster = receipt.roster ?? view.roster.map { entry in
                var e = entry
                if let t = theirs[entry.studentId] { e.mark = t } else if let m = mine[entry.studentId] { e.mark = m }
                return e
            }
            view.status = status
            view.revision = receipt.register.revision
            view.submittedAt = receipt.register.submittedAt ?? view.submittedAt
            if status == "submitted" {
                view.can.write = false
                view.can.submit = false
            }
            cached.view = view
            roster = cached
        }
        listing?.item.status = status
        schoolStatus = status
        receivedAt = receipt.receivedAt
        setConflicts(status == "submitted" ? [] : (conflicts ?? []).filter { old in
            !receipt.conflicts.contains { $0.studentId == old.studentId }
        } + receipt.conflicts)
    }

    /// A submission that was not applied: its marks wait again, with their own op ids, as a draft, and
    /// the roster, when the school sent one, shows who is still missing.
    mutating func requeue(_ batchId: String, schoolRoster: [RosterPupil]) {
        guard let index = sealedBatches.firstIndex(where: { $0.batchId == batchId }) else { return }
        let batch = sealedBatches[index]
        // The school never got these marks, so a newer tap takes over what they replaced (FR-026).
        // It may sit in a later batch, which has not been sent yet: batches leave in order.
        var replaced = Set(batch.body.ops.map(\.studentId))
        let from = Dictionary(batch.body.ops.map { ($0.studentId, $0.fromMark) }, uniquingKeysWith: { first, _ in first })
        for i in sealedBatches.indices.dropFirst(index + 1) where sealedBatches[i].state == .queued {
            for j in sealedBatches[i].body.ops.indices {
                let student = sealedBatches[i].body.ops[j].studentId
                if replaced.remove(student) != nil { sealedBatches[i].body.ops[j].fromMark = from[student] ?? nil }
            }
        }
        for op in batch.body.ops {
            if let row = marks[op.studentId] {
                if row.batchId == batchId {
                    marks[op.studentId]?.batchId = nil
                } else if row.batchId == nil, replaced.contains(op.studentId) {
                    marks[op.studentId]?.fromMark = op.fromMark
                }
            } else {
                marks[op.studentId] = PupilMark(mark: op.mark, markedAt: op.markedAt, opId: op.opId, batchId: nil, fromMark: op.fromMark)
            }
        }
        sealedBatches.removeAll { $0.batchId == batchId }
        if !schoolRoster.isEmpty, var cached = roster {
            var known: [String: RegisterMark?] = [:]
            for entry in cached.view.roster { known.updateValue(entry.mark, forKey: entry.studentId) }
            // Names and order from the school; marks stay the school's own, not this batch's.
            cached.view.roster = schoolRoster.map {
                RosterPupil(studentId: $0.studentId, name: $0.name, mark: known[$0.studentId] ?? nil, activity: $0.activity, announced: $0.announced)
            }
            roster = cached
        }
    }

    mutating func setBatch(_ batchId: String, state: BatchState, code: String?) {
        guard let i = sealedBatches.firstIndex(where: { $0.batchId == batchId }) else { return }
        sealedBatches[i].state = state
        sealedBatches[i].problemCode = code
    }

    mutating func countAttempt(_ batchId: String) {
        guard let i = sealedBatches.firstIndex(where: { $0.batchId == batchId }) else { return }
        sealedBatches[i].attempts += 1
    }

    mutating func blockRemaining(_ state: BatchState, code: String) {
        for i in sealedBatches.indices where sealedBatches[i].state == .queued {
            sealedBatches[i].state = state
            sealedBatches[i].problemCode = code
        }
    }

    mutating func markSubmittedElsewhere() {
        if var cached = roster {
            cached.view.status = "submitted"
            cached.view.can.write = false
            cached.view.can.submit = false
            roster = cached
        }
        schoolStatus = "submitted"
        conflicts = nil
    }

    /// Marks of a register sent elsewhere that the school has too are no longer unsent; the rest wait for the
    /// person (FR-030).
    mutating func dropMatching(_ view: RegisterSnapshot) {
        let superseded = Set(sealedBatches.filter { $0.state == .superseded }.map(\.batchId))
        for pupil in view.roster {
            if let row = marks[pupil.studentId], let id = row.batchId, superseded.contains(id), row.mark == pupil.mark {
                marks.removeValue(forKey: pupil.studentId)
            }
        }
        let kept = Set(marks.values.compactMap(\.batchId))
        sealedBatches.removeAll { $0.state == .superseded && !kept.contains($0.batchId) }
    }

    /// Unsent marks that differ from a register already sent.
    var differingMarks: Int {
        let superseded = Set(sealedBatches.filter { $0.state == .superseded }.map(\.batchId))
        return marks.values.count { $0.batchId.map(superseded.contains) ?? false }
    }

    /// Where the register's marks stand (Android `SyncEngine.outcome`).
    func outcome(now: Date) -> FlushOutcome {
        let superseded = Set(sealedBatches.filter { $0.state == .superseded }.map(\.batchId))
        // Marks of a register sent elsewhere have their own notice: they can no longer be "sent now".
        let waitingSince = marks.values.filter { !($0.batchId.map(superseded.contains) ?? false) }.compactMap { WireTime.date($0.markedAt) }
            + sealedBatches.filter { $0.state != .superseded }.map(\.createdAt)
        let stale = waitingSince.min().map { now.timeIntervalSince($0) > offlineRetention } ?? false
        let proposals = marks.compactMap { student, row -> ProposedCorrection? in
            guard let id = row.batchId, superseded.contains(id) else { return nil }
            return ProposedCorrection(studentId: student, proposedMark: row.mark)
        }.sorted { $0.studentId < $1.studentId }
        let queued = sealedBatches.filter { $0.state == .queued }
        let waiting = marks.values.contains { $0.batchId == nil }
        let blocked = sealedBatches.first { $0.state == .blocked }
        let signIn = sealedBatches.contains { $0.state == .needsSignIn }
        let indicator: SyncIndicator =
            if signIn { .needsSignIn }
            else if blocked != nil { .needsDiscardConfirm }
            else if queued.contains(where: { $0.attempts >= 3 }) { .failed }
            else if state == .sending { .sending }
            else if queued.contains(where: \.isSubmit) { .submittedLocal }
            else if !queued.isEmpty || waiting { .savedLocal }
            else { .sent }
        return FlushOutcome(
            indicator: indicator,
            receivedAt: receivedAt,
            conflicts: conflicts ?? [],
            proposedCorrections: proposals,
            hasStaleUnsent: stale,
            problemCode: blocked?.problemCode ?? sealedBatches.first { $0.state != .queued }?.problemCode,
            retryable: (!queued.isEmpty || waiting) && blocked == nil && !signIn,
            unsentMarks: marks.count,
            schoolStatus: schoolStatus
        )
    }

    /// True for a roster this teacher holds only through cover (004 R7): the cover can end at any
    /// moment and the phone cannot check that offline, so such a roster is never kept.
    static func isSubstitute(_ view: RegisterSnapshot, role: String) -> Bool {
        role == "teacher" && view.teacherOfRecord.source == "cover"
            && (view.can.write || view.can.submit || view.can.correct || view.can.submitLate)
    }
}

/// Display rank of a mark in the register: unmarked, absent, late, excused, present (012 FR-028).
func markRank(_ mark: RegisterMark?) -> Int {
    switch mark {
    case nil: 0
    case .absent: 1
    case .late: 2
    case .excused: 3
    case .present: 4
    }
}

/// Roster in register order (Android `registerOrder`); stable, so the school's order holds within a state.
func registerOrder(_ roster: [RosterPupil], marks: [String: RegisterMark?]) -> [RosterPupil] {
    roster.enumerated()
        .sorted {
            (markRank(marks[$0.element.studentId] ?? nil), $0.offset) < (markRank(marks[$1.element.studentId] ?? nil), $1.offset)
        }
        .map(\.element)
}

// MARK: - The store

/// Writes a register file. Tests wrap it to count writes or to fail one.
struct RegisterFileIO: Sendable {
    var write: @Sendable (Data, URL, Data.WritingOptions) throws -> Void
    var read: @Sendable (URL) -> Data? = { try? Data(contentsOf: $0) }
    /// False keeps every register in this process: no folder, no file (053 T030).
    var onDisk = true
    var delete: @Sendable (URL) -> Void = { try? FileManager.default.removeItem(at: $0) }

    static func memory() -> RegisterFileIO {
        let files = OSAllocatedUnfairLock(initialState: [URL: Data]())
        return RegisterFileIO(
            write: { data, url, _ in files.withLock { $0[url] = data } },
            read: { url in files.withLock { $0[url] } },
            onDisk: false,
            delete: { url in files.withLock { $0[url] = nil } }
        )
    }

    static let live = RegisterFileIO { data, url, options in try data.write(to: url, options: options) }
}

enum RegisterStoreError: Error, Equatable {
    /// A register file exists but cannot be read: it is kept as is, never overwritten.
    case unreadable(String)
}

/// Serializes every read and write of the register files (research R5). Each change is one whole
/// file written atomically (temporary file, then rename), readable after the first unlock, under a
/// directory excluded from backups.
actor RegisterStore {
    /// `Data.write` options of every register file.
    static let writeOptions: Data.WritingOptions = [.atomic, .completeFileProtectionUntilFirstUserAuthentication]

    static var defaultRoot: URL {
        URL.applicationSupportDirectory.appending(path: "offline", directoryHint: .isDirectory)
    }

    nonisolated let root: URL
    private let now: @Sendable () -> Date
    private let newId: @Sendable () -> String
    private let io: RegisterFileIO
    /// Registers with a request in flight in this process (`state == .sending`).
    private var inFlight: Set<URL> = []
    private var rootPrepared = false

    init(
        root: URL = RegisterStore.defaultRoot,
        now: @escaping @Sendable () -> Date = { Date() },
        newId: @escaping @Sendable () -> String = { UUIDv7.string() },
        io: RegisterFileIO = .live
    ) {
        self.root = root
        self.now = now
        self.newId = newId
        self.io = io
    }

    // MARK: Files

    /// `<root>/<account>/<school>/<membership>/`, each component escaped.
    nonisolated func directory(_ owner: OfflineScope) -> URL {
        accountDirectory(owner.accountKey)
            .appending(path: Self.component(owner.schoolId), directoryHint: .isDirectory)
            .appending(path: Self.component(owner.membershipId), directoryHint: .isDirectory)
    }

    nonisolated func fileURL(_ owner: OfflineScope, _ sessionId: String) -> URL {
        directory(owner).appending(path: Self.component(sessionId) + ".json", directoryHint: .notDirectory)
    }

    nonisolated func accountDirectory(_ accountKey: String) -> URL {
        root.appending(path: Self.component(accountKey), directoryHint: .isDirectory)
    }

    /// Letters, digits, `-` and `_` as is; everything else percent-escaped (`account:` → `account%3A`).
    private nonisolated static func component(_ value: String) -> String {
        let allowed = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_")
        let escaped = value.addingPercentEncoding(withAllowedCharacters: allowed) ?? ""
        return escaped.isEmpty ? "%00" : escaped
    }

    private func load(_ url: URL) throws -> OfflineRegister? {
        guard let data = io.read(url) else { return nil }
        guard var register = try? JSONDecoder().decode(OfflineRegister.self, from: data) else {
            throw RegisterStoreError.unreadable(url.lastPathComponent)
        }
        // A `sending` state left by a process that ended mid-request.
        if register.state == .sending && !inFlight.contains(url) { register.refreshDerived(sending: false) }
        return register
    }

    private func save(_ register: OfflineRegister) throws {
        var register = register
        let url = fileURL(register.owner, register.sessionId)
        register.refreshDerived(sending: inFlight.contains(url))
        if io.onDisk {
            try prepareRoot()
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        try io.write(try encoder.encode(register), url, Self.writeOptions)
    }

    /// Creates the root once, excluded from backups (its content is never restored on a new phone).
    private func prepareRoot() throws {
        if rootPrepared { return }
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        var url = root
        try url.setResourceValues(values)
        rootPrepared = true
    }

    private func remove(_ url: URL) {
        io.delete(url)
        guard io.onDisk else { return }
        var dir = url.deletingLastPathComponent()
        let rootPath = root.standardizedFileURL.path(percentEncoded: false)
        // Empty owner directories go too, up to the root.
        while dir.standardizedFileURL.path(percentEncoded: false).count > rootPath.count,
              (try? FileManager.default.contentsOfDirectory(atPath: dir.path(percentEncoded: false)))?.isEmpty == true {
            try? FileManager.default.removeItem(at: dir)
            dir = dir.deletingLastPathComponent()
        }
    }

    /// Every readable register file on the phone (account-wide housekeeping only).
    private func everything() -> [OfflineRegister] {
        let urls = FileManager.default.enumerator(at: root, includingPropertiesForKeys: nil)?.allObjects as? [URL] ?? []
        return urls.filter { $0.pathExtension == "json" }
            .compactMap { try? load($0) }
            .sorted { ($0.date, $0.startTime, $0.sessionId) < ($1.date, $1.startTime, $1.sessionId) }
    }

    /// Reads, changes and writes one register as one step. Setting the register to nil deletes the
    /// file; an unchanged register is not written again.
    @discardableResult
    func mutate<T: Sendable>(
        _ owner: OfflineScope, _ sessionId: String,
        _ change: @Sendable (inout OfflineRegister?, _ now: Date, _ newId: () -> String) -> T
    ) throws -> T {
        let url = fileURL(owner, sessionId)
        let before = try load(url)
        var register = before
        let result = change(&register, now(), newId)
        if register != before {
            if let register { try save(register) } else { remove(url) }
        }
        return result
    }

    // MARK: Reads

    func register(_ owner: OfflineScope, _ sessionId: String) -> OfflineRegister? {
        try? load(fileURL(owner, sessionId))
    }

    /// The registers of one owner (same account and membership).
    func registers(_ owner: OfflineScope) -> [OfflineRegister] {
        everything().filter { $0.owner.accountKey == owner.accountKey && $0.owner.membershipId == owner.membershipId }
    }

    func pendingMarks(_ owner: OfflineScope, _ sessionId: String) -> [String: RegisterMark?] {
        register(owner, sessionId)?.pendingMarks ?? [:]
    }

    func hasWaitingMarks(_ owner: OfflineScope, _ sessionId: String) -> Bool {
        !(register(owner, sessionId)?.openBatch.isEmpty ?? true)
    }

    func outcome(_ owner: OfflineScope, _ sessionId: String) -> FlushOutcome {
        (register(owner, sessionId) ?? OfflineRegister(owner: owner, sessionId: sessionId)).outcome(now: now())
    }

    // MARK: Taps

    /// Stores one tap: one atomic write.
    func recordMark(_ owner: OfflineScope, _ sessionId: String, student: String, mark: RegisterMark?, shown: RegisterMark? = nil) throws {
        try recordMarks(owner, sessionId, [student: mark], shown: shown.map { [student: $0] } ?? [:])
    }

    /// Stores several taps ("mark remaining present", undo) in one atomic write. Never waits for a
    /// send in progress.
    func recordMarks(_ owner: OfflineScope, _ sessionId: String, _ taps: [String: RegisterMark?], shown: [String: RegisterMark] = [:]) throws {
        if taps.isEmpty { return }
        try mutate(owner, sessionId) { register, now, newId in
            var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
            r.record(taps, shown: shown, at: WireTime.string(now), newId: newId)
            register = r
        }
    }

    /// Seals the open batch (and the submission) into one sealed batch; nil when nothing waits.
    @discardableResult
    func seal(_ owner: OfflineScope, _ sessionId: String, submit: [String]? = nil, baseRevision: Int? = nil,
              lateReason: String? = nil) throws -> SealedBatch? {
        try mutate(owner, sessionId) { register, now, newId in
            var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
            let batch = r.seal(submit: submit, baseRevision: baseRevision, lateReason: lateReason, now: now, newId: newId)
            if batch != nil { register = r }
            return batch
        }
    }

    /// Seals the submission unless a refused change was not shown yet (`OfflineRegister.sealSubmission`).
    func sealSubmission(_ owner: OfflineScope, _ sessionId: String, rosterIds: [String], baseRevision: Int?,
                        lateReason: String?, seen: [SyncConflict]) throws -> Bool {
        try mutate(owner, sessionId) { register, now, newId in
            var r = register ?? OfflineRegister(owner: owner, sessionId: sessionId)
            let sealed = r.sealSubmission(rosterIds, baseRevision: baseRevision, lateReason: lateReason, seen: seen, now: now, newId: newId)
            if sealed { register = r }
            return sealed
        }
    }

    /// Marks a register as having a request in flight (`state == .sending`) or not.
    func setSending(_ owner: OfflineScope, _ sessionId: String, _ sending: Bool) {
        let url = fileURL(owner, sessionId)
        if sending { inFlight.insert(url) } else { inFlight.remove(url) }
        guard let r = try? load(url) else { return }
        try? save(r)
    }

    // MARK: Cached copies (015 FR-030)

    /// Keeps the school's answer for showing the register without a connection. A substitute's
    /// roster is not kept: only the register's identity and receipts are.
    func cacheView(_ view: RegisterSnapshot, owner: OfflineScope) throws {
        try mutate(owner, view.session.id) { register, now, _ in
            var r = register ?? OfflineRegister(owner: owner, sessionId: view.session.id)
            r.date = view.session.sessionDate
            r.groupLabel = view.session.group.label
            r.startTime = view.session.startTime
            if view.status == "submitted" { r.dropMatching(view) }
            // Asked for before an acknowledgment and answered after it: the copy keeps the acknowledged marks (FR-027).
            if let kept = r.roster?.view, kept.revision > view.revision {
                register = r
                return
            }
            r.schoolStatus = view.status
            if view.status == "submitted" { r.conflicts = nil }
            if OfflineRegister.isSubstitute(view, role: owner.role) {
                r.roster = nil
            } else {
                let limits = [
                    now.addingTimeInterval(offlineRetention),
                    WireTime.date(view.correctionWindowEndsAt),
                    WireTime.day(view.session.sessionDate)?.addingTimeInterval(offlineRetention),
                ].compactMap { $0 }
                r.roster = CachedRoster(view: view, fetchedAt: now, usableUntil: limits.min() ?? now)
            }
            register = r
        }
    }

    /// The cached register while it may still be shown; never a substitute's roster.
    func cachedView(_ owner: OfflineScope, _ sessionId: String) -> CachedRoster? {
        guard let cached = register(owner, sessionId)?.roster, cached.usableUntil > now(),
              !OfflineRegister.isSubstitute(cached.view, role: owner.role) else { return nil }
        return cached
    }

    /// When the roster was fetched: used to skip a prefetch made minutes ago.
    func cachedAt(_ owner: OfflineScope, _ sessionId: String) -> Date? {
        register(owner, sessionId)?.roster?.fetchedAt
    }

    /// Keeps the "my registers" rows the school returned (no names), usable for 72 hours.
    func cacheList(_ items: [RegisterListing], owner: OfflineScope) throws {
        for item in items {
            try mutate(owner, item.session.id) { register, now, _ in
                var r = register ?? OfflineRegister(owner: owner, sessionId: item.session.id)
                r.date = item.session.sessionDate
                r.groupLabel = item.session.group.label
                r.startTime = item.session.startTime
                r.listing = CachedListing(item: item, usableUntil: now.addingTimeInterval(offlineRetention))
                register = r
            }
        }
    }

    /// Cached rows that may still be shown; cover rows only online.
    func cachedList(_ owner: OfflineScope) -> [RegisterListing] {
        let now = now()
        return registers(owner).compactMap { r in
            guard let l = r.listing, l.usableUntil > now, !l.item.cover else { return nil }
            return l.item
        }
    }

    /// Stops showing a register this owner may no longer open (403/404, ended cover): the roster
    /// goes; unsent marks stay, without names, until the owner confirms a discard.
    func forgetRoster(_ owner: OfflineScope, _ sessionId: String) throws {
        try mutate(owner, sessionId) { register, _, _ in
            guard var r = register else { return }
            r.roster = nil
            r.listing = nil
            register = r.hasUnsent ? r : nil
        }
    }

    /// After the owner confirmed it: deletes every unsent mark and batch of the register.
    func discard(_ owner: OfflineScope, _ sessionId: String) throws {
        try mutate(owner, sessionId) { register, _, _ in
            guard var r = register else { return }
            r.marks = [:]
            r.sealedBatches = []
            r.notes = nil // 040 behaviour notes: the owner discards the register's unsent work, notes included
            register = r.roster == nil ? nil : r
        }
    }

    // MARK: Account-wide rules (Android `OfflineHousekeeping`)

    /// Unsent marks of an account on this phone (all its memberships).
    func unsentMarks(_ accountKey: String) -> Int {
        // 040 behaviour notes: a waiting note is unsent work too.
        everything().filter { $0.owner.accountKey == accountKey }.reduce(0) { $0 + $1.marks.count + $1.waitingNotes.count }
    }

    /// Registers of the account's current memberships with something to send: queued batches, or
    /// taps still waiting for a batch (taps made before a restart).
    func queued(_ accountKey: String, membershipIds: Set<String>) -> [RegisterRef] {
        everything().filter { r in
            r.owner.accountKey == accountKey && membershipIds.contains(r.owner.membershipId)
                && (r.sealedBatches.contains { $0.state == .queued } || !r.openBatch.isEmpty
                    || r.waitingNotes.contains { $0.state == .queued }) // 040 behaviour notes
        }.map { RegisterRef(owner: $0.owner, sessionId: $0.sessionId) }
    }

    /// Unsent work of `accountKey` under memberships it no longer holds.
    func endedRoles(_ accountKey: String, membershipIds: Set<String>) -> [UnsentWork] {
        unsent(accountKey).filter { !membershipIds.contains($0.owner.membershipId) }
    }

    /// Every register of the account with unsent marks: the explicit sign-out confirmation names them.
    func unsentRegisters(_ accountKey: String) -> [UnsentWork] {
        unsent(accountKey)
    }

    /// Unsent work the owner must send or discard (004 R4): older than 72 hours, under an ended
    /// membership, or refused by the school.
    func needsSendOrDiscard(_ accountKey: String, membershipIds: Set<String>) -> [UnsentWork] {
        let now = now()
        let flagged = Set(everything().filter { r in
            r.owner.accountKey == accountKey && r.hasUnsent && (
                !membershipIds.contains(r.owner.membershipId)
                    || (r.oldestUnsentAt.map { now.timeIntervalSince($0) > offlineRetention } ?? false)
                    || r.sealedBatches.contains { $0.state == .blocked || $0.state == .superseded }
            )
        }.map { RegisterRef(owner: $0.owner, sessionId: $0.sessionId) })
        return unsent(accountKey).filter { flagged.contains(RegisterRef(owner: $0.owner, sessionId: $0.sessionId)) }
    }

    private func unsent(_ accountKey: String) -> [UnsentWork] {
        everything().filter { $0.owner.accountKey == accountKey && $0.hasUnsent }
            // shortcut: notes counted as marks in the unsent wording (040), until a notes string exists.
            .map { UnsentWork(owner: $0.owner, sessionId: $0.sessionId, groupLabel: $0.groupLabel, sessionDate: $0.date, marks: $0.marks.count + $0.waitingNotes.count, differing: $0.differingMarks) }
            .sorted { ($0.sessionDate, $0.groupLabel, $0.sessionId) < ($1.sessionDate, $1.groupLabel, $1.sessionId) }
    }

    /// The school verified `accountKey` holding `membershipIds`: drops rosters of other accounts,
    /// of ended memberships and past their clock (keeping unsent marks, without names), releases
    /// what an expired sign-in held back, and lists what may be sent and what waits for a decision.
    @discardableResult
    func onVerified(_ accountKey: String, membershipIds: Set<String>) -> (toSend: [RegisterRef], endedRoles: [UnsentWork]) {
        let now = now()
        for r in everything() {
            let held = r.owner.accountKey == accountKey && membershipIds.contains(r.owner.membershipId)
            try? mutate(r.owner, r.sessionId) { register, _, _ in
                guard var x = register else { return }
                if !held || (x.roster?.usableUntil ?? .distantPast) <= now { x.roster = nil }
                if !held || (x.listing?.usableUntil ?? .distantPast) <= now { x.listing = nil }
                let known = Set(x.sealedBatches.map(\.batchId))
                // A mark whose batch is gone was never acknowledged with it: it waits again.
                for (student, row) in x.marks where row.batchId.map({ !known.contains($0) }) ?? false {
                    x.marks[student]?.batchId = nil
                }
                if held {
                    for i in x.sealedBatches.indices where x.sealedBatches[i].state == .needsSignIn {
                        x.sealedBatches[i].state = .queued
                        x.sealedBatches[i].attempts = 0
                        x.sealedBatches[i].problemCode = nil
                    }
                }
                register = (x.roster == nil && x.listing == nil && !x.hasUnsent) ? nil : x
            }
        }
        return (queued(accountKey, membershipIds: membershipIds), endedRoles(accountKey, membershipIds: membershipIds))
    }

    /// The session of `accountKey` is no longer valid (401): its queued batches wait for the same
    /// account to be verified again (research R4).
    func holdForSignIn(_ accountKey: String, code: String = "unauthenticated") {
        for r in everything() where r.owner.accountKey == accountKey && r.sealedBatches.contains(where: { $0.state == .queued }) {
            try? mutate(r.owner, r.sessionId) { register, _, _ in
                register?.blockRemaining(.needsSignIn, code: code)
            }
        }
    }

    /// Explicit sign-out or sign out everywhere, after the person confirmed: nothing of the account
    /// stays on the phone. Another account's work is untouched.
    func signOut(_ accountKey: String) {
        let dir = accountDirectory(accountKey).standardizedFileURL.path(percentEncoded: false)
        inFlight = inFlight.filter { !$0.standardizedFileURL.path(percentEncoded: false).hasPrefix(dir) }
        try? FileManager.default.removeItem(at: accountDirectory(accountKey))
    }

    /// The person confirmed deleting what an ended role left on the phone.
    func deleteMembership(_ accountKey: String, membershipId: String) {
        for r in everything() where r.owner.accountKey == accountKey && r.owner.membershipId == membershipId {
            remove(fileURL(r.owner, r.sessionId))
        }
    }

    /// Removes every register file (reinstall wipe, tests).
    func deleteAll() {
        inFlight = []
        rootPrepared = false
        try? FileManager.default.removeItem(at: root)
    }
}

/// Time-ordered UUIDs (RFC 9562 version 7) for `batch_id` and `op_id` (004 R3): 48 bits of Unix
/// milliseconds, the version, 74 random bits and the variant. Foundation has no generator.
enum UUIDv7 {
    static func make(at date: Date = Date()) -> UUID {
        var rng = SystemRandomNumberGenerator()
        let ms = UInt64(max(0, date.timeIntervalSince1970 * 1000))
        var b = [UInt8](repeating: 0, count: 16)
        for i in 0..<6 { b[i] = UInt8(truncatingIfNeeded: ms >> (8 * (5 - i))) }
        for i in 6..<16 { b[i] = rng.next() }
        b[6] = 0x70 | (b[6] & 0x0F)
        b[8] = 0x80 | (b[8] & 0x3F)
        return UUID(uuid: (b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]))
    }

    /// Lowercase, as the server returns identifiers.
    static func string(at date: Date = Date()) -> String {
        make(at: date).uuidString.lowercased()
    }
}
