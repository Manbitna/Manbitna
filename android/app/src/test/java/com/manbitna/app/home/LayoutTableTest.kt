package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 033 FR-001, FR-005, FR-008, FR-019: one fixed layout per role; grants only hide pages inside it. */
class LayoutTableTest {
    private val director = SchoolAccess("director", listOf("manage_roles", "tuition"), scanEntrance = true)
    private val administrator = SchoolAccess("administrator", emptyList())
    private val teacher = SchoolAccess("teacher", emptyList(), scanEntrance = true)
    private val finance = SchoolAccess("finance_officer", listOf("tuition"))

    @Test fun theHubRolesGetTheSchoolTab() {
        assertEquals(
            listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Scan, SchoolPage.Conversations, SchoolPage.School),
            barPages(director),
        )
        assertEquals(
            listOf(SchoolPage.Home, SchoolPage.Registers, SchoolPage.Scan, SchoolPage.Conversations, SchoolPage.School),
            barPages(teacher),
        )
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Conversations, SchoolPage.School), barPages(finance))
        assertEquals(LayoutKind.Hub, layoutKind("administrator"))
    }

    @Test fun guardiansAndStudentsKeepTheirFourDestinationsAndHaveNoSchoolTab() {
        for (role in listOf("guardian", "student")) {
            val bar = barPages(SchoolAccess(role, emptyList()))
            // a student has no chat, so the tab opens the announcements
            val messages = if (role == "student") SchoolPage.Inbox else SchoolPage.Conversations
            assertEquals(listOf(SchoolPage.Home, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, messages), bar)
            assertEquals(LayoutKind.Simple, layoutKind(role))
        }
    }

    @Test fun anUnknownRoleFallsBackToSimple() {
        assertEquals(LayoutKind.Simple, layoutKind("operator"))
        assertEquals(LayoutKind.Simple, layoutKind("someone_new"))
        assertFalse(SchoolPage.School in barPages(SchoolAccess("someone_new", emptyList())))
    }

    @Test fun grantsNeverAddOrRemoveTheSchoolTabOnlyTheScanner() {
        val withoutScan = barPages(director.copy(scanEntrance = false))
        assertFalse(SchoolPage.Scan in withoutScan)
        assertEquals(barPages(director) - SchoolPage.Scan, withoutScan)
        assertTrue(SchoolPage.School in barPages(director.copy(permissions = emptyList())))
        assertTrue(SchoolPage.School in barPages(teacher.copy(permissions = listOf("anything"))))
    }

    @Test fun switchingRoleSwitchesTheLayout() {
        assertTrue(SchoolPage.School in barPages(teacher))
        assertFalse(SchoolPage.School in barPages(SchoolAccess("guardian", emptyList())))
    }

    @Test fun favouritesAreFixedPerRoleAndNeverShowARefusedPage() {
        assertEquals(
            listOf(SchoolPage.Students, SchoolPage.Outstanding, SchoolPage.Tuition),
            favourites(director),
        )
        // no tuition grant: the shortcut is skipped, not left empty
        assertEquals(
            listOf(SchoolPage.Students, SchoolPage.Outstanding),
            favourites(administrator),
        )
        assertEquals(listOf(SchoolPage.Tuition, SchoolPage.Students, SchoolPage.Search), favourites(finance))
        assertTrue(favourites(teacher).isEmpty())
        assertTrue(favourites(SchoolAccess("guardian", emptyList())).isEmpty())
        assertTrue(favourites(director).all(director::allows))
    }
}
