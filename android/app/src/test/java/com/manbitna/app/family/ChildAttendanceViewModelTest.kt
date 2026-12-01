package com.manbitna.app.family

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.FamilyAttendanceDto
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.StudentRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US5 T125: guardian child attendance & 403 for unlinked child. */
class ChildAttendanceViewModelTest {
    @Test
    fun loadsReleasedMarksAndSurfacesForbiddenForUnlinkedChild() = runBlocking {
        val api = FakeAttendanceApi()
        api.familyAttendance = FamilyAttendanceDto(
            student = StudentRef("p-1", "أمين"),
            labels = MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"),
            entries = listOf(FamilyEntryDto("2026-11-01", "day", "الأولى أ", null, null, "absent", true)),
        )
        val vm = ChildAttendanceViewModel(api)
        assertTrue(vm.loadChild("p-1"))
        assertEquals(1, vm.data?.entries?.size)
        assertTrue(vm.data!!.entries[0].corrected)

        api.nextProblem = ApiProblem(403, "forbidden", "")
        assertFalse(vm.loadChild("p-unlinked"))
        assertEquals("forbidden", vm.problem?.code)
    }
}
