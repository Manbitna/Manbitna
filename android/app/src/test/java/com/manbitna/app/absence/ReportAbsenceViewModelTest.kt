package com.manbitna.app.absence

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

/** Feature 004 US1 T047: validation, on-behalf late reason, overlap problem mapping. */
class ReportAbsenceViewModelTest {

    @Test
    fun validatesRangeAndOnBehalfLateReason() = runBlocking {
        val api = FakeAttendanceApi()
        val now = Instant.parse("2026-11-01T09:00:00Z")
        val vm = ReportAbsenceViewModel(api, nowProvider = { now })

        // Backwards range rejected locally.
        assertFalse(vm.submit(startsAt = "2026-11-01T11:00:00Z", endsAt = "2026-11-01T08:00:00Z"))
        assertEquals("validation_failed", vm.problem?.code)

        // On-behalf after start requires late reason.
        assertTrue(vm.needsLateReason(onBehalf = true, startsAtIso = "2026-11-01T07:30:00Z"))
        assertFalse(vm.submit(staffId = "st-amina", startsAt = "2026-11-01T07:30:00Z", endsAt = "2026-11-01T11:00:00Z"))
        assertEquals("late_reason_required", vm.problem?.code)

        // With late reason succeeds.
        assertTrue(
            vm.submit(
                staffId = "st-amina",
                startsAt = "2026-11-01T07:30:00Z",
                endsAt = "2026-11-01T11:00:00Z",
                lateReason = "أبلغت هاتفياً بعد بداية الحصة",
            )
        )
        assertNotNull(vm.created)
        assertTrue(vm.created!!.onBehalf)
    }

    @Test
    fun mapsServerOverlapProblem() = runBlocking {
        val api = FakeAttendanceApi()
        api.nextProblem = ApiProblem(409, "absence_overlaps", "توجد غيبة أخرى تتداخل")
        val vm = ReportAbsenceViewModel(api, nowProvider = { Instant.parse("2026-11-01T06:00:00Z") })

        assertFalse(vm.submit(startsAt = "2026-11-01T07:30:00Z", endsAt = "2026-11-01T11:00:00Z"))
        assertEquals("absence_overlaps", vm.problem?.code)
    }
}
