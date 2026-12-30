import Foundation

/// Where every page lives (051; `contracts/navigation.md`): the entries, their tabs and the rows of
/// «إدارة المدرسة». Port of Android `home/SchoolSections.kt` and the web's `places.rs`; `cargo run -p tokens --
/// parity` compares them, so keep one `place(` or `tab(` per line with its id first. Labels are Fluent keys.
enum SchoolSections {
    /// A tab or a row: `id` is the web's, and the page it opens decides who sees it.
    struct PlaceTab: Equatable, Sendable {
        var id: String
        var page: SchoolPage
        var labelKey: String
    }

    struct Place: Equatable, Sendable {
        var id: String
        var labelKey: String
        var icon: String
        var tabs: [PlaceTab]
    }

    struct AdminRow: Equatable, Sendable {
        var tab: PlaceTab
        var icon: String
        var hintKey: String?

        /// The calendar opens on one section, named by the row's id.
        var route: SchoolRoute { SchoolRoute(tab.page, relatedId: tab.page == .Calendar ? tab.id : nil) }
    }

    struct AdminGroup: Equatable, Sendable {
        var labelKey: String
        var rows: [AdminRow]
    }

    /// An entry of the office's «المدرسة» and the line naming what is inside.
    struct Listed: Equatable, Sendable {
        var place: Place
        var lineKey: String
    }

    private static func tab(_ id: String, _ page: SchoolPage, _ labelKey: String) -> PlaceTab {
        PlaceTab(id: id, page: page, labelKey: labelKey)
    }

    private static func place(_ id: String, _ labelKey: String, _ icon: String, _ tabs: PlaceTab...) -> Place {
        Place(id: id, labelKey: labelKey, icon: icon, tabs: tabs)
    }

    private static func row(_ id: String, _ page: SchoolPage, _ labelKey: String, _ icon: String, _ hintKey: String? = nil) -> AdminRow {
        AdminRow(tab: tab(id, page, labelKey), icon: icon, hintKey: hintKey)
    }

    private static let officePlaces: [Place] = [
        place(
            "notification-center", "notification-center-title", "bell",
            tab("notification-center", .NotificationCenter, "notification-center-title")
        ),
        place(
            "today", "place-today", "sun",
            tab("today", .Today, "ops-tab-sessions"),
            tab("late-registers", .Outstanding, "ops-tab-outstanding"),
            tab("absent", .AbsentPupils, "place-absent"),
            tab("cover", .CoverDesk, "place-cover"),
            tab("release", .ReleaseQueue, "place-release")
        ),
        place(
            "week", "nav-timetable", "calendar-days",
            tab("timetable", .Week, "nav-week"),
            tab("activities", .Activities, "activities-title"),
            tab("closures", .Calendar, "calendar-tab-exceptions"),
            tab("changes", .Timetables, "place-versions")
        ),
        place(
            "students", "students-directory-title", "graduation-cap",
            tab("students", .Students, "students-directory-title"),
            tab("guardians", .Guardians, "guardians-directory-title"),
            tab("behaviour-notes", .BehaviourNotes, "behaviour-feed-title")
        ),
        place(
            "groups", "groups-title", "users",
            tab("groups", .Groups, "groups-title")
        ),
        place(
            "staff", "teachers-directory-title", "user",
            tab("staff", .Staff, "teachers-directory-title")
        ),
        place(
            "paper", "paper-title", "printer",
            tab("sheets", .Paper, "paper-title")
        ),
        place(
            "employees", "employees-directory-title", "users",
            tab("employees", .Employees, "employees-directory-title")
        ),
        place(
            "tuition", "nav-section-finance", "wallet",
            tab("tuition", .Tuition, "tuition-followup-title")
        ),
    ]

    private static let teacherPlaces: [Place] = [
        place(
            "week", "schedule-teacher-title", "calendar-days",
            tab("my-week", .Week, "nav-week"),
            tab("registers", .Registers, "nav-registers"),
            tab("my-absences", .MyAbsences, "absence-my-title"),
            tab("cover", .CoverDesk, "ops-tab-cover")
        ),
        place(
            "groups", "groups-teacher-title", "users",
            tab("my-groups", .Groups, "groups-teacher-title"),
            tab("my-behaviour-notes", .MyBehaviourNotes, "behaviour-mine-title")
        ),
    ]

