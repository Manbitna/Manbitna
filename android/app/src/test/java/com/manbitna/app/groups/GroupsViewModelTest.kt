package com.manbitna.app.groups

import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRoster
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.RosterEntry
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** T054 (US3): capacity warning then override with a reason, transfer, and roster by date. */
class GroupsViewModelTest {

    @Test
    fun capacityWarningThenOverrideWithReason() = runBlocking {
        val api = FakeSchedulingApi()
        val fullGroup = GroupSummary("g-1", "p-1", "العربية", "t-1", "الفصل الأول", "الثالثة أ", capacity = 10, studentCount = 10, archived = false)
        api.groups.add(fullGroup)

        val vm = GroupsViewModel(api)
        val firstAttempt = vm.addStudent("g-1", "stu-11", "2026-12-05")
        assertFalse(firstAttempt)
        assertNotNull("capacity_exceeded must raise capacityWarning", vm.capacityWarning)
        assertTrue(vm.capacityWarning!!.canOverride)

        val overrideAttempt = vm.addStudent("g-1", "stu-11", "2026-12-05", capacityOverrideReason = "موافقة المدير")
        assertTrue(overrideAttempt)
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
}
