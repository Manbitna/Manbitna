import Foundation
import Inbox005
import Testing
@testable import Manbitna

@MainActor
struct CalendarRoomsTests {
    private final class Script: CalendarService, @unchecked Sendable {
        private(set) var created: [(name: String, campusId: String?)] = []

        func years() async throws -> [Sched.Year] { [] }
        func exceptions() async throws -> [Sched.Exception] { [] }
        func programmes() async throws -> [Sched.Programme] { [] }
        func rooms() async throws -> [Sched.Room] { [] }
        func createYear(label: String, startsOn: String, endsOn: String) async throws {}
        func createTerm(yearId: String, label: String, startsOn: String, endsOn: String) async throws {}
        func draftException(kind: String, label: String, startsOn: String, endsOn: String) async throws {}
        func createProgramme(name: String, teachingDays: [Int]?) async throws {}
        func createRoom(name: String, campusId: String?) async throws { created.append((name, campusId)) }
        func campuses() async -> [Sched.Ref] { [Sched.Ref(id: "c-1", name: "Main campus")] }
        func archiveRoom(id: String) async throws {}
    }

    /// 003 FR-027: a room belongs to one of the school's active campuses.
    @Test func aRoomIsAddedToTheChosenCampus() async {
        let script = Script()
        let model = CalendarModel(service: script)
        await model.loadAll()
        #expect(model.campuses.map(\.id) == ["c-1"])
        #expect(await model.createRoom(name: "Room 6", campusId: "c-1"))
        #expect(script.created.first?.campusId == "c-1")
    }

    /// 005 FR-028: the notice of a reported absence says which day of the cover desk to open.
    @Test func aNoticesActionNamesTheDeskAndItsDay() throws {
        let action = try JSONDecoder().decode(
            InboxSchemas.NoticeDetail.ActionPayload.self, from: Data(#"{"route":"cover_desk","date":"2026-12-24"}"#.utf8)
        )
        #expect(action.route == .coverDesk && action.date == "2026-12-24")
    }
}
