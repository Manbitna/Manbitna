package com.manbitna.app.absence

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US1 T047: validation, on-behalf late reason, overlap problem mapping. */
class ReportAbsenceViewModelTest {

    @Test
    fun asksForTheLateReasonOnlyWhenTheSchoolSaysASessionHasStarted() = runBlocking {
        val api = FakeAttendanceApi()
        val vm = ReportAbsenceViewModel(api)

        // Backwards range rejected locally.
        assertFalse(vm.submit(startsAt = "2026-11-01T11:00:00Z", endsAt = "2026-11-01T08:00:00Z"))
        assertEquals("validation_failed", vm.problem?.code)

        // FR-011: the whole of today is entered without a reason until the school refuses it.
        assertFalse(vm.lateReasonNeeded)
        api.nextProblem = ApiProblem(422, "late_reason_required", "أُدخل الغياب بعد بدايته")
        assertFalse(vm.submit(staffId = "st-amina", startsAt = "2026-11-01T00:00:00Z", endsAt = "2026-11-02T00:00:00Z"))
        assertTrue(vm.lateReasonNeeded)
        assertFalse("still no reason", vm.submit(staffId = "st-amina", startsAt = "2026-11-01T00:00:00Z", endsAt = "2026-11-02T00:00:00Z"))
        assertEquals("late_reason_required", vm.problem?.code)

        assertTrue(
            vm.submit(
                staffId = "st-amina", startsAt = "2026-11-01T00:00:00Z", endsAt = "2026-11-02T00:00:00Z",
                lateReason = "أبلغت هاتفياً بعد بداية الحصة",
            )
        )
        assertTrue(vm.created!!.onBehalf)
    }

    /** 004 FR-043: a teacher changes a report nobody confirmed, in place. */
    @Test
    fun changesAReportInsteadOfAddingOne() = runBlocking {
        val api = FakeAttendanceApi()
        val report = api.reportAbsence(null, "2026-11-01T06:30:00Z", "2026-11-01T10:00:00Z")
        val vm = ReportAbsenceViewModel(api)

        assertTrue(vm.submit(startsAt = "2026-11-01T06:30:00Z", endsAt = "2026-11-01T11:00:00Z", absenceId = report.id))
        assertEquals("2026-11-01T11:00:00Z", api.absences.single().endsAt)
    }

    @Test
    fun mapsServerOverlapProblem() = runBlocking {
        val api = FakeAttendanceApi()
        api.nextProblem = ApiProblem(409, "absence_overlaps", "توجد غيبة أخرى تتداخل")
        val vm = ReportAbsenceViewModel(api)

        assertFalse(vm.submit(startsAt = "2026-11-01T07:30:00Z", endsAt = "2026-11-01T11:00:00Z"))
        assertEquals("absence_overlaps", vm.problem?.code)
    }
}
