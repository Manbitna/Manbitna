import Foundation

/// المدرسة (033 FR-003): the School tab's sections, in the order of `contracts/layouts.md`. Port of Android
/// `home/SchoolSections.kt`, so both platforms list the same pages in the same order. Every page is in one
/// section only. Learning has no phone page yet (029 is web first), so it appears when its pages do. Messaging
/// pages are not sections: they live in Messages. Replaces the 028 المزيد directory and the 017 drawer model.
enum SchoolSections {
    struct Section: Equatable, Sendable {
        /// The Fluent id of the heading, also the section's key for its expanded state.
        var titleKey: String
        var pages: [SchoolPage]
    }

    private static let all: [Section] = [
        Section(titleKey: "nav-section-community", pages: [
            .Students, .Guardians, .Groups, .Staff, .OwnStaff, .Inventory, .Suggestions,
            .NotificationCenter, .BehaviourNotes, .MyBehaviourNotes, // 040 behaviour notes
        ]),
        Section(titleKey: "nav-section-planning", pages: [
            .Week, .Timetables, .Calendar, .Activities, .Changes, .ExtraSessions, .CoverDesk, .OfficeAbsences, .MyAbsences,
        ]),
        Section(titleKey: "nav-section-attendance", pages: [
            .Today, .Registers, .Outstanding, .AbsentPupils, .ReleaseQueue, .Scan, .AttendanceSettings,
        ]),
        Section(titleKey: "nav-section-finance", pages: [.Tuition]),
        Section(titleKey: "nav-section-admin", pages: [.PeopleAdmin, .Employees, .Settings, .Campuses, .Grants, .Audit, .Support]),
    ]

    /// The sections the person may use: refused pages, then empty sections, are dropped (FR-005). The scanner
    /// waits for the school's answer, as in the bar. A Simple layout has no School tab, so no section.
    static func sections(for access: SchoolAccess, scanEntrance: Bool) -> [Section] {
        guard RoleLayout.kind(access.role) == .hub else { return [] }
        return all.compactMap { section in
            let pages = section.pages.filter {
                access.allows($0) && ($0 != .Scan || scanEntrance) && ($0 != .BehaviourNotes || access.role == "director") // 040
            }
            return pages.isEmpty ? nil : Section(titleKey: section.titleKey, pages: pages)
        }
    }
}
