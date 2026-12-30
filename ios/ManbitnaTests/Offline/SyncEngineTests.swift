import Foundation
import HTTPTypes
import OpenAPIRuntime
import Testing
import os
@testable import Manbitna

// MARK: - A server-like school

/// Answers the 004 R3 sync protocol like the server (Android `FakeSchool`): a receipt per
/// `batch_id` (the same body is answered again, another body under the same id is
/// `batch_id_reused`), per-pupil last write by `min(marked_at, received_at)` for an op that names the mark
/// it replaces (FR-026: a change to a mark it does not name is a conflict, and a conflict stops the
/// submission), an atomic submission
/// that needs every pupil on the roster (`roster_incomplete` applies nothing), and
/// `register_submitted` afterwards. One register per session id. Fictional data only.
actor FakeSchool: RegisterSyncAPI {
    struct Register {
        var roster: [String]
        var status = "untouched"
        var revision = 0
        var marks: [String: (mark: RegisterMark?, at: Date)] = [:]
    }

    private let defaultRoster: [String]
    private var registers: [String: Register] = [:]
    private var receivedSeq = 0.0
    private var receipts: [String: (SyncBody, SyncReceipt)] = [:]

    /// Every op the school applied, in order: an op id appears at most once.
    private(set) var appliedOps: [String] = []
    /// Bodies that reached the school (replays included).
    private(set) var arrivals: [SyncBody] = []
    /// Every send attempt, with the token it carried, reached or not.
    private(set) var attempts: [(body: SyncBody, token: String)] = []
    /// Thrown in order before the request reaches the school.
    private var failures: [APIError] = []
    /// No connection: requests fail before reaching the school.
    private var offline = false
    private var droppedReads = 0
    /// The next applied batch's answer is lost on the way back (the school keeps it).
    private var loseNextResponse = false
    /// Runs once while the next request is in flight.
    private var duringRequest: (@Sendable () async -> Void)?

    private(set) var views: [String: RegisterSnapshot] = [:]
    private var viewFailures: [String: APIError] = [:]
    private var listings: [RegisterListing] = []
    private var listFailure: APIError?
    private(set) var listCalls: [String] = []
    private(set) var viewCalls: [String] = []

    init(roster: [String]) { defaultRoster = roster }

    func fail(_ failure: APIError...) { failures += failure }
    func setOffline(_ value: Bool) { offline = value }
    var isOffline: Bool { offline }
    func loseNextAnswer() { loseNextResponse = true }
    func whileSending(_ hook: @escaping @Sendable () async -> Void) { duringRequest = hook }
    func enrol(_ pupil: String, in sessionId: String) { registers[sessionId, default: Register(roster: defaultRoster)].roster.append(pupil) }
    func submittedElsewhere(_ sessionId: String) { registers[sessionId, default: Register(roster: defaultRoster)].status = "submitted" }
    func officeMarked(_ sessionId: String, _ pupil: String, _ mark: RegisterMark, at: Date) {
        registers[sessionId, default: Register(roster: defaultRoster)].marks[pupil] = (mark, at)
    }
    /// Another device marks pupils; the register's revision moves with it.
    func markedElsewhere(_ sessionId: String, _ marks: [String: RegisterMark], at: Date = WireTime.date("2026-11-01T06:00:00Z")!) {
        for (pupil, mark) in marks { registers[sessionId, default: Register(roster: defaultRoster)].marks[pupil] = (mark, at) }
        registers[sessionId]?.revision += 1
        if registers[sessionId]?.status == "untouched" { registers[sessionId]?.status = "in_progress" }
    }
    /// The next reads of a register get no answer.
    func dropReads(_ count: Int) { droppedReads = count }
    /// The register as `GET …/register` answers it now.
    func current(_ sessionId: String) -> RegisterSnapshot {
        let r = registers[sessionId] ?? Register(roster: defaultRoster)
        var view = registerView(
            sessionId, r.roster.map { RosterPupil(studentId: $0, name: "تلميذ \($0)", mark: r.marks[$0]?.mark ?? nil) },
            status: r.status, canWrite: r.status != "submitted"
        )
        view.revision = r.revision
        return view
    }
    func publish(_ view: RegisterSnapshot) { views[view.session.id] = view }
    func refuseView(_ sessionId: String, _ failure: APIError) { viewFailures[sessionId] = failure }
    func list(_ items: [RegisterListing], failure: APIError? = nil) { listings = items; listFailure = failure }

    func status(_ sessionId: String) -> String { registers[sessionId]?.status ?? "untouched" }
    func marks(_ sessionId: String) -> [String: RegisterMark?] {
        var result: [String: RegisterMark?] = [:]
        for (pupil, value) in registers[sessionId]?.marks ?? [:] { result.updateValue(value.mark, forKey: pupil) }
        return result
    }

    func syncRegister(membershipId: String, sessionId: String, body: SyncBody, token: String) async throws(APIError) -> SyncReceipt {
        attempts.append((body, token))
        if !failures.isEmpty { throw failures.removeFirst() }
        if offline { throw APIError.transport(.offline) }
        if let hook = duringRequest {
            duringRequest = nil
            await hook()
        }
        arrivals.append(body)
        if let receipt = receipts[body.batchId] {
            if receipt.0 != body { throw schoolRefusal(422, "batch_id_reused") }
            var answer = receipt.1
            answer.replayed = true
            return answer
        }
        var register = registers[sessionId] ?? Register(roster: defaultRoster)
        if register.status == "submitted" { throw schoolRefusal(409, "register_submitted") }
        receivedSeq += 1
        let receivedAt = WireTime.date("2026-11-01T08:00:00Z")!.addingTimeInterval(receivedSeq)
        var after = register.marks
        var applied: [String] = []
        var conflicts: [SyncConflict] = []
        for op in body.ops {
            let effective = min(WireTime.date(op.markedAt)!, receivedAt)
            if let current = after[op.studentId],
               effective < current.at || (current.mark != nil && current.mark != op.mark && current.mark != op.fromMark) {
                conflicts.append(SyncConflict(studentId: op.studentId, serverMark: current.mark, setByName: "الإدارة", setAt: WireTime.string(current.at)))
            } else {
                after[op.studentId] = (op.mark, effective)
                applied.append(op.opId)
            }
        }
        let final = body.submit != nil && conflicts.isEmpty
        if final {
            let missing = register.roster.filter { (after[$0]?.mark ?? nil) == nil }
            if !missing.isEmpty {
                throw APIError.problem(APIProblem(
                    status: 422, code: "roster_incomplete", title: "", errors: nil, missing: missing,
                    roster: register.roster.map { RosterPupil(studentId: $0, name: "تلميذ \($0)", mark: after[$0]?.mark ?? nil) }
                ))
            }
        }
        register.marks = after
        register.revision += 1
        register.status = final ? "submitted" : "in_progress"
        registers[sessionId] = register
        appliedOps += applied
        let answer = SyncReceipt(
            register: RegisterSummary(sessionId: sessionId, status: register.status, revision: register.revision,
                                      submittedAt: final ? WireTime.string(receivedAt) : nil),
            applied: applied, conflicts: conflicts, receivedAt: WireTime.string(receivedAt)
        )
        receipts[body.batchId] = (body, answer)
        if loseNextResponse {
            loseNextResponse = false
            throw APIError.transport(.timeout)
        }
        return answer
    }

    func register(membershipId: String, sessionId: String, token: String) async throws(APIError) -> RegisterSnapshot {
        viewCalls.append(sessionId)
        if offline { throw APIError.transport(.offline) }
        if let failure = viewFailures[sessionId] { throw failure }
        if droppedReads > 0 {
            droppedReads -= 1
            throw APIError.transport(.timeout)
        }
        if let view = views[sessionId] { return view }
        guard registers[sessionId] != nil else { throw schoolRefusal(404, "not_found") }
        return current(sessionId)
    }

    func myRegisters(membershipId: String, from: String, to: String, token: String) async throws(APIError) -> [RegisterListing] {
        listCalls.append("\(from)..\(to)")
        if offline { throw APIError.transport(.offline) }
        if let listFailure { throw listFailure }
        return listings
    }
}

