package com.manbitna.app.followup

import com.manbitna.app.api.AbsentPupilItemDto
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.StudentRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US6 T136: absent pupils list loads non-present pupils with follow-up counts. */
class AbsentPupilsViewModelTest {
    @Test
    fun loadsAbsentPupils() = runBlocking {
        val api = FakeAttendanceApi()
        val s1 = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        api.absentPupils.add(AbsentPupilItemDto(StudentRef("p-1", "أمين"), GroupRef("g-1", "الأولى أ"), s1, "absent", "m-1", 0))
        val vm = AbsentPupilsViewModel(api)
        assertTrue(vm.load("2026-11-01"))
        assertEquals(1, vm.items.size)
        assertEquals("absent", vm.items[0].mark)
    }
}
