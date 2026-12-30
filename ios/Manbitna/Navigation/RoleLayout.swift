import Foundation

/// 051 FR-017: the bar is chosen by the selected role, never by grants; grants only remove pages inside it.
/// Port of Android `home/RoleLayout.kt` and `home/MessagesSegments.kt` (`contracts/navigation.md`).
enum RoleLayout {
    static let officeRoles: Set<String> = ["director", "administrator"]

    /// The Messages tab opens the chat list; a role without chat (student) opens the announcements.
    static func messagesRoot(_ access: SchoolAccess) -> SchoolPage {
        access.allows(.Conversations) ? .Conversations : .Inbox
    }

    /// The bottom bar, first item on the right in Arabic. A page the person may not open is left out, so the
    /// scanner hides until the school allows entrance scanning.
    static func barPages(_ access: SchoolAccess, scanEntrance: Bool) -> [SchoolPage] {
        let messages = messagesRoot(access)
        let pages: [SchoolPage] = switch access.role {
        case "director", "administrator": [.Home, .Today, .Scan, messages, .School]
        case "teacher": [.Home, .Week, .Scan, .Groups, messages]
        case "finance_officer": [.Home, .Tuition, .Students, messages]
        default: [.Home, .FamilyAttendance, .FamilyWeek, messages]
        }
        return pages.filter { access.allows($0) && ($0 != .Scan || scanEntrance) }
    }
}

/// 033 Messages: chat, announcements and the suggestion box under one tab, with one unread total.
/// Suggestions are never counted (030 FR-007): the summary has no field for them.
struct MessagesSummary: Equatable, Sendable {
    var inboxUnread: Int?
    var roomUnread = 0

    /// The tab's badge; nil until the inbox answers rather than a wrong number.
    var total: Int? { inboxUnread.map { $0 + roomUnread } }

    /// Unread conversations, older private threads included; a muted one adds nothing (054 FR-020).
    static func roomUnread(_ rooms: [(muted: Bool, unread: Int)]) -> Int {
        rooms.filter { !$0.muted && $0.unread > 0 }.count
    }
}

enum MessagesSegments {
    /// The permitted inbox, conversations and suggestion segments, in order (033 FR-015).
    static func segments(_ access: SchoolAccess, summary: MessagesSummary = MessagesSummary()) -> [SchoolPage] {
        // Conversations stay when group chat is off: private conversations live there (054 FR-012).
        // Suggestions segment visibility stays gated on the school's answer (`suggestionBox`), while
        // `allows(.Suggestions)` remains open for cold-launch push deeplinks (matching Android).
        return [SchoolPage.Conversations, .Inbox, .Suggestions].filter { page in
            access.allows(page) && (page != .Suggestions || access.suggestionBox)
        }
    }

    /// The bar tab a page belongs to: its entry's, or «المدرسة» for what the office's bar has no room for.
    static func barOwner(_ page: SchoolPage, access: SchoolAccess) -> SchoolPage {
        if [.Inbox, .Conversations, .Suggestions].contains(page) { return RoleLayout.messagesRoot(access) }
        let bar = RoleLayout.barPages(access, scanEntrance: true)
        let owner = SchoolSections.viewOwner(page)
        if bar.contains(owner) { return owner }
        // The notifications are a bell on the home.
        if owner == .NotificationCenter { return .Home }
        let entry = SchoolSections.places(access).first { place in place.tabs.contains { $0.page == owner } }?.tabs.first?.page
        if let entry, bar.contains(entry) { return entry }
        let listed = entry != nil || owner == .Admin
            || SchoolSections.adminGroups(access).contains { group in group.rows.contains { $0.tab.page == owner } }
        return listed && bar.contains(.School) ? .School : page
    }

    /// The tab to mark for a stack: the nearest page, from the top, that a tab owns, so a chat opened from
    /// Messages keeps Messages marked (033 FR-001). The stack starts at Home, hence the fallback.
    static func selectedTab(_ stack: [SchoolPage], tabs: [SchoolPage], access: SchoolAccess) -> SchoolPage {
        stack.reversed().lazy.map { barOwner($0, access: access) }.first(where: tabs.contains) ?? .Home
    }
}
