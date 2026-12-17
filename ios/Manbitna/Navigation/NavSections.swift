import Foundation

/// The sections of the side navigation, as the web groups them (`crates/app/src/nav.rs`, 012 FR-015): the
/// unlabelled entries first, then Today, Community and Administration. Every page a role may open from a list
/// is one tap from the drawer (017 FR-037). Port of `Section` and `DEFS`; the Android drawer builds the same
/// model, so both platforms reach the same pages in the same order.
enum NavSections {
    struct Section: Equatable, Sendable {
        /// The Fluent id of the heading; nil for the unlabelled first section.
        var titleKey: String?
        var pages: [SchoolPage]
    }

    /// The pages of the drawer for a role: only those it may open, in the web's order. A section with no page
    /// the role may open is left out, and so is a page that has no standing name.
    static func sections(for access: SchoolAccess) -> [Section] {
        let candidates: [Section]
        switch access.role {
        case "guardian", "student", "teacher":
            // These roles use the bottom bar and their home; the drawer is the office's (and finance's).
            return []
        default:
            candidates = [
                Section(titleKey: nil, pages: [.Inbox, .Suggestions, .Conversations]),
                Section(titleKey: "nav-section-today", pages: [
                    .Today, .OfficeAbsences, .CoverDesk, .AbsentPupils, .Outstanding, .ReleaseQueue,
                    .Timetables, .Calendar, .Changes, .AttendanceSettings,
                ]),
                Section(titleKey: "nav-section-community", pages: [
                    .Students, .Guardians, .Staff, .Groups, .OwnStaff, .PeopleAdmin,
                ]),
                // The web's "pay" entry is left out: the pay area is not built (012 FR-050).
                Section(titleKey: "nav-section-admin", pages: [
                    .Employees, .Inventory, .Tuition, .Settings, .Campuses, .Grants, .Audit, .Support,
                ]),
            ]
        }
        return candidates.compactMap { section in
            let pages = section.pages.filter { access.allows($0) && $0.titleKey(role: access.role) != nil }
            return pages.isEmpty ? nil : Section(titleKey: section.titleKey, pages: pages)
        }
    }

    /// Every page the drawer offers, flat (Home and Account aside).
    static func pages(for access: SchoolAccess) -> [SchoolPage] {
        sections(for: access).flatMap(\.pages)
    }

    /// المزيد (028 FR-028; Android `moreSections`): people search first (drawn apart from the service filter),
    /// then the services by task with the suggestion box beside the messages. A drawer page no task names still
    /// follows, under its own section, so nothing is lost. Home is in the bottom bar.
    static func directory(for access: SchoolAccess) -> [Section] {
        guard access.allows(.More) else { return [] }
        let tasks: [(String, [SchoolPage])] = [
            ("nav-section-today", [
                .Today, .Outstanding, .Week, .Calendar, .AbsentPupils, .OfficeAbsences, .CoverDesk, .ReleaseQueue,
                .Timetables, .Changes,
            ]),
            ("nav-section-community", [.Students, .Groups, .Inbox, .Suggestions]),
            ("nav-section-admin", [.Tuition, .AttendanceSettings]),
        ]
        let drawer = sections(for: access)
        let named = Set(tasks.flatMap(\.1))
        var result = [Section(titleKey: nil, pages: [.Search].filter(access.allows))]
        result += tasks.map { key, pages in
            let rest = drawer.filter { $0.titleKey == key }.flatMap(\.pages).filter { !named.contains($0) }
            return Section(titleKey: key, pages: pages.filter(access.allows) + rest)
        }
        result += drawer.filter { section in !tasks.contains { $0.0 == section.titleKey } }
            .map { Section(titleKey: $0.titleKey, pages: $0.pages.filter { !named.contains($0) }) }
        result.append(Section(titleKey: nil, pages: [.Account]))
        return result.filter { !$0.pages.isEmpty }
    }
}