func schoolRefusal(_ status: Int, _ code: String) -> APIError {
    status == 401 ? .unauthenticated : .problem(APIProblem(status: status, code: code, title: "", errors: nil))
}

/// The signed-in session as the school last verified it.
final class SessionBox: Sendable {
    private let value = OSAllocatedUnfairLock<VerifiedSession?>(initialState: nil)

    var current: VerifiedSession? { value.withLock { $0 } }
    func set(_ session: VerifiedSession?) { value.withLock { $0 = session } }
}

func verifiedSession(_ token: String, _ owner: OfflineScope, memberships: [String]? = nil) -> VerifiedSession {
    VerifiedSession(
        token: token, verifiedTokenFingerprint: tokenFingerprint(token), accountKey: owner.accountKey,
        memberships: (memberships ?? [owner.membershipId]).map {
            .init(membershipId: $0, schoolId: owner.schoolId, role: "teacher", timeZone: TimeZone(identifier: "Africa/Casablanca")!)
        }
    )
}

// MARK: - Tests

/// 017 T033: the 004 R3 protocol against a server-like school (FR-014, research R4), with the
/// Android cases of `SyncEngineTest`, `DraftDeliveryTest` and `BackgroundSendOwnershipTest`.
final class SyncEngineTests {
    let root = freshRoot()
    let clock = TestClock()
    let ids = TestIds()
    let sessions = SessionBox()
    let store: RegisterStore

    init() {
        store = makeStore(root: root, clock: clock, ids: ids)
        sessions.set(verifiedSession("tok-a", teacherA))
    }

    deinit { try? FileManager.default.removeItem(at: root) }

    private func makeEngine(_ school: FakeSchool, store: RegisterStore? = nil) -> SyncEngine {
        let sessions = sessions
        let clock = clock
        return SyncEngine(store: store ?? self.store, api: school, session: { sessions.current }, now: { clock.now })
    }

    private func restartedStore() -> RegisterStore { makeStore(root: root, clock: clock, ids: ids) }

    // MARK: Sealing

    @Test func theOpenBatchIsSealedOnTheFirstSendAttemptAndLaterTapsGoInTheNext() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2", "p-3"])
        let engine = makeEngine(school)
        let store = store
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": .present])
        let waiting = try #require(await store.register(teacherA, "s-1"))
        #expect(waiting.sealedBatches.isEmpty, "taps wait in the open batch until a send")
        await school.whileSending { try? await store.recordMark(teacherA, "s-1", student: "p-3", mark: .late) }

        let first = await engine.send(teacherA, "s-1")
        let sent = await school.arrivals
        #expect(sent.count == 1)
        #expect(sent[0].ops.map(\.opId) == waiting.openBatch.map(\.opId), "the open batch, sealed with its op ids")
        #expect(first.indicator == .savedLocal, "the tap made during the send waits for the next batch")
        #expect(await store.pendingMarks(teacherA, "s-1") == ["p-3": .late])

