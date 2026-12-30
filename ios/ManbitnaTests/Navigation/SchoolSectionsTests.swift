import Testing
@testable import Manbitna

/// 051: the entries, tabs and rows of contracts/navigation.md; a page has one place and nothing is refused.
/// Same rows as Android `home/SchoolSectionsTest.kt`.
@Suite struct SchoolSectionsTests {
    private let director = SchoolAccess(role: "director", permissions: ["manage_roles", "tuition", "contact_visibility"], suggestionBox: true, paperTeachers: true)
    private let administrator = SchoolAccess(role: "administrator", permissions: [])
    private let teacher = SchoolAccess(role: "teacher", permissions: [])
    private let finance = SchoolAccess(role: "finance_officer", permissions: ["tuition"])

    private func ids(_ access: SchoolAccess) -> [String] { SchoolSections.places(access).map(\.id) }
    private func tabs(_ access: SchoolAccess, _ id: String) -> [String] {
        SchoolSections.places(access).first { $0.id == id }?.tabs.map(\.id) ?? []
    }

    @Test func theDirectorsEntriesAndTabsAreTheContracts() {
        #expect(ids(director) == ["notification-center", "today", "week", "students", "groups", "staff", "paper", "employees", "tuition"])
        #expect(tabs(director, "today") == ["today", "late-registers", "absent", "cover", "release"])
        #expect(tabs(director, "paper") == ["sheets"])
        // 061 FR-004: no entry in a school without a teacher on paper.
        #expect(!ids(administrator).contains("paper"))
        #expect(tabs(director, "week") == ["timetable", "activities", "closures", "changes"])
        #expect(tabs(director, "students") == ["students", "guardians", "behaviour-notes"])
        #expect(tabs(administrator, "students") == ["students", "guardians"])
    }

    @Test func theOtherRolesHaveTheirOwn() {
        #expect(ids(teacher) == ["week", "groups"])
        #expect(tabs(teacher, "week") == ["my-week", "registers", "my-absences"])
        #expect(tabs(teacher, "groups") == ["my-groups", "my-behaviour-notes"])
        #expect(ids(finance) == ["tuition", "students"])
        #expect(ids(SchoolAccess(role: "guardian", permissions: [])).isEmpty)
    }

    @Test func theAdministrationRowsFollowWhatThePersonMayOpen() {
        let rows = { (a: SchoolAccess) in SchoolSections.adminGroups(a).flatMap(\.rows).map(\.tab.id) }
        #expect(rows(director) == [
            "settings", "campuses", "inventory", "years", "programmes", "rooms", "people", "grants", "support", "audit",
            "attendance-settings",
        ])
        #expect(!rows(administrator).contains("people"))
        #expect(SchoolSections.adminGroups(administrator).allSatisfy { !$0.rows.isEmpty })
        #expect(rows(teacher).isEmpty && rows(finance).isEmpty)
    }

    @Test func theSchoolListIsWhatTheBarHasNoRoomForThenTheAdministration() {
        #expect(SchoolSections.schoolList(director).map(\.place.id) == ["week", "students", "groups", "staff", "paper", "employees", "tuition", "admin"])
        #expect(SchoolSections.schoolList(teacher).isEmpty)
    }

    @Test func aPageMarksTheEntryItBelongsTo() {
        #expect(MessagesSegments.barOwner(.Outstanding, access: director) == .Today)
        #expect(MessagesSegments.barOwner(.Guardians, access: director) == .School)
        #expect(MessagesSegments.barOwner(.Grants, access: director) == .School)
        #expect(MessagesSegments.barOwner(.Registers, access: teacher) == .Week)
    }

    @Test func aTabRowShowsOnlyWithMoreThanOneTab() {
        #expect(SchoolSections.placeTabs(director, .ExtraSessions).map(\.id).first == "today")
        #expect(SchoolSections.placeTabs(director, .Groups).isEmpty)
    }
}