    /// The finance officer's two entries; the office's «المالية» is the same page.
    private static let financePlaces: [Place] = [
        place(
            "tuition", "nav-section-finance", "wallet",
            tab("tuition", .Tuition, "tuition-followup-title")
        ),
        place(
            "students", "students-directory-title", "graduation-cap",
            tab("students", .Students, "students-directory-title")
        ),
    ]

    private static let admin: [AdminGroup] = [
        AdminGroup(labelKey: "nav-school", rows: [
            row("settings", .Settings, "place-settings", "settings", "place-settings-hint"),
            row("campuses", .Campuses, "admin-nav-campuses", "house", "place-campuses-hint"),
            row("inventory", .Inventory, "inventory-title", "layout-grid", "place-inventory-hint"),
        ]),
        AdminGroup(labelKey: "place-group-year", rows: [
            row("years", .Calendar, "calendar-tab-years", "calendar"),
            row("programmes", .Calendar, "calendar-tab-programmes", "file-text"),
            row("rooms", .Calendar, "calendar-tab-rooms", "layout-grid"),
        ]),
        AdminGroup(labelKey: "place-group-accounts", rows: [
            row("people", .PeopleAdmin, "place-people", "user-plus", "place-people-hint"),
            row("grants", .Grants, "admin-nav-grants", "shield-check", "place-grants-hint"),
            row("support", .Support, "admin-nav-support", "circle-help"),
            row("audit", .Audit, "admin-nav-audit", "file-text"),
        ]),
        AdminGroup(labelKey: "place-group-rules", rows: [
            row("attendance-settings", .AttendanceSettings, "attendance-settings-title", "clipboard-check", "place-attendance-hint"),
        ]),
    ]

    private static func visible(_ access: SchoolAccess, _ page: SchoolPage) -> Bool {
        access.allows(page)
            && (page != .BehaviourNotes || access.role == "director") // 040: the feed is the direction's
    }

    /// The entries of the role with the tabs the person may open; an entry without one is dropped.
    static func places(_ access: SchoolAccess) -> [Place] {
        let all: [Place] = switch access.role {
        case "director", "administrator": officePlaces
        case "teacher": teacherPlaces
        case "finance_officer": financePlaces
        default: []
        }
        return all.compactMap { place in
            var place = place
            place.tabs = place.tabs.filter { visible(access, $0.page) }
            return place.tabs.isEmpty || place.id == "paper" && !access.paperTeachers ? nil : place
        }
    }

    /// A view of a tab counts as the tab's page.
    static func viewOwner(_ page: SchoolPage) -> SchoolPage {
        switch page {
        case .ExtraSessions: .Today
        case .OfficeAbsences: .CoverDesk
        case .Changes: .Timetables
        default: page
        }
    }

    /// The tabs shown on a page: empty when it is not a tab or its entry has only one.
    static func placeTabs(_ access: SchoolAccess, _ page: SchoolPage) -> [PlaceTab] {
        let owner = viewOwner(page)
        let tabs = places(access).first { place in place.tabs.contains { $0.page == owner } }?.tabs ?? []
        return tabs.count > 1 ? tabs : []
    }

    /// «إدارة المدرسة» (FR-008): the groups with a row the person may open.
    static func adminGroups(_ access: SchoolAccess) -> [AdminGroup] {
        guard RoleLayout.officeRoles.contains(access.role) else { return [] }
        return admin.compactMap { group in
            var group = group
            group.rows = group.rows.filter { access.allows($0.tab.page) }
            return group.rows.isEmpty ? nil : group
        }
    }

    /// The office's «المدرسة» (FR-018): the entries the bar has no room for, then «إدارة المدرسة».
    static func schoolList(_ access: SchoolAccess) -> [Listed] {
        guard RoleLayout.officeRoles.contains(access.role) else { return [] }
        let adminEntry = place("admin", "nav-administration", "settings", tab("admin", .Admin, "nav-administration"))
        let lines = [
            "week": "school-line-week",
            "students": access.role == "director" ? "school-line-students" : "school-line-students-admin",
            "groups": "school-line-groups", "staff": "school-line-staff", "paper": "school-line-paper", "employees": "school-line-employees",
            "tuition": "school-line-tuition", "admin": "school-line-admin",
        ]
        return (places(access) + [adminEntry]).compactMap { place in lines[place.id].map { Listed(place: place, lineKey: $0) } }
    }
}
