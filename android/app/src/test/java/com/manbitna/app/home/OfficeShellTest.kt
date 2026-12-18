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

    private fun sections(access: SchoolAccess) = schoolSections(access).flatMap { it.entries }.map { it.page }

    @Test fun everySheetDestinationIsInTheBarOrTheSectionsAndNothingElseIsRefused() {
        for (access in roles) {
            val menu = sheetSections(access).flatMap { it.entries }.map { it.page } + SchoolPage.Account
            // البحث عن شخص is the School screen's own first row, above the service search.
            // Account is the School screen's foot row, not a section.
            val reachable = officeTabs(access).map { it.page } + sections(access) + SchoolPage.Account
            assertEquals("${access.role} ${access.permissions}", emptyList<SchoolPage>(), menu.filter { access.allows(it) && it !in reachable })
            assertTrue(reachable.all { access.allows(it) })
            assertEquals("no row twice", sections(access).size, sections(access).toSet().size)
        }
    }

    @Test fun theBarHidesWhatTheRoleCannotOpen() {
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Conversations, SchoolPage.School), officeTabs(roles.first()).map { it.page })
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Conversations, SchoolPage.School), officeTabs(roles.last()).map { it.page })
        assertFalse(SchoolAccess("guardian", emptyList()).allows(SchoolPage.School))
    }

    @Test fun aTabRootHasNoBackButAPushedPageReturnsToItsOrigin() {
        val root = SchoolNavigation("s").jump(SchoolRoute(SchoolPage.School))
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
