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

    /** FR-011: a session that has started needs its reason, for a substitute and for leaving it uncovered. */
    @Test
    fun aStartedSessionNeedsAReasonAndThenTakesASubstitute() = runBlocking {
        val api = FakeAttendanceApi()
        val session = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        val free = CandidateDto("st-free", "خالد", "regular", true)
        api.coverOptions = CoverOptionsDto(session, listOf(free), emptyList(), emptyList(), "confirmed", changeReasonRequired = true)
        val vm = CoverOptionsViewModel(api)
        assertTrue(vm.loadOptions("s-1"))

        assertFalse(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "assigned", "st-free"), free))
        assertEquals("reason_required", vm.problem?.code)
        assertFalse(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "uncovered", note = "لا بديل")))
        assertTrue(api.coverHistory.isEmpty())

        assertTrue(vm.decide("s-1", CoverDecisionRequestDto("a-1", null, "assigned", "st-free", changeReason = "وصل الخبر متأخرًا"), free))
        assertEquals("وصل الخبر متأخرًا", api.coverHistory.single().changeReason)
    }

    /** FR-042: confirming reads the choices again. */
    @Test
    fun confirmingTheAbsenceReadsTheChoicesAgain() = runBlocking {
        val api = FakeAttendanceApi()
        val session = AttendanceSessionRef("s-1", GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00")
        val absence = api.reportAbsence(null, "2026-11-01T06:30:00Z", "2026-11-01T10:00:00Z")
        api.coverOptions = CoverOptionsDto(session, emptyList(), emptyList(), emptyList(), "reported")
        val vm = CoverOptionsViewModel(api)
        vm.loadOptions("s-1")
        assertEquals("reported", vm.options?.absenceStatus)

        api.coverOptions = api.coverOptions!!.copy(absenceStatus = "confirmed")
        assertTrue(vm.confirmAbsence(absence.id, "s-1"))
        assertEquals("confirmed", api.absences.single().status)
        assertEquals("confirmed", vm.options?.absenceStatus)
    }
}
