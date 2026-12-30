import Foundation
import Testing
@testable import Manbitna

/// 004 FR-026 to FR-030 against `FakeSchool`, which refuses a change to a mark the phone does not name (Android
/// `NoLostMarkTest`): no mark the school holds is overwritten unseen, no mark on the phone disappears unsaid, and a
/// register is final only once the person has seen what was refused.
@MainActor
final class NoLostMarkTests {
    let root = freshRoot()
    let clock = TestClock()
    let sessions = SessionBox()
    let store: RegisterStore
    let school = FakeSchool(roster: ["p-1", "p-2", "p-3"])
    let app = AppModel()
    let engine: SyncEngine

    init() {
        let (clock, sessions, school) = (clock, sessions, school)
        store = makeStore(root: root, clock: clock)
        engine = SyncEngine(store: store, api: school, session: { sessions.current }, now: { clock.now })
        sessions.set(verifiedSession("tok-a", teacherA))
    }

    deinit { try? FileManager.default.removeItem(at: root) }

    /// Reads the fake school as the register screen does.
    private struct Reader: RegisterReading {
        let school: FakeSchool

        func register(_ sessionId: String) async throws(APIError) -> OpenedRegister {
            if await school.isOffline { throw .transport(.offline) }
            return OpenedRegister(snapshot: await school.current(sessionId))
        }
        func mine(from: String?, to: String?) async throws(APIError) -> [RegisterListing] {
            try await school.myRegisters(membershipId: "", from: from ?? "", to: to ?? "", token: "")
        }
        func correct(sessionId: String, studentId: String, from: RegisterMark?, to: RegisterMark, reason: String) async throws(APIError) -> CorrectionOutcome {
            CorrectionOutcome(applied: to)
        }
    }

    private func model() -> RegisterModel {
        RegisterModel(
            owner: teacherA, offline: OfflineWork(app: app, store: store, engine: engine), reader: Reader(school: school),
            draftDelay: .seconds(600)
        )
    }

    private func sentFrom(_ pupil: String) async -> [RegisterMark?] {
        await school.arrivals.flatMap(\.ops).filter { $0.studentId == pupil }.map(\.fromMark)
    }

    private func emptyPhone() async -> Bool {
        let register = await store.register(teacherA, "s-1")
        return register?.marks.isEmpty ?? true && register?.sealedBatches.isEmpty ?? true
    }

    @Test func aFillFromAnOldCopyNeverReplacesAMarkAndIsNotSubmittedUntilSeen() async throws {
        let model = model()
        #expect(await model.open("s-1"))
        await school.markedElsewhere("s-1", ["p-1": .absent]) // from the web, after the phone read the register
        await school.setOffline(true)
        await model.markRemainingPresent()
        await model.retrySend() // a draft is sealed and waits
        #expect(await !model.submit())
        #expect(model.syncState == .submittedLocal)
        #expect(await store.register(teacherA, "s-1")?.sealedBatches.map(\.isSubmit) == [false, true])

        // The background send: the draft is refused one change, so the submission behind it is held.
        await school.setOffline(false)
        await engine.sendPending()
        #expect(await school.marks("s-1") == ["p-1": .absent, "p-2": .present, "p-3": .present])
        #expect(await school.status("s-1") == "in_progress")
        #expect(await emptyPhone())

        // After a restart the person is still told, sees the school's mark, and a second send submits.
        let again = self.model()
        #expect(await again.open("s-1"))
        #expect(again.conflicts.map(\.studentId) == ["p-1"])
        #expect(again.marks["p-1"] == .absent)
        #expect(await again.submit())
        #expect(await school.status("s-1") == "submitted")
        #expect(await school.marks("s-1")["p-1"] == .some(.absent))
        #expect(again.conflicts.isEmpty)
    }

    @Test func aConflictInTheSubmissionItselfIsShownAndNotReportedAsSubmitted() async throws {
        let model = model()
        await model.open("s-1")
        await school.markedElsewhere("s-1", ["p-2": .late])
        await model.markRemainingPresent()
        #expect(await !model.submit(), "a received draft is not a submission")
        #expect(model.marks["p-2"] == .late)
        #expect(model.conflicts.map(\.studentId) == ["p-2"])
        #expect(model.register?.can.write == true)
        #expect(!model.undoIds.contains("p-2"), "undo leaves the school's mark alone")
        #expect(await model.submit())
        #expect(await school.marks("s-1") == ["p-1": .present, "p-2": .late, "p-3": .present])
    }