        let second = await engine.send(teacherA, "s-1")
        #expect(second.indicator == .sent)
        let all = await school.arrivals
        #expect(all.count == 2)
        #expect(all[1].ops.map(\.studentId) == ["p-3"])
        #expect(all[0].batchId != all[1].batchId)
    }

    @Test func aRetryResendsTheSameBodyWithTheSameBatchIdAndAdoptsConflicts() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.officeMarked("s-1", "p-1", .absent, at: firstMorning.addingTimeInterval(1800))
        await school.fail(APIError.transport(.offline))
        let engine = makeEngine(school)
        try await store.cacheView(registerView("s-1", pupils("p-1")), owner: teacherA)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .present)
        let sealed = try #require(try await store.seal(teacherA, "s-1"))

        let first = await engine.send(teacherA, "s-1")
        #expect(first.indicator == .savedLocal)
        #expect(first.retryable)
        #expect(await store.pendingMarks(teacherA, "s-1") == ["p-1": .present])

        let second = await engine.send(teacherA, "s-1")
        #expect(second.indicator == .sent)
        let attempts = await school.attempts.map(\.body)
        #expect(attempts.map(\.batchId) == [sealed.batchId, sealed.batchId])
        #expect(attempts[0] == attempts[1], "the retry carries the sealed body unchanged")
        #expect(second.conflicts.map(\.serverMark) == [.absent])
        #expect(await store.pendingMarks(teacherA, "s-1").isEmpty)
        #expect(await store.cachedView(teacherA, "s-1")?.view.roster.first?.mark == .absent, "the school's newer mark is adopted")
        let r = try #require(await store.register(teacherA, "s-1"))
        #expect(r.sealedBatches.isEmpty && r.marks.isEmpty)
    }

    @Test func anUncertainAnswerKeepsTheBatchAndItsReplayIsAppliedOnce() async throws {
        let school = FakeSchool(roster: ["p-1"])
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        await school.loseNextAnswer()

        let lost = await engine.send(teacherA, "s-1")
        #expect(lost.indicator == .savedLocal)
        #expect(lost.retryable)
        #expect(try #require(await store.register(teacherA, "s-1")).sealedBatches.count == 1, "kept until the school's answer")
        #expect(await school.appliedOps.count == 1)

        let again = await engine.send(teacherA, "s-1")
        #expect(again.indicator == .sent)
        #expect(Set(await school.arrivals.map(\.batchId)).count == 1, "the replay carried the same batch")
        #expect(await school.appliedOps.count == 1, "applied once")
    }

    @Test func retryableAnswersKeepTheBatchUnchangedAndCountAttempts() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.fail(APIError.transport(.timeout), schoolRefusal(503, "unavailable"), schoolRefusal(429, "rate_limited"))
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-5", student: "p-1", mark: .present)
        let sealed = try #require(try await store.seal(teacherA, "s-5", submit: ["p-1"]))
        for _ in 0..<3 { await engine.send(teacherA, "s-5") }

        let state = await engine.state(teacherA, "s-5")
        #expect(state.indicator == .failed)
        #expect(state.retryable, "still sent again later")
        let batch = try #require(await store.register(teacherA, "s-5")?.sealedBatches.first)
        #expect(batch.body == sealed.body)
        #expect(batch.attempts == 3)
    }

    // MARK: Receipts and states

    @Test func theReceiptRemovesTheBatchAndOnlyTheSchoolsAcceptanceIsFinal() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2"])
        let engine = makeEngine(school)
        try await store.cacheView(registerView("s-1", pupils("p-1", "p-2")), owner: teacherA)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        let opId = try #require(await store.register(teacherA, "s-1")?.marks["p-1"]?.opId)

        let draft = await engine.send(teacherA, "s-1")
        #expect(draft.indicator == .sent)
        #expect(draft.schoolStatus == "in_progress")
        #expect(draft.receivedAt != nil)
        #expect(await school.appliedOps == [opId])
        #expect(await school.status("s-1") == "in_progress", "a draft, not the final register")
        let afterDraft = try #require(await store.register(teacherA, "s-1"))
        #expect(afterDraft.sealedBatches.isEmpty && afterDraft.marks.isEmpty)
        #expect(afterDraft.state == .receivedDraft)

        // After a restart the phone still knows the school received a draft.
        let restarted = restartedStore()
        #expect(await restarted.register(teacherA, "s-1")?.state == .receivedDraft)
        #expect(await restarted.outcome(teacherA, "s-1").receivedAt == draft.receivedAt)

        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-2", mark: .present)
        let final = try await engine.submit(teacherA, "s-1", rosterIds: ["p-1", "p-2"], baseRevision: 1)
        #expect(final.indicator == .sent)
        #expect(final.schoolStatus == "submitted")
        #expect(await store.register(teacherA, "s-1")?.state == .acceptedFinal)
        let view = try #require(await store.cachedView(teacherA, "s-1")?.view)
        #expect(view.status == "submitted")
        #expect(!view.can.write)
    }

    @Test func draftsAndTheSubmissionArriveInOrder() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2"])
        let engine = makeEngine(school)
        await school.setOffline(true)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        #expect(await engine.send(teacherA, "s-1").indicator == .savedLocal)
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-2", mark: .present)
        let pending = try await engine.submit(teacherA, "s-1", rosterIds: ["p-1", "p-2"], baseRevision: 0)
        #expect(pending.indicator == .submittedLocal, "submitted on this phone, not yet received")
        #expect(pending.schoolStatus != "submitted")

        await school.setOffline(false)
        let done = await engine.send(teacherA, "s-1")
        #expect(done.indicator == .sent)
        #expect(done.schoolStatus == "submitted")
        #expect(await school.arrivals.map { $0.submit != nil } == [false, true], "the draft first, then the submission")
        #expect(await school.marks("s-1") == ["p-1": .absent, "p-2": .present])
    }

    // MARK: Sign-in

    @Test func a401MovesWorkToNeedsSignInUntilTheSameAccountSignsInAgain() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.fail(schoolRefusal(401, "unauthenticated"))
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        try await store.seal(teacherA, "s-1", submit: ["p-1"])
        try await store.recordMark(teacherA, "s-2", student: "p-1", mark: .absent)
        try await store.seal(teacherA, "s-2")

        let report = await engine.sendPending()
        #expect(report.needsSignIn)
        #expect(report.attempted == 1, "the other registers are not tried with a refused session")
        #expect(await store.register(teacherA, "s-1")?.state == .needsSignIn)
        #expect(await store.register(teacherA, "s-2")?.state == .needsSignIn, "all of the account's queued work waits")
        #expect(await store.pendingMarks(teacherA, "s-1") == ["p-1": .late], "the marks are kept")

        // Signed out: nothing is sent.
        sessions.set(nil)
        await engine.sendPending()
        #expect(await engine.send(teacherA, "s-1").indicator == .needsSignIn)
        // Another account signs in on the phone, even one listing the same membership id.
        sessions.set(verifiedSession("tok-b", teacherB, memberships: [teacherB.membershipId, teacherA.membershipId]))
        await engine.onVerified()
        #expect(await school.attempts.count == 1)
        #expect(await store.register(teacherA, "s-1")?.state == .needsSignIn)

        // The same account signs in again (new token) and the school confirms the membership.
        sessions.set(verifiedSession("tok-a2", teacherA))
        let ended = await engine.onVerified()
        #expect(ended.isEmpty)
        let attempts = await school.attempts
        #expect(attempts.count == 3)
        #expect(attempts.dropFirst().allSatisfy { $0.token == "tok-a2" }, "resumed with the new token")
        #expect(await school.status("s-1") == "submitted")
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
    }

    @Test func anExpiredSignInHoldsLaterBatchesSoTheOrderIsKept() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.fail(schoolRefusal(401, "unauthenticated"))
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        #expect(await engine.send(teacherA, "s-1").indicator == .needsSignIn)
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        await engine.send(teacherA, "s-1")
        #expect(await school.arrivals.isEmpty, "nothing reached the school out of order")
        #expect(await store.register(teacherA, "s-1")?.sealedBatches.map(\.state) == [.needsSignIn, .queued])

        sessions.set(verifiedSession("tok-a2", teacherA))
        await engine.onVerified()
        #expect(await engine.state(teacherA, "s-1").indicator == .sent)
        #expect(await school.marks("s-1") == ["p-1": .late])
    }

    @Test func onlyTheVerifiedOwnerSendsTheWork() async throws {
        let school = FakeSchool(roster: ["p-1"])
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        try await store.seal(teacherA, "s-1", submit: ["p-1"])

        sessions.set(nil)
        #expect(await engine.sendPending().attempted == 0)
        // A copy verified for another token (a new sign-in not checked yet) is not this session's.
        var unverified = verifiedSession("tok-new", teacherA)
        unverified.verifiedTokenFingerprint = tokenFingerprint("tok-old")
        sessions.set(unverified)
        await engine.sendPending()
        await engine.send(teacherA, "s-1")
        // The phone's next user, even holding a membership with the same id.
        sessions.set(verifiedSession("tok-b", teacherB, memberships: [teacherB.membershipId, teacherA.membershipId]))
        await engine.sendPending()
        await engine.send(teacherA, "s-1")
        // The same account under another role: an ended membership waits for its owner's decision.
        sessions.set(verifiedSession("tok-a", teacherA, memberships: ["m-a-guardian"]))
        await engine.sendPending()
        await engine.send(teacherA, "s-1")
        #expect(await school.attempts.isEmpty)
        #expect(await store.register(teacherA, "s-1")?.sealedBatches.count == 1, "still kept for its owner")

        sessions.set(verifiedSession("tok-a", teacherA))
        await school.fail(APIError.transport(.offline))
        #expect(await engine.sendPending().remaining == 1)
        #expect(await engine.sendPending().remaining == 0)
        #expect(await school.arrivals.count == 1)
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
        #expect(await store.register(teacherA, "s-1")?.state == .acceptedFinal, "the receipt stays, without names")
    }

    @Test func anEngineOnlySendsItsOwnersWork() async throws {
        let school = FakeSchool(roster: ["p-1"])
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-6", student: "p-1", mark: .absent)
        sessions.set(verifiedSession("tok-b", teacherB))
        #expect(await engine.send(teacherB, "s-6").indicator == .sent, "B has nothing for this register")
        #expect(await school.attempts.isEmpty)
        #expect(await store.pendingMarks(teacherA, "s-6") == ["p-1": .absent])
    }

    @Test func tapsStoredBeforeARestartAreFoundAndSentByTheirOwner() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2"])
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-2", mark: .present)
        let opIds = Set(try #require(await store.register(teacherA, "s-1")).marks.values.map(\.opId))

        // The app was killed; it starts again and the school verifies the same account.
        let engine = makeEngine(school, store: restartedStore())
        await engine.onVerified()
        #expect(await school.marks("s-1") == ["p-1": .late, "p-2": .present])
        #expect(Set(await school.appliedOps) == opIds, "op ids unchanged from the taps")
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
    }

    // MARK: Refusals

    @Test func anIncompleteSubmissionDeliversItsMarksAsADraftAndCompletesLater() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2"])
        let engine = makeEngine(school)
        try await store.cacheView(registerView("s-1", pupils("p-1", "p-2")), owner: teacherA)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": .present])
        let opIds = Set(try #require(await store.register(teacherA, "s-1")).marks.values.map(\.opId))
        try await store.seal(teacherA, "s-1", submit: ["p-1", "p-2"], baseRevision: 0)
        await school.enrol("p-3", in: "s-1")

        let refused = await engine.send(teacherA, "s-1")
        #expect(refused.missing == ["p-3"])
        #expect(refused.schoolStatus != "submitted")
        #expect(await school.marks("s-1") == ["p-1": .absent, "p-2": .present], "the marks reached the school as a draft")
        #expect(Set(await school.appliedOps) == opIds, "with their own op ids")
        #expect(await school.status("s-1") == "in_progress")
        #expect(await store.cachedView(teacherA, "s-1")?.view.roster.map(\.studentId) == ["p-1", "p-2", "p-3"])
        #expect(await store.register(teacherA, "s-1")?.sealedBatches.isEmpty == true, "the refused batch is gone")

        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-3", mark: .late)
        let done = try await engine.submit(teacherA, "s-1", rosterIds: ["p-1", "p-2", "p-3"], baseRevision: 1)
        #expect(done.schoolStatus == "submitted")
        #expect(await school.marks("s-1") == ["p-1": .absent, "p-2": .present, "p-3": .late])
        let applied = await school.appliedOps
        #expect(applied.count == 3 && Set(applied).count == 3, "each mark reached the school exactly once")
        #expect(await store.cachedView(teacherA, "s-1")?.view.status == "submitted")
    }

    @Test func aRegisterSubmittedElsewhereKeepsThePhonesMarksAsProposalsAcrossRestart() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.submittedElsewhere("s-4")
        let engine = makeEngine(school)
        try await store.cacheView(registerView("s-4", pupils("p-1")), owner: teacherA)
        try await store.recordMark(teacherA, "s-4", student: "p-1", mark: .excused)
        let outcome = try await engine.submit(teacherA, "s-4", rosterIds: ["p-1"], baseRevision: 1)
        // FR-030: nothing failed that trying again could fix.
        #expect(outcome.indicator == .sent)
        #expect(!outcome.retryable)
        #expect(outcome.proposedCorrections == [ProposedCorrection(studentId: "p-1", proposedMark: .excused)])

        let restarted = restartedStore()
        #expect(await restarted.outcome(teacherA, "s-4").proposedCorrections.map(\.proposedMark) == [.excused])
        let view = try #require(await restarted.cachedView(teacherA, "s-4")?.view)
        #expect(view.status == "submitted")
        #expect(!view.can.write)
        #expect(await restarted.pendingMarks(teacherA, "s-4").isEmpty, "proposals are not merged into the register")
    }

    @Test func aClosedCorrectionWindowKeepsTheMarksUntilTheOwnerDiscardsThem() async throws {
        let school = FakeSchool(roster: ["p-1"])
        await school.fail(schoolRefusal(423, "correction_window_closed"))
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        let outcome = try await engine.submit(teacherA, "s-1", rosterIds: ["p-1"], baseRevision: 1, lateReason: "نسيت")
        #expect(outcome.indicator == .needsDiscardConfirm)
        #expect(outcome.problemCode == "correction_window_closed")
        #expect(!outcome.retryable)
        #expect(outcome.lastProblem == schoolRefusal(423, "correction_window_closed"))

        await engine.sendPending()
        #expect(await school.attempts.count == 1, "never sent again")
        #expect(await store.needsSendOrDiscard(teacherA.accountKey, membershipIds: [teacherA.membershipId]).count == 1)
        try await engine.discardConfirmed(teacherA, "s-1")
        #expect(await store.register(teacherA, "s-1") == nil)
    }

    @Test func refusedAccessHidesTheRosterAndKeepsMarksUntilTheOwnerDiscardsThem() async throws {
        let school = FakeSchool(roster: ["p-1", "p-2"])
        await school.fail(schoolRefusal(403, "cover_access_ended"))
        let engine = makeEngine(school)
        try await store.cacheView(registerView("s-3", pupils("p-1", "p-2")), owner: teacherA)
        try await store.recordMark(teacherA, "s-3", student: "p-1", mark: .absent)
        try await store.seal(teacherA, "s-3")
        try await store.recordMark(teacherA, "s-3", student: "p-2", mark: .present)

        let outcome = await engine.send(teacherA, "s-3")
        #expect(outcome.indicator == .needsDiscardConfirm)
        #expect(outcome.problemCode == "cover_access_ended")
        #expect(await store.cachedView(teacherA, "s-3") == nil, "no roster is shown after a refusal")
        let r = try #require(await store.register(teacherA, "s-3"))
        #expect(r.sealedBatches.allSatisfy { $0.state == .blocked })
        #expect(outcome.unsentMarks == 2)
        #expect(r.pendingMarks.isEmpty, "blocked marks are not merged into a register")

        try await engine.discardConfirmed(teacherA, "s-3")
        #expect(await store.register(teacherA, "s-3") == nil)
    }

    // MARK: Triggers and prefetch

    @Test func aUsableNetworkPathSendsPendingWorkOncePerChange() async throws {
        let school = FakeSchool(roster: ["p-1"])
        let engine = makeEngine(school)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        #expect(await engine.pathChanged(satisfied: false) == false)
        #expect(await engine.pathChanged(satisfied: true))
        #expect(await school.arrivals.count == 1)
        #expect(await engine.pathChanged(satisfied: true) == false, "no new send without a change")
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        await engine.pathChanged(satisfied: false)
        #expect(await engine.pathChanged(satisfied: true))
        #expect(await school.arrivals.count == 2)
    }

    @Test func prefetchCachesTheComingOpenRosters() async throws {
        let school = FakeSchool(roster: ["p-1"])
        let engine = makeEngine(school)
        await school.list([
            listing("s-open"), listing("s-cover", cover: true), listing("s-done", status: "submitted"),
            listing("s-ended", date: "2026-11-02"),
        ])
        await school.publish(registerView("s-open", pupils("p-1")))
        await school.refuseView("s-ended", schoolRefusal(403, "cover_access_ended"))
        try await store.recordMark(teacherA, "s-ended", student: "p-1", mark: .absent)

        await engine.prefetch()
        #expect(await school.listCalls == ["2026-11-01..2026-11-05"], "today to the day after the next two teaching days")
        #expect(await school.viewCalls == ["s-open", "s-ended"], "no cover roster, no submitted register")
        #expect(await store.cachedView(teacherA, "s-open") != nil)
        #expect(await store.cachedList(teacherA).map(\.session.id) == ["s-done", "s-open"])
        #expect(await store.cachedView(teacherA, "s-ended") == nil)
        #expect(await engine.state(teacherA, "s-ended").indicator == .needsDiscardConfirm, "refused work waits for the owner")

        clock.advance(60)
        await engine.prefetch()
        #expect(await school.viewCalls.filter { $0 == "s-open" }.count == 1, "a roster fetched minutes ago is not fetched again")

        sessions.set(nil)
        await engine.prefetch()
        #expect(await school.listCalls.count == 2, "nothing without a verified session")
    }

    @Test func thePrefetchRangeIsSchoolLocal() {
        let late = WireTime.date("2026-11-01T23:30:00Z")!
        #expect(SyncEngine.prefetchRange(now: late, timeZone: TimeZone(identifier: "UTC")!) == ("2026-11-01", "2026-11-05"))
        #expect(SyncEngine.prefetchRange(now: late, timeZone: TimeZone(identifier: "Asia/Riyadh")!) == ("2026-11-02", "2026-11-06"))
    }

    // MARK: Wire

    @Test func aSealedBodyMatchesThe004SyncRequest() throws {
        let body = SyncBody(
            batchId: "b-1", baseRevision: nil,
            ops: [MarkOp(opId: "o-1", studentId: "p-1", mark: nil, markedAt: "2026-11-01T07:00:00.000Z")],
            submit: SubmitIntent(submittedAt: "2026-11-01T07:05:00.000Z", studentIds: ["p-1"], lateReason: nil)
        )
        let json = try #require(try JSONSerialization.jsonObject(with: JSONEncoder().encode(body)) as? [String: Any])
        #expect(Set(json.keys) == ["batch_id", "ops", "submit"])
        let op = try #require((json["ops"] as? [[String: Any]])?.first)
        #expect(Set(op.keys) == ["op_id", "student_id", "mark", "marked_at"], "mark is sent, even when null")
        #expect(op["mark"] is NSNull)
        let submit = try #require(json["submit"] as? [String: Any])
        #expect(Set(submit.keys) == ["submitted_at", "student_ids"])
    }

    @Test func serverAnswersDecode() throws {
        let receipt = try JSONDecoder().decode(SyncReceipt.self, from: Data("""
        {"register":{"session_id":"s-1","status":"in_progress","revision":2,"submitted_at":null,"released_at":null},
         "applied":["o-1"],"rejected":[{"op_id":"o-2","student_id":"p-9","reason":"not_on_roster"}],
         "conflicts":[{"student_id":"p-2","server_mark":null,"set_by_name":"الإدارة","set_at":"2026-11-01T08:10:00+00:00"}],
         "received_at":"2026-11-01T08:12:00.123456+00:00","replayed":false}
        """.utf8))
        #expect(receipt.conflicts.first?.serverMark == nil)
        #expect(WireTime.date(receipt.receivedAt) != nil)
        #expect(WireTime.date("2026-11-01T08:10:00+00:00") == WireTime.date("2026-11-01T08:10:00Z"))

        let view = try JSONDecoder().decode(RegisterSnapshot.self, from: Data("""
        {"session":{"id":"s-1","group":{"id":"g-1","label":"الأولى أ"},"session_date":"2026-11-01","start_time":"08:00",
          "end_time":"09:00","room":null,"status":"scheduled"},"scope":"session","status":"in_progress","revision":1,
         "due_at":"2026-11-01T09:15:00+00:00","overdue":false,"teacher_of_record":{"staff_id":null,"name":"","source":"regular"},
         "labels":{"present":"حاضر","absent":"غائب","late":"متأخر","excused":"بعذر"},
         "roster":[{"student_id":"p-1","name":"تلميذ","mark":"late","submitted_mark":null,"corrected":false,"marked_at":null}],
         "submitted_at":null,"released_at":null,"correction_window_ends_at":"2026-11-03T23:00:00+00:00",
         "can":{"write":true,"submit":true,"correct":false,"release":false,"submit_late":false},"server_time":"2026-11-01T08:00:00+00:00"}
        """.utf8))
        #expect(view.roster.first?.mark == .late)
        #expect(view.teacherOfRecord.staffId == nil)
    }

    @Test func uuidV7IsTimeOrderedWithVersionAndVariant() {
        let a = UUIDv7.string(at: WireTime.date("2026-11-01T07:00:00Z")!)
        let b = UUIDv7.string(at: WireTime.date("2026-11-01T07:00:00.001Z")!)
        #expect(a < b)
        #expect(Array(a)[14] == "7")
        #expect("89ab".contains(Array(a)[19]))
        let hex = a.replacingOccurrences(of: "-", with: "").prefix(12)
        #expect(UInt64(hex, radix: 16) == UInt64(WireTime.date("2026-11-01T07:00:00Z")!.timeIntervalSince1970 * 1000))
        #expect(UUID(uuidString: a) != nil)
    }
}

