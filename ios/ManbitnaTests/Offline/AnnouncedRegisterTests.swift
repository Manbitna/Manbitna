import Foundation
import Testing
@testable import Manbitna

/// 059 FR-007, FR-008, FR-013: a family's announced absence on the teacher's register (Android
/// `AnnouncedRegisterTest`). Fictional data.
@MainActor
final class AnnouncedRegisterTests {
    let root = freshRoot()
    let clock = TestClock()
    let sessions = SessionBox()
    let store: RegisterStore
    let school = FakeSchool(roster: ["p-1", "p-2", "p-3"])
    let app = AppModel()
    let engine: SyncEngine
    nonisolated static let roster = ["p-1", "p-2", "p-3"].map { RosterPupil(studentId: $0, name: "تلميذ \($0)", mark: nil, announced: $0 == "p-2") }

    init() {
        let (clock, sessions, school) = (clock, sessions, school)
        store = makeStore(root: root, clock: clock)
        engine = SyncEngine(store: store, api: school, session: { sessions.current }, now: { clock.now })
        sessions.set(verifiedSession("tok-a", teacherA))
    }

    deinit { try? FileManager.default.removeItem(at: root) }

    private struct Reader: RegisterReading {
        var offline = false

        func register(_ sessionId: String) async throws(APIError) -> OpenedRegister {
            if offline { throw .transport(.offline) }
            return OpenedRegister(snapshot: registerView(sessionId, AnnouncedRegisterTests.roster))
        }
        func mine(from: String?, to: String?) async throws(APIError) -> [RegisterListing] { [] }
        func correct(sessionId: String, studentId: String, from: RegisterMark?, to: RegisterMark, reason: String) async throws(APIError) -> CorrectionOutcome {
            CorrectionOutcome(applied: to)
        }
    }

    private func model(offline: Bool = false) -> RegisterModel {
        RegisterModel(
            owner: teacherA, offline: OfflineWork(app: app, store: store, engine: engine), reader: Reader(offline: offline), draftDelay: .seconds(600)
        )
    }

    @Test func markingTheRestLeavesAnAnnouncedPupilToTheTeacher() async {
        let model = model()
        #expect(await model.open("s-1"))
        await model.markRemainingPresent()
        #expect(model.marks == ["p-1": .present, "p-3": .present])
        // Nothing is marked for them, so the register cannot go until the teacher chooses, and any mark is allowed.
        #expect(await !model.submit())
        #expect(model.missingStudentIds == ["p-2"])
        await model.undoMarkRemaining()
        #expect(model.marks.isEmpty)
        await model.setMark("p-2", .present)
        #expect(model.marks["p-2"] == .present)
    }

    @Test func offlineTheSavedRosterStillSaysItAndTheRestStillSkipsThem() async {
        #expect(await model().open("s-1"))
        // The app restarted without a connection: only the phone's own copy is left.
        await school.setOffline(true)
        let model = model(offline: true)
        #expect(await model.open("s-1"))
        #expect(model.savedCopyAt != nil)
        #expect(model.register?.roster.filter { $0.announced == true }.map(\.studentId) == ["p-2"])
        await model.markRemainingPresent()
        #expect(model.marks == ["p-1": .present, "p-3": .present])
        #expect(await Set(store.pendingMarks(teacherA, "s-1").keys) == ["p-1", "p-3"])
    }

    /// A roster saved before this version still opens; and were the school ever to send a reason, the phone does not keep it.
    @Test func anOlderRosterStillReadsAndAReasonIsNeverKept() throws {
        let older = try JSONDecoder().decode(RosterPupil.self, from: Data(#"{"student_id":"p-1","name":"أمين","mark":"late","activity":true}"#.utf8))
        #expect(older.announced == nil && older.mark == .late && older.activity == true)
        let sent = #"{"student_id":"p-2","name":"سلمى","announced":true,"category":"illness"}"#
        let pupil = try JSONDecoder().decode(RosterPupil.self, from: Data(sent.utf8))
        #expect(pupil.announced == true)
        let kept = try String(decoding: JSONEncoder().encode(pupil), as: UTF8.self)
        #expect(kept.contains("announced") && !kept.contains("illness"))
    }
}
