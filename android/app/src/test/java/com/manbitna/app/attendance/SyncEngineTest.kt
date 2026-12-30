package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceSessionRef
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.MarkLabelsDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.RegisterCanDto
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.TeacherOfRecordDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.attendance.sync.OfflineHousekeeping
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

internal val TEACHER_A = OfflineScope("acct-a", "school-sidr", "m-a-teacher", "teacher")
internal val TEACHER_B = OfflineScope("acct-b", "school-sidr", "m-b-teacher", "teacher")

/** A fictional register view for tests; `windowEndsAt` bounds offline use. */
internal fun registerView(
    sessionId: String,
    roster: List<RosterEntryDto>,
    status: String = "in_progress",
    revision: Int = 1,
    canWrite: Boolean = true,
    windowEndsAt: String = "2030-01-01T00:00:00Z",
) = RegisterViewDto(
    session = AttendanceSessionRef(sessionId, GroupRef("g-1", "الأولى أ"), "2026-11-01", "08:00", "09:00"),
    scope = "session",
    status = status,
    revision = revision,
    dueAt = "2026-11-01T09:15:00Z",
    overdue = false,
    teacherOfRecord = TeacherOfRecordDto("st-a", "أمينة", "regular"),
    labels = MarkLabelsDto("حاضر", "غائب", "متأخر", "بعذر"),
    roster = roster,
    correctionWindowEndsAt = windowEndsAt,
    can = RegisterCanDto(write = canWrite, submit = canWrite, correct = false, release = false, submitLate = false),
    serverTime = "2026-11-01T08:05:00Z",
)

internal fun pupils(vararg ids: String) = ids.map { RosterEntryDto(it, "تلميذ $it", null) }

/**
 * 004 US3 T090 sealed batches, kept current by 015 FR-025/FR-031: replay with the same id,
 * conflicts, an incomplete submission that loses nothing, expired sign-in, refused access,
 * a register submitted elsewhere and repeated transport failures.
 */
class SyncEngineTest {
    private var clock = 1_800_000_000_000L
    private val store = InMemoryRegisterStore()
    private val api = FakeAttendanceApi()
    private var ids = 0
    private fun engine(scope: OfflineScope = TEACHER_A) = SyncEngine(store, api, scope, nowMs = { clock }, newId = { "id-${++ids}" })

    @Test
    fun sealedBatchReplaysWithSameBatchIdAndAdoptsConflicts() = runBlocking {
        val sent = mutableListOf<SyncRequestDto>()
        var failFirst = true
        api.syncHandler = { sid, req ->
            sent += req
            if (failFirst) {
                failFirst = false
                throw IOException("network dropped after the school stored the batch")
            }
            SyncResultDto(
                register = RegisterSummaryDto(sid, "in_progress", 2),
                applied = emptyList(),
                conflicts = listOf(SyncConflictDto("p-1", "absent", "الإدارة", "2026-11-01T08:10:00Z")),
                receivedAt = "2026-11-01T08:12:00Z",
                replayed = true,
            )
        }
        val engine = engine()
        engine.cacheView(registerView("s-1", pupils("p-1")))
        engine.recordMark("s-1", "p-1", "present")
        val sealed = engine.sealCurrentBatch("s-1")!!

        val first = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SAVED_LOCAL, first.indicator)
        assertTrue(first.retryable)
        assertEquals("present", engine.pendingMarks("s-1")["p-1"])