    @Test func aConflictFoundInTheBackgroundStopsASubmitFromAScreenThatHasNotShownIt() async throws {
        let model = model()
        await model.open("s-1")
        await school.markedElsewhere("s-1", ["p-1": .absent])
        await model.markRemainingPresent()
        await engine.send(teacherA, "s-1") // the background, while the screen shows its own marks
        #expect(model.conflicts.isEmpty)
        #expect(await !model.submit())
        #expect(await school.status("s-1") == "in_progress")
        #expect(model.marks["p-1"] == .absent)
        #expect(model.conflicts.map(\.studentId) == ["p-1"])
        #expect(await model.submit())
    }

    @Test func theOpenScreenFollowsWhatTheBackgroundDid() async throws {
        let model = model()
        await model.open("s-1")
        await school.markedElsewhere("s-1", ["p-1": .absent])
        await model.markRemainingPresent()
        await engine.sendPending()
        await model.answered()
        #expect(model.marks["p-1"] == .absent)
        #expect(model.conflicts.map(\.studentId) == ["p-1"])

        await school.submittedElsewhere("s-1") // sent by the office meanwhile
        await model.setMark("p-2", .late)
        await engine.sendPending()
        await model.answered()
        #expect(model.register?.status == "submitted")
        #expect(model.marks["p-2"] == .present)
        #expect(model.proposedCorrections.map(\.studentId) == ["p-2"])
    }

    @Test func changingYourOwnMarkTwiceNamesWhatTheSchoolHas() async throws {
        let model = model()
        await model.open("s-1")
        // Two taps before anything is sent: the school still has no mark.
        await model.setMark("p-1", .absent)
        await model.setMark("p-1", .late)
        #expect(await model.retrySend())
        // Then twice again, over an acknowledged mark.
        clock.advance(1)
        await model.setMark("p-1", .absent)
        await model.setMark("p-1", .excused)
        #expect(await model.retrySend())
        #expect(await sentFrom("p-1") == [nil, .late])
        #expect(await school.marks("s-1")["p-1"] == .some(.excused))

        // Offline: a sealed batch waits, and the newer tap names that batch's mark.
        await school.setOffline(true)
        clock.advance(1)
        await model.setMark("p-1", .present)
        await model.retrySend()
        clock.advance(1)
        await model.setMark("p-1", .absent)
        await school.setOffline(false)
        #expect(await model.retrySend())
        #expect(await sentFrom("p-1") == [nil, .late, .excused, .present])
        #expect(await school.marks("s-1")["p-1"] == .some(.absent))
        #expect(model.conflicts.isEmpty, "no false conflict")
    }

    @Test func undoingAFillClearsOnlyWhatItSet() async throws {
        let model = model()
        await model.open("s-1")
        await model.markRemainingPresent()
        #expect(await model.retrySend())
        clock.advance(1)
        await model.setMark("p-1", .absent) // changed since the fill
        await school.markedElsewhere("s-1", ["p-2": .late])
        await model.undoMarkRemaining()
        await model.retrySend()
        #expect(await school.marks("s-1")["p-1"] == .some(.absent), "the later tap stays")
        #expect(await school.marks("s-1")["p-2"] == .some(.late), "the office's mark stays")
        #expect(await school.marks("s-1")["p-3"] == .some(nil))
        #expect(model.marks["p-2"] == .late)
    }

