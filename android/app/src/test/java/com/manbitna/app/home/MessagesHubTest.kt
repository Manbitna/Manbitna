package com.manbitna.app.home

import com.manbitna.app.api.ConversationSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

/** 033 FR-015 to FR-018: one Messages tab, segments by role and opt-in, one unread total. */
class MessagesHubTest {
    private fun room(unread: Int, muted: Boolean = false) = ConversationSummary(
        "r$unread", "group", null, "n", "p", "open", "m", 3, unread, muted, true, false, false, false,
        null, null, null, 0, 0, "2026-12-15T10:00:00Z",
    )

    @Test fun theTabCountAddsUnreadAnnouncementsAndUnreadUnmutedConversations() {
        assertEquals(2, roomUnread(listOf(room(2), room(3), room(0), room(40, muted = true))))
        assertEquals(7, MessagesSummary(inboxUnread = 2, roomUnread = 5).total)
    }

    /** 054 FR-020: a reply in an older private thread is counted, and is gone once its reader opened it. */
    @Test fun anUnreadPrivateThreadIsPartOfTheCountUntilItIsRead() {
        assertEquals(1, roomUnread(listOf(room(1).copy(kind = "thread"), room(0).copy(kind = "thread"))))
    }

    @Test fun theCountWaitsForTheInboxRatherThanShowingAWrongNumber() {
        assertNull(MessagesSummary(inboxUnread = null, roomUnread = 5).total)
    }

    @Test fun segmentsFollowTheRoleAndTheSchoolOptIns() {
        val guardian = SchoolAccess("guardian", emptyList(), suggestionBox = true)
        assertEquals(listOf(SchoolPage.Conversations, SchoolPage.Inbox, SchoolPage.Suggestions), messageSegments(guardian))
        // a guardian whose school offers no suggestion box has chat and announcements
        assertEquals(listOf(SchoolPage.Conversations, SchoolPage.Inbox), messageSegments(SchoolAccess("guardian", emptyList())))
    }

    @Test fun aStudentHasOnlyAnnouncementsSoNoRowIsShown() {
        assertEquals(listOf(SchoolPage.Inbox), messageSegments(SchoolAccess("student", emptyList(), suggestionBox = true)))
    }

    @Test fun suggestionsAreNeverPartOfTheCount() {
        // the summary has no field for them: nothing a suggestion does can change the badge
        assertFalse(MessagesSummary::class.java.declaredFields.any { it.name.contains("suggest", ignoreCase = true) })
    }

    @Test fun theSegmentsAreOneBarTab() {
        val teacher = SchoolAccess("teacher", emptyList())
        assertEquals(SchoolPage.Conversations, barOwner(SchoolPage.Inbox, teacher))
        assertEquals(SchoolPage.Conversations, barOwner(SchoolPage.Suggestions, teacher))
        assertEquals(SchoolPage.Inbox, barOwner(SchoolPage.Inbox, SchoolAccess("student", emptyList())))
        assertEquals(SchoolPage.Week, barOwner(SchoolPage.Week, teacher))
    }

    @Test fun aPushedPageKeepsItsTabSelected() {
        val director = SchoolAccess("director", emptyList())
        val tabs = listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Conversations, SchoolPage.School)
        val home = SchoolPage.Home
        assertEquals(SchoolPage.Conversations, selectedTab(listOf(home, SchoolPage.Conversations, SchoolPage.ConversationDetail), tabs, director))
        assertEquals(SchoolPage.Conversations, selectedTab(listOf(home, SchoolPage.Inbox, SchoolPage.ConversationDetail), tabs, director))
        assertEquals(SchoolPage.School, selectedTab(listOf(home, SchoolPage.School, SchoolPage.Students, SchoolPage.StudentRecord), tabs, director))
        assertEquals(SchoolPage.Home, selectedTab(listOf(home, SchoolPage.Outstanding), tabs, director))
    }
}
