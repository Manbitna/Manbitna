package com.manbitna.app.groups

import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRoster
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.RosterEntry
import com.manbitna.app.ui.components.Needs
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** T054 (US3): capacity warning then override with a reason, transfer, and roster by date. */
class GroupsViewModelTest {

    /** 008 FR-012: a school without groups is told what it lacks first. */
    @Test
    fun anEmptySchoolNeedsAYearThenAProgrammeThenAGroup() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = GroupsViewModel(api)
        vm.loadFilters()
        assertEquals(Needs.Year, vm.needs)
        api.createAcademicYear("2026/2027", "2026-09-01", "2027-06-30")
        vm.loadFilters()
        assertEquals(Needs.Programme, vm.needs)
        api.createProgramme("العربية", null)
        vm.loadFilters()
        assertEquals(Needs.Group, vm.needs)
    }

    @Test
    fun capacityWarningThenOverrideWithReason() = runBlocking {
        val api = FakeSchedulingApi()
        val fullGroup = GroupSummary("g-1", "p-1", "العربية", "t-1", "الفصل الأول", "الثالثة أ", capacity = 10, studentCount = 10, archived = false)
        api.groups.add(fullGroup)

        val vm = GroupsViewModel(api)
        val firstAttempt = vm.addStudents("g-1", listOf("stu-11"), "2026-12-05")
        assertNull(firstAttempt)
        assertNotNull("capacity_exceeded must raise capacityWarning", vm.capacityWarning)
        assertTrue(vm.capacityWarning!!.canOverride)

        val overrideAttempt = vm.addStudents("g-1", listOf("stu-11"), "2026-12-05", capacityOverrideReason = "موافقة المدير")
        assertEquals(1, overrideAttempt?.added)
        assertNull(vm.capacityWarning)
        assertEquals("موافقة المدير", vm.enrolments.single().capacityOverrideReason)
    }

    @Test
    fun transferAndRosterByDate() = runBlocking {
        val api = FakeSchedulingApi()
        api.groups.add(GroupSummary("g-1", "p-1", "العربية", "t-1", "الفصل الأول", "العربية ١", 20, 5, false))
        api.groups.add(GroupSummary("g-2", "p-1", "العربية", "t-1", "الفصل الأول", "العربية ٢", 20, 4, false))
        api.rosterByDate["g-1" to "2026-12-01"] = GroupRoster("g-1", "2026-12-01", listOf(RosterEntry("stu-1", "سلمى بوزيد")))
        api.rosterByDate["g-1" to "2027-01-05"] = GroupRoster("g-1", "2027-01-05", emptyList())

        val vm = GroupsViewModel(api)
        vm.loadRoster("g-1", "2026-12-01")
        assertEquals(listOf("سلمى بوزيد"), vm.roster?.entries?.map { it.name })

        assertTrue(vm.transferStudent("stu-1", "g-1", "g-2", "2027-01-01", "تغيير المستوى"))
        assertEquals("g-2", api.enrolmentsByGroup["g-2"]?.single()?.groupId)
        assertEquals("g-1", api.enrolmentsByGroup["g-2"]?.single()?.transferredFromId)

        vm.loadRoster("g-1", "2027-01-05")
        assertTrue(vm.roster!!.entries.isEmpty())
    }

    /** FR-010a: several students in one action, those already in are counted; every choice says its places. */
    @Test
    fun addsSeveralAtOnceAndSaysThePlaces() = runBlocking {
        val api = FakeSchedulingApi()
        val group = GroupSummary("g-1", "p-1", "العربية", "t-1", "الفصل الأول", "الثالثة أ", capacity = 14, studentCount = 12, archived = false)
        val twin = group.copy(id = "g-2", programmeName = "القرآن", studentCount = 14)
        api.groups += listOf(group, twin)
        val vm = GroupsViewModel(api)
        vm.addStudents("g-1", listOf("a"), "2026-12-05")
        val placed = vm.addStudents("g-1", listOf("a", "b"), "2026-12-05")
        assertEquals(1, placed?.added)
        assertEquals(1, placed?.already)
        assertEquals(listOf("a", "b"), vm.enrolments.map { it.studentId })

        val all = listOf(group, twin)
        assertTrue(all.needsReason("g-1", 3))
        assertEquals(false, all.needsReason("g-1", 2))
        assertEquals("الثالثة أ · القرآن · الفصل الأول · 14/14 · ممتلئة", groupChoiceLabel(twin, all, "ممتلئة"))
        assertEquals("الثالثة أ · 12/14", groupChoiceLabel(group, listOf(group), "ممتلئة"))
    }

    /** The sheet of a record or a selection: a refused size is said at its field and nothing is added twice. */
    @Test
    fun theAddSheetAsksForTheReasonOnceTheLastPlaceIsTaken() = runBlocking {
        val api = FakeSchedulingApi()
        api.groups.add(GroupSummary("g-1", "p-1", "العربية", "t-1", "الفصل الأول", "الثالثة أ", capacity = 1, studentCount = 1, archived = false))
        val state = AddToGroupState(api) { listOf("a", "b") }
        state.pick = GroupPick("g-1")
        assertNull(state.submit("2026-12-05"))
        assertNotNull(state.errors["capacity_override_reason"])
        assertNull(state.banner)
        state.pick = GroupPick("g-1", "موافقة المدير")
        assertEquals(2, state.submit("2026-12-05")?.added)
    }
}
