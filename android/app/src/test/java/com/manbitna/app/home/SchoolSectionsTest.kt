package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 051: the entries, tabs and rows of contracts/navigation.md; a page has one place and nothing is refused. */
class SchoolSectionsTest {
    private val director = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), scanEntrance = true, suggestionBox = true, paperTeachers = true)
    private val administrator = SchoolAccess("administrator", emptyList())
    private val teacher = SchoolAccess("teacher", emptyList(), scanEntrance = true)
    private val finance = SchoolAccess("finance_officer", listOf("tuition"))

    private fun ids(a: SchoolAccess) = places(a).map { p -> p.id to p.tabs.map { it.id } }

    @Test fun theDirectorsEntriesAndTabsAreTheContracts() {
        assertEquals(
            listOf(
                "notification-center" to listOf("notification-center"),
                "today" to listOf("today", "late-registers", "absent", "cover", "release"),
                "week" to listOf("timetable", "activities", "closures", "changes"),
                "students" to listOf("students", "guardians", "behaviour-notes"),
                "groups" to listOf("groups"),
                "staff" to listOf("staff"),
                "paper" to listOf("sheets"),
                "employees" to listOf("employees"),
                "tuition" to listOf("tuition"),
            ),
            ids(director),
        )
        assertEquals(listOf("students", "guardians"), ids(administrator).first { it.first == "students" }.second)
    }

    @Test fun theOtherRolesHaveTheirOwn() {
        assertEquals(
            listOf("week" to listOf("my-week", "registers", "my-absences"), "groups" to listOf("my-groups", "my-behaviour-notes")),
            ids(teacher),
        )
        assertEquals(listOf("tuition", "students"), ids(finance).map { it.first })
        assertTrue(places(SchoolAccess("guardian", emptyList())).isEmpty())
        // 061 FR-004: no entry in a school without a teacher on paper.
        assertTrue(places(administrator).none { it.id == "paper" })
        assertEquals("cover", ids(teacher.copy(verifiedCoverCoordinator = true)).first().second.last())
    }

    @Test fun aPageHasOnePlace() {
        val pages = places(director).flatMap { p -> p.tabs.map { it.page } } +
            adminGroups(director).flatMap { g -> g.rows.map { it.tab.page } }.filter { it != SchoolPage.Calendar }
        assertEquals(pages.size, pages.toSet().size)
    }

    @Test fun theAdministrationRowsFollowWhatThePersonMayOpen() {
        val rows = adminGroups(director).flatMap { g -> g.rows.map { it.tab.id } }
        assertEquals(
            listOf("settings", "campuses", "inventory", "years", "programmes", "rooms", "people", "grants", "support", "audit", "attendance-settings"),
            rows,
        )
        assertFalse("people" in adminGroups(administrator).flatMap { g -> g.rows.map { it.tab.id } })
        assertTrue(adminGroups(administrator).all { it.rows.isNotEmpty() })
        assertTrue(adminGroups(teacher).isEmpty() && adminGroups(finance).isEmpty())
    }

    @Test fun theSchoolListIsWhatTheBarHasNoRoomForThenTheAdministration() {
        assertEquals(listOf("week", "students", "groups", "staff", "paper", "employees", "tuition", "admin"), schoolList(director).map { it.first.id })
        assertTrue(schoolList(teacher).isEmpty())
    }

    @Test fun theWideSheetIsTheSameEntriesFlat() {
        val sheet = sheetEntries(director).map { it.page }
        assertEquals(listOf(SchoolPage.Home, SchoolPage.NotificationCenter, SchoolPage.Today), sheet.take(3))
        assertEquals(listOf(SchoolPage.Conversations, SchoolPage.Admin), sheet.takeLast(2))
        assertTrue(sheet.all(director::allows))
    }

    @Test fun aPageMarksTheEntryItBelongsTo() {
        assertEquals(SchoolPage.Today, barOwner(SchoolPage.Outstanding, director))
        assertEquals(SchoolPage.School, barOwner(SchoolPage.Guardians, director))
        assertEquals(SchoolPage.School, barOwner(SchoolPage.Grants, director))
        assertEquals(SchoolPage.Week, barOwner(SchoolPage.Registers, teacher))
        assertEquals(SchoolPage.Today, sheetOwner(director, SchoolPage.ExtraSessions))
        assertEquals(SchoolPage.Admin, sheetOwner(director, SchoolPage.Inventory))
    }
}
