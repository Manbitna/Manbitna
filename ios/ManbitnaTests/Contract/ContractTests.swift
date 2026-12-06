import Foundation
import Testing
import Attendance004
import Demo010
import Inbox005
import Scheduling003
import Students002
import Workspace001
@testable import Manbitna

/// One real read per generated module, against the demo devserver (research R16, T014): the generated
/// client decodes what the server sends, so a schema the server breaks fails here with the operation
/// and the field. Skipped without `MANBITNA_TEST_API_URL` (see `ContractServer`). Each story that
/// adds operations to the app adds its reads here.
@Suite("ContractTests", .enabled(if: ContractServer.isDemo))
struct ContractTests {
    /// Today and the next days in the school's calendar (Europe/Paris, the demo school's zone).
    private static func isoDay(offset days: Int = 0) -> String {
        var calendar = Calendar(identifier: .iso8601)
        calendar.timeZone = TimeZone(identifier: "Europe/Paris")!
        let date = calendar.date(byAdding: .day, value: days, to: Date())!
        let c = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", c.year!, c.month!, c.day!)
    }

    // MARK: 010 demo

    @Test func demoPersonas() async throws {
        let anonymous = API(baseURL: ContractServer.baseURL!, credentials: StaticCredentials(token: nil))
        let personas = try await read("listDemoPersonas") {
            try await anonymous.demo.listDemoPersonas().ok.body.json
        }
        #expect(personas.personas.count == 7, "the seven demo roles of the entrance (010 FR-004)")
        #expect(personas.personas.allSatisfy { !$0.name.isEmpty && !$0._try.isEmpty })
    }

    @Test func demoEnterAsEachPersonaSignsIn() async throws {
        for persona in [Demo010.Components.Schemas.PersonaKey.director, .teacher, .guardian] {
            let session = try await ContractHarness.shared.demo(persona)
            let me = try await read("getMe(\(persona.rawValue))") { try await session.api.workspace.getMe().ok.body.json }
            #expect(me.memberships.contains { $0.membershipId == session.membershipId })
        }
    }

    @Test func demoMailbox() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let mailbox = try await read("listDemoMailbox") { try await director.api.demo.listDemoMailbox().ok.body.json }
        #expect(mailbox.messages.count <= 50)
    }

    // MARK: 001 workspace

    @Test func meContextAndHome() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let id = director.membershipId
        let me = try await read("getMe") { try await director.api.workspace.getMe().ok.body.json }
        #expect(!me.memberships.isEmpty)
        let context = try await read("getContext") {
            try await director.api.workspace.getContext(path: .init(membershipId: id)).ok.body.json
        }
        #expect(context.membershipId == id)
        let home = try await read("getHome") {
            try await director.api.workspace.getHome(path: .init(membershipId: id)).ok.body.json
        }
        #expect(home.role == context.role)
    }

    @Test func peopleDirectory() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        _ = try await read("listPeople") {
            try await director.api.workspace.listPeople(path: .init(membershipId: director.membershipId)).ok.body.json
        }
    }

    @Test func guardianChildren() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        let children = try await read("listChildren") {
            try await guardian.api.workspace.listChildren(path: .init(membershipId: guardian.membershipId)).ok.body.json
        }
        #expect(!children.isEmpty, "the demo guardian has linked children")
    }

    // MARK: 002 students

    @Test func studentsDirectory() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        let page = try await read("listStudents") {
            try await director.api.students.listStudents(path: .init(membershipId: director.membershipId)).ok.body.json
        }
        #expect(!page.items.isEmpty)
    }

    // MARK: 003 scheduling

    @Test func groups() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        _ = try await read("listGroups") {
            try await director.api.scheduling.listGroups(path: .init(membershipId: director.membershipId)).ok.body.json
        }
    }

    @Test func teacherSessions() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        _ = try await read("listMySessions") {
            try await teacher.api.scheduling.listMySessions(
                path: .init(membershipId: teacher.membershipId),
                query: .init(from: Self.isoDay(), to: Self.isoDay(offset: 6))
            ).ok.body.json
        }
    }

    // MARK: 004 attendance

    @Test func teacherRegisters() async throws {
        let teacher = try await ContractHarness.shared.demo(.teacher)
        _ = try await read("listMyRegisters") {
            try await teacher.api.attendance.listMyRegisters(
                path: .init(membershipId: teacher.membershipId),
                query: .init(from: Self.isoDay(), to: Self.isoDay(offset: 2))
            ).ok.body.json
        }
    }

    @Test func officeAttendanceToday() async throws {
        let director = try await ContractHarness.shared.demo(.director)
        _ = try await read("getAttendanceToday") {
            try await director.api.attendance.getAttendanceToday(path: .init(membershipId: director.membershipId)).ok.body.json
        }
        _ = try await read("listOutstandingRegisters") {
            try await director.api.attendance.listOutstandingRegisters(path: .init(membershipId: director.membershipId)).ok.body.json
        }
    }

    // MARK: 005 inbox

    @Test func inboxLists() async throws {
        let guardian = try await ContractHarness.shared.demo(.guardian)
        _ = try await read("listInboxNotices") {
            try await guardian.api.inbox.listInboxNotices(path: .init(membershipId: guardian.membershipId)).ok.body.json
        }
        let director = try await ContractHarness.shared.demo(.director)
        _ = try await read("listInboxNotices(sent)") {
            try await director.api.inbox.listInboxNotices(
                path: .init(membershipId: director.membershipId), query: .init(view: .sent)
            ).ok.body.json
        }
    }
}