    @Test func aRequeuedSubmissionHandsWhatItReplacedToTheNewerTap() async throws {
        await school.markedElsewhere("s-1", ["p-1": .late])
        await school.setOffline(true)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent, shown: .late)
        try await store.recordMark(teacherA, "s-1", student: "p-2", mark: .present)
        _ = try await engine.submit(teacherA, "s-1", rosterIds: ["p-1", "p-2"], baseRevision: nil)
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .excused, shown: .absent)
        // One tap sealed behind the submission (the draft of a failed send), one still waiting.
        await engine.send(teacherA, "s-1")
        clock.advance(1)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .present, shown: .excused)

        await school.setOffline(false)
        let outcome = await engine.send(teacherA, "s-1") // p-3 is missing: the submission comes back
        #expect(outcome.missing == ["p-3"])
        await engine.send(teacherA, "s-1")
        #expect(await school.marks("s-1")["p-1"] == .some(.present))
        #expect(await school.marks("s-1")["p-2"] == .some(.present))
        #expect(await store.outcome(teacherA, "s-1").conflicts.isEmpty, "the school never had the refused mark")
        #expect(await emptyPhone())
    }

    @Test func aRefusedChangeOutlivesARestartAndIsDealtWithByMarkingAgain() async throws {
        await school.markedElsewhere("s-1", ["p-1": .absent])
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .present)
        await engine.send(teacherA, "s-1")
        try await store.cacheView(await school.current("s-1"), owner: teacherA)
        let restarted = makeStore(root: root, clock: clock)
        #expect(await restarted.outcome(teacherA, "s-1").conflicts.map(\.studentId) == ["p-1"])
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .late, shown: .absent)
        #expect(await store.outcome(teacherA, "s-1").conflicts.isEmpty)
        await engine.send(teacherA, "s-1")
        #expect(await school.marks("s-1")["p-1"] == .some(.late))
    }

    @Test func anAnswerFromBeforeTheAcknowledgmentDoesNotReplaceTheCopy() async throws {
        let before = await school.current("s-1")
        try await store.cacheView(before, owner: teacherA)
        try await store.recordMark(teacherA, "s-1", student: "p-1", mark: .absent)
        await engine.send(teacherA, "s-1")
        try await store.cacheView(before, owner: teacherA) // asked for first, answered last (FR-027)
        #expect(await store.cachedView(teacherA, "s-1")?.view.roster.first?.mark == .absent)
    }

    // MARK: A register sent elsewhere (FR-030)

    private func sentByTheOffice(_ marks: [String: RegisterMark]) async {
        await school.markedElsewhere("s-1", marks)
        await school.submittedElsewhere("s-1")
    }

    @Test func equalMarksOfARegisterSentElsewhereLeaveThePhone() async throws {
        let model = model()
        await model.open("s-1")
        await sentByTheOffice(["p-1": .present, "p-2": .present, "p-3": .present])
        await model.markRemainingPresent()
        await model.retrySend()
        #expect(model.problem?.problemCode == "register_submitted")
        #expect(model.proposedCorrections.isEmpty)
        #expect(model.syncState == .sent)
        #expect(await emptyPhone())
        #expect(await store.unsentRegisters(teacherA.accountKey).isEmpty, "sign-out does not warn")
        let banners = model.banners(l10n: L10n(.ar), names: [:], onRetry: {}, onDiscard: {})
        #expect(banners.map(\.id) == ["elsewhere"], "one notice, and nothing to try again")
    }

    @Test func aDifferentMarkIsKeptAsTheOneProposalUntilTheSchoolHasIt() async throws {
        let model = model()
        await model.open("s-1")
        await sentByTheOffice(["p-1": .absent, "p-2": .present, "p-3": .present])
        await model.markRemainingPresent()
        #expect(await !model.submit())
        #expect(model.proposedCorrections == [ProposedCorrection(studentId: "p-1", proposedMark: .present)])
        #expect(model.marks["p-1"] == .absent)
        #expect(model.syncState == .sent)
        let banners = model.banners(l10n: L10n(.ar), names: [:], onRetry: {}, onDiscard: {})
        #expect(banners.map(\.id) == ["proposed"], "one notice")
        #expect(banners.first?.lines.map(\.id) == ["p-1"])
        clock.advance(offlineRetention + 1)
        let state = await store.outcome(teacherA, "s-1")
        #expect(!state.retryable && !state.hasStaleUnsent, "nothing to send again")
        #expect(await store.unsentRegisters(teacherA.accountKey).map { [$0.marks, $0.differing] } == [[1, 1]])
        #expect(await store.queued(teacherA.accountKey, membershipIds: [teacherA.membershipId]).isEmpty)

        // The school takes the correction: the mark no longer differs, so nothing is left.
        await school.markedElsewhere("s-1", ["p-1": .present])
        await model.open("s-1")
        #expect(model.proposedCorrections.isEmpty)
        #expect(await emptyPhone())
    }

    @Test func discardingTheDifferencesEmptiesTheStore() async throws {
        let model = model()
        await model.open("s-1")
        await sentByTheOffice(["p-1": .absent, "p-2": .present, "p-3": .present])
        await model.markRemainingPresent()
        await model.retrySend()
        await model.discardUnsent()
        #expect(await emptyPhone())
        #expect(model.proposedCorrections.isEmpty && model.problem == nil)
    }

    @Test func withoutAnAnswerToCompareWithTheMarksWaitForTheNextConnection() async throws {
        try await store.recordMarks(teacherA, "s-1", ["p-1": .present, "p-2": .late])
        await sentByTheOffice(["p-1": .present, "p-2": .present, "p-3": .present])
        await school.dropReads(1)
        let first = await engine.send(teacherA, "s-1")
        #expect(first.retryable)
        #expect(first.indicator == .savedLocal)
        #expect(await store.register(teacherA, "s-1")?.marks.count == 2)

        let second = await engine.send(teacherA, "s-1")
        #expect(second.proposedCorrections == [ProposedCorrection(studentId: "p-2", proposedMark: .late)])
        #expect(await store.register(teacherA, "s-1")?.marks.count == 1)
    }

    // MARK: The list and old files

    @Test func aDeliveredRegisterLeavesTheToDoListAndSaysSo() async throws {
        var item = listing("s-1")
        item.view = "todo"
        await school.list([item])
        await school.publish(await school.current("s-1")) // the list's prefetch reads it
        let delivered = Counter()
        await engine.whenAnswered { delivered.add() }
        let model = model()
        #expect(await model.loadMine(now: "2026-11-01 10:00"))
        await model.open("s-1")
        await school.setOffline(true)
        await model.markRemainingPresent()
        _ = await model.submit()
        await model.loadMine(now: "2026-11-01 10:00")
        #expect(model.localStates["s-1"] == .submittedLocal, "said on the card while it waits")
        await school.setOffline(false)
        await engine.sendPending()
        #expect(delivered.value > 0, "Home reads the list again")
        #expect(await store.cachedList(teacherA).map(\.listView) == ["sent"])
    }

    private final class Counter: @unchecked Sendable {
        private let lock = NSLock()
        private var count = 0
        var value: Int { lock.withLock { count } }
        func add() { lock.withLock { count += 1 } }
    }

    @Test func aSavedRowOfASessionThatHasStartedSinceIsToDo() {
        var item = listing("s-1")
        item.view = "upcoming"
        #expect(item.at("2026-11-01 07:59").listView == "upcoming")
        #expect(item.at("2026-11-01 08:00").listView == "todo")
        item.canWrite = false
        #expect(item.at("2026-11-02 08:00").listView == "upcoming")
    }

    @Test func filesAndSealedBodiesOfTheEarlierVersionStillRead() throws {
        let mark = try JSONDecoder().decode(PupilMark.self, from: Data(#"{"mark":"late","markedAt":"2026-11-01T07:00:00Z","opId":"o"}"#.utf8))
        #expect(mark.fromMark == nil && mark.mark == .late)
        let op = try JSONDecoder().decode(MarkOp.self, from: Data(#"{"op_id":"o","student_id":"p","mark":null,"marked_at":"2026-11-01T07:00:00Z"}"#.utf8))
        #expect(op.fromMark == nil)
        let can = try JSONDecoder().decode(RegisterCan.self, from: Data(#"{"write":true,"submit":true,"correct":false,"release":false,"submit_late":false}"#.utf8))
        #expect(can.excuse == nil)
    }

    @Test func aRegisterPastItsWindowSaysWhoRecordsIt() {
        #expect(registerView("s-1", [], status: "untouched", canWrite: false, windowEndsAt: "2026-11-01T08:00:00Z").closed)
        #expect(!registerView("s-1", [], status: "untouched", canWrite: false).closed, "a colleague inside the window")
        #expect(!registerView("s-1", [], status: "submitted", canWrite: false, windowEndsAt: "2026-11-01T08:00:00Z").closed)
    }

    @Test func homeNamesAnEndTimeOnlyWhenEveryLateSessionHasEnded() {
        func late(_ id: String, _ end: String) -> OutstandingRegister {
            OutstandingRegister(sessionId: id, groupLabel: "الأولى أ", sessionDate: "2026-11-01", startTime: "08:00", endTime: end, hasTeacher: true)
        }
        let items = [late("s-1", "09:00"), late("s-2", "14:30:00")]
        #expect(items.endedAt(today: "2026-11-01", now: "13:55") == nil, "one session is still running")
        #expect(items.endedAt(today: "2026-11-01", now: "14:30:05") == "14:30")
        #expect(items.endedAt(today: "2026-11-02", now: "14:30") == nil)
    }

    @Test func theMenuKeepsCancellingWhenThePageOnlySaysWhyNot() throws {
        func preview(_ canCancel: Bool, _ refusal: String?) throws -> PresenceWire.SessionCancelPreview {
            var json: [String: Any] = [
                "sessionId": "s-1", "revision": "r", "sessionLabel": "الأولى أ", "status": "scheduled", "canCancel": canCancel,
                "canRestore": false, "canCallGuardians": false, "reasonRequired": true, "noticeOffered": false, "noticeTicked": false,
                "guardianCount": 0, "callOffered": false, "callTicked": false, "officeWillBeAlerted": false,
            ]
            json["refusal"] = refusal
            return try JSONDecoder().decode(PresenceWire.SessionCancelPreview.self, from: JSONSerialization.data(withJSONObject: json))
        }
        #expect(SessionCancelEntry.menuAction(try preview(true, nil))?.0 == "session-cancel-action")
        #expect(SessionCancelEntry.menuAction(try preview(false, "بدأت الحصة. اتصل بالإدارة."))?.0 == "session-cancel-action")
        #expect(SessionCancelEntry.action(try preview(false, "بدأت الحصة. اتصل بالإدارة.")) == nil)
    }
}
