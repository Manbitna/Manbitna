package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.local.decodeSyncRequest
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.attendance.sync.SyncScheduler
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.LocalDateTime

/**
 * 004 FR-026 to FR-030 against [FakeSchool], which refuses a change to a mark the phone does not name: no mark
 * the school holds is overwritten unseen, no mark on the phone disappears unsaid, and a register is final only
 * once the person has seen what was refused.
 */
class NoLostMarkTest {
    private var clock = Instant.parse("2026-11-01T07:00:00Z").toEpochMilli()
    private val store = InMemoryRegisterStore()
    private var ids = 0
    private val roster = listOf("p-1", "p-2", "p-3")
    private val school = FakeSchool(roster).apply { live = true }

    private fun engine() = SyncEngine(store, school, TEACHER_A, nowMs = { clock }, newId = { "id-${++ids}" })
    private fun viewModel() = RegisterViewModel(school, engine(), SyncScheduler.None, nowMs = { clock })
    private fun sentFrom(pupil: String) = school.arrivals.flatMap { it.ops }.filter { it.studentId == pupil }.map { it.fromMark }

    @Test
    fun aFillFromAnOldCopyNeverReplacesAMarkAndIsNotSubmittedUntilSeen() = runBlocking {
        val vm = viewModel()
        assertTrue(vm.open("s-1"))
        school.markElsewhere("p-1", "absent") // from the web, after the phone read the register
        school.offline = true
        vm.markRemainingPresent()
        vm.retrySend() // a draft is sealed and waits
        assertFalse(vm.submit())
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, vm.syncState)
        assertEquals(listOf(false, true), store.batches(TEACHER_A, "s-1").map { it.isSubmit })

        // The background job delivers it: the draft is refused one change, so the submission behind it is held.
        school.offline = false
        engine().flush("s-1")
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present", "p-3" to "present"), school.marks())
        assertEquals("in_progress", school.status)
        assertTrue("nothing is left behind on the phone", store.marks.isEmpty() && store.batches.isEmpty())