// MARK: - The live client

/// Records requests and answers each with a fixed status and body.
final class StubTransport: ClientTransport, Sendable {
    private let log = OSAllocatedUnfairLock<[(request: HTTPRequest, body: Data?)]>(initialState: [])
    private let answer: @Sendable (HTTPRequest) -> (Int, String)

    init(_ answer: @escaping @Sendable (HTTPRequest) -> (Int, String)) { self.answer = answer }

    var requests: [(request: HTTPRequest, body: Data?)] { log.withLock { $0 } }

    func send(_ request: HTTPRequest, body: HTTPBody?, baseURL: URL, operationID: String) async throws -> (HTTPResponse, HTTPBody?) {
        let data: Data? = if let body { try await Data(collecting: body, upTo: 1 << 20) } else { nil }
        log.withLock { $0.append((request, data)) }
        let (status, json) = answer(request)
        return (HTTPResponse(status: .init(code: status), headerFields: [.contentType: "application/json"]), HTTPBody(json))
    }
}

final class StubCredentials: APICredentials {
    private let token: OSAllocatedUnfairLock<String?>
    private let rejections = OSAllocatedUnfairLock(initialState: 0)

    init(token: String?) { self.token = OSAllocatedUnfairLock(initialState: token) }

    var rejected: Int { rejections.withLock { $0 } }
    func bearerToken() async -> String? { token.withLock { $0 } }
    func language() async -> String? { "ar" }
    func sessionRejected() async { rejections.withLock { $0 += 1 } }
}

