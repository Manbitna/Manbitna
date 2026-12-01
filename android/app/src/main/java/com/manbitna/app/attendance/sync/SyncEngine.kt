package com.manbitna.app.attendance.sync

import com.manbitna.app.attendance.local.LocalMarkEntity
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.attendance.local.OutboxBatchEntity
import com.manbitna.app.attendance.local.RegisterDao
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.MarkOpDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SubmitIntentDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.util.UUID

/** Abstraction over [RegisterDao] so [SyncEngine] is tested fast on JVM without Android SQLite. */
interface LocalRegisterStore {
    suspend fun getRegister(sessionId: String): LocalRegisterEntity?
    suspend fun upsertRegister(entity: LocalRegisterEntity)
    suspend fun getMarks(sessionId: String): List<LocalMarkEntity>
    suspend fun getDirtyMarks(sessionId: String): List<LocalMarkEntity>
    suspend fun upsertMarks(marks: List<LocalMarkEntity>)
    suspend fun sealBatch(batch: OutboxBatchEntity, studentIds: List<String>)
    suspend fun getBatches(sessionId: String): List<OutboxBatchEntity>
    suspend fun getAllBatches(): List<OutboxBatchEntity>
    suspend fun upsertBatch(batch: OutboxBatchEntity)
    suspend fun deleteBatch(batchId: String)
    suspend fun purgeExpired(cutoffMs: Long): Int
    suspend fun purgeOnSignOut()
}

class RoomRegisterStore(private val dao: RegisterDao) : LocalRegisterStore {
    override suspend fun getRegister(sessionId: String) = dao.getRegister(sessionId)
    override suspend fun upsertRegister(entity: LocalRegisterEntity) = dao.upsertRegister(entity)
    override suspend fun getMarks(sessionId: String) = dao.getMarks(sessionId)
    override suspend fun getDirtyMarks(sessionId: String) = dao.getDirtyMarks(sessionId)
    override suspend fun upsertMarks(marks: List<LocalMarkEntity>) = dao.markAndPersist(marks)
    override suspend fun sealBatch(batch: OutboxBatchEntity, studentIds: List<String>) = dao.sealBatchTransaction(batch, studentIds)
    override suspend fun getBatches(sessionId: String) = dao.getBatches(sessionId)
    override suspend fun getAllBatches() = dao.getAllBatches()
    override suspend fun upsertBatch(batch: OutboxBatchEntity) = dao.upsertBatch(batch)
    override suspend fun deleteBatch(batchId: String) = dao.deleteBatch(batchId)
    override suspend fun purgeExpired(cutoffMs: Long) = dao.purgeExpired(cutoffMs)
    override suspend fun purgeOnSignOut() = dao.purgeOnSignOut()
}

data class ProposedCorrection(val studentId: String, val proposedMark: String)

enum class SyncIndicatorState { SAVED_LOCAL, SUBMITTED_LOCAL, SENDING, SENT, FAILED, NEEDS_SIGN_IN, NEEDS_DISCARD_CONFIRM }

data class FlushOutcome(
    val indicator: SyncIndicatorState,
    val receivedAt: String? = null,
    val conflicts: List<SyncConflictDto> = emptyList(),
    val proposedCorrections: List<ProposedCorrection> = emptyList(),
    val hasStaleUnsent: Boolean = false,
)

/**
 * Offline-first register sync engine (feature 004 US3 T108; research R3, R4):
 * - Seals batches before first send and never mutates sealed batches on retry (same `batch_id`).
 * - Adopts server marks on conflicts.
 * - Converts `409 register_submitted` into proposed corrections without losing local marks.
 * - Keeps queue on 401 (`NEEDS_SIGN_IN`); asks before discarding on 403 (`NEEDS_DISCARD_CONFIRM`).
 * - Purges rosters after 72 h, NEVER silently purging unsent batches older than 72 h.
 */
