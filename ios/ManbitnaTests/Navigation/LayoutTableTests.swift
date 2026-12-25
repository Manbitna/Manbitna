import Testing
@testable import Manbitna

/// 050 FR-017: one fixed layout per role; grants only hide pages inside it.
/// Same rows as Android `home/LayoutTableTest.kt` (`specs/033-mobile-school-hub/contracts/layouts.md`).
@Suite struct LayoutTableTests {
    private let director = SchoolAccess(role: "director", permissions: ["manage_roles", "tuition"])
    private let administrator = SchoolAccess(role: "administrator", permissions: [])
    private let teacher = SchoolAccess(role: "teacher", permissions: [])
    private let finance = SchoolAccess(role: "finance_officer", permissions: ["tuition"])

    @Test func eachRoleHasTheBarOfTheContract() {
        #expect(RoleLayout.barPages(director, scanEntrance: true) == [.Home, .Today, .Scan, .Conversations, .School])
        #expect(RoleLayout.barPages(teacher, scanEntrance: true) == [.Home, .Week, .Scan, .Groups, .Conversations])
        #expect(RoleLayout.barPages(finance, scanEntrance: true) == [.Home, .Tuition, .Students, .Conversations])
        #expect(RoleLayout.barPages(administrator, scanEntrance: false) == [.Home, .Today, .Conversations, .School])
    }

    @Test func guardiansAndStudentsKeepTheirFourDestinationsAndHaveNoSchoolTab() {
        for role in ["guardian", "student"] {
            let bar = RoleLayout.barPages(SchoolAccess(role: role, permissions: []), scanEntrance: true)
            // a student has no chat, so the tab opens the announcements
            let messages: SchoolPage = role == "student" ? .Inbox : .Conversations
            #expect(bar == [.Home, .FamilyAttendance, .FamilyWeek, messages])
        }
    }

    @Test func onlyTheOfficeHasTheSchoolTabAndGrantsOnlyMoveTheScanner() {
        #expect(!RoleLayout.barPages(SchoolAccess(role: "someone_new", permissions: []), scanEntrance: true).contains(.School))
        let withScan = RoleLayout.barPages(director, scanEntrance: true)
        #expect(RoleLayout.barPages(director, scanEntrance: false) == withScan.filter { $0 != .Scan })
        #expect(RoleLayout.barPages(SchoolAccess(role: "director", permissions: []), scanEntrance: true).contains(.School))
        #expect(!RoleLayout.barPages(teacher, scanEntrance: true).contains(.School))
        #expect(!RoleLayout.barPages(finance, scanEntrance: true).contains(.School))
    }
}
