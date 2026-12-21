package com.manbitna.app.home

import com.manbitna.app.api.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OfficeNavigationTest {
    private val director = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"))
    private val finance = SchoolAccess("finance_officer", listOf("tuition"))
    private val financeWithoutGrant = SchoolAccess("finance_officer", emptyList())

    private fun pages(access: SchoolAccess) = sheetSections(access).flatMap { it.entries }.map { it.page }

    @Test fun everyEntryIsAPageTheRoleOpens() {
        for (access in listOf(director, finance, financeWithoutGrant, SchoolAccess("administrator", emptyList()))) {
            assertTrue(pages(access).all { access.allows(it) })
        }
    }

    @Test fun theDirectorReachesEveryAreaOfTheOldHomeMenu() {
        val pages = pages(director)
        listOf(
            SchoolPage.Home, SchoolPage.Conversations, SchoolPage.Today, SchoolPage.CoverDesk, SchoolPage.Outstanding,
            SchoolPage.Timetables, SchoolPage.Calendar, SchoolPage.Students, SchoolPage.Guardians, SchoolPage.Groups,
            SchoolPage.Staff, SchoolPage.Tuition, SchoolPage.Inventory, SchoolPage.Settings, SchoolPage.PeopleAdmin,
        ).forEach { assertTrue("$it", it in pages) }
    }

    @Test fun theFinanceOfficerSeesFinanceAndNoSchoolWork() {
        val pages = pages(finance)
        assertTrue(SchoolPage.Tuition in pages)
        assertFalse(SchoolPage.Inventory in pages)
        assertFalse(SchoolPage.Settings in pages)
        assertFalse(SchoolPage.CoverDesk in pages)
        assertFalse(SchoolPage.Tuition in pages(financeWithoutGrant))
    }

    @Test fun theSuggestionBoxIsASchoolSectionRowOnlyWhenTheSchoolOffersIt() {
        fun inSections(a: SchoolAccess) = schoolSections(a).flatMap { it.entries }.any { it.page == SchoolPage.Suggestions }
        assertFalse(inSections(SchoolAccess("administrator", emptyList())))
        assertTrue(inSections(SchoolAccess("administrator", emptyList(), suggestionBox = true)))
        // the director always has the box (030)
        assertTrue(inSections(director))
        assertFalse(inSections(SchoolAccess("teacher", emptyList())))
        assertTrue(inSections(SchoolAccess("teacher", emptyList(), suggestionBox = true)))
        // The notice inbox remains reachable from Messages for office and teaching roles (033 FR-015).
        assertTrue(SchoolPage.Inbox in messageSegments(director.copy(suggestionBox = true)))
        assertTrue(SchoolPage.Inbox in messageSegments(SchoolAccess("teacher", emptyList())))
        assertEquals(
            listOf(SchoolPage.Inbox, SchoolPage.Conversations, SchoolPage.Suggestions),
            messageSegments(SchoolAccess("guardian", emptyList(), suggestionBox = true)),
        )
    }

    @Test fun aRecordBelongsToTheListItWasOpenedFrom() {
        assertEquals(SchoolPage.Tuition, drawerOwner(SchoolPage.RecordPayment))
        assertEquals(SchoolPage.Students, drawerOwner(SchoolPage.StudentRecord))
    }

    @Test fun serverTargetsOpenScreensTheAppHas() {
        assertEquals(SchoolRoute(SchoolPage.CoverDesk), routeFor(Target("cover_desk", null, emptyMap(), "/x")))
        assertEquals(SchoolRoute(SchoolPage.TuitionPayer, "p1"), routeFor(Target("payer", "p1", emptyMap(), "/x")))
        // a target that needs an id and has none opens nothing
        assertNull(routeFor(Target("group", null, emptyMap(), "/x")))
        assertNull(routeFor(Target("unknown_screen", null, emptyMap(), "/x")))
    }

    @Test fun theDrawerJumpKeepsTheHomeUnderThePage() {
        val nav = SchoolNavigation("s").push(SchoolRoute(SchoolPage.Students)).push(SchoolRoute(SchoolPage.StudentRecord, "1"))
        val jumped = nav.jump(SchoolRoute(SchoolPage.Groups))
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Groups), jumped.entries.map { it.route.page })
        assertNotNull(jumped.pop())
        assertEquals(1, jumped.pop().entries.size)
        assertEquals(1, jumped.jump(SchoolRoute(SchoolPage.Home)).entries.size)
    }

    /** SC-008: the box shows as a destination only, and only to people the school offers it to. */
    @Test fun theSuggestionBoxIsADestinationWithNoDataOfItsOwn() {
        fun entries(a: SchoolAccess) = sheetSections(a).flatMap { it.entries }.filter { it.page == SchoolPage.Suggestions }
        // It is a School section row, not a bar tab, a count or a search result.
        assertEquals(1, entries(SchoolAccess("director", listOf("manage_roles"), suggestionBox = true)).size)
        assertEquals(MessagesSummary(inboxUnread = 2, roomUnread = 3).total, 5)
        assertTrue(officeTabs(SchoolAccess("director", emptyList(), suggestionBox = true)).none { it.page == SchoolPage.Suggestions })
        assertTrue(!SchoolAccess("student", emptyList(), suggestionBox = true).allows(SchoolPage.Suggestions))
    }
}
