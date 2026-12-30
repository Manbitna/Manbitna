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

    private fun pages(access: SchoolAccess) = (sheetEntries(access).map { it.page } + places(access).flatMap { p -> p.tabs.map { it.page } } +
        adminGroups(access).flatMap { g -> g.rows.map { it.tab.page } })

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

    @Test fun theSuggestionBoxIsATabOfTheMessagesOnlyWhenTheSchoolOffersIt() {
        fun inMessages(a: SchoolAccess) = SchoolPage.Suggestions in messageSegments(a)
        assertFalse(inMessages(SchoolAccess("administrator", emptyList())))
        assertTrue(inMessages(SchoolAccess("administrator", emptyList(), suggestionBox = true)))
        // the director always has the box (030)
        assertTrue(inMessages(director))
        assertFalse(inMessages(SchoolAccess("teacher", emptyList())))
        assertTrue(inMessages(SchoolAccess("teacher", emptyList(), suggestionBox = true)))
        // The notice inbox remains reachable from Messages for office and teaching roles (033 FR-015).
        assertTrue(SchoolPage.Inbox in messageSegments(director.copy(suggestionBox = true)))
        assertTrue(SchoolPage.Inbox in messageSegments(SchoolAccess("teacher", emptyList())))
        assertEquals(
            listOf(SchoolPage.Conversations, SchoolPage.Inbox, SchoolPage.Suggestions),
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
        // 002 FR-029: the home names the status; the list opens on that view.
        assertEquals(mapOf("view" to "applicant"), routeFor(Target("students", null, mapOf("status" to "applicant"), "/x"))?.prefill)
        assertEquals(SchoolRoute(SchoolPage.Students), routeFor(Target("students", null, emptyMap(), "/x")))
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
}
