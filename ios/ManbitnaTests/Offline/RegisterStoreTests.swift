import Foundation
import Testing
import os
@testable import Manbitna

// Fixtures shared by the offline register tests (fictional data only).

let teacherA = OfflineScope(accountKey: "account:acct-a", schoolId: "school-sidr", membershipId: "m-a-teacher", role: "teacher")
let teacherB = OfflineScope(accountKey: "account:acct-b", schoolId: "school-sidr", membershipId: "m-b-teacher", role: "teacher")

let firstMorning = WireTime.date("2026-11-01T07:00:00Z")!

func pupils(_ ids: String...) -> [RosterPupil] {
    ids.map { RosterPupil(studentId: $0, name: "تلميذ \($0)", mark: nil) }
}

func registerView(
    _ sessionId: String,
    _ roster: [RosterPupil],
    date: String = "2026-11-01",
    status: String = "in_progress",
    canWrite: Bool = true,
    source: String = "regular",
    windowEndsAt: String = "2030-01-01T00:00:00Z"
) -> RegisterSnapshot {
    RegisterSnapshot(
        session: RegisterSession(id: sessionId, group: RegisterGroup(id: "g-1", label: "الأولى أ"), sessionDate: date, startTime: "08:00", endTime: "09:00"),
        scope: "session", status: status, revision: 1,
        teacherOfRecord: TeacherOfRecord(staffId: "st-a", name: "أمينة", source: source),
        labels: RegisterLabels(present: "حاضر", absent: "غائب", late: "متأخر", excused: "بعذر"),
        roster: roster, submittedAt: nil, correctionWindowEndsAt: windowEndsAt,
        can: RegisterCan(write: canWrite, submit: canWrite, correct: false, release: false, submitLate: false),
        dueAt: "2026-11-01T09:15:00Z", serverTime: "2026-11-01T08:05:00Z"
    )
}

func listing(_ sessionId: String, date: String = "2026-11-01", status: String = "untouched", cover: Bool = false, canWrite: Bool = true) -> RegisterListing {
    RegisterListing(
        session: RegisterSession(id: sessionId, group: RegisterGroup(id: "g-1", label: "الأولى أ"), sessionDate: date, startTime: "08:00", endTime: "09:00"),
        scope: "session", status: status, dueAt: "2026-11-01T09:15:00Z", cover: cover, rosterSize: 2, canWrite: canWrite
    )
}

final class TestClock: Sendable {
    private let value: OSAllocatedUnfairLock<Date>

    init(_ start: Date = firstMorning) { value = OSAllocatedUnfairLock(initialState: start) }

    var now: Date { value.withLock { $0 } }
    func advance(_ seconds: TimeInterval) { value.withLock { $0 = $0.addingTimeInterval(seconds) } }
    func set(_ date: Date) { value.withLock { $0 = date } }
}

final class TestIds: Sendable {
    private let next = OSAllocatedUnfairLock(initialState: 0)

    func make() -> String { "id-\(next.withLock { $0 += 1; return $0 })" }
}

/// A fresh store root inside the test runner's temporary directory.
func freshRoot() -> URL {
    FileManager.default.temporaryDirectory.appending(path: "offline-tests/\(UUID().uuidString)", directoryHint: .isDirectory)
}

func makeStore(root: URL, clock: TestClock, ids: TestIds = TestIds(), io: RegisterFileIO = .live) -> RegisterStore {
    RegisterStore(root: root, now: { clock.now }, newId: { ids.make() }, io: io)
}

/// Records every register file write.
final class WriteRecorder: Sendable {
    private let writes = OSAllocatedUnfairLock<[(URL, Data.WritingOptions)]>(initialState: [])
    private let failing = OSAllocatedUnfairLock(initialState: false)

    var count: Int { writes.withLock { $0.count } }
    var options: [Data.WritingOptions] { writes.withLock { $0.map(\.1) } }
    func failNext(_ fail: Bool) { failing.withLock { $0 = fail } }

