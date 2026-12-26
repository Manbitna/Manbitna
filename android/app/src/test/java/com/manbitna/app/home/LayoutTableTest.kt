package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 051 FR-017: one fixed layout per role; grants only hide pages inside it. */
class LayoutTableTest {
    private val director = SchoolAccess("director", listOf("manage_roles", "tuition"), scanEntrance = true)
    private val administrator = SchoolAccess("administrator", emptyList())
    private val teacher = SchoolAccess("teacher", emptyList(), scanEntrance = true)
    private val finance = SchoolAccess("finance_officer", listOf("tuition"))

    @Test fun eachRoleHasTheBarOfTheContract() {
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Today, SchoolPage.Scan, SchoolPage.Conversations, SchoolPage.School), barPages(director))
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Week, SchoolPage.Scan, SchoolPage.Groups, SchoolPage.Conversations), barPages(teacher))
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Tuition, SchoolPage.Students, SchoolPage.Conversations), barPages(finance))
    }

    @Test fun guardiansAndStudentsKeepTheirFourDestinationsAndHaveNoSchoolTab() {
        for (role in listOf("guardian", "student")) {
            val bar = barPages(SchoolAccess(role, emptyList()))
            // a student has no chat, so the tab opens the announcements
            val messages = if (role == "student") SchoolPage.Inbox else SchoolPage.Conversations
            assertEquals(listOf(SchoolPage.Home, SchoolPage.FamilyAttendance, SchoolPage.FamilyWeek, messages), bar)
        }
    }

    @Test fun anUnknownRoleHasNoSchoolTab() {
        assertFalse(SchoolPage.School in barPages(SchoolAccess("someone_new", emptyList())))
    }

    @Test fun grantsNeverAddOrRemoveTheSchoolTabOnlyTheScanner() {
        val withoutScan = barPages(director.copy(scanEntrance = false))
        assertEquals(barPages(director) - SchoolPage.Scan, withoutScan)
        assertTrue(SchoolPage.School in barPages(director.copy(permissions = emptyList())))
    }

    @Test fun onlyTheOfficeHasTheSchoolTab() {
        assertTrue(SchoolPage.School in barPages(administrator))
        assertFalse(SchoolPage.School in barPages(teacher))
        assertFalse(SchoolPage.School in barPages(finance))
    }
}
