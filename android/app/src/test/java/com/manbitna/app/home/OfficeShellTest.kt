package com.manbitna.app.home

import com.manbitna.app.ui.foldArabic
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 028 FR-002, FR-005: the bar and «المدرسة» keep every destination, and back returns where it came from. */
class OfficeShellTest {
    private val roles = listOf(
        SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility")),
        SchoolAccess("director", emptyList()),
        SchoolAccess("administrator", emptyList()),
        SchoolAccess("finance_officer", listOf("tuition")),
        SchoolAccess("finance_officer", emptyList()),
    )

    @Test fun everySheetDestinationIsInTheBarOnTheSchoolListOrTheHome() {
        for (access in roles) {
            val listed = barPages(access) + schoolList(access).flatMap { (place, _) -> place.tabs.map { it.page } } +
                places(access).filter { p -> p.tabs.first().page in barPages(access) }.flatMap { p -> p.tabs.map { it.page } }
            // The notifications are the home's bell.
            val lost = sheetEntries(access).map { it.page }.filter { it !in listed && it != SchoolPage.NotificationCenter }
            assertEquals("${access.role} ${access.permissions}", emptyList<SchoolPage>(), lost)
            assertTrue(listed.all { access.allows(it) })
        }
    }

    @Test fun theBarHidesWhatTheRoleCannotOpen() {
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Today, SchoolPage.Conversations, SchoolPage.School), officeTabs(roles.first()).map { it.page })
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Students, SchoolPage.Conversations).filter(roles.last()::allows), officeTabs(roles.last()).map { it.page })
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