    var io: RegisterFileIO {
        RegisterFileIO { data, url, options in
            if self.failing.withLock({ $0 }) { throw CocoaError(.fileWriteNoPermission) }
            self.writes.withLock { $0.append((url, options)) }
            try RegisterFileIO.live.write(data, url, options)
        }
    }
}

/// 017 T032: the register store on the phone (FR-013–FR-015, research R5), with the Android cases
/// of `RegisterRoomStoreTest`, `SyncEngineTest` (housekeeping) and `DraftDeliveryTest` (ordering).
final class RegisterStoreTests {
    let root = freshRoot()
    let clock = TestClock()

    deinit { try? FileManager.default.removeItem(at: root) }

    // MARK: One atomic write per tap

    @Test func eachTapIsOneAtomicProtectedWriteHoldingTheMarkAndItsQueueEntry() async throws {
        let recorder = WriteRecorder()
        let store = makeStore(root: root, clock: clock, io: recorder.io)

        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        #expect(recorder.count == 1)
        let first = try #require(await store.register(teacherA, "s-1"))
        #expect(first.marks["p-1"]?.mark == .absent)
        #expect(first.openBatch.map(\.studentId) == ["p-1"], "the tap and its queue entry are the same write")
        #expect(first.state == .savedLocal)

        // "Mark remaining present": several taps, still one write.
        try await store.recordMarks(teacherA, "s-1", ["p-2": .present, "p-3": .present])
        #expect(recorder.count == 2)
        #expect(recorder.options.allSatisfy { $0.contains(.atomic) && $0.contains(.completeFileProtectionUntilFirstUserAuthentication) })

        let files = try FileManager.default.contentsOfDirectory(atPath: store.directory(teacherA).path(percentEncoded: false))
        #expect(files == ["s-1.json"], "no temporary file is left beside the register")
    }

    @Test func aFailedWriteKeepsTheTapsAlreadySaved() async throws {
        let recorder = WriteRecorder()
        let store = makeStore(root: root, clock: clock, io: recorder.io)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)

        recorder.failNext(true)
        await #expect(throws: (any Error).self) { try await store.recordMark(teacherA, "s-1", student: "p-2", mark: .late) }
        recorder.failNext(false)

