package com.manbitna.app.attendance

import com.manbitna.api.Me
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.attendance.sync.SyncDecision
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncEnvironment
import com.manbitna.app.attendance.sync.SyncTarget
import com.manbitna.app.attendance.sync.sendQueuedAsOwner
import com.manbitna.app.auth.VerifiedIdentity
import com.manbitna.app.auth.sampleMembership
import com.manbitna.app.auth.tokenFingerprint
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 015 FR-031 and contracts/behavior.md "Android": the background job sends a batch only with the
 * session the school verified for the batch's own account and still-held membership. A shared
 * phone's next user, an unverified sign-in or an ended role never carries those marks.
 */
class BackgroundSendOwnershipTest {
    private val store = InMemoryRegisterStore()
    private val api = FakeAttendanceApi()
    private val received = mutableListOf<SyncRequestDto>()
    private val target = SyncTarget(TEACHER_A, "s-1")

    init {
        api.syncHandler = { sid, req ->
            received += req
            SyncResultDto(RegisterSummaryDto(sid, "submitted", 2), req.ops.map { it.opId }, receivedAt = "2026-11-01T08:20:00Z")
        }
    }

    private fun identity(token: String, accountKey: String, vararg memberships: String) = VerifiedIdentity(
        tokenFingerprint = tokenFingerprint(token),
        accountKey = accountKey,
        me = Me(email = "fictional@example.test", memberships = memberships.map { sampleMembership(it, "teacher") }),
        verifiedAtMs = 0,
    )

    private suspend fun queueOneSubmission() {
        val engine = SyncEngine(store, api, TEACHER_A)
        engine.recordMark("s-1", "p-1", "absent")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("p-1"))
    }

    private suspend fun send(env: SyncEnvironment?) =
        sendQueuedAsOwner(env, target) { scope, _ -> SyncEngine(store, api, scope) }

    @Test
    fun signedOutOrUnverifiedSessionsSendNothing() = runBlocking {
        queueOneSubmission()
        assertEquals(SyncDecision.Done, send(null))
        // A copy verified for another token (a new sign-in not checked yet) is not this session's.
        assertEquals(SyncDecision.Done, send(SyncEnvironment("tok-new", identity("tok-old", TEACHER_A.accountKey, TEACHER_A.membershipId))))
        assertTrue(received.isEmpty())
        assertEquals(1, store.batches.size)
    }

    @Test
    fun anotherAccountsSessionNeverCarriesTheMarks() = runBlocking {
        queueOneSubmission()
        val nextUser = SyncEnvironment("tok-b", identity("tok-b", TEACHER_B.accountKey, TEACHER_B.membershipId, TEACHER_A.membershipId))
        assertEquals(SyncDecision.Done, send(nextUser))
        assertTrue(received.isEmpty())
        assertEquals("still kept for its owner", 1, store.batches.size)
    }

    @Test
    fun anEndedMembershipWaitsForItsOwnersDecision() = runBlocking {
        queueOneSubmission()
        val sameAccountOtherRole = SyncEnvironment("tok-a", identity("tok-a", TEACHER_A.accountKey, "m-a-guardian"))
        assertEquals(SyncDecision.Done, send(sameAccountOtherRole))
        assertTrue(received.isEmpty())
    }

    @Test
    fun theOwnerSendsOnceAndRetriesAfterNoAnswer() = runBlocking {
        queueOneSubmission()
        val owner = SyncEnvironment("tok-a", identity("tok-a", TEACHER_A.accountKey, TEACHER_A.membershipId))
        api.nextProblem = TransportFailure.Offline.problem()
        assertEquals(SyncDecision.Retry, send(owner))
        assertEquals(SyncDecision.Done, send(owner))
        assertEquals(1, received.size)
        assertTrue(store.batches.isEmpty() && store.marks.isEmpty())
    }
}
