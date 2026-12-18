import Testing
@testable import Manbitna

/// 033 FR-001, FR-005, FR-008, FR-019: one fixed layout per role; grants only hide pages inside it.
/// Same rows as Android `home/LayoutTableTest.kt` (`specs/033-mobile-school-hub/contracts/layouts.md`).
@Suite struct LayoutTableTests {
    private let director = SchoolAccess(role: "director", permissions: ["manage_roles", "tuition"])
    private let administrator = SchoolAccess(role: "administrator", permissions: [])
    private let teacher = SchoolAccess(role: "teacher", permissions: [])
    private let finance = SchoolAccess(role: "finance_officer", permissions: ["tuition"])

    @Test func theHubRolesGetTheSchoolTab() {
        #expect(RoleLayout.barPages(director, scanEntrance: true) == [.Home, .Week, .Scan, .Conversations, .School])
        #expect(RoleLayout.barPages(teacher, scanEntrance: true) == [.Home, .Registers, .Scan, .Conversations, .School])
        #expect(RoleLayout.barPages(finance, scanEntrance: true) == [.Home, .Conversations, .School])
        #expect(RoleLayout.kind("administrator") == .hub)
    }

    @Test func guardiansAndStudentsKeepTheirFourDestinationsAndHaveNoSchoolTab() {
        for role in ["guardian", "student"] {
            let bar = RoleLayout.barPages(SchoolAccess(role: role, permissions: []), scanEntrance: true)
            // a student has no chat, so the tab opens the announcements
            let messages: SchoolPage = role == "student" ? .Inbox : .Conversations
            #expect(bar == [.Home, .FamilyAttendance, .FamilyWeek, messages])
            #expect(RoleLayout.kind(role) == .simple)
        }
    }

    @Test func anUnknownRoleFallsBackToSimple() {
        #expect(RoleLayout.kind("operator") == .simple)
        #expect(RoleLayout.kind("someone_new") == .simple)
        #expect(!RoleLayout.barPages(SchoolAccess(role: "someone_new", permissions: []), scanEntrance: true).contains(.School))
    }

    @Test func grantsNeverAddOrRemoveTheSchoolTabOnlyTheScanner() {
        let withScan = RoleLayout.barPages(director, scanEntrance: true)
        let withoutScan = RoleLayout.barPages(director, scanEntrance: false)
        #expect(!withoutScan.contains(.Scan))
        #expect(withoutScan == withScan.filter { $0 != .Scan })
        #expect(RoleLayout.barPages(SchoolAccess(role: "director", permissions: []), scanEntrance: true).contains(.School))
        #expect(RoleLayout.barPages(SchoolAccess(role: "teacher", permissions: ["anything"]), scanEntrance: true).contains(.School))
    }

    @Test func switchingRoleSwitchesTheLayout() {
        #expect(RoleLayout.barPages(teacher, scanEntrance: false).contains(.School))
        #expect(!RoleLayout.barPages(SchoolAccess(role: "guardian", permissions: []), scanEntrance: false).contains(.School))
    }

    @Test func favouritesAreFixedPerRoleAndNeverShowARefusedPage() {
        #expect(RoleLayout.favourites(director) == [.Students, .Outstanding, .Tuition])
        // no tuition grant: the shortcut is skipped, not left empty
        #expect(RoleLayout.favourites(administrator) == [.Students, .Outstanding])
        #expect(RoleLayout.favourites(finance) == [.Tuition, .Students, .Search])
        #expect(RoleLayout.favourites(teacher).isEmpty)
        #expect(RoleLayout.favourites(SchoolAccess(role: "guardian", permissions: [])).isEmpty)
        #expect(RoleLayout.favourites(director).allSatisfy(director.allows))
    }
}