        let restarted = makeStore(root: root, clock: clock)
        #expect(await restarted.pendingMarks(teacherA, "s-1") == ["p-1": .absent])
    }

    @Test func tapsSurviveARestartWithTheirOpIds() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": nil])
        let ops = try #require(await store.register(teacherA, "s-1")).openBatch
        await store.setSending(teacherA, "s-1", true)

        // The process ended mid-request: a new store reads the same work, not "sending".
        let restarted = makeStore(root: root, clock: clock)
        let again = try #require(await restarted.register(teacherA, "s-1"))
        #expect(again.openBatch == ops)
        #expect(again.state == .savedLocal)
        #expect(await restarted.pendingMarks(teacherA, "s-1") == ["p-1": .absent, "p-2": nil])
    }

    @Test func aRegisterIsOneFileUnderItsAccountSchoolAndMembership() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1")), owner: teacherA)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)

        let url = store.fileURL(teacherA, "s-1")
        #expect(Array(url.pathComponents.suffix(4)) == ["account%3Aacct-a", "school-sidr", "m-a-teacher", "s-1.json"])
        let json = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        for field in ["sessionId", "date", "roster", "marks", "sealedBatches", "state", "oldestUnsentAt"] {
            #expect(json[field] != nil, "OfflineRegister.\(field)")
        }
        #expect(json["date"] as? String == "2026-11-01")
    }

    @Test func filesAreProtectedUntilFirstUnlockAndExcludedFromBackup() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .present)

        #expect(try root.resourceValues(forKeys: [.isExcludedFromBackupKey]).isExcludedFromBackup == true)
        #expect(RegisterStore.writeOptions.contains(.completeFileProtectionUntilFirstUserAuthentication))
        let attributes = try FileManager.default.attributesOfItem(atPath: store.fileURL(teacherA, "s-1").path(percentEncoded: false))
        if let protection = attributes[.protectionKey] as? FileProtectionType {
            #expect(protection == .completeUntilFirstUserAuthentication)
        }
    }

    // MARK: Roster clock

    @Test func theRosterIsShownUntil72HoursAfterTheRegisterDate() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1"), date: "2026-11-02"), owner: teacherA)
        #expect(await store.cachedView(teacherA, "s-1") != nil)

        clock.set(WireTime.date("2026-11-04T06:59:59Z")!)
        #expect(await store.cachedView(teacherA, "s-1") != nil, "72 h after fetching is not over yet")
        clock.set(WireTime.date("2026-11-04T07:00:00Z")!)
        #expect(await store.cachedView(teacherA, "s-1") == nil, "72 hours after fetching")

        clock.set(firstMorning)
        try await store.cacheView(registerView("s-2", pupils("p-1"), date: "2026-10-30"), owner: teacherA)
        clock.set(WireTime.date("2026-11-02T00:00:01Z")!)
        #expect(await store.cachedView(teacherA, "s-2") == nil, "72 hours after the register's date")
    }

    @Test func offlineCopyIsNotShownAfterItsLimit() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-8", pupils("p-1"), windowEndsAt: "2026-11-01T10:00:00Z"), owner: teacherA)
        #expect(await store.cachedView(teacherA, "s-8") != nil)
        clock.advance(3 * 3600 + 1)
        #expect(await store.cachedView(teacherA, "s-8") == nil, "never past the correction window")
    }

    @Test func housekeepingDropsExpiredRostersButNeverSilentlyDeletesUnsentMarks() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-old", pupils("p-1")), owner: teacherA)
        try await store.cacheView(registerView("s-unsent", pupils("p-1")), owner: teacherA)
        try await store.recordMark(teacherA, "s-unsent", student: "p-1", mark: .absent)
        try await store.seal(teacherA, "s-unsent", submit: ["p-1"])

        clock.advance(offlineRetention + 60)
        await store.onVerified(teacherA.accountKey, membershipIds: [teacherA.membershipId])
        #expect(await store.register(teacherA, "s-old") == nil, "no unsent work and the clock ran out: the file goes")
        let kept = try #require(await store.register(teacherA, "s-unsent"))
        #expect(kept.roster == nil, "the roster's names leave the phone")
        #expect(await store.unsentMarks(teacherA.accountKey) == 1)
        #expect(await store.outcome(teacherA, "s-unsent").hasStaleUnsent)
    }

    @Test func aSubstitutesRosterIsNeverKept() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1"), source: "cover"), owner: teacherA)
        let r = try #require(await store.register(teacherA, "s-1"))
        #expect(r.roster == nil)
        #expect(r.date == "2026-11-01")
        #expect(await store.cachedView(teacherA, "s-1") == nil)
    }

    @Test func cachedListShowsOnlyTheOwnersRowsInRangeWithoutCover() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheList([listing("s-1"), listing("s-2", date: "2026-11-03"), listing("s-3", cover: true)], owner: teacherA)
        #expect(await store.cachedList(teacherA, from: "2026-11-01", to: "2026-11-03").map(\.session.id) == ["s-1"])
        #expect(await store.cachedList(teacherB, from: "2026-11-01", to: "2026-11-05").isEmpty)
        clock.advance(offlineRetention + 1)
        #expect(await store.cachedList(teacherA, from: "2026-11-01", to: "2026-11-05").isEmpty)
    }

    // MARK: Unsent clock

    @Test func unsentWorkOlderThan72HoursAsksToSendOrDiscardAndIsNeverPurged() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1", "p-2")), owner: teacherA)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": .present])
        let held: Set<String> = [teacherA.membershipId]
        #expect(await store.needsSendOrDiscard(teacherA.accountKey, membershipIds: held).isEmpty)
        #expect(try #require(await store.register(teacherA, "s-1")).oldestUnsentAt == firstMorning)

        clock.advance(offlineRetention + 1)
        await store.onVerified(teacherA.accountKey, membershipIds: held)
        #expect(await store.unsentMarks(teacherA.accountKey) == 2, "never purged silently")
        let flagged = await store.needsSendOrDiscard(teacherA.accountKey, membershipIds: held)
        #expect(flagged.map(\.sessionId) == ["s-1"])
        #expect(flagged.first?.marks == 2)
        #expect(await store.outcome(teacherA, "s-1").hasStaleUnsent)

        try await store.discard(teacherA, "s-1")
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
        #expect(await store.register(teacherA, "s-1") == nil)
    }

    @Test func anEndedMembershipKeepsItsUnsentMarksUntilTheOwnerDecides() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1", "p-2")), owner: teacherA)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": .late])

        let verified = await store.onVerified(teacherA.accountKey, membershipIds: ["m-a-guardian"])
        #expect(verified.toSend.isEmpty, "an ended role's marks are not sent")
        #expect(verified.endedRoles == [UnsentWork(owner: teacherA, sessionId: "s-1", groupLabel: "الأولى أ", sessionDate: "2026-11-01", marks: 2)])
        #expect(await store.cachedView(teacherA, "s-1") == nil, "the roster goes with the membership")
        #expect(await store.needsSendOrDiscard(teacherA.accountKey, membershipIds: ["m-a-guardian"]).count == 1)

        await store.deleteMembership(teacherA.accountKey, membershipId: teacherA.membershipId)
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
        #expect(!FileManager.default.fileExists(atPath: store.directory(teacherA).path(percentEncoded: false)))
    }

    // MARK: Accounts

    @Test func anotherAccountOnTheSamePhoneNeitherSeesNorSendsTheWork() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1", "p-2")), owner: teacherA)
        try await store.cacheList([listing("s-1")], owner: teacherA)
        try await store.recordMarks(teacherA, "s-1", ["p-1": .absent, "p-2": .late])
        try await store.seal(teacherA, "s-1")

        #expect(await store.cachedView(teacherB, "s-1") == nil)
        #expect(await store.pendingMarks(teacherB, "s-1").isEmpty)
        #expect(await store.cachedList(teacherB, from: "2026-11-01", to: "2026-11-02").isEmpty)
        #expect(await store.queued(teacherB.accountKey, membershipIds: [teacherB.membershipId, teacherA.membershipId]).isEmpty)

        // B is verified on the phone: A's roster names leave it, A's unsent marks stay for A.
        await store.onVerified(teacherB.accountKey, membershipIds: [teacherB.membershipId])
        #expect(await store.cachedView(teacherA, "s-1") == nil)
        #expect(await store.unsentMarks(teacherA.accountKey) == 2)
        #expect(await store.unsentMarks(teacherB.accountKey) == 0)
        await store.signOut(teacherB.accountKey)
        #expect(await store.unsentMarks(teacherA.accountKey) == 2, "another account's sign-out leaves A's marks")

        await store.signOut(teacherA.accountKey)
        #expect(await store.unsentMarks(teacherA.accountKey) == 0)
        #expect(!FileManager.default.fileExists(atPath: store.accountDirectory(teacherA.accountKey).path(percentEncoded: false)))
    }

    @Test func explicitSignOutNamesTheUnsentRegistersThenRemovesTheAccount() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.cacheView(registerView("s-1", pupils("p-1")), owner: teacherA)
        try await store.cacheView(registerView("s-2", pupils("p-1"), date: "2026-11-02"), owner: teacherA)
        try await store.cacheView(registerView("s-9", pupils("p-1")), owner: teacherA)
        try await store.recordMark(teacherA, "s-2", student: "p-1", mark: .absent)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        try await store.recordMark(teacherB, "s-1", student: "p-1", mark: .present)

        // The confirmation names them, oldest first; nothing is deleted yet.
        #expect(await store.unsentRegisters(teacherA.accountKey).map(\.sessionId) == ["s-1", "s-2"])
        #expect(await store.unsentMarks(teacherA.accountKey) == 2)

        await store.signOut(teacherA.accountKey)
        #expect(await store.register(teacherA, "s-9") == nil, "rosters go at explicit sign-out")
        #expect(await store.unsentRegisters(teacherA.accountKey).isEmpty)
        #expect(await store.pendingMarks(teacherB, "s-1") == ["p-1": .present])
    }

    @Test func workHeldForSignInIsReleasedOnlyForTheSameAccountAndMembership() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        try await store.seal(teacherA, "s-1")
        await store.holdForSignIn(teacherA.accountKey)
        #expect(try #require(await store.register(teacherA, "s-1")).state == .needsSignIn)
        #expect(await store.queued(teacherA.accountKey, membershipIds: [teacherA.membershipId]).isEmpty)
        #expect(await store.pendingMarks(teacherA, "s-1") == ["p-1": .absent], "held marks still show on the register")

        await store.onVerified(teacherB.accountKey, membershipIds: [teacherB.membershipId, teacherA.membershipId])
        #expect(try #require(await store.register(teacherA, "s-1")).state == .needsSignIn)
        await store.onVerified(teacherA.accountKey, membershipIds: ["m-a-guardian"])
        #expect(try #require(await store.register(teacherA, "s-1")).state == .needsSignIn, "not under an ended membership")

        let verified = await store.onVerified(teacherA.accountKey, membershipIds: [teacherA.membershipId])
        #expect(verified.toSend == [RegisterRef(owner: teacherA, sessionId: "s-1")])
        #expect(try #require(await store.register(teacherA, "s-1")).state == .savedLocal)
    }

    // MARK: Batches

    @Test func batchesSealedInTheSameInstantKeepTheirOrder() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        let first = try #require(try await store.seal(teacherA, "s-1"))
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        let second = try #require(try await store.seal(teacherA, "s-1"))
        let submit = try #require(try await store.seal(teacherA, "s-1", submit: ["p-1"]))
        #expect(first.createdAt < second.createdAt && second.createdAt < submit.createdAt)
        #expect(try #require(await store.register(teacherA, "s-1")).sealedBatches.map(\.batchId) == [first.batchId, second.batchId, submit.batchId])
        #expect(try await store.seal(teacherA, "s-1") == nil, "nothing waits: nothing is sealed")
    }

    @Test func aNewTapReplacesTheOpenOpButNeverChangesASealedBatch() async throws {
        let store = makeStore(root: root, clock: clock)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        let sealed = try #require(try await store.seal(teacherA, "s-1"))
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late)
        let r = try #require(await store.register(teacherA, "s-1"))
        #expect(r.sealedBatches.first?.body == sealed.body)
        #expect(r.openBatch.map(\.mark) == [.late])
        #expect(r.openBatch.first?.opId != sealed.body.ops.first?.opId)
        #expect(r.pendingMarks == ["p-1": .late])
    }

    @Test func registerOrderPutsUnmarkedFirstAndKeepsTheSchoolsOrder() {
        let roster = pupils("p-1", "p-2", "p-3", "p-4", "p-5", "p-6")
        let marks: [String: RegisterMark?] = ["p-1": .present, "p-2": .absent, "p-3": nil, "p-4": .late, "p-5": .absent]
        #expect(registerOrder(roster, marks: marks).map(\.studentId) == ["p-3", "p-6", "p-2", "p-5", "p-4", "p-1"])
    }
}
