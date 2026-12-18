package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 033 FR-003 to FR-005 and SC-002: every page in one section, nothing refused, nothing dropped. */
class SchoolSectionsTest {
    private val director = SchoolAccess("director", listOf("manage_roles", "tuition", "contact_visibility"), scanEntrance = true, suggestionBox = true)
    private val teacher = SchoolAccess("teacher", emptyList(), scanEntrance = true)
    private val finance = SchoolAccess("finance_officer", listOf("tuition"))
    private val finance0 = SchoolAccess("finance_officer", emptyList())

    private fun pages(a: SchoolAccess) = schoolSections(a).flatMap { it.entries }.map { it.page }

    @Test fun aPageIsInAtMostOneSection() {
        val all = pages(director)
        assertEquals(all.size, all.toSet().size)
    }

    @Test fun theDirectorReachesEveryPageTheOldMoreAndDrawerListed() {
        // the pages of the removed 028 More directory and 022 drawer, less Home, Inbox, Suggestions, Conversations,
        // Account and Search, which are the bar, Messages, the foot and the search row
        val expected = setOf(
            SchoolPage.Today, SchoolPage.OfficeAbsences, SchoolPage.CoverDesk, SchoolPage.AbsentPupils,
            SchoolPage.Outstanding, SchoolPage.ReleaseQueue, SchoolPage.Week, SchoolPage.Timetables,
            SchoolPage.Calendar, SchoolPage.Changes, SchoolPage.AttendanceSettings, SchoolPage.Students,
            SchoolPage.Guardians, SchoolPage.Groups, SchoolPage.Staff, SchoolPage.PeopleAdmin,
            SchoolPage.Employees, SchoolPage.Inventory, SchoolPage.Tuition, SchoolPage.Settings,
            SchoolPage.Campuses, SchoolPage.Grants, SchoolPage.Audit, SchoolPage.Support, SchoolPage.Scan,
        )
        val got = pages(director).toSet()
        assertTrue("missing ${expected - got}", got.containsAll(expected))
    }

    @Test fun messagingPagesAreNotSections() {
        val all = pages(director)
        assertFalse(SchoolPage.Inbox in all)
        assertFalse(SchoolPage.Conversations in all)
    }

    @Test fun everyListedPageIsOneTheRoleOpensAndNoSectionIsEmpty() {
        for (a in listOf(director, teacher, finance, finance0, SchoolAccess("administrator", emptyList()))) {
            assertTrue(pages(a).all(a::allows))
            assertTrue(schoolSections(a).all { it.entries.isNotEmpty() })
        }
    }

    @Test fun aTeacherSeesTheirOwnWorkAndNoOfficePages() {
        val p = pages(teacher)
        assertTrue(SchoolPage.Registers in p && SchoolPage.MyAbsences in p && SchoolPage.Groups in p)
        assertFalse(SchoolPage.Settings in p || SchoolPage.CoverDesk in p || SchoolPage.Tuition in p)
    }

    @Test fun theFinanceOfficerKeepsStudentsFinanceAndTheirOwnRecord() {
        val p = pages(finance)
        assertTrue(SchoolPage.Tuition in p && SchoolPage.Students in p && SchoolPage.OwnStaff in p)
        assertFalse(SchoolPage.Tuition in pages(finance0))
        assertFalse(SchoolPage.Inventory in p)
    }

    @Test fun theWideSheetIsTheSameModelWithHomeAndMessagesFirst() {
        val sheet = sheetSections(director)
        assertEquals(listOf(SchoolPage.Home, SchoolPage.Conversations), sheet.first().entries.map { it.page })
        assertEquals(schoolSections(director), sheet.drop(1))
    }
}
