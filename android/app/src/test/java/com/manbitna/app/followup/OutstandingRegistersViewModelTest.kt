package com.manbitna.app.followup

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.OutstandingPageDto
import com.manbitna.app.api.OutstandingTotalsDto
import com.manbitna.app.api.StaffRef
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Feature 004 US4 T113: outstanding registers listing, totals and rate-limited remind. */
class OutstandingRegistersViewModelTest {
    @Test
    fun loadsOutstandingAndHandlesRateLimitedRemind() = runBlocking {
        val api = FakeAttendanceApi()
        val sess = AttendanceSessionRef("s-1", GroupRef("g-1", "الثالثة أ"), "2026-11-01", "10:00", "11:00")
        api.outstandingPage = OutstandingPageDto(
            items = listOf(OutstandingItemDto(sess, "day", "untouched", "2026-11-01T09:00:00Z", true, StaffRef("st-1", "أمينة"), false)),
            totals = OutstandingTotalsDto(expected = 5, submittedOnTime = 4),
        )
        val vm = OutstandingRegistersViewModel(api)
        assertTrue(vm.load())
        assertEquals(1, vm.items.size)
        assertEquals(5, vm.totals.expected)
        assertTrue(vm.remind("s-1"))

        api.nextProblem = ApiProblem(429, "rate_limited", "أُرسل تذكير قبل قليل")
        assertFalse(vm.remind("s-1"))
        assertEquals("rate_limited", vm.problem?.code)
    }
}
