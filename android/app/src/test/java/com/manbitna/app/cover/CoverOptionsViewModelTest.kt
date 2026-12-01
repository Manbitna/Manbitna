package com.manbitna.app.cover

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.CandidateDto
import com.manbitna.app.api.CoverDecisionRequestDto
import com.manbitna.app.api.CoverOptionsDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US2 T068: override reason gate, blocked rejection and cover_conflict reload. */
class CoverOptionsViewModelTest {

    @Test
    fun enforcesOverrideGateAndHandlesCoverConflict() = runBlocking {
        val api = FakeAttendanceApi()
        val session = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        val free = CandidateDto("st-free", "خالد", "regular", true)
        val busy = CandidateDto("st-busy", "هالة", "regular", true, overrideFlags = listOf("busy"))
        val blocked = CandidateDto("st-amina", "أمينة", "regular", true, blockedReasons = listOf("absent_themselves"))
        api.coverOptions = CoverOptionsDto(session, listOf(free), listOf(busy), listOf(blocked))

        val vm = CoverOptionsViewModel(api)
        assertTrue(vm.loadOptions("s-1"))

        // Busy candidate without override reason blocked locally.
        assertFalse(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "assigned", "st-busy"), busy))
        assertEquals("override_reason_required", vm.problem?.code)

        // Blocked candidate refused locally.
        assertFalse(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "assigned", "st-amina", overrideReason = "سبب"), blocked))
        assertEquals("substitute_unavailable", vm.problem?.code)

        // Server conflict sets conflictDetected and reloads options.
        api.nextProblem = ApiProblem(409, "cover_conflict", "اتخذ شخص آخر قرارًا")
        assertFalse(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "assigned", "st-free"), free))
        assertTrue(vm.conflictDetected)
        assertEquals("cover_conflict", vm.problem?.code)
    }
}
