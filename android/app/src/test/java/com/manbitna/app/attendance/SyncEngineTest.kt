package com.manbitna.app.attendance

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.RegisterSummaryDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.attendance.local.LocalMarkEntity
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.attendance.local.OutboxBatchEntity
import com.manbitna.app.attendance.sync.LocalRegisterStore
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

private class InMemoryRegisterStore : LocalRegisterStore {
    val registers = mutableMapOf<String, LocalRegisterEntity>()
    val marks = mutableMapOf<Pair<String, String>, LocalMarkEntity>()
    val batches = mutableMapOf<String, OutboxBatchEntity>()

    override suspend fun getRegister(sessionId: String) = registers[sessionId]
    override suspend fun upsertRegister(entity: LocalRegisterEntity) { registers[entity.sessionId] = entity }
    override suspend fun getMarks(sessionId: String) = marks.values.filter { it.sessionId == sessionId }
    override suspend fun getDirtyMarks(sessionId: String) = marks.values.filter { it.sessionId == sessionId && it.dirty }
    override suspend fun upsertMarks(marks: List<LocalMarkEntity>) { marks.forEach { this.marks[it.sessionId to it.studentId] = it } }
    override suspend fun sealBatch(batch: OutboxBatchEntity, studentIds: List<String>) {
        batches[batch.batchId] = batch
        studentIds.forEach { sid -> marks[batch.sessionId to sid]?.let { marks[batch.sessionId to sid] = it.copy(dirty = false) } }
    }
    override suspend fun getBatches(sessionId: String) = batches.values.filter { it.sessionId == sessionId }.sortedBy { it.createdAtMs }
    override suspend fun getAllBatches() = batches.values.sortedBy { it.createdAtMs }
    override suspend fun upsertBatch(batch: OutboxBatchEntity) { batches[batch.batchId] = batch }
    override suspend fun deleteBatch(batchId: String) { batches.remove(batchId) }
    override suspend fun purgeExpired(cutoffMs: Long): Int {
        val unsentSessions = batches.values.map { it.sessionId }.toSet()
        val toRemove = registers.values.filter { it.fetchedAtMs < cutoffMs && it.sessionId !in unsentSessions }.map { it.sessionId }
        toRemove.forEach { registers.remove(it) }
        return toRemove.size
    }
    override suspend fun purgeOnSignOut() {
        batches.clear(); marks.clear(); registers.clear()
    }
}

/** Feature 004 US3 T090: sealed batches, replay, conflicts, register_submitted, 401/403, 72 h purge & sign-out. */
class SyncEngineTest {

    @Test
    fun sealedBatchReplaysWithSameBatchIdAndAdoptsConflicts() = runBlocking {
        val store = InMemoryRegisterStore()
        val api = FakeAttendanceApi()
        val sentBatchIds = mutableListOf<String>()
        var failFirst = true
        api.syncHandler = { sid, req: SyncRequestDto ->
            sentBatchIds.add(req.batchId)
            if (failFirst) {
                failFirst = false
                throw RuntimeException("network dropped after server write")
            }
            SyncResultDto(
                register = RegisterSummaryDto(sid, "in_progress", 2),
                applied = emptyList(),
                conflicts = listOf(SyncConflictDto("st-1", "absent", "الإدارة", "2026-11-01T08:10:00Z")),
                receivedAt = "2026-11-01T08:12:00Z",
                replayed = true,
            )
        }
        val engine = SyncEngine(store, api, nowMs = { 1_700_000_000_000L })
        engine.recordMark("s-1", "st-1", "present")
        val sealed = engine.sealCurrentBatch("s-1")!!

        // First flush fails -> batch stays sealed locally.
        val o1 = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SAVED_LOCAL, o1.indicator)
        assertEquals(1, store.getBatches("s-1").size)

        // Second flush resends the EXACT SAME batch_id and adopts conflict server_mark.
        val o2 = engine.flush("s-1")
        assertEquals(SyncIndicatorState.SENT, o2.indicator)
        assertEquals(listOf(sealed.batchId, sealed.batchId), sentBatchIds)
        assertEquals("absent", store.getMarks("s-1").first().mark)
        assertTrue(store.getBatches("s-1").isEmpty())
    }

    @Test
    fun convertsRegisterSubmittedToProposedCorrectionsAndHandles401And403() = runBlocking {
        val store = InMemoryRegisterStore()
        val api = FakeAttendanceApi()
        val engine = SyncEngine(store, api)

        // 409 register_submitted -> proposed corrections.
        engine.recordMark("s-1", "st-1", "absent")
        engine.sealCurrentBatch("s-1", submitRosterIds = listOf("st-1"))
        api.nextProblem = ApiProblem(409, "register_submitted", "أُرسل من قبل")
        val subConflict = engine.flush("s-1")
        assertEquals(1, subConflict.proposedCorrections.size)
        assertEquals("st-1", subConflict.proposedCorrections[0].studentId)

        // 401 keeps queue intact.
        engine.recordMark("s-2", "st-1", "late")
        engine.sealCurrentBatch("s-2")
        api.nextProblem = ApiProblem(401, "unauthenticated", "")
        assertEquals(SyncIndicatorState.NEEDS_SIGN_IN, engine.flush("s-2").indicator)
        assertEquals(1, store.getBatches("s-2").size)

        // 403 asks confirmation before dropping queue.
        api.nextProblem = ApiProblem(403, "forbidden", "")
        assertEquals(SyncIndicatorState.NEEDS_DISCARD_CONFIRM, engine.flush("s-2").indicator)
        assertEquals(1, store.getBatches("s-2").size)
        engine.discardConfirmed("s-2")
        assertTrue(store.getBatches("s-2").isEmpty())
    }

    @Test
    fun purgeDeletesStaleRostersButNeverSilentlyDeletesUnsentBatchesAndSignOutClearsAll() = runBlocking {
        val store = InMemoryRegisterStore()
        val api = FakeAttendanceApi()
        var clock = 10_000_000_000L
        val engine = SyncEngine(store, api, nowMs = { clock })

        store.upsertRegister(LocalRegisterEntity("s-old", "m-1", "session", "الأولى أ", "2026-10-20", "08:00", "09:00", "untouched", 0, "[]", clock))
        store.upsertRegister(LocalRegisterEntity("s-unsent", "m-1", "session", "الثالثة أ", "2026-10-20", "10:00", "11:00", "in_progress", 1, "[]", clock))
        engine.recordMark("s-unsent", "st-1", "absent")
        engine.sealCurrentBatch("s-unsent")

        // Advance > 72 hours.
        clock += SyncEngine.PURGE_TTL_MS + 60_000L
        val staleCount = engine.runPurge()
        assertEquals(1, staleCount)
        assertEquals(null, store.getRegister("s-old"))
        assertTrue("unsent roster & batch preserved", store.getRegister("s-unsent") != null && store.getBatches("s-unsent").size == 1)

        // Sign-out purges everything.
        engine.onSignOut()
        assertFalse(store.getAllBatches().isNotEmpty())
        assertEquals(null, store.getRegister("s-unsent"))
    }
}
