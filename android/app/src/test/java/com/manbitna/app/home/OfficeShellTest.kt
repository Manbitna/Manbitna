package com.manbitna.app.home

import com.manbitna.app.ui.foldArabic
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 028 FR-002, FR-005: the bar and المزيد keep every destination, and back returns where it came from. */
class OfficeShellTest {
    private val roles = listOf(
        SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility")),
        SchoolAccess("director", emptyList()),
        SchoolAccess("administrator", emptyList()),
        SchoolAccess("finance_officer", listOf("tuition")),
        SchoolAccess("finance_officer", emptyList()),
    )

    private fun more(access: SchoolAccess) = moreSections(access).flatMap { it.entries }.map { it.page }

    @Test fun everyDrawerDestinationIsInTheBarOrInMoreAndNothingElseIsRefused() {
        for (access in roles) {
            val menu = officeDrawer(access).flatMap { it.entries }.map { it.page } + SchoolPage.Account
            // البحث عن شخص is the screen's own first row, above the service search.
            val reachable = officeTabs(access).map { it.page } + more(access)
            assertEquals("${access.role} ${access.permissions}", emptyList<SchoolPage>(), menu.filter { access.allows(it) && it !in reachable })
            assertTrue(reachable.all { access.allows(it) })
            assertEquals("no row twice", more(access).size, more(access).toSet().size)
        }
    }

    @Test fun moreStartsInThePrototypeOrder() {
        assertEquals(
            listOf(
                SchoolPage.Today, SchoolPage.Outstanding, SchoolPage.Week, SchoolPage.Calendar, SchoolPage.AbsentPupils,
                SchoolPage.OfficeAbsences, SchoolPage.CoverDesk, SchoolPage.ReleaseQueue, SchoolPage.Timetables, SchoolPage.Changes,
                SchoolPage.Students, SchoolPage.Groups, SchoolPage.Inbox,
            ),
            more(roles.first()).take(13),
        )
    }

    @Test fun theBarHidesWhatTheRoleCannotOpen() {
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Inbox, SchoolPage.More), officeTabs(roles.first()).map { it.page })
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Inbox, SchoolPage.More), officeTabs(roles.last()).map { it.page })
        assertFalse(SchoolAccess("teacher", emptyList()).allows(SchoolPage.More))
    }

    @Test fun aTabRootHasNoBackButAPushedPageReturnsToItsOrigin() {
        val root = SchoolNavigation("s").jump(SchoolRoute(SchoolPage.More))
        assertTrue(root.current.root)
        val pushed = root.push(SchoolRoute(SchoolPage.Students))
        assertFalse(pushed.current.root)
        // The origin keeps its entry key, which is what its saved filters and scroll are stored under.
        val back = SchoolNavigation.restore("s", pushed.save()).pop()
        assertEquals(root.current, back.current)
        // Tapping the tab of a page that was pushed makes it a root.
        val inbox = SchoolNavigation("s").push(SchoolRoute(SchoolPage.Inbox)).jump(SchoolRoute(SchoolPage.Inbox))
        assertTrue(inbox.current.root)
    }

    @Test fun currentAndNextClassesFollowTheSchoolClock() {
        val day = daySessions(OfficeFixtures.sessions, "18:05")
        assertEquals(listOf("الإتقان", "الفجر"), day.current.map { it.group.label })
        assertEquals(listOf("الإتقان", "الفجر"), daySessions(OfficeFixtures.sessions, "17:00").next.map { it.group.label })
        assertTrue(daySessions(OfficeFixtures.sessions, "20:00").let { it.current.isEmpty() && it.next.isEmpty() })
    }

    @Test fun serviceSearchFoldsArabicVariants() {
        assertEquals(foldArabic("الاداره"), foldArabic("الإدَارة"))
        assertTrue(foldArabic("الغائبون اليوم").contains(foldArabic("الغائبون")))
    }
}
