package com.manbitna.app.checkin

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.TransportFailure
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class CheckInViewModelTest {
    private class MemoryStore : ScanStore {
        val scans = mutableListOf<PendingScan>()
        private val answers = mutableMapOf<String, String>()
        override fun pending() = scans.toList()
        override fun add(scan: PendingScan) { scans += scan }
        override fun remove(scanId: String) { scans.removeAll { it.scanId == scanId } }
        override fun saveAnswer(membershipId: String, outcome: String?) {
            if (outcome == null) answers.remove(membershipId) else answers[membershipId] = outcome
        }
        override fun answer(membershipId: String) = answers[membershipId]
        override var offsetMs = 0L
    }

    private val now = Instant.parse("2026-12-10T08:00:00Z").toEpochMilli()

    @Test
    fun anOfflineScanKeepsItsTimeAndIsSentLater() = runBlocking {
        val api = FakeAttendanceApi()
        val store = MemoryStore()
        var scheduled = 0
        val vm = CheckInViewModel(api, store, "m-1", onQueued = { scheduled++ }, nowMs = { now }, serverOffsetMs = { 90_000 })

        api.nextProblem = TransportFailure.Offline.problem()
        vm.scanned("MB1.P.x.y")
        assertEquals(CheckInState.Queued, vm.state)
        assertEquals(1, scheduled)
        assertEquals("stamped on the school's clock", "2026-12-10T08:01:30Z", store.scans.single().scannedAt)

        api.nextProblem = null
        vm.open()
        assertEquals(CheckInState.Answered("accepted", "الأولى أ"), vm.state)
        assertEquals("2026-12-10T08:01:30Z", api.scans.single().third)
        assertTrue(store.scans.isEmpty())
    }

    @Test
    fun aRefusedRequestIsNotSentAgain() = runBlocking {
        val api = FakeAttendanceApi()
        val store = MemoryStore()
        api.nextProblem = ApiProblem(422, "scan_id_reused", "")
        val vm = CheckInViewModel(api, store, "m-1", nowMs = { now }, serverOffsetMs = { null })
        vm.scanned("MB1.P.x.y")
        assertTrue(vm.state is CheckInState.Failed)
        assertTrue(store.scans.isEmpty())
    }
}
