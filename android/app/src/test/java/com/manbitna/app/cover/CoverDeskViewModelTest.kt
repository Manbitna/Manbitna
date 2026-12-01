package com.manbitna.app.cover

import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.StaffRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US2 T068: cover desk grouping puts pending first and counts undecided sessions. */
class CoverDeskViewModelTest {

    @Test
    fun groupsPendingBeforeAssigned() = runBlocking {
        val api = FakeAttendanceApi()
        val s1 = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        val s2 = AttendanceSessionRef("s-2", GroupRef("g-2", "الثالثة أ"), "2026-11-01", "10:00", "11:00")
        api.deskItems.add(DeskItemDto(s2, "a-1", "confirmed", StaffRef("st-1", "أمينة"), "assigned"))
        api.deskItems.add(DeskItemDto(s1, "a-1", "confirmed", StaffRef("st-1", "أمينة"), "pending"))

        val vm = CoverDeskViewModel(api)
        assertTrue(vm.load("2026-11-01"))
        assertEquals(1, vm.pendingCount)
        assertEquals(listOf("pending", "assigned"), vm.grouped().keys.toList())
    }
}
