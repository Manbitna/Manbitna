package com.manbitna.app.attendance

import com.manbitna.api.Me
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.SyncDecision
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncEnvironment
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.attendance.sync.SyncScheduler
import com.manbitna.app.attendance.sync.SyncTarget
import com.manbitna.app.attendance.sync.sendQueuedAsOwner
import com.manbitna.app.auth.OfflineScope
import com.manbitna.app.auth.VerifiedIdentity
import com.manbitna.app.auth.sampleMembership
import com.manbitna.app.auth.tokenFingerprint
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

/**
 * 015 FR-024/FR-025/FR-031 against a server-like school ([FakeSchool]): every tap reaches the
 * school as a draft under its original op id, including taps stored before a restart; drafts and
 * the submission keep their order; a lost answer is replayed, not applied twice; an incomplete
 * submission keeps every mark; and only the school's acceptance is final.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class DraftDeliveryTest {
    private var clock = Instant.parse("2026-11-01T07:00:00Z").toEpochMilli()
    private val store = InMemoryRegisterStore()
    private var ids = 0
    private fun engine(school: FakeSchool, scope: OfflineScope = TEACHER_A) =
        SyncEngine(store, school, scope, nowMs = { clock }, newId = { "id-${++ids}" })

    private fun tick() {
        clock += 1_000
    }

    @Test
    fun aTapReachesTheSchoolAsADraftWithItsOwnOpIdAndIsNotFinal() = runBlocking {
        val school = FakeSchool(listOf("p-1", "p-2"))
        val engine = engine(school)
        engine.cacheView(registerView("s-1", pupils("p-1", "p-2")))
        engine.recordMark("s-1", "p-1", "absent")
        val opId = store.marks.values.single().opId

        val outcome = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, outcome.indicator)
        assertEquals("in_progress", outcome.schoolStatus)
        assertNotNull(outcome.receivedAt)
        assertEquals(listOf(opId), school.appliedOps)
        assertEquals(mapOf("p-1" to "absent"), school.marks())
        assertEquals("a draft, not the final register", "in_progress", school.status)

        // After a restart the phone still knows the school received a draft, not a final register.
        val restarted = engine(school).state("s-1")
        assertEquals(SyncIndicatorState.SENT, restarted.indicator)
        assertEquals("in_progress", restarted.schoolStatus)
        assertEquals(outcome.receivedAt, restarted.receivedAt)
    }

    @Test
    fun tapsStoredBeforeARestartAreFoundAndSentByTheirOwner() = runBlocking {
        val school = FakeSchool(listOf("p-1", "p-2"))
        engine(school).recordMark("s-1", "p-1", "late")
        tick()
        engine(school).recordMark("s-1", "p-2", "present")
        val opIds = store.marks.values.map { it.opId }.toSet()

        // The app was killed; it starts again and the school verifies the same account.
        val verified = OfflineHousekeeping(store) { clock }.onVerified(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId))
        assertEquals(listOf(TEACHER_A.membershipId to "s-1"), verified.toSend)

        val identity = VerifiedIdentity(
            tokenFingerprint = tokenFingerprint("tok-a"),
            accountKey = TEACHER_A.accountKey,
            me = Me(email = "fictional@example.test", memberships = listOf(sampleMembership(TEACHER_A.membershipId, "teacher"))),
            verifiedAtMs = clock,
        )
        val decision = sendQueuedAsOwner(SyncEnvironment("tok-a", identity), SyncTarget(TEACHER_A, "s-1")) { scope, _ -> engine(school, scope) }
        assertEquals(SyncDecision.Done, decision)
        assertEquals(mapOf("p-1" to "late", "p-2" to "present"), school.marks())
        assertEquals("op ids unchanged from the taps", opIds, school.appliedOps.toSet())
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty())
    }

    @Test
    fun draftsAndTheSubmissionArriveInOrderAndOnlyTheAcceptanceIsFinal() = runBlocking {
        val school = FakeSchool(listOf("p-1", "p-2"))
        val engine = engine(school)
        school.offline = true
        engine.recordMark("s-1", "p-1", "absent")
        assertEquals(SyncIndicatorState.SAVED_LOCAL, engine.flush("s-1").indicator)
        tick()
        engine.recordMark("s-1", "p-2", "present")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"), baseRevision = 0)
        val pending = engine.state("s-1")
        assertEquals(SyncIndicatorState.SUBMITTED_LOCAL, pending.indicator)
        assertFalse(pending.schoolStatus == "submitted")

        school.offline = false
        val done = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, done.indicator)
        assertEquals("submitted", done.schoolStatus)
        val delivered = school.arrivals.filter { it.ops.isNotEmpty() || it.submit != null }
        assertEquals("the draft first, then the submission", listOf(false, true), delivered.map { it.submit != null })
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), school.marks())
        assertEquals("submitted", school.status)
    }

    @Test
    fun batchesSealedInTheSameMillisecondKeepTheirOrder() = runBlocking {
        val school = FakeSchool(listOf("p-1"))
        val engine = engine(school)
        engine.recordMark("s-1", "p-1", "absent")
        val first = engine.sealCurrentBatch("s-1")!!
        engine.recordMark("s-1", "p-1", "late")
        val second = engine.sealCurrentBatch("s-1")!!
        val submit = engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1"))!!
        assertTrue(first.createdAtMs < second.createdAtMs && second.createdAtMs < submit.createdAtMs)
        assertEquals(listOf(first.batchId, second.batchId, submit.batchId), store.batches(TEACHER_A, "s-1").map { it.batchId })
    }

    @Test
    fun aLostAnswerIsReplayedWithTheSameBatchAndNotAppliedTwice() = runBlocking {
        val school = FakeSchool(listOf("p-1"))
        val engine = engine(school)
        engine.recordMark("s-1", "p-1", "absent")
        school.loseNextResponse = true
        val lost = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SAVED_LOCAL, lost.indicator)
        assertTrue(lost.retryable)
        assertEquals(1, school.appliedOps.size)

        val again = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, again.indicator)
        assertEquals("the replay carried the same batch", 1, school.arrivals.map { it.batchId }.distinct().size)
        assertEquals("applied once", 1, school.appliedOps.size)
    }

    @Test
    fun anIncompleteSubmissionDeliversItsMarksAsADraftAndCompletesLater() = runBlocking {
        val school = FakeSchool(listOf("p-1", "p-2"))
        val engine = engine(school)
        engine.cacheView(registerView("s-1", pupils("p-1", "p-2")))
        engine.recordMark("s-1", "p-1", "absent")
        engine.recordMark("s-1", "p-2", "present")
        val opIds = store.marks.values.map { it.opId }.toSet()
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"), baseRevision = 0)
        school.roster += "p-3" // enrolled at the school while the phone was offline

        val refused = engine.flush("s-1")
        assertEquals(listOf("p-3"), refused.missing)
        assertEquals("the marks reached the school as a draft", mapOf("p-1" to "absent", "p-2" to "present"), school.marks())
        assertEquals("with their own op ids", opIds, school.appliedOps.toSet())
        assertEquals("in_progress", school.status)
        assertEquals(listOf("p-1", "p-2", "p-3"), engine.cachedView("s-1")!!.view.roster.map { it.studentId })

        tick()
        engine.recordMark("s-1", "p-3", "late")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2", "p-3"), baseRevision = 1)
        assertEquals("submitted", engine.flush("s-1").schoolStatus)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present", "p-3" to "late"), school.marks())
        assertEquals("no op applied twice", school.appliedOps.size, school.appliedOps.toSet().size)
        assertEquals(3, school.appliedOps.size)
    }

    @Test
    fun anExpiredSignInHoldsLaterBatchesSoTheOrderIsKept() = runBlocking {
        val school = FakeSchool(listOf("p-1"))
        val engine = engine(school)
        engine.recordMark("s-1", "p-1", "absent")
        school.nextProblem = com.manbitna.app.api.ApiProblem(401, "unauthenticated", "")
        assertEquals(SyncIndicatorState.NEEDS_SIGN_IN, engine.flush("s-1").indicator)
        tick()
        engine.recordMark("s-1", "p-1", "late")
        engine.flush("s-1")
        assertTrue("nothing reached the school out of order", school.arrivals.isEmpty())
        assertEquals(listOf(BatchState.NEEDS_SIGN_IN, BatchState.QUEUED), store.batches(TEACHER_A, "s-1").map { it.state })

        OfflineHousekeeping(store) { clock }.onVerified(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId))
        assertEquals(SyncIndicatorState.SENT, engine.flush("s-1").indicator)
        assertEquals(mapOf("p-1" to "late"), school.marks())
    }

    @Test
    fun theOpenRegisterSendsTapsAsADraftAndOnlyTheSchoolMakesItFinal() = runTest {
        val school = FakeSchool(listOf("p-1", "p-2"))
        school.registers["s-1"] = registerView("s-1", pupils("p-1", "p-2"))
        val woken = mutableListOf<Boolean>()
        val vm = RegisterViewModel(
            api = school,
            syncEngine = engine(school),
            scheduler = object : SyncScheduler {
                override fun enqueue(scope: OfflineScope, sessionId: String, expedited: Boolean) { woken += expedited }
            },
            nowMs = { clock },
            deliveryScope = this,
            draftDelayMs = 2_000,
        )
        vm.open("s-1")
        vm.setMark("p-1", "absent")
        assertEquals("a background send is scheduled for the tap", listOf(false), woken)
        assertEquals(SyncIndicatorState.SAVED_LOCAL, vm.syncState)
        assertTrue(school.arrivals.isEmpty())

        advanceTimeBy(2_001)
        runCurrent()
        assertEquals(mapOf("p-1" to "absent"), school.marks())
        assertTrue(vm.draftReceived)
        assertFalse(vm.finalAccepted)
        assertFalse("still open on the phone", vm.register?.status == "submitted")
        assertTrue(vm.register!!.can.write)

        vm.markRemainingPresent()
        advanceTimeBy(2_001)
        runCurrent()
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), school.marks())

        assertTrue(vm.submit())
        assertTrue(vm.finalAccepted)
        assertFalse(vm.draftReceived)
        assertEquals("submitted", vm.register?.status)
        assertFalse(vm.register!!.can.write)
    }
}