class SyncEngine(
    private val store: LocalRegisterStore,
    private val api: AttendanceApi,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
    private val uuidGen: () -> String = { UUID.randomUUID().toString() },
) {
    companion object {
        const val PURGE_TTL_MS: Long = 72L * 3600L * 1000L
    }

    suspend fun recordMark(sessionId: String, studentId: String, mark: String?) {
        val iso = Instant.ofEpochMilli(nowMs()).toString()
        store.upsertMarks(listOf(LocalMarkEntity(sessionId, studentId, mark, iso, uuidGen(), dirty = true)))
    }

    suspend fun sealCurrentBatch(
        sessionId: String,
        submitRosterIds: List<String>? = null,
        baseRevision: Int? = null,
        lateReason: String? = null,
    ): OutboxBatchEntity? {
        val dirty = store.getDirtyMarks(sessionId)
        if (dirty.isEmpty() && submitRosterIds == null) return null
        val batchId = uuidGen()
        val nowIso = Instant.ofEpochMilli(nowMs()).toString()
        val req = SyncRequestDto(
            batchId = batchId,
            baseRevision = baseRevision,
            ops = dirty.map { MarkOpDto(it.opId, it.studentId, it.mark, it.markedAtIso) },
            submit = submitRosterIds?.let { SubmitIntentDto(nowIso, it, lateReason) },
        )
        val batch = OutboxBatchEntity(
            batchId = batchId,
            sessionId = sessionId,
            kind = "marks",
            sealedBodyJson = encodeSyncRequest(req),
            isSubmit = submitRosterIds != null,
            createdAtMs = nowMs(),
            attempts = 0,
            state = if (submitRosterIds != null) "submitted_local" else "saved_local",
        )
        store.sealBatch(batch, dirty.map { it.studentId })
        return batch
    }

    suspend fun flush(sessionId: String): FlushOutcome {
        val batches = store.getBatches(sessionId)
        if (batches.isEmpty()) return FlushOutcome(SyncIndicatorState.SENT)
        val hasStale = batches.any { nowMs() - it.createdAtMs > PURGE_TTL_MS }
        val allConflicts = mutableListOf<SyncConflictDto>()
        var lastReceived: String? = null

        for (b in batches) {
            val req = decodeSyncRequest(b.sealedBodyJson)
            try {
                val res = api.syncRegister(sessionId, req)
                lastReceived = res.receivedAt
                allConflicts.addAll(res.conflicts)
                // Adopt winning server marks on conflict.
                if (res.conflicts.isNotEmpty()) {
                    val existing = store.getMarks(sessionId).associateBy { it.studentId }
                    val updated = res.conflicts.map { c ->
                        val prev = existing[c.studentId]
                        LocalMarkEntity(sessionId, c.studentId, c.serverMark, c.setAt, prev?.opId ?: uuidGen(), dirty = false)
                    }
                    store.upsertMarks(updated)
                }
                store.deleteBatch(b.batchId)
            } catch (e: ProblemException) {
                when (e.problem.status) {
                    401 -> {
                        store.upsertBatch(b.copy(state = "needs_sign_in"))
                        return FlushOutcome(SyncIndicatorState.NEEDS_SIGN_IN, hasStaleUnsent = hasStale)
                    }
                    403 -> {
                        store.upsertBatch(b.copy(state = "needs_discard_confirm"))
                        return FlushOutcome(SyncIndicatorState.NEEDS_DISCARD_CONFIRM, hasStaleUnsent = hasStale)
                    }
                    409 -> {
                        if (e.problem.code == "register_submitted") {
                            val proposed = req.ops.mapNotNull { op -> op.mark?.let { ProposedCorrection(op.studentId, it) } }
                            store.deleteBatch(b.batchId)
                            return FlushOutcome(
                                indicator = SyncIndicatorState.FAILED,
                                conflicts = allConflicts,
                                proposedCorrections = proposed,
                                hasStaleUnsent = hasStale,
                            )
                        }
                        store.upsertBatch(b.copy(attempts = b.attempts + 1, state = "failed"))
                        return FlushOutcome(SyncIndicatorState.FAILED, hasStaleUnsent = hasStale)
                    }
                    else -> {
                        val nextAttempts = b.attempts + 1
                        val failed = nextAttempts >= 3 || e.problem.status in 400..499
                        store.upsertBatch(b.copy(attempts = nextAttempts, state = if (failed) "failed" else b.state))
                        return FlushOutcome(
                            if (failed) SyncIndicatorState.FAILED else if (b.isSubmit) SyncIndicatorState.SUBMITTED_LOCAL else SyncIndicatorState.SAVED_LOCAL,
                            hasStaleUnsent = hasStale,
                        )
                    }
                }
            } catch (_: Exception) {
                val nextAttempts = b.attempts + 1
                store.upsertBatch(b.copy(attempts = nextAttempts))
                return FlushOutcome(
                    if (b.isSubmit) SyncIndicatorState.SUBMITTED_LOCAL else SyncIndicatorState.SAVED_LOCAL,
                    hasStaleUnsent = hasStale,
                )
            }
        }
        return FlushOutcome(SyncIndicatorState.SENT, receivedAt = lastReceived, conflicts = allConflicts, hasStaleUnsent = false)
    }

    /** Purges rosters older than 72 h; never purges unsent batches silently (returns count of stale unsent). */
    suspend fun runPurge(): Int {
        val cutoff = nowMs() - PURGE_TTL_MS
        store.purgeExpired(cutoff)
        return store.getAllBatches().count { it.createdAtMs < cutoff }
    }

    suspend fun discardConfirmed(sessionId: String) {
        store.getBatches(sessionId).forEach { store.deleteBatch(it.batchId) }
    }

    suspend fun onSignOut() {
        store.purgeOnSignOut()
    }
}

internal fun encodeSyncRequest(req: SyncRequestDto): String {
    val ops = JSONArray().apply {
        req.ops.forEach { o ->
            put(JSONObject().put("op_id", o.opId).put("student_id", o.studentId).put("mark", o.mark ?: JSONObject.NULL).put("marked_at", o.markedAt))
        }
    }
    return JSONObject().put("batch_id", req.batchId).put("ops", ops).apply {
        req.baseRevision?.let { put("base_revision", it) }
        req.submit?.let { s ->
            put("submit", JSONObject().put("submitted_at", s.submittedAt).put("student_ids", JSONArray(s.studentIds)).apply {
                s.lateReason?.let { put("late_reason", it) }
            })
        }
    }.toString()
}

internal fun decodeSyncRequest(json: String): SyncRequestDto {
    val o = JSONObject(json)
    val opsArr = o.getJSONArray("ops")
    val ops = List(opsArr.length()) { i ->
        val x = opsArr.getJSONObject(i)
        MarkOpDto(
            opId = x.getString("op_id"),
            studentId = x.getString("student_id"),
            mark = if (x.isNull("mark")) null else x.getString("mark"),
            markedAt = x.getString("marked_at"),
        )
    }
    val sub = o.optJSONObject("submit")?.let { s ->
        val ids = s.getJSONArray("student_ids").let { a -> List(a.length()) { a.getString(it) } }
        SubmitIntentDto(s.getString("submitted_at"), ids, if (s.isNull("late_reason")) null else s.optString("late_reason").takeIf { it.isNotEmpty() })
    }
    return SyncRequestDto(
        batchId = o.getString("batch_id"),
        baseRevision = if (o.has("base_revision") && !o.isNull("base_revision")) o.getInt("base_revision") else null,
        ops = ops,
        submit = sub,
    )
}