struct LiveRegisterAPITests {
    private let base = URL(string: "https://school.example.test/api/v1")!
    private let body = SyncBody(
        batchId: "b-1", ops: [
            MarkOp(opId: "o-1", studentId: "p-1", mark: nil, markedAt: "2026-11-01T07:00:00.123Z"),
            MarkOp(opId: "o-2", studentId: "p-2", mark: .absent, markedAt: "2026-11-01T07:00:01.007Z", fromMark: .late),
        ],
        submit: SubmitIntent(submittedAt: "2026-11-01T07:05:00.250Z", studentIds: ["p-1", "p-2"], lateReason: nil)
    )
    private static let receipt = #"{"register":{"session_id":"s-1","status":"in_progress","revision":2,"submitted_at":null,"released_at":null},"applied":["o-1"],"rejected":[],"conflicts":[{"student_id":"p-2","server_mark":null,"set_by_name":null,"set_at":"2026-11-01T08:10:00+00:00"}],"received_at":"2026-11-01T08:12:00.123456+00:00","replayed":true}"#

    @Test func syncSendsTheSealedBodyWithTheVerifiedTokenAndReadsTheReceipt() async throws {
        let transport = StubTransport { _ in (200, Self.receipt) }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-current"), transport: transport)
        let receipt = try await api.syncRegister(membershipId: "m-a-teacher", sessionId: "s-1", body: body, token: "tok-a")
        #expect(receipt.applied == ["o-1"])
        #expect(receipt.replayed)
        #expect(receipt.conflicts == [SyncConflict(studentId: "p-2", serverMark: nil, setByName: nil, setAt: "2026-11-01T08:10:00.000Z")])
        #expect(WireTime.date(receipt.receivedAt) != nil)

        let sent = try #require(transport.requests.first)
        #expect(sent.request.method == .post)
        #expect(sent.request.path == "/m/m-a-teacher/sessions/s-1/register/sync")
        #expect(sent.request.headerFields[.authorization] == "Bearer tok-a", "the token the school verified, not whatever is current")
        #expect(sent.request.headerFields[.acceptLanguage] == "ar")
        let sentBody = try #require(sent.body)
        let json = try #require(try JSONSerialization.jsonObject(with: sentBody) as? [String: Any])
        #expect(json["batch_id"] as? String == "b-1")
        #expect(json["base_revision"] == nil)
        let ops = try #require(json["ops"] as? [[String: Any]])
        #expect(ops[0]["mark"] == nil, "left out means unmarked (004 MarkOp.mark)")
        #expect(ops[1]["mark"] as? String == "absent")
        #expect(ops.map { $0["from_mark"] as? String } == [nil, "late"], "what each tap replaced (FR-026)")
        #expect(ops.map { $0["marked_at"] as? String } == ["2026-11-01T07:00:00.123Z", "2026-11-01T07:00:01.007Z"], "instants keep their milliseconds")
        #expect((json["submit"] as? [String: Any])?["submitted_at"] as? String == "2026-11-01T07:05:00.250Z")
    }