        val second = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, second.indicator)
        assertEquals(listOf(sealed.batchId, sealed.batchId), sent.map { it.batchId })
        assertEquals("the retry carries the sealed body unchanged", sent[0], sent[1])
        assertTrue(engine.pendingMarks("s-1").isEmpty())
        assertEquals("absent", engine.cachedView("s-1")!!.view.roster.single().mark)
        assertTrue(store.batches.isEmpty() && store.marks.isEmpty())
    }

    @Test
    fun incompleteSubmissionKeepsEveryMarkAndNamesTheMissingPupil() = runBlocking {
        val accepted = mutableListOf<SyncRequestDto>()
        api.syncHandler = { sid, req ->
            val ids = req.ops.map { it.studentId }.toSet()
            if (req.submit != null && "p-3" !in ids) {
                throw ProblemException(
                    ApiProblem(
                        422, "roster_incomplete", "",
                        missing = listOf("p-3"),
                        roster = pupils("p-1", "p-2", "p-3"),
                    ),
                )
            }
            accepted += req
            val status = if (req.submit != null) "submitted" else "in_progress"
            SyncResultDto(RegisterSummaryDto(sid, status, 3, "2026-11-01T08:20:00Z"), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
        val engine = engine()
        engine.cacheView(registerView("s-1", pupils("p-1", "p-2")))
        engine.recordMark("s-1", "p-1", "absent")
        engine.recordMark("s-1", "p-2", "present")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2"), baseRevision = 1)

        val refused = engine.flush("s-1")
        assertEquals(listOf("p-3"), refused.missing)
        assertFalse("the register is not submitted", refused.schoolStatus == "submitted")
        // Nothing was lost: the refused submission's marks went out again as a draft, same op ids.
        val draft = accepted.single()
        assertNull(draft.submit)
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present"), draft.ops.associate { it.studentId to it.mark })
        assertTrue("the refused batch is gone", store.batches.isEmpty())
        assertEquals(listOf("p-1", "p-2", "p-3"), engine.cachedView("s-1")!!.view.roster.map { it.studentId })

        engine.recordMark("s-1", "p-3", "late")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1", "p-2", "p-3"), baseRevision = 1)
        val done = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, done.indicator)
        val delivered = accepted.flatMap { it.ops }
        assertEquals("each mark reaches the school exactly once", listOf("p-1", "p-2", "p-3"), delivered.map { it.studentId }.sorted())
        assertEquals(mapOf("p-1" to "absent", "p-2" to "present", "p-3" to "late"), delivered.associate { it.studentId to it.mark })
        assertTrue(store.marks.isEmpty())
        assertEquals("submitted", engine.cachedView("s-1")!!.view.status)
    }

    @Test
    fun expiredSignInKeepsTheQueueUntilTheSameAccountIsVerifiedAgain() = runBlocking {
        val engine = engine()
        engine.recordMark("s-2", "p-1", "late")
        engine.sealCurrentBatch("s-2", submitRosterIds = listOf("p-1"))
        api.nextProblem = ApiProblem(401, "unauthenticated", "")
        assertEquals(SyncIndicatorState.NEEDS_SIGN_IN, engine.flush("s-2").indicator)

        var calls = 0
        api.syncHandler = { sid, req -> calls++; SyncResultDto(RegisterSummaryDto(sid, "submitted", 2), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:30:00Z") }
        assertEquals("held back until sign-in", SyncIndicatorState.NEEDS_SIGN_IN, engine.flush("s-2").indicator)
        assertEquals(0, calls)
        assertEquals("late", engine.pendingMarks("s-2")["p-1"])

        // Another account verified on this phone does not release the batch.
        OfflineHousekeeping(store) { clock }.onVerified(TEACHER_B.accountKey, setOf(TEACHER_B.membershipId))
        assertEquals(SyncIndicatorState.NEEDS_SIGN_IN, engine.state("s-2").indicator)

        val verified = OfflineHousekeeping(store) { clock }.onVerified(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId))
        assertEquals(listOf(TEACHER_A.membershipId to "s-2"), verified.toSend)
        assertEquals(SyncIndicatorState.SENT, engine.flush("s-2").indicator)
        assertEquals(1, calls)
    }

    @Test
    fun refusedAccessHidesTheRosterAndKeepsMarksUntilTheOwnerDiscardsThem() = runBlocking {
        val engine = engine()
        engine.cacheView(registerView("s-3", pupils("p-1", "p-2")))
        engine.recordMark("s-3", "p-1", "absent")
        engine.sealCurrentBatch("s-3", submitRosterIds = null)
        engine.recordMark("s-3", "p-2", "present")
        engine.sealCurrentBatch("s-3")
        api.nextProblem = ApiProblem(403, "cover_access_ended", "")

        val outcome = engine.flush("s-3")
        assertEquals(SyncIndicatorState.NEEDS_DISCARD_CONFIRM, outcome.indicator)
        assertEquals("cover_access_ended", outcome.problemCode)
        assertNull("no roster is shown after a refusal", engine.cachedView("s-3"))
        assertTrue(store.batches.values.all { it.state == BatchState.BLOCKED })
        assertEquals(2, outcome.unsentMarks)
        assertTrue("blocked marks are not merged into a register", engine.pendingMarks("s-3").isEmpty())

        engine.discardConfirmed("s-3")
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty() && store.registers.isEmpty())
    }

    @Test
    fun registerSubmittedElsewhereKeepsThePhoneMarksAsProposalsAcrossRestart() = runBlocking {
        engine().cacheView(registerView("s-4", pupils("p-1")))
        engine().recordMark("s-4", "p-1", "excused")
        engine().sealCurrentBatch("s-4", submitRosterIds = listOf("p-1"))
        api.nextProblem = ApiProblem(409, "register_submitted", "")
        api.registers["s-4"] = registerView("s-4", listOf(RosterEntryDto("p-1", "تلميذ p-1", "absent")), status = "submitted", revision = 2, canWrite = false)
        val outcome = engine().flush("s-4")
        // FR-030: nothing failed that trying again could fix.
        assertEquals(SyncIndicatorState.SENT, outcome.indicator)
        assertFalse(outcome.retryable)
        assertEquals("p-1", outcome.proposedCorrections.single().studentId)

        // A new engine over the same store (an app restart) still knows the proposals.
        val restarted = engine().state("s-4")
        assertEquals("excused", restarted.proposedCorrections.single().proposedMark)
        assertEquals("submitted", engine().cachedView("s-4")!!.view.status)
        assertFalse(engine().cachedView("s-4")!!.view.can.write)
    }

    @Test
    fun repeatedTransportFailuresKeepTheBatchAndAskForARetry() = runBlocking {
        val engine = engine()
        engine.recordMark("s-5", "p-1", "present")
        val sealed = engine.sealCurrentBatch("s-5", submitRosterIds = listOf("p-1"))!!
        repeat(3) {
            api.nextProblem = TransportFailure.Timeout.problem()
            engine.flush("s-5")
        }
        val state = engine.state("s-5")
        assertEquals(SyncIndicatorState.FAILED, state.indicator)
        assertTrue("still sent again later", state.retryable)
        assertEquals(sealed.sealedBodyJson, store.batches.getValue(sealed.batchId).sealedBodyJson)
        assertEquals(3, store.batches.getValue(sealed.batchId).attempts)
    }

    @Test
    fun anEngineOnlySeesItsOwnScope() = runBlocking {
        val a = engine(TEACHER_A)
        val b = engine(TEACHER_B)
        a.cacheView(registerView("s-6", pupils("p-1")))
        a.recordMark("s-6", "p-1", "absent")
        a.sealCurrentBatch("s-6")
        assertNull(b.cachedView("s-6"))
        assertTrue(b.pendingMarks("s-6").isEmpty())
        assertEquals(SyncIndicatorState.SENT, b.flush("s-6").indicator)
        assertNotNull(a.cachedView("s-6"))
        assertEquals("nothing was sent through B's client", 1, store.batches.size)
    }

    @Test
    fun offlineCopyIsNotShownAfterItsLimit() = runBlocking {
        val engine = engine()
        engine.cacheView(registerView("s-7", pupils("p-1")))
        assertNotNull(engine.cachedView("s-7"))
        clock += SyncEngine.PURGE_TTL_MS + 1
        assertNull("72 h after fetching", engine.cachedView("s-7"))

        clock = java.time.Instant.parse("2027-01-15T09:00:00Z").toEpochMilli()
        engine.cacheView(registerView("s-8", pupils("p-1"), windowEndsAt = "2027-01-15T10:00:00Z"))
        clock += 2 * 3600_000L
        assertNull("never past the correction window", engine.cachedView("s-8"))
    }

    @Test
    fun housekeepingDropsExpiredRostersButNeverSilentlyDeletesUnsentMarks() = runBlocking {
        val engine = engine()
        val housekeeping = OfflineHousekeeping(store) { clock }
        engine.cacheView(registerView("s-old", pupils("p-1")))
        engine.cacheView(registerView("s-unsent", pupils("p-1")))
        engine.recordMark("s-unsent", "p-1", "absent")
        engine.sealCurrentBatch("s-unsent", submitRosterIds = listOf("p-1"))

        clock += SyncEngine.PURGE_TTL_MS + 60_000L
        housekeeping.onVerified(TEACHER_A.accountKey, setOf(TEACHER_A.membershipId))
        assertNull(store.registers[Triple(TEACHER_A.accountKey, TEACHER_A.membershipId, "s-old")])
        val kept: LocalRegisterEntity = store.registers.getValue(Triple(TEACHER_A.accountKey, TEACHER_A.membershipId, "s-unsent"))
        assertNull("the roster's names leave the phone", kept.viewJson)
        assertEquals(1, housekeeping.unsentMarks(TEACHER_A.accountKey))
        assertTrue("stale unsent marks are flagged", engine.state("s-unsent").hasStaleUnsent)

        housekeeping.deleteAccount(TEACHER_B.accountKey)
        assertEquals("another account's sign-out leaves A's marks", 1, housekeeping.unsentMarks(TEACHER_A.accountKey))
        housekeeping.deleteAccount(TEACHER_A.accountKey)
        assertTrue(store.marks.isEmpty() && store.batches.isEmpty() && store.registers.isEmpty())
    }
}
