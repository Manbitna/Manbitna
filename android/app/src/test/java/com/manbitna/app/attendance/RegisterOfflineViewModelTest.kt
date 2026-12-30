package com.manbitna.app.attendance

import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.attendance.sync.SyncScheduler
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDateTime

/**
 * 015 FR-030, FR-031, FR-038: marks live in the scoped store, not in the screen. A new view model
 * over the same store (rotation, process death) shows them again; without a connection the saved
 * copy opens; an offline submission stays "submitted from this phone" until the school answers.
 */
class RegisterOfflineViewModelTest {
    private val clock = 1_800_000_000_000L
    private val store = InMemoryRegisterStore()
    private val api = FakeAttendanceApi()
    private val scheduled = mutableListOf<Pair<String, Boolean>>()
    private val scheduler = object : SyncScheduler {
        override fun enqueue(scope: OfflineScope, sessionId: String, expedited: Boolean) {
            scheduled += sessionId to expedited
        }
    }

    private fun viewModel(scope: OfflineScope = TEACHER_A) =
        RegisterViewModel(api, SyncEngine(store, api, scope, nowMs = { clock }), scheduler, nowMs = { clock })

    @Test
    fun marksSurviveANewViewModelAndAreMergedIntoTheSchoolsRegister() = runBlocking {
        api.registers["s-1"] = registerView("s-1", pupils("p-1", "p-2", "p-3"))
        val first = viewModel()
        assertTrue(first.open("s-1"))
        first.setMark("p-1", "absent")
        first.setMark("p-2", "late")

        // Recreated (rotation or restart): the school still has no marks, the phone has two.
        val second = viewModel()
        assertTrue(second.open("s-1"))
        assertEquals(mapOf("p-1" to "absent", "p-2" to "late", "p-3" to null), second.marks)
        assertEquals(SyncIndicatorState.SAVED_LOCAL, second.syncState)
        assertNull("online copy", second.savedCopyAtMs)
    }

    @Test
    fun withoutAConnectionTheSavedCopyOpensWithThePhonesMarks() = runBlocking {
        api.registers["s-1"] = registerView("s-1", pupils("p-1", "p-2"))
        val online = viewModel()
        assertTrue(online.open("s-1"))
        online.setMark("p-1", "present")

        api.nextProblem = TransportFailure.Offline.problem()
        val offline = viewModel()
        assertTrue(offline.open("s-1"))
        assertEquals(clock, offline.savedCopyAtMs)
        assertNull("no error while the saved copy is shown", offline.problem)
        assertEquals("present", offline.marks["p-1"])
        offline.setMark("p-2", "absent")
        assertEquals(mapOf("p-1" to "present", "p-2" to "absent"), SyncEngine(store, api, TEACHER_A).pendingMarks("s-1"))
    }

    @Test
    fun withNothingSavedTheOfflineProblemAsksForARetry() = runBlocking {
        api.nextProblem = TransportFailure.Offline.problem()
        val vm = viewModel()
        assertFalse(vm.open("s-9"))
        assertEquals("network_unavailable", vm.problem?.code)
        assertNull(vm.register)
    }

    @Test
    fun anotherAccountNeverSeesTheSavedCopyOrTheMarks() = runBlocking {
        api.registers["s-1"] = registerView("s-1", pupils("p-1"))
        val a = viewModel(TEACHER_A)
        a.open("s-1")
        a.setMark("p-1", "absent")

        api.nextProblem = TransportFailure.Offline.problem()
        val b = viewModel(TEACHER_B)
        assertFalse(b.open("s-1"))
        assertNull(b.register)
        assertTrue(b.marks.isEmpty())
    }

    @Test
    fun anOfflineSubmissionStaysSubmittedFromThisPhoneUntilTheSchoolAnswers() = runBlocking {
        api.registers["s-1"] = registerView("s-1", pupils("p-1", "p-2"))
        val vm = viewModel()
        vm.open("s-1")
        vm.setMark("p-1", "absent")
        vm.setMark("p-2", "present")
        api.nextProblem = TransportFailure.Offline.problem()
        assertFalse(vm.submit())
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, vm.syncState)
        assertEquals("each tap schedules a background send; the submission sends now",
            listOf("s-1" to false, "s-1" to false, "s-1" to true), scheduled)

        // After a restart, still offline: the saved copy says what the phone did.
        api.nextProblem = TransportFailure.Offline.problem()
        val restarted = viewModel()
        assertTrue(restarted.open("s-1"))
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, restarted.syncState)
        assertEquals("absent", restarted.marks["p-1"])

        val received = mutableListOf<SyncRequestDto>()
        api.syncHandler = { sid, req ->
            received += req
            SyncResultDto(RegisterSummaryDto(sid, "submitted", 2, "2026-11-01T08:20:00Z"), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
        assertTrue(restarted.retrySend())
        assertEquals(SyncIndicatorState.SENT, restarted.syncState)
        assertEquals("2026-11-01T08:20:00Z", restarted.lastReceivedAt)
        assertEquals(listOf("p-1", "p-2"), received.single().ops.map { it.studentId }.sorted())
        assertNotNull(received.single().submit)
    }

    @Test
    fun anExpiredSignInIsReportedToTheAppAndKeepsTheMarks() = runBlocking {
        api.registers["s-1"] = registerView("s-1", pupils("p-1"))
        var expired = 0
        val vm = RegisterViewModel(api, SyncEngine(store, api, TEACHER_A, nowMs = { clock }), scheduler, nowMs = { clock }) { expired++ }
        vm.open("s-1")
        vm.setMark("p-1", "absent")
        api.nextProblem = com.manbitna.app.api.ApiProblem(401, "unauthenticated", "")
        assertFalse(vm.submit())
        assertEquals(SyncIndicatorState.NEEDS_SIGN_IN, vm.syncState)
        assertEquals(401, vm.problem?.status)
        assertEquals(1, expired)
        assertEquals("absent", SyncEngine(store, api, TEACHER_A).pendingMarks("s-1")["p-1"])
    }

    @Test
    fun theListFallsBackToTheSavedCopyAndShowsLocalStates() = runBlocking {
        val item = MyRegisterItemDto(registerView("s-1", pupils("p-1")).session, "session", "untouched", "2026-11-01T09:15:00Z", false, 1, true)
        api.myRegisters += item
        api.registers["s-1"] = registerView("s-1", pupils("p-1"))
        val vm = viewModel()
        assertTrue(vm.loadMine(LocalDateTime.parse("2026-11-01T10:00")))
        assertFalse(vm.listFromSavedCopy)
        vm.open("s-1")
        vm.setMark("p-1", "late")

        api.nextProblem = TransportFailure.Timeout.problem()
        val offline = viewModel()
        assertTrue(offline.loadMine(LocalDateTime.parse("2026-11-01T10:00")))
        assertTrue(offline.listFromSavedCopy)
        assertEquals(listOf("s-1"), offline.myRegisters.map { it.session.id })
        assertEquals(SyncIndicatorState.SAVED_LOCAL, offline.localStates["s-1"])

        // The roster was prefetched with the list: it opens offline too.
        api.nextProblem = TransportFailure.Offline.problem()
        assertTrue(viewModel().open("s-1"))
    }
}