/// The same reads as people of both fixture schools, signed in by email code (T030, constitution VI).
/// Needs `ios/scripts/devserver.sh fixtures <port>` and `MANBITNA_TEST_MODE=fixtures` (the `Fixtures`
/// test plan sets it).
@Suite("ContractFixturesTests", .enabled(if: ContractServer.isFixtures))
struct ContractFixturesTests {
    @Test func everyFixturePersonSignsInAndReadsTheirContext() async throws {
        for person in FixturePerson.allCases {
            let session = try await ContractHarness.shared.fixture(person)
            let context = try await read("getContext(\(person.email))") {
                try await session.api.workspace.getContext(path: .init(membershipId: session.membershipId)).ok.body.json
            }
            #expect(context.membershipId == session.membershipId)
            _ = try await read("getHome(\(person.email))") {
                try await session.api.workspace.getHome(path: .init(membershipId: session.membershipId)).ok.body.json
            }
        }
    }

    @Test func yusufIsInBothSchoolsAndEachContextIsItsOwn() async throws {
        let yusuf = try await ContractHarness.shared.fixture(.yusuf)
        let me = try await read("getMe(yusuf)") { try await yusuf.api.workspace.getMe().ok.body.json }
        let slugs = Set(me.memberships.map(\.school.slug))
        #expect(slugs.isSuperset(of: ["sidr", "nour"]), "one account, two schools: \(slugs)")
        for membership in me.memberships {
            let context = try await read("getContext(yusuf, \(membership.school.slug))") {
                try await yusuf.api.workspace.getContext(path: .init(membershipId: membership.membershipId)).ok.body.json
            }
            #expect(context.school.slug == membership.school.slug)
        }
    }

    @Test func directoriesAreSchoolScoped() async throws {
        let sidr = try await ContractHarness.shared.fixture(.sidrDirector)
        let nour = try await ContractHarness.shared.fixture(.nourDirector)
        let sidrStudents = try await read("listStudents(sidr)") {
            try await sidr.api.students.listStudents(path: .init(membershipId: sidr.membershipId)).ok.body.json
        }
        let nourStudents = try await read("listStudents(nour)") {
            try await nour.api.students.listStudents(path: .init(membershipId: nour.membershipId)).ok.body.json
        }
        let sidrIDs = Set(sidrStudents.items.map(\.studentId))
        let nourIDs = Set(nourStudents.items.map(\.studentId))
        #expect(sidrIDs.isDisjoint(with: nourIDs), "no student appears in both schools (constitution II)")
        _ = try await read("listGroups(sidr)") {
            try await sidr.api.scheduling.listGroups(path: .init(membershipId: sidr.membershipId)).ok.body.json
        }
    }

    @Test func teachersReadTheirRegisters() async throws {
        for person in [FixturePerson.amina, .yusuf] {
            let teacher = try await ContractHarness.shared.fixture(person)
            _ = try await read("listMyRegisters(\(person.email))") {
                try await teacher.api.attendance.listMyRegisters(path: .init(membershipId: teacher.membershipId)).ok.body.json
            }
            _ = try await read("listInboxNotices(\(person.email))") {
                try await teacher.api.inbox.listInboxNotices(path: .init(membershipId: teacher.membershipId)).ok.body.json
            }
        }
    }
}
