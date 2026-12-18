import Testing
@testable import Manbitna

/// 033 FR-003 to FR-005 and SC-002: every page in one section, nothing refused, nothing dropped.
/// Same rows as Android `home/SchoolSectionsTest.kt`.
@Suite struct SchoolSectionsTests {
    private let director = SchoolAccess(role: "director", permissions: ["manage_roles", "tuition", "contact_visibility"], suggestionBox: true)
    private let teacher = SchoolAccess(role: "teacher", permissions: [])
    private let finance = SchoolAccess(role: "finance_officer", permissions: ["tuition"])
    private let finance0 = SchoolAccess(role: "finance_officer", permissions: [])

    private func pages(_ access: SchoolAccess, scanEntrance: Bool = true) -> [SchoolPage] {
        SchoolSections.sections(for: access, scanEntrance: scanEntrance).flatMap(\.pages)
    }

    @Test func aPageIsInAtMostOneSection() {
        let all = pages(director)
        #expect(all.count == Set(all).count)
    }

    @Test func theSectionsKeepTheContractOrder() {
        #expect(SchoolSections.sections(for: director, scanEntrance: true).map(\.titleKey) == [
            "nav-section-community", "nav-section-planning", "nav-section-attendance", "nav-section-finance", "nav-section-admin",
        ])
    }

    @Test func theDirectorReachesEveryPageTheOldMoreListed() {
        // the pages of the removed 028 More directory, less Home, Inbox, Conversations, Account and Search, which
        // are the bar, Messages, the foot and the search row
        let expected: Set<SchoolPage> = [
            .Today, .OfficeAbsences, .CoverDesk, .AbsentPupils, .Outstanding, .ReleaseQueue, .Week, .Timetables,
            .Calendar, .Changes, .AttendanceSettings, .Students, .Guardians, .Groups, .Staff, .PeopleAdmin,
            .Employees, .Inventory, .Tuition, .Settings, .Campuses, .Grants, .Audit, .Support, .Scan,
        ]
        let got = Set(pages(director))
        #expect(expected.isSubset(of: got), "missing \(expected.subtracting(got))")
    }

    @Test func messagingPagesAreNotSections() {
        let all = pages(director)
        #expect(!all.contains(.Inbox))
        #expect(!all.contains(.Conversations))
    }

    @Test func everyListedPageIsOneTheRoleOpensAndNoSectionIsEmpty() {
        for access in [director, teacher, finance, finance0, SchoolAccess(role: "administrator", permissions: [])] {
            #expect(pages(access).allSatisfy(access.allows), "\(access.role)")
            #expect(SchoolSections.sections(for: access, scanEntrance: true).allSatisfy { !$0.pages.isEmpty })
        }
    }

    @Test func theScannerIsListedOnlyOnceTheSchoolAllowsIt() {
        #expect(pages(director, scanEntrance: true).contains(.Scan))
        #expect(!pages(director, scanEntrance: false).contains(.Scan))
    }

    @Test func aTeacherSeesTheirOwnWorkAndNoOfficePages() {
        let p = pages(teacher)
        #expect(p.contains(.Registers) && p.contains(.MyAbsences) && p.contains(.Groups))
        #expect(!(p.contains(.Settings) || p.contains(.CoverDesk) || p.contains(.Tuition)))
    }

    @Test func theFinanceOfficerKeepsStudentsFinanceAndTheirOwnRecord() {
        let p = pages(finance)
        #expect(p.contains(.Tuition) && p.contains(.Students) && p.contains(.OwnStaff))
        #expect(!pages(finance0).contains(.Tuition))
        #expect(!p.contains(.Inventory))
    }

    @Test func familiesAndUnknownRolesHaveNoSchoolTabSections() {
        for role in ["guardian", "student", "operator"] {
            #expect(SchoolSections.sections(for: SchoolAccess(role: role, permissions: []), scanEntrance: true).isEmpty)
        }
    }

    @Test func theSuggestionBoxFollowsTheSchoolOptIn() {
        #expect(pages(director).contains(.Suggestions))
        #expect(!pages(SchoolAccess(role: "director", permissions: [])).contains(.Suggestions))
    }
}