        // After a restart the person is still told, sees the school's mark, and a second send submits.
        val again = viewModel()
        assertTrue(again.open("s-1"))
        assertEquals(listOf("p-1"), again.conflicts.map { it.studentId })
        assertEquals("absent", again.marks["p-1"])
        assertTrue(again.submit())
        assertEquals("submitted", school.status)
        assertEquals("absent", school.marks()["p-1"])
        assertTrue(again.conflicts.isEmpty())
    }

    @Test
    fun aConflictInTheSubmissionItselfIsShownAndNotReportedAsSubmitted() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        school.markElsewhere("p-2", "late")
        vm.markRemainingPresent()
        assertFalse("a received draft is not a submission", vm.submit())
        assertEquals("late", vm.marks["p-2"])
        assertEquals(listOf("p-2"), vm.conflicts.map { it.studentId })
        assertTrue(vm.register!!.can.write)
        assertFalse("undo leaves the school's mark alone", "p-2" in vm.undoIds)
        assertTrue(vm.submit())
        assertEquals(mapOf("p-1" to "present", "p-2" to "late", "p-3" to "present"), school.marks())
    }

    @Test
    fun aConflictFoundByTheBackgroundJobStopsASubmitFromAScreenThatHasNotShownIt() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        school.markElsewhere("p-1", "absent")
        vm.markRemainingPresent()
        engine().flush("s-1") // the job, while the screen shows its own marks
        assertTrue(vm.conflicts.isEmpty())
        // Either the person sends before the screen has caught up, or the screen catches up by itself.
        val caughtUp = viewModel().apply { open("s-1") }
        assertEquals("absent", caughtUp.marks["p-1"])
        assertFalse(vm.submit())
        assertEquals("in_progress", school.status)
        assertEquals("absent", vm.marks["p-1"])
        assertEquals(listOf("p-1"), vm.conflicts.map { it.studentId })
        assertTrue(vm.submit())
    }

    @Test
    fun theOpenScreenFollowsWhatTheBackgroundJobDid() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        school.markElsewhere("p-1", "absent")
        vm.markRemainingPresent()
        engine().flush("s-1")
        vm.onAnswered()
        assertEquals("absent", vm.marks["p-1"])
        assertEquals(listOf("p-1"), vm.conflicts.map { it.studentId })

        school.status = "submitted" // sent by the office meanwhile
        vm.setMark("p-2", "late")
        engine().flush("s-1")
        vm.onAnswered()
        assertEquals("submitted", vm.register?.status)
        assertEquals("present", vm.marks["p-2"])
        assertEquals(listOf("p-2"), vm.proposedCorrections.map { it.studentId })
    }

    @Test
    fun changingYourOwnMarkTwiceNamesWhatTheSchoolHas() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        // Two taps before anything is sent: the school still has no mark.
        vm.setMark("p-1", "absent")
        vm.setMark("p-1", "late")
        assertTrue(vm.retrySend())
        // Then twice again, over an acknowledged mark.
        clock += 1_000
        vm.setMark("p-1", "absent")
        vm.setMark("p-1", "excused")
        assertTrue(vm.retrySend())
        assertEquals(listOf(null, "late"), sentFrom("p-1"))
        assertEquals("excused", school.marks()["p-1"])

        // Offline: a sealed batch waits, and the newer tap names that batch's mark.
        school.offline = true
        clock += 1_000
        vm.setMark("p-1", "present")
        vm.retrySend()
        clock += 1_000
        vm.setMark("p-1", "absent")
        school.offline = false
        assertTrue(vm.retrySend())
        assertEquals(listOf(null, "late", "excused", "present"), sentFrom("p-1").distinct())
        assertEquals("absent", school.marks()["p-1"])
        assertTrue("no false conflict", vm.conflicts.isEmpty())
    }

    @Test
    fun undoingAFillClearsOnlyWhatItSet() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        vm.markRemainingPresent()
        assertTrue(vm.retrySend())
        clock += 1_000
        vm.setMark("p-1", "absent") // changed since the fill
        school.markElsewhere("p-2", "late", at = "2026-11-01T08:30:00Z")
        vm.undoMarkRemaining()
        vm.retrySend()
        assertEquals("the later tap stays", "absent", school.marks()["p-1"])
        assertEquals("the office's mark stays", "late", school.marks()["p-2"])
        assertNull(school.marks()["p-3"])
        assertEquals("late", vm.marks["p-2"])
    }

    @Test
    fun aRequeuedSubmissionHandsWhatItReplacedToTheNewerTap() = runBlocking {
        school.markElsewhere("p-1", "late")
        val engine = engine()
        school.offline = true
        engine.recordMark("s-1", "p-1", "absent", shown = "late")
        engine.recordMarks("s-1", mapOf("p-2" to "present"))
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"))
        clock += 1_000
        engine.recordMark("s-1", "p-1", "excused", shown = "absent")
        // One tap sealed behind the submission (the draft of a failed send), one still waiting.
        engine.flush("s-1")
        clock += 1_000
        engine.recordMark("s-1", "p-1", "present", shown = "excused")

        school.offline = false
        val outcome = engine.flush("s-1") // p-3 is missing: the submission comes back
        assertEquals(listOf("p-3"), outcome.missing)
        engine.flush("s-1")
        assertEquals("present", school.marks()["p-1"])
        assertTrue("the school never had the refused mark", engine.state("s-1").conflicts.isEmpty())
        assertEquals("present", school.marks()["p-2"])
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty())
    }

    @Test
    fun aRefusedChangeOutlivesARestartAndTheListReload() = runBlocking {
        val engine = engine()
        engine.cacheView(school.getRegister("s-1"))
        school.markElsewhere("p-1", "absent")
        engine.recordMark("s-1", "p-1", "present")
        engine.flush("s-1")
        engine.cacheList(emptyList())
        engine.cacheView(school.getRegister("s-1"))
        assertEquals(listOf("p-1"), engine().state("s-1").conflicts.map { it.studentId })
        engine().recordMark("s-1", "p-1", "late", shown = "absent")
        assertTrue("marked again: dealt with", engine().state("s-1").conflicts.isEmpty())
        engine().flush("s-1")
        assertEquals("late", school.marks()["p-1"])
    }

    @Test
    fun anAnswerFromBeforeTheAcknowledgmentDoesNotReplaceTheCopy() = runBlocking {
        val engine = engine()
        val before = school.getRegister("s-1")
        engine.cacheView(before)
        engine.recordMark("s-1", "p-1", "absent")
        engine.flush("s-1")
        engine.cacheView(before) // the read was asked for first and answered last (FR-027)
        assertEquals("absent", engine.cachedView("s-1")!!.view.roster.first().mark)
    }

    // A register sent elsewhere (FR-030) -----------------------------------------------------------

    private fun sentByTheOffice(vararg marks: Pair<String, String>) {
        marks.forEach { (pupil, mark) -> school.markElsewhere(pupil, mark) }
        school.status = "submitted"
    }

    @Test
    fun equalMarksOfARegisterSentElsewhereLeaveThePhoneAndTheSignOutCount() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        sentByTheOffice("p-1" to "present", "p-2" to "present", "p-3" to "present")
        vm.markRemainingPresent()
        assertFalse(vm.retrySend() && vm.problem == null)
        assertEquals("register_submitted", vm.problem?.code)
        assertTrue(vm.proposedCorrections.isEmpty())
        assertEquals(SyncIndicatorState.SENT, vm.syncState)
        assertFalse(vm.staleUnsent)
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty())
        assertEquals(0, OfflineHousekeeping(store) { clock }.unsentMarks(TEACHER_A.accountKey))
    }

    @Test
    fun aDifferentMarkIsKeptAsTheOneProposalUntilDiscardedOrCorrected() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        sentByTheOffice("p-1" to "absent", "p-2" to "present", "p-3" to "present")
        vm.markRemainingPresent()
        vm.submit()
        assertEquals(listOf("p-1" to "present"), vm.proposedCorrections.map { it.studentId to it.proposedMark })
        assertEquals("absent", vm.marks["p-1"])
        assertEquals(SyncIndicatorState.SENT, vm.syncState)
        clock += SyncEngine.PURGE_TTL_MS + 1
        val state = engine().state("s-1")
        assertFalse("nothing to send again", state.retryable || state.hasStaleUnsent)
        val housekeeping = OfflineHousekeeping(store) { clock }
        assertEquals(1, housekeeping.unsentMarks(TEACHER_A.accountKey))
        assertEquals(1, housekeeping.differingMarks(TEACHER_A.accountKey))
        assertTrue(housekeeping.queued(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId)).isEmpty())

        // The school takes the correction: the mark no longer differs, so nothing is left.
        school.markElsewhere("p-1", "present")
        vm.open("s-1")
        assertTrue(vm.proposedCorrections.isEmpty() && store.marks.isEmpty() && store.batches.isEmpty())
    }

    @Test
    fun discardingTheDifferencesEmptiesTheStore() = runBlocking {
        val vm = viewModel()
        vm.open("s-1")
        sentByTheOffice("p-1" to "absent", "p-2" to "present", "p-3" to "present")
        vm.markRemainingPresent()
        vm.retrySend()
        vm.discardUnsent()
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty())
        assertTrue(vm.proposedCorrections.isEmpty())
        assertNull(vm.problem)
    }

    @Test
    fun withoutAnAnswerToCompareWithTheMarksWaitForTheNextConnection() = runBlocking {
        val engine = engine()
        engine.recordMark("s-1", "p-1", "present")
        engine.recordMark("s-1", "p-2", "late")
        sentByTheOffice("p-1" to "present", "p-2" to "present", "p-3" to "present")
        school.failRegisterReads = 1
        val first = engine.flush("s-1")
        assertTrue(first.retryable)
        assertEquals(SyncIndicatorState.SAVED_LOCAL, first.indicator)
        assertEquals(2, store.marks.size)
        assertEquals(BatchState.QUEUED, store.batches.values.single().state)

        val second = engine.flush("s-1")
        assertEquals(listOf("p-2" to "late"), second.proposedCorrections.map { it.studentId to it.proposedMark })
        assertEquals(1, store.marks.size)
    }

    // The list (FR-028) ----------------------------------------------------------------------------

    @Test
    fun aDeliveredRegisterLeavesTheToDoList() = runBlocking {
        school.myRegisters += com.manbitna.app.api.MyRegisterItemDto(
            registerView("s-1", pupils("p-1")).session, "session", "untouched", "2026-11-01T09:15:00Z", false, 3, true, "todo",
        )
        val now = LocalDateTime.parse("2026-11-01T10:00")
        val vm = viewModel()
        assertTrue(vm.loadMine(now))
        vm.open("s-1")
        school.offline = true
        vm.markRemainingPresent()
        vm.submit()
        vm.loadMine(now)
        assertEquals("said on the card while it waits", SyncIndicatorState.SUBMITTED_LOCAL, vm.localStates["s-1"])
        school.offline = false
        val seen = SyncEngine.answered.value
        engine().flush("s-1")
        assertTrue("Home reads the list again", SyncEngine.answered.value > seen)
        // Even from the copy on the phone, the register is no longer to do.
        assertEquals(listOf("sent"), engine().cachedList().map { it.listView })
    }

    @Test
    fun aSavedRowOfASessionThatHasStartedSinceIsToDo() {
        val item = com.manbitna.app.api.MyRegisterItemDto(
            registerView("s-1", pupils("p-1")).session, "session", "untouched", "2026-11-01T09:15:00Z", false, 1, true, "upcoming",
        )
        assertEquals("upcoming", item.at(LocalDateTime.parse("2026-11-01T07:59")).listView)
        assertEquals("todo", item.at(LocalDateTime.parse("2026-11-01T08:00")).listView)
        assertEquals("closed", item.copy(view = "closed", canWrite = false).at(LocalDateTime.parse("2026-11-09T08:00")).listView)
    }

    @Test
    fun theSealedBodyCarriesTheReplacedMarkAndOldBodiesStillRead() = runBlocking {
        val engine = engine()
        engine.recordMark("s-1", "p-1", "late", shown = "absent")
        val body = engine.sealCurrentBatch("s-1")!!.sealedBodyJson
        assertEquals("absent", decodeSyncRequest(body)!!.ops.single().fromMark)
        val old = """{"batchId":"b","ops":[{"opId":"o","studentId":"p-1","mark":"late","markedAt":"2026-11-01T07:00:00Z"}]}"""
        assertNull(decodeSyncRequest(old)!!.ops.single().fromMark)
    }

    @Test
    fun aSubstituteWithoutASavedCopyIsStillToldWhatWasRefused() = runBlocking {
        school.cover = true
        val vm = viewModel()
        vm.open("s-1")
        school.markElsewhere("p-1", "absent")
        vm.markRemainingPresent()
        assertFalse(vm.submit())
        assertEquals(listOf("p-1"), vm.conflicts.map { it.studentId })
        assertEquals("absent", vm.marks["p-1"])
        assertNull("no roster is kept", engine().cachedView("s-1"))
    }

    @Test
    fun anUnreachableProblemNeverLooksLikeARefusal() = runBlocking {
        val engine = engine()
        engine.recordMark("s-1", "p-1", "absent")
        school.nextProblem = ApiProblem(500, "internal", "")
        val outcome = engine.flush("s-1")
        assertTrue(outcome.retryable)
        assertEquals(1, store.marks.size)
    }
}
