import Foundation
import Testing
@testable import Manbitna

/// The family home's rules (017 T087; Android `FamilyHomeScreens.kt`).
struct FamilyHomeTests {
    private let today = LocalDate(iso: "2026-12-06")!

    private func session(_ id: String, _ date: String, _ start: String, status: String = "scheduled") -> FamilySession {
        FamilySession(
            id: id, group: "g", date: date, start: start, end: "10:00", status: status, cancelNote: nil,
            room: nil, teacher: nil, extra: false, changes: []
        )
    }

    @Test func theNextSessionsAreTheFirstLaterDayWithAClassThatIsNotCancelled() throws {
        let sessions = [
            session("today", "2026-12-06", "08:00"),
            session("cancelled", "2026-12-07", "08:00", status: "cancelled"),
            session("late", "2026-12-08", "10:30"),
            session("early", "2026-12-08", "08:00"),
            session("after", "2026-12-09", "08:00"),
            session("unreadable", "soon", "08:00"),
        ]
        let next = try #require(FamilyHomeLogic.nextSessions(sessions, after: today))
        #expect(next.day == LocalDate(iso: "2026-12-08"))
        #expect(next.sessions.map(\.id) == ["early", "late"])
        #expect(FamilyHomeLogic.nextSessions([session("today", "2026-12-06", "08:00")], after: today) == nil)
    }

    @Test func theGreetingFollowsTheSchoolsClock() {
        let noonUTC = Date(timeIntervalSince1970: 1_796_558_400) // 2026-12-06 12:00 UTC
        #expect(FamilyHomeLogic.isMorning(now: noonUTC, zone: "Africa/Algiers") == false, "13:00 in Algiers")
        #expect(FamilyHomeLogic.isMorning(now: noonUTC, zone: "America/New_York"), "07:00 in New York")
    }

    // MARK: 029 FR-031

    private struct Reader: FamilyReading {
        var read: Result<FamilyAttendance, APIError>
        var linked: [FamilyChild] = []

        func children() async throws(APIError) -> [FamilyChild] { linked }
        func childProfile(studentId: String) async throws(APIError) -> FamilyProfile { throw .transport(.offline) }
        func ownProfile() async throws(APIError) -> FamilyProfile { throw .transport(.offline) }
        func attendance(studentId: String?) async throws(APIError) -> FamilyAttendance { try read.get() }
        func sessions(studentId: String, from: String, to: String) async throws(APIError) -> [FamilySession] { [] }
        func weekendDays() async throws(APIError) -> [Int] { [5, 6] }
    }

    private struct NoNotice: FamilyNoticeReading {
        var asks: Result<Set<String>, APIError> = .failure(.transport(.offline))
        func latestNotice(childId: String?) async throws(APIError) -> FamilyHomeNotice? { nil }
        func askable() async throws(APIError) -> Set<String> { try asks.get() }
    }

    // MARK: 012 FR-023

    @MainActor private func guardianHome(memory: FamilyMemory, asks: Result<Set<String>, APIError> = .failure(.transport(.offline))) -> FamilyHomeModel {
        let linked = ["c-1", "c-2"].map { FamilyChild(id: $0, name: $0, isPayer: false, status: nil) }
        return FamilyHomeModel(
            reader: Reader(read: .failure(.transport(.offline)), linked: linked), notices: NoNotice(asks: asks), membershipId: "m-1",
            isGuardian: true, ownName: "لينا", today: today, weekendDays: [5, 6], memory: memory
        )
    }

    @Test @MainActor func homeFollowsTheChildChosenOnAnotherFamilyTab() async {
        let memory = FamilyMemory()
        let model = guardianHome(memory: memory)
        await model.reload()
        #expect(model.subject?.id == "c-1")
        memory.choose("c-2", in: "m-1")
        await model.followChoice()
        #expect(model.subject?.id == "c-2")
        memory.choose("stranger", in: "m-1")
        await model.followChoice()
        #expect(model.subject?.id == "c-2", "only a linked child")
        memory.choose("c-1", in: "another-school")
        await model.followChoice()
        #expect(model.subject?.id == "c-2")
    }

    /// Writing to the school is not offered where the request would be refused.
    @Test @MainActor func writingIsOfferedOnlyWhereTheSchoolTakesQuestions() async {
        let model = guardianHome(memory: FamilyMemory(), asks: .success(["c-2"]))
        #expect(model.mayAsk, "until the school answers")
        await model.reload()
        #expect(!model.mayAsk)
        model.select("c-2")
        #expect(model.mayAsk)
    }

    @MainActor private func learnerHome(_ read: Result<FamilyAttendance, APIError>) async -> FamilyHomeModel {
        let model = FamilyHomeModel(
            reader: Reader(read: read), notices: NoNotice(), membershipId: "m-1", isGuardian: false, ownName: "بلال", today: today,
            weekendDays: [5, 6], memory: FamilyMemory()
        )
        await model.reload()
        return model
    }

    /// The tile opens the learner's own progress; when their pupil id cannot be read there is none.
    @Test @MainActor func aLearnerReachesTheirOwnProgressOnceTheirPupilIdIsKnown() async {
        let known = await learnerHome(.success(FamilyAttendance(studentId: "p-7", studentName: "بلال", labels: [:], entries: [])))
        #expect(known.progressId == "p-7")
        let unknown = await learnerHome(.failure(.transport(.offline)))
        #expect(unknown.progressId == nil)
    }
}
