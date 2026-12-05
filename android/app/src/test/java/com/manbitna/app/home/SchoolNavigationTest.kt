package com.manbitna.app.home

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SchoolNavigationTest {
    @Test
    fun `office can open a pupil for attendance but needs a contact grant to call`() {
        val office = SchoolAccess("administrator", emptyList())
        val caller = SchoolAccess("administrator", listOf("contact_visibility"))
        assertTrue(office.allows(SchoolPage.AbsentPupils))
        assertTrue(office.allows(SchoolPage.PupilAttendance))
        assertFalse(office.allows(SchoolPage.CallGuardian))
        assertFalse(office.allows(SchoolPage.PeopleAdmin))
        assertTrue(caller.allows(SchoolPage.CallGuardian))

        val teacherWithContacts = SchoolAccess("teacher", listOf("contact_visibility"))
        assertFalse(teacherWithContacts.allows(SchoolPage.CallGuardian))
        assertFalse(teacherWithContacts.allows(SchoolPage.ReleaseQueue))
    }

    @Test
    fun `a teacher cover coordinator is verified separately from announcement rights`() {
        val teacher = SchoolAccess("teacher", listOf("cover_announcements"))
        assertTrue(teacher.allows(SchoolPage.ReportMyAbsence))
        assertFalse(teacher.allows(SchoolPage.CoverDesk))
        val coordinator = teacher.copy(verifiedCoverCoordinator = true)
        assertTrue(coordinator.allows(SchoolPage.CoverDesk))
        assertTrue(coordinator.allows(SchoolPage.OfficeAbsence))
        assertFalse(coordinator.allows(SchoolPage.Staff))
        assertFalse(coordinator.allows(SchoolPage.Outstanding))
    }

    @Test
    fun `office call restores its pupil and mark and Back returns to the exact list`() {
        val scope = navigationScope("session-a", "school-a", "membership-a", "director")
        val call = SchoolRoute(SchoolPage.CallGuardian, "student-a", "mark-a")
        val stack = SchoolNavigation(scope)
            .push(SchoolRoute(SchoolPage.AbsentPupils))
            .push(call)
            .push(SchoolRoute(SchoolPage.Account))

        val restored = SchoolNavigation.restore(scope, stack.save())
        assertEquals(SchoolPage.Account, restored.current.route.page)
        assertEquals(call, restored.pop().current.route)
        assertEquals(SchoolPage.AbsentPupils, restored.pop().pop().current.route.page)
        assertEquals(SchoolPage.Home, restored.pop().pop().pop().current.route.page)
    }

    @Test
    fun `restored navigation is isolated by session school membership and role`() {
        val scope = navigationScope("session-a", "school-a", "membership-a", "teacher")
        val saved = SchoolNavigation(scope).push(SchoolRoute(SchoolPage.Register, "session-id")).save()
        listOf(
            navigationScope("session-b", "school-a", "membership-a", "teacher"),
            navigationScope("session-a", "school-b", "membership-a", "teacher"),
            navigationScope("session-a", "school-a", "membership-b", "teacher"),
            navigationScope("session-a", "school-a", "membership-a", "guardian"),
        ).forEach { other ->
            assertEquals(SchoolPage.Home, SchoolNavigation.restore(other, saved).current.route.page)
        }
        assertTrue(saved.none { it.contains("session-a") })
    }

    @Test
    fun `family profile entry never becomes a staff pupil route`() {
        val guardian = SchoolAccess("guardian", emptyList())
        val student = SchoolAccess("student", emptyList())
        assertTrue(guardian.allows(SchoolPage.ChildProfile))
        assertFalse(guardian.allows(SchoolPage.OwnStudentProfile))
        assertFalse(guardian.allows(SchoolPage.StudentRecord))
        assertFalse(student.allows(SchoolPage.ChildProfile))
        assertTrue(student.allows(SchoolPage.OwnStudentProfile))
    }

    @Test
    fun `an absent cover item cannot restore without the exact absence and session`() {
        val stack = SchoolNavigation("scope")
            .push(SchoolRoute(SchoolPage.CoverOptions, "session-a", "absence-a", "2026-12-04"))
        val saved = stack.save()
        saved[saved.lastIndex - 1] = ""
        assertEquals(SchoolPage.Home, SchoolNavigation.restore("scope", saved).current.route.page)
    }
}
