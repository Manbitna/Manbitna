package com.manbitna.app.absence

import com.manbitna.app.api.FakeAttendanceApi
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US1 T047: listing, confirming, withdrawing and amending absences. */
class AbsencesViewModelTest {

    @Test
    fun confirmsAmendsAndEnforcesReasons() = runBlocking {
        val api = FakeAttendanceApi()
        val created = api.reportAbsence(null, "2026-11-01T06:30:00Z", "2026-11-01T10:00:00Z", "ظرف عائلي", null)
        val vm = AbsencesViewModel(api)

        assertTrue(vm.loadList())
        assertEquals(1, vm.items.size)

        assertTrue(vm.confirm(created.id))
        assertEquals("confirmed", vm.detail?.status)

        // Short reason rejected locally.
        assertFalse(vm.amend(created.id, "2026-11-01T06:30:00Z", "2026-11-01T11:00:00Z", null, "لا"))
        assertEquals("reason_required", vm.problem?.code)

        assertTrue(vm.amend(created.id, "2026-11-01T06:30:00Z", "2026-11-01T11:00:00Z", "تمديد", "تحديث وقت العودة"))
        assertEquals(created.id, vm.detail?.replacesAbsenceId)
        assertEquals("confirmed", vm.detail?.status)
    }
}