    @Test func everyRetryOfASealedBatchSendsTheSameRequest() async throws {
        let transport = StubTransport { _ in (503, #"{"type":"about:blank","title":"","status":503,"code":"unavailable"}"#) }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-a"), transport: transport)
        // The batch read back from the phone's file, as after a restart.
        let stored = try JSONDecoder().decode(SyncBody.self, from: JSONEncoder().encode(body))
        for sealed in [body, stored, body] {
            // Each try carries its own random client request id (032), so match the problem, not the id.
            let error = await #expect(throws: APIError.self) {
                try await api.syncRegister(membershipId: "m", sessionId: "s-1", body: sealed, token: "tok-a")
            }
            guard case .problem(let problem)? = error else { Issue.record("expected a problem, got \(String(describing: error))"); continue }
            #expect(problem.status == 503)
            #expect(problem.code == "unavailable")
        }
        let bodies = transport.requests.map(\.body)
        #expect(bodies.count == 3)
        #expect(Set(bodies).count == 1, "byte for byte")
    }

    @Test func rosterIncompleteCarriesTheMissingPupilsAndTheRoster() async throws {
        let transport = StubTransport { _ in
            (422, #"{"type":"about:blank","title":"ناقص","status":422,"code":"roster_incomplete","missing":["p-3"],"roster":[{"student_id":"p-3","name":"تلميذ","mark":null}]}"#)
        }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-a"), transport: transport)
        do throws(APIError) {
            _ = try await api.syncRegister(membershipId: "m-a-teacher", sessionId: "s-1", body: body, token: "tok-a")
            Issue.record("expected a refusal")
        } catch {
            guard case .problem(let p) = error else { Issue.record("not a problem: \(error)"); return }
            #expect(p.code == "roster_incomplete")
            #expect(p.status == 422)
            #expect(p.missing == ["p-3"])
            #expect(p.roster?.map(\.studentId) == ["p-3"])
        }
    }

    @Test func aRegisterWithoutTeacherOfRecordAndWithMarksDecodes() async throws {
        let transport = StubTransport { _ in
            (200, #"{"session":{"id":"s-1","group":{"id":"g-1","label":"الأولى أ"},"session_date":"2026-11-01","start_time":"08:00","end_time":"09:00","room":null,"status":"scheduled"},"scope":"session","status":"in_progress","revision":1,"due_at":"2026-11-01T09:15:00+00:00","overdue":false,"teacher_of_record":{"staff_id":null,"name":"","source":"regular"},"labels":{"present":"حاضر","absent":"غائب","late":"متأخر","excused":"بعذر"},"roster":[{"student_id":"p-1","name":"تلميذ","mark":"late","submitted_mark":null,"corrected":false,"marked_at":null},{"student_id":"p-2","name":"تلميذ ب","mark":null}],"submitted_at":null,"released_at":null,"correction_window_ends_at":"2026-11-03T23:00:00+00:00","can":{"write":true,"submit":true,"correct":false,"release":false,"submit_late":false},"server_time":"2026-11-01T08:00:00.5+00:00"}"#)
        }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-a"), transport: transport)
        let view = try await api.register(membershipId: "m-a-teacher", sessionId: "s-1", token: "tok-a")
        #expect(view.roster.map(\.mark) == [.late, nil])
        #expect(view.teacherOfRecord.staffId == nil)
        #expect(WireTime.date(view.correctionWindowEndsAt) == WireTime.date("2026-11-03T23:00:00Z"))
        #expect(transport.requests.first?.request.path == "/m/m-a-teacher/sessions/s-1/register")
    }

    @Test func a401EndsOnlyTheSessionThatSentIt() async throws {
        let transport = StubTransport { _ in (401, #"{"type":"about:blank","title":"","status":401,"code":"unauthenticated"}"#) }
        let newer = StubCredentials(token: "tok-newer")
        let api = LiveRegisterAPI(baseURL: base, credentials: newer, transport: transport)
        await #expect(throws: APIError.unauthenticated) {
            try await api.syncRegister(membershipId: "m", sessionId: "s-1", body: body, token: "tok-a")
        }
        #expect(newer.rejected == 0, "a newer sign-in is left alone")

        let same = StubCredentials(token: "tok-a")
        let api2 = LiveRegisterAPI(baseURL: base, credentials: same, transport: transport)
        await #expect(throws: APIError.unauthenticated) {
            try await api2.syncRegister(membershipId: "m", sessionId: "s-1", body: body, token: "tok-a")
        }
        #expect(same.rejected == 1)
    }

    @Test func aForeignAnswerIsNoAnswer() async throws {
        let transport = StubTransport { _ in (200, "<html>Wi-Fi sign-in</html>") }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-a"), transport: transport)
        await #expect(throws: APIError.transport(.unrecognized)) {
            try await api.syncRegister(membershipId: "m", sessionId: "s-1", body: body, token: "tok-a")
        }
    }

    @Test func myRegistersReadsTheList() async throws {
        let transport = StubTransport { _ in
            (200, #"{"from":"2026-11-01","to":"2026-11-05","items":[{"session":{"id":"s-1","group":{"id":"g-1","label":"الأولى أ"},"session_date":"2026-11-01","start_time":"08:00","end_time":"09:00","room":null,"status":"scheduled"},"scope":"session","status":"untouched","due_at":"2026-11-01T09:15:00+00:00","cover":false,"roster_size":25,"can_write":true}]}"#)
        }
        let api = LiveRegisterAPI(baseURL: base, credentials: StubCredentials(token: "tok-a"), transport: transport)
        let items = try await api.myRegisters(membershipId: "m-a-teacher", from: "2026-11-01", to: "2026-11-05", token: "tok-a")
        #expect(items.map(\.session.id) == ["s-1"])
        #expect(items.first?.rosterSize == 25)
        let request = try #require(transport.requests.first?.request)
        #expect(request.path == "/m/m-a-teacher/registers/mine?from=2026-11-01&to=2026-11-05")
        #expect(request.headerFields[.authorization] == "Bearer tok-a")
    }

    @Test func problemDetailsKeepTheir004Extras() throws {
        let decode = { (json: String) in try JSONDecoder().decode(APIProblem.self, from: Data(json.utf8)) }
        let submitted = try decode(#"{"type":"t","title":"x","status":409,"code":"register_submitted","register":{"session_id":"s-1","status":"submitted","revision":3}}"#)
        #expect(submitted.register == RegisterSummary(sessionId: "s-1", status: "submitted", revision: 3, submittedAt: nil))
        let daily = try decode(#"{"type":"t","title":"x","status":404,"code":"no_register_for_session","anchor_session_id":"s-0"}"#)
        #expect(daily.anchorSessionId == "s-0")
        let plain = try decode(#"{"type":"t","title":"x","status":422,"code":"validation_failed","errors":{"name":"مطلوب"}}"#)
        #expect(plain == APIProblem(status: 422, code: "validation_failed", title: "x", errors: ["name": "مطلوب"]))
        // An extra that does not decode never costs the problem its code.
        let odd = try decode(#"{"type":"t","title":"x","status":422,"code":"roster_incomplete","missing":["p-3"],"roster":[{"student_id":"p-3","name":"n","mark":"unknown"}]}"#)
        #expect(odd.code == "roster_incomplete" && odd.missing == ["p-3"] && odd.roster == nil)
    }
}
