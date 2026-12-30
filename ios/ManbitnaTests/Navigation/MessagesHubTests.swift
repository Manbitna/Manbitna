import Foundation
import Testing
@testable import Manbitna

/// 033 FR-015 to FR-018: one Messages tab, segments by role and opt-in, one unread total.
/// Mirrors Android `home/MessagesHubTest.kt` (T018, T019).
@Suite struct MessagesHubTests {
    @Test func theTabCountAddsUnreadAnnouncementsAndUnreadUnmutedRooms() {
        #expect(MessagesSummary.roomUnread([(false, 2), (false, 3), (false, 0), (true, 40)]) == 2)
        #expect(MessagesSummary(inboxUnread: 2, roomUnread: 5).total == 7)
    }

    /// 054 FR-020: a reply in an older private thread is counted, and is gone once its reader opened it.
    @Test func anUnreadPrivateThreadIsPartOfTheCountUntilItIsRead() {
        func thread(_ unread: Int64) -> ConvRow {
            .thread(.init(id: "t", label: "Office", unreadCount: unread, state: .open, updatedAt: Date(), canReply: true, canAssign: false, canResolve: false))
        }
        #expect(MessagesSummary.roomUnread([thread(2).reading, thread(0).reading]) == 1)
    }

    @Test func theCountWaitsForTheInboxRatherThanShowingAWrongNumber() {
        #expect(MessagesSummary(inboxUnread: nil, roomUnread: 5).total == nil)
    }

    @Test func segmentsFollowTheRoleAndTheSchoolOptIns() {
        let guardian = SchoolAccess(role: "guardian", permissions: [], suggestionBox: true)
        #expect(MessagesSegments.segments(guardian) == [.Conversations, .Inbox, .Suggestions])
        // a guardian whose school offers no suggestion box has chat only, so no row
        #expect(MessagesSegments.segments(SchoolAccess(role: "guardian", permissions: [])) == [.Conversations, .Inbox])
    }

    @Test func aStudentHasOnlyAnnouncementsSoNoRowIsShown() {
        #expect(MessagesSegments.segments(SchoolAccess(role: "student", permissions: [], suggestionBox: true)) == [.Inbox])
    }

    @Test func hubRolesCanReachAnnouncementsFromMessages() {
        for role in ["director", "teacher"] {
            #expect(MessagesSegments.segments(SchoolAccess(role: role, permissions: [], suggestionBox: true)).contains(.Inbox))
        }
    }

    @Test func suggestionsAreNeverPartOfTheCount() {
        // the summary has no field for them: nothing a suggestion does can change the badge
        #expect(!Mirror(reflecting: MessagesSummary()).children.contains { ($0.label ?? "").lowercased().contains("suggest") })
    }

    /// T019: a notice, a room or the suggestion box opened from a link keeps the Messages tab selected.
    @Test func theSegmentsAreOneBarTab() {
        let teacher = SchoolAccess(role: "teacher", permissions: [])
        #expect(MessagesSegments.barOwner(.Inbox, access: teacher) == .Conversations)
        #expect(MessagesSegments.barOwner(.Suggestions, access: teacher) == .Conversations)
        #expect(MessagesSegments.barOwner(.Inbox, access: SchoolAccess(role: "student", permissions: [])) == .Inbox)
        #expect(MessagesSegments.barOwner(.Week, access: teacher) == .Week)
        #expect(MessagesSegments.barOwner(.MyAbsences, access: teacher) == .Week)
    }

    /// 033 FR-001: a chat or record opened from a tab keeps that tab marked.
    @Test func aPushedPageKeepsItsTabSelected() {
        let director = SchoolAccess(role: "director", permissions: [])
        let tabs: [SchoolPage] = [.Home, .Today, .Conversations, .School]
        #expect(MessagesSegments.selectedTab([.Home, .Conversations, .ConversationDetail], tabs: tabs, access: director) == .Conversations)
        #expect(MessagesSegments.selectedTab([.Home, .Inbox, .ConversationDetail], tabs: tabs, access: director) == .Conversations)
        #expect(MessagesSegments.selectedTab([.Home, .School, .Students, .StudentRecord], tabs: tabs, access: director) == .School)
        #expect(MessagesSegments.selectedTab([.Home, .Outstanding], tabs: tabs, access: director) == .Today)
    }

    /// T019: a deep link to a notice opens on top of the stack and Back returns to where it came from.
    @Test func aNoticeLinkPushesAndBackReturns() {
        let nav = SchoolNavigation(scope: "s").push(SchoolRoute(.Conversations))
        let opened = nav.push(SchoolRoute(.Inbox, id: "n1"))
        #expect(opened.current.route == SchoolRoute(.Inbox, id: "n1"))
        #expect(opened.pop().current.route.page == .Conversations)
    }
}
