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
}
