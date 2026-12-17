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

    /// 028 T012: everything the drawer offered an office role is in المزيد (Home is in the bar), once, and
    /// nothing the role may not open.
    @Test func moreKeepsEveryDrawerDestinationAndNothingUnauthorised() {
        let permissions: [Set<String>] = [[], ["manage_roles"], ["contact_visibility"], ["tuition"], ["manage_roles", "contact_visibility", "tuition"]]
        for role in ["director", "administrator", "finance_officer"] {
            for held in permissions {
                let access = SchoolAccess(role: role, permissions: held)
                let more = NavSections.directory(for: access).flatMap(\.pages)
                // The week agenda (028 M03) is new beside the drawer pages.
                let drawer = flat(access) + [SchoolPage.Search, .Account, .Week].filter(access.allows)
                #expect(Set(more) == Set(drawer), "\(role) \(held)")
                #expect(more.count == Set(more).count, "\(role) \(held): a page twice")
                #expect(more.allSatisfy(access.allows))
            }
        }
        for role in ["teacher", "guardian", "student", "operator"] {
            #expect(NavSections.directory(for: SchoolAccess(role: role, permissions: [])).isEmpty)
        }
    }
}
