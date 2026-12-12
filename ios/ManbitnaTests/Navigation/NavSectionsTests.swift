import Testing
@testable import Manbitna

/// 017 FR-037: the drawer groups pages as the web does, and offers only what the role may open.
@Suite struct NavSectionsTests {
    private func flat(_ access: SchoolAccess) -> [SchoolPage] { NavSections.pages(for: access) }

    @Test func directorSeesEverySectionInWebOrder() {
        let access = SchoolAccess(role: "director", permissions: ["tuition"])
        let sections = NavSections.sections(for: access)
        #expect(sections.map(\.titleKey) == [nil, "nav-section-today", "nav-section-community", "nav-section-admin"])
        #expect(flat(access).contains(.Tuition))
        #expect(flat(access).contains(.Inventory))
        #expect(access.allows(.Search))
    }

    @Test func financeOfficerReachesTuitionAndStudentsInOneHop() {
        let access = SchoolAccess(role: "finance_officer", permissions: ["tuition"])
        let pages = flat(access)
        #expect(pages.contains(.Tuition))
        #expect(pages.contains(.Students))
        #expect(!pages.contains(.Inventory))
        #expect(access.allows(.Search))
    }

    @Test func financeOfficerWithoutTuitionHasNoTuitionOrSearch() {
        let access = SchoolAccess(role: "finance_officer", permissions: [])
        #expect(!flat(access).contains(.Tuition))
        #expect(!access.allows(.Search))
    }

    @Test func familyAndTeacherUseTheBottomBarNotTheDrawer() {
        for role in ["guardian", "student", "teacher"] {
            #expect(NavSections.sections(for: SchoolAccess(role: role, permissions: [])).isEmpty)
        }
    }

    @Test func noSectionIsEmptyAndNoPageRepeats() {
        let access = SchoolAccess(role: "administrator", permissions: ["tuition"])
        let sections = NavSections.sections(for: access)
        #expect(sections.allSatisfy { !$0.pages.isEmpty })
        let pages = flat(access)
        #expect(Set(pages).count == pages.count)
    }
}
