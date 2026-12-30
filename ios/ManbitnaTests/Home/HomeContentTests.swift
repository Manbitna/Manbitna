import Foundation
import Testing
@testable import Manbitna

/// The role home (P10; 015 FR-039): what the school sent as readable rows, never as objects, and the
/// shortcuts each role gets from the same access table as Android.
struct HomeContentTests {
    private func home(_ json: String) -> HomeContent? {
        HomeContent(json: Data(json.utf8))
    }

    @Test func aClassReadsAsGroupTimeAndRoomAndKeepsItsIdentifier() throws {
        let content = try #require(home(#"""
        {"role":"teacher","sections":[
          {"id":"next_session","items":[
            {"id":"s-1","group":{"id":"g","label":"الصف الأول أ"},"session_date":"2026-12-06","start_time":"08:00","end_time":"09:00",
             "status":"scheduled","room":{"id":"r","name":"قاعة 3"},"teacher":{"id":"t","name":"أمينة"}},
            {"id":"s-2","group":{"label":"الصف الثاني"},"start_time":"10:00","end_time":"11:00","status":"cancelled"}]},
          {"id":"notices","items":[]}]}
        """#))
        let sessions = try #require(content.section("next_session"))
        #expect(sessions.sent == 2 && sessions.unreadable == 0)
        guard case .session(let first) = sessions.items[0], case .session(let second) = sessions.items[1] else {
            Issue.record("both items are classes"); return
        }
        #expect(first.id == "s-1" && first.group == "الصف الأول أ" && first.start == "08:00" && first.end == "09:00")
        #expect(first.room == "قاعة 3" && first.teacher == "أمينة" && first.date == "2026-12-06" && !first.cancelled)
        #expect(second.cancelled && second.room == nil)
        #expect(content.section("notices")?.items.isEmpty == true)
    }

    /// 005 FR-017: whoever the school does not let write is not shown «مراسلة المدرسة»; an older server says nothing.
    @Test func theHomeSaysWhetherThePersonMayWriteToTheSchool() {
        #expect(home(#"{"role":"student","sections":[],"can_message_school":false}"#)?.canMessageSchool == false)
        #expect(home(#"{"role":"guardian","sections":[]}"#)?.canMessageSchool == nil)
    }

    /// 012 FR-022.
    @Test func aCancelledClassIsNeverTheNextSession() throws {
        func next(_ statuses: String...) -> HomeSession? {
            let items = statuses.enumerated().map { #"{"id":"s-\#($0)","group":{"label":"g"},"start_time":"08:00","end_time":"09:00","status":"\#($1)"}"# }
            return home(#"{"role":"teacher","sections":[{"id":"next_session","items":[\#(items.joined(separator: ","))]}]}"#)?.nextSession
        }
        #expect(next("cancelled", "scheduled")?.id == "s-1")
        #expect(next("changed", "scheduled")?.id == "s-0")
        #expect(next("cancelled") == nil)
    }

    @Test func anItemTheAppCannotReadIsCountedNeverPrinted() throws {
        let content = try #require(home(#"""
        {"role":"administrator","sections":[{"id":"enrolment_queue","items":[
          {"student_id":"st-1","name_ar":"سلمى","school_number":"1042"},
          {"weird":{"nested":[1,2,3]}},
          {"group":{"label":"x"}}]}]}
        """#))
        let queue = try #require(content.section("enrolment_queue"))
        #expect(queue.items.count == 1)
        #expect(queue.unreadable == 2)
        guard case .person(let person) = queue.items[0] else { Issue.record("a person"); return }
        #expect(person.name == "سلمى" && person.detail == "1042" && person.id == "st-1")
    }

    @Test func aGuardiansChildrenCarryTheirIdentifier() throws {
        let content = try #require(home(#"{"role":"guardian","sections":[{"id":"children","items":[{"student_id":"c-1","name":"ياسين"},{"student_id":"c-2","name":"مريم"}]}]}"#))
        #expect(content.children.map(\.id) == ["c-1", "c-2"])
    }

    @Test func dataThatIsNotAHomeIsIgnored() {
        #expect(home("not json") == nil)
        #expect(home(#"{"sections":[]}"#) == nil)
    }

    // MARK: shortcuts

    private func pages(_ access: SchoolAccess) -> [SchoolPage] {
        HomeLinks.groups(for: access).flatMap(\.pages)
    }

    @Test func everyShortcutIsAPageTheRoleMayOpen() {
        let accesses = [
            SchoolAccess(role: "director", permissions: ["manage_roles", "contact_visibility"]),
            SchoolAccess(role: "administrator", permissions: []),
            SchoolAccess(role: "finance_officer", permissions: ["tuition"]),
            SchoolAccess(role: "teacher", permissions: []),
            SchoolAccess(role: "guardian", permissions: []),
            SchoolAccess(role: "student", permissions: []),
        ]
        for access in accesses {
            for page in pages(access) { #expect(access.allows(page), "\(access.role) may open \(page)") }
        }
    }

    @Test func administrationOnlyAppearsWithTheGrant() {
        #expect(pages(SchoolAccess(role: "director", permissions: ["manage_roles"])).contains(.PeopleAdmin))
        #expect(!pages(SchoolAccess(role: "director", permissions: [])).contains(.PeopleAdmin))
        #expect(!pages(SchoolAccess(role: "administrator", permissions: [])).contains(.Audit))
    }

    @Test func eachRoleGetsItsOwnShortcuts() {
        let teacher = pages(SchoolAccess(role: "teacher", permissions: []))
        #expect(teacher.contains(.Registers) && teacher.contains(.ReportMyAbsence) && teacher.contains(.MyAbsences))
        #expect(!teacher.contains(.CoverDesk), "the cover desk needs a verified coordinator")
        #expect(pages(SchoolAccess(role: "teacher", permissions: [], verifiedCoverCoordinator: true)).contains(.CoverDesk))

        let guardian = pages(SchoolAccess(role: "guardian", permissions: []))
        #expect(guardian == [.FamilyAttendance, .FamilyWeek, .FamilyProfiles, .Enquiry])
        let student = pages(SchoolAccess(role: "student", permissions: []))
        #expect(student == [.FamilyAttendance, .FamilyWeek, .OwnStudentProfile, .Enquiry])

        let finance = pages(SchoolAccess(role: "finance_officer", permissions: ["tuition"]))
        #expect(finance.contains(.Students) && finance.contains(.OwnStaff) && !finance.contains(.Enrol))
    }

    @Test func everyShortcutHasItsWords() {
        let l10n = L10n(.en)
        for access in [SchoolAccess(role: "director", permissions: ["manage_roles"]), SchoolAccess(role: "teacher", permissions: [])] {
            for page in pages(access) {
                guard let key = page.titleKey(role: access.role) else {
                    Issue.record("\(page) has no title"); continue
                }
                #expect(l10n.t(key) != key, "\(key) is translated")
            }
        }
    }

    /// 028 FR-038: these pages print no heading of their own, so the bar must have a name for them.
    @Test func pagesWithAStandingNameTitleTheirBar() {
        let pages: [SchoolPage] = [
            .Enrol, .EditStudent, .Duplicates, .Import, .ImportHistory, .MyAbsence, .OfficeAbsence, .PickAbsentTeacher,
            .ReportTeacherAbsence, .CoverOptions, .CoverHistory, .CallGuardian, .PupilAttendance, .Correction,
        ]
        for page in pages { #expect(page.titleKey(role: "director") != nil, "\(page.rawValue)") }
    }
}
