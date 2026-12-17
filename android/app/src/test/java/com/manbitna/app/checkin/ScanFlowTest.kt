package com.manbitna.app.checkin

import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.CheckInResultDto
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.ScanChoiceDto
import com.manbitna.app.api.ScanTargetDto
import java.io.IOException
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The M05 rows that matter on the phone: one, several, refusal, uncertain, revoked, and the late wording. */
class ScanFlowTest {
    private val choices = listOf(
        ScanChoiceDto("s1", "الفجر", "سلمى ناصر", "قاعة 1", "2026-12-15T16:00:00+01:00", "2026-12-15T17:30:00+01:00"),
        ScanChoiceDto("s2", "الإتقان", "خليل عادل", null, "2026-12-15T16:00:00+01:00", "2026-12-15T17:30:00+01:00"),
    )

    @Test fun oneEligibleRegisterIsMarkedAndNamed() = runBlocking {
        val api = FakeAttendanceApi()
        api.entranceResult = CheckInResultDto("accepted", "آدم منصور", ScanTargetDto("s1", "الفجر", null, "a", "b"))
        val vm = CheckInViewModel(api, null)
        vm.scanned("mbc1:fictional")
        assertEquals("آدم منصور", (vm.state as CheckInState.Answered).studentName)
        assertNull(api.entranceScans.single().third)
    }

    @Test fun severalRegistersPauseUntilOnePickedAndNewScanIdIsUsed() = runBlocking {
        val api = FakeAttendanceApi()
        api.entranceResult = CheckInResultDto("choose", null, choices = choices)
        val vm = CheckInViewModel(api, null)
        vm.scanned("mbc1:fictional")
        assertTrue(vm.state is CheckInState.Choose)
        assertFalse(vm.capturing)
        vm.scanned("mbc1:other")
        assertEquals("a paused scanner takes no second card", 1, api.entranceScans.size)
        api.entranceResult = CheckInResultDto("accepted", "آدم منصور")
        vm.choose(choices[1])
        assertEquals("s2", api.entranceScans.last().third)
        assertTrue(api.entranceScans[0].first != api.entranceScans[1].first)
    }

    @Test fun dismissingAChoiceSendsNothing() = runBlocking {
        val api = FakeAttendanceApi()
        api.entranceResult = CheckInResultDto("choose", null, choices = choices)
        val vm = CheckInViewModel(api, null)
        vm.scanned("mbc1:fictional")
        vm.dismiss()
        assertEquals(CheckInState.Ready, vm.state)
        assertEquals(1, api.entranceScans.size)
    }

    @Test fun staleChoiceShowsFreshChoicesOrAClosure() = runBlocking {
        val api = FakeAttendanceApi()
        api.entranceResult = CheckInResultDto("stale_choice", null, choices = choices.take(1))
        val vm = CheckInViewModel(api, null)
        vm.scanned("c")
        assertTrue((vm.state as CheckInState.Choose).stale)
        vm.dismiss()
        api.entranceResult = CheckInResultDto("stale_choice", null)
        vm.scanned("c")
        assertEquals(CheckInState.Answered("no_session", null), vm.state)
    }

    @Test fun lostAnswerIsReconciledWithTheSameScanId() = runBlocking {
        val sent = mutableListOf<String>()
        val flaky = object : AttendanceApi by FakeAttendanceApi() {
            override suspend fun entranceCheckIn(scanId: String, code: String, sessionId: String?): CheckInResultDto {
                sent += scanId
                if (sent.size == 1) throw IOException("lost")
                return CheckInResultDto("already_recorded", "آدم منصور")
            }
        }
        val vm = CheckInViewModel(flaky, null)
        vm.scanned("c")
        assertEquals(CheckInState.Uncertain, vm.state)
        vm.scanned("d")
        assertEquals("no second card until the first is settled", 1, sent.size)
        vm.reconcile()
        assertEquals(2, sent.size)
        assertEquals(sent[0], sent[1])
        assertEquals("already_recorded", (vm.state as CheckInState.Answered).outcome)
    }

    @Test fun aLostGrantStopsCaptureAndEmptiesTheRecentList() = runBlocking {
        val api = FakeAttendanceApi()
        api.entranceResult = CheckInResultDto("not_authorised")
        val vm = CheckInViewModel(api, null)
        vm.scanned("c")
        assertEquals(CheckInState.Revoked, vm.state)
        assertFalse(vm.capturing)
        assertTrue(vm.recent.isEmpty())
    }

    @Test fun lateWordingSaysNothingAboutAlertsBeforeTheDeadline() {
        val zone = ZoneId.of("Africa/Algiers")
        fun at(h: Int, m: Int) = ZonedDateTime.of(2026, 12, 15, h, m, 0, 0, zone)
        val until = "2026-12-15T16:30:00+01:00"
        assertEquals(LateScan(false, false), lateScan("2026-12-15", "16:00", until, at(15, 59), zone))
        assertEquals(LateScan(true, false), lateScan("2026-12-15", "16:00", until, at(16, 20), zone))
        assertEquals(LateScan(true, true), lateScan("2026-12-15", "16:00", until, at(18, 5), zone))
        assertEquals(LateScan(true, false), lateScan("2026-12-15", "16:00", null, at(18, 5), zone))
    }
}
