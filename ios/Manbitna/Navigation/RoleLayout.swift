import Foundation

/// 033: the layout is chosen by the selected role, never by grants; grants only remove pages inside it.
/// Port of Android `home/RoleLayout.kt` and `home/MessagesSegments.kt` (`contracts/layouts.md`).
enum LayoutKind: Equatable, Sendable { case hub, simple }

enum RoleLayout {
    /// Roles that get the School tab. Anything else, an unknown role included, gets the Simple layout (FR-019).
    static let hubRoles: Set<String> = ["director", "administrator", "teacher", "finance_officer"]

    static func kind(_ role: String) -> LayoutKind { hubRoles.contains(role) ? .hub : .simple }

    /// The Messages tab opens the chat list; a role without chat (student) opens the announcements.
    static func messagesRoot(_ access: SchoolAccess) -> SchoolPage {
        access.allows(.Conversations) ? .Conversations : .Inbox
    }

    /// The bottom bar, first item on the right in Arabic. A page the person may not open is left out, so the
    /// scanner hides until the school allows entrance scanning and a finance officer has no working page.
    static func barPages(_ access: SchoolAccess, scanEntrance: Bool) -> [SchoolPage] {
        let pages: [SchoolPage] = switch kind(access.role) {
        case .hub: [.Home, access.role == "teacher" ? .Registers : .Week, .Scan, messagesRoot(access), .School]
        case .simple: [.Home, .FamilyAttendance, .FamilyWeek, messagesRoot(access)]
        }
        return pages.filter { access.allows($0) && ($0 != .Scan || scanEntrance) }
    }

    /// Up to three fixed shortcuts for the School tab (FR-008); a page the person may not open is skipped.
    static func favourites(_ access: SchoolAccess) -> [SchoolPage] {
        let wanted: [SchoolPage] = switch access.role {
        case "director", "administrator": [.Students, .Outstanding, .Tuition]
        case "finance_officer": [.Tuition, .Students, .Search]
        default: []
        }
        return Array(wanted.filter(access.allows).prefix(3))
    }
}

/// 033 Messages: chat, announcements and the suggestion box under one tab, with one unread total.
/// Suggestions are never counted (030 FR-007): the summary has no field for them.
struct MessagesSummary: Equatable, Sendable {
    var inboxUnread: Int?
    var roomUnread = 0
    /// Whether the school enabled group chat; nil while unknown, so a slow answer does not hide the segment.
    var chatEnabled: Bool?

    /// The tab's badge; nil until the inbox answers rather than a wrong number.
    var total: Int? { inboxUnread.map { $0 + roomUnread } }

    /// Unread posts of the rooms the person may read; a muted room adds nothing (031 FR-005).
    static func roomUnread(_ rooms: [(muted: Bool, unread: Int)]) -> Int {
        rooms.filter { !$0.muted }.reduce(0) { $0 + $1.unread }
    }
}

enum MessagesSegments {
    /// The segments above Conversations and Suggestions, in order. Roles with a School tab reach the box there,
    /// so only the Simple layout has a row; one segment left means no row (FR-015).
    static func segments(_ access: SchoolAccess, summary: MessagesSummary = MessagesSummary()) -> [SchoolPage] {
        guard RoleLayout.kind(access.role) == .simple else { return [] }
        // Announcements are a filter inside the chat list, not a segment of their own.
        return [SchoolPage.Conversations, .Suggestions].filter {
            access.allows($0) && ($0 != .Conversations || summary.chatEnabled != false)
        }
    }

    /// The bar tab a page belongs to: the segments are one tab (the bar marks a root page only).
    static func barOwner(_ page: SchoolPage, access: SchoolAccess) -> SchoolPage {
        [.Inbox, .Conversations, .Suggestions].contains(page) ? RoleLayout.messagesRoot(access) : page
    }

    /// The tab to mark for a stack: the nearest page, from the top, that a tab owns, so a chat opened from
    /// Messages keeps Messages marked (033 FR-001). The stack starts at Home, hence the fallback.
    static func selectedTab(_ stack: [SchoolPage], tabs: [SchoolPage], access: SchoolAccess) -> SchoolPage {
        stack.reversed().lazy.map { barOwner($0, access: access) }.first(where: tabs.contains) ?? .Home
    }
}
