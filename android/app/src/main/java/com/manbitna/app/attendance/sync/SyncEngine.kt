package com.manbitna.app.attendance.sync

import androidx.room.withTransaction
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.BehaviourNewNotes
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.parseNewNotes
import com.manbitna.app.api.toJson
import com.manbitna.app.behaviour.OutboxNoteEntity
import org.json.JSONObject
import com.manbitna.app.api.MarkOpDto
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.api.SubmitIntentDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.SyncRequestDto
import com.manbitna.app.api.SyncResultDto
import com.manbitna.app.api.isRetryable
import com.manbitna.app.api.transportFailureOf
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.attendance.local.LocalMarkEntity
import com.manbitna.app.attendance.local.LocalRegisterEntity
import com.manbitna.app.attendance.local.OutboxBatchEntity
import com.manbitna.app.attendance.local.RegisterDatabase
import com.manbitna.app.attendance.local.decodeConflicts
import com.manbitna.app.attendance.local.decodeRegisterItem
import com.manbitna.app.attendance.local.decodeRegisterView
import com.manbitna.app.attendance.local.decodeSyncRequest
import com.manbitna.app.attendance.local.encodeConflicts
import com.manbitna.app.attendance.local.encodeRegisterItem
import com.manbitna.app.attendance.local.encodeRegisterView
import com.manbitna.app.attendance.local.encodeSyncRequest
import com.manbitna.app.auth.OFFLINE_RETENTION_MS
import com.manbitna.app.auth.OfflineScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import java.time.Instant
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

/**
 * Storage behind [SyncEngine]: Room on the phone, in memory in JVM tests. Scoped reads name the
 * account and membership; the `all*` reads exist only for account-wide housekeeping.
 */
interface LocalRegisterStore {
    suspend fun <T> transaction(block: suspend () -> T): T
    suspend fun register(scope: OfflineScope, sessionId: String): LocalRegisterEntity?
    suspend fun registers(scope: OfflineScope): List<LocalRegisterEntity>
    suspend fun marks(scope: OfflineScope, sessionId: String): List<LocalMarkEntity>
    suspend fun batches(scope: OfflineScope, sessionId: String): List<OutboxBatchEntity>
    suspend fun allRegisters(): List<LocalRegisterEntity>
    suspend fun allMarks(): List<LocalMarkEntity>
    suspend fun allBatches(): List<OutboxBatchEntity>
    suspend fun putRegister(entity: LocalRegisterEntity)
    suspend fun putMarks(marks: List<LocalMarkEntity>)
    suspend fun putBatch(batch: OutboxBatchEntity)
    suspend fun deleteRegisters(entities: List<LocalRegisterEntity>)
    suspend fun deleteMarks(marks: List<LocalMarkEntity>)
    suspend fun deleteBatch(batchId: String)
    suspend fun deleteAll()

    /** Whether quarantined version 1 marks exist (their content is never read). */
    suspend fun hasLegacyUnsent(): Boolean

    // 040 behaviour notes: the notes outbox, scoped like the marks.
    suspend fun notes(scope: OfflineScope, sessionId: String): List<OutboxNoteEntity>
    suspend fun allNotes(): List<OutboxNoteEntity>
    suspend fun putNote(note: OutboxNoteEntity)
    suspend fun deleteNote(clientNoteId: String)
}

class RoomRegisterStore(private val db: RegisterDatabase) : LocalRegisterStore {
    private val dao = db.registerDao()
    private val noteDao = db.behaviourNoteDao() // 040 behaviour notes
    override suspend fun <T> transaction(block: suspend () -> T): T = db.withTransaction { block() }
    override suspend fun register(scope: OfflineScope, sessionId: String) = dao.register(scope.accountKey, scope.membershipId, sessionId)
    override suspend fun registers(scope: OfflineScope) = dao.registers(scope.accountKey, scope.membershipId)
    override suspend fun marks(scope: OfflineScope, sessionId: String) = dao.marks(scope.accountKey, scope.membershipId, sessionId)
    override suspend fun batches(scope: OfflineScope, sessionId: String) = dao.batches(scope.accountKey, scope.membershipId, sessionId)
    override suspend fun allRegisters() = dao.allRegisters()
    override suspend fun allMarks() = dao.allMarks()
    override suspend fun allBatches() = dao.allBatches()
    override suspend fun putRegister(entity: LocalRegisterEntity) = dao.putRegister(entity)
    override suspend fun putMarks(marks: List<LocalMarkEntity>) = dao.putMarks(marks)
    override suspend fun putBatch(batch: OutboxBatchEntity) = dao.putBatch(batch)
    override suspend fun deleteRegisters(entities: List<LocalRegisterEntity>) = dao.deleteRegisters(entities)
    override suspend fun deleteMarks(marks: List<LocalMarkEntity>) = dao.deleteMarks(marks)
    override suspend fun deleteBatch(batchId: String) = dao.deleteBatch(batchId)
    /** Deletes owned work only: the version 1 quarantine stays until the school decides. */
    override suspend fun deleteAll() = db.withTransaction {
        dao.deleteAllBatches()
        dao.deleteAllMarks()
        dao.deleteAllRegisters()
        noteDao.deleteAllNotes() // 040 behaviour notes
    }

    override suspend fun hasLegacyUnsent() = dao.hasLegacyUnsent()

    // 040 behaviour notes
    override suspend fun notes(scope: OfflineScope, sessionId: String) = noteDao.notes(scope.accountKey, scope.membershipId, sessionId)
    override suspend fun allNotes() = noteDao.allNotes()
    override suspend fun putNote(note: OutboxNoteEntity) = noteDao.putNote(note)
    override suspend fun deleteNote(clientNoteId: String) = noteDao.deleteNote(clientNoteId)
}

/** A mark the school does not have, for a register sent elsewhere (004 FR-030); null: the phone had cleared the pupil. */
data class ProposedCorrection(val studentId: String, val proposedMark: String?)

enum class SyncIndicatorState { SAVED_LOCAL, SUBMITTED_LOCAL, SENDING, SENT, FAILED, NEEDS_SIGN_IN, NEEDS_DISCARD_CONFIRM }

/**
 * Where a register's marks stand after a send attempt, read back from the store (so it is the
 * same after a restart). [missing] names the pupils the school still needs before it accepts a
 * submission; [problemCode] says why blocked marks cannot be sent; [retryable] tells the
 * background job to try again later.
 */
data class FlushOutcome(
    val indicator: SyncIndicatorState,
    val receivedAt: String? = null,
    /** Changes the school refused, kept until the person marks the pupil again or sends the register (FR-026). */
    val conflicts: List<SyncConflictDto> = emptyList(),
    val proposedCorrections: List<ProposedCorrection> = emptyList(),
    val hasStaleUnsent: Boolean = false,
    val missing: List<String> = emptyList(),
    val problemCode: String? = null,
    val retryable: Boolean = false,
    val unsentMarks: Int = 0,
    /** The school's refusal in this send, with its localised title; null after a success or no answer. */
    val lastProblem: ApiProblem? = null,
    /**
     * The register's status at the school when it last answered for this phone (`in_progress`,
     * `submitted`, …). With [SyncIndicatorState.SENT] and [receivedAt], `submitted` means the
     * school accepted the final register; anything else is a draft the school received (FR-024).
     */
    val schoolStatus: String? = null,
)

/** A register as this phone last saw it, for showing it without the school (015 FR-030). */
data class CachedRegister(val view: RegisterViewDto, val fetchedAtMs: Long)

/**
 * Offline-first register sync for one owner (004 US3, R3/R4; 015 FR-031). Everything it reads and
 * writes belongs to [scope], and [api] must be that membership's client with the same account's
 * session, so marks are never sent or shown under another account, school or role.
 *
 * - A tap is stored at once, with its op id. Each send first seals the marks waiting on the phone
 *   into a draft batch (or, on submit, into the submission), so drafts reach the school too. A
 *   sealed batch never changes and is resent with the same `batch_id` until the school answers,
 *   including across restarts; batches of a register leave in the order they were sealed.
 * - The school's answer decides what happens to the marks: acknowledged marks leave the phone;
 *   conflicts adopt the school's mark and hold any submission behind them until the person has
 *   seen them (FR-026); an incomplete submission puts its marks back in the queue and names the
 *   missing pupils; a register submitted elsewhere is read again, marks equal to the school's leave
 *   the phone and the others become proposed corrections (FR-030); an expired sign-in keeps them for the same account; a refusal keeps them until
 *   the owner confirms a discard. No answer, a timeout or a server failure keeps the batch as is.
 */
class SyncEngine(
    private val store: LocalRegisterStore,
    private val api: AttendanceApi,
    val scope: OfflineScope,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
    private val newId: () -> String = { UUID.randomUUID().toString() },
    // 040 behaviour notes: sends the register's queued notes after its marks; null leaves them queued.
    private val notesApi: BehaviourNotesApi? = null,
) {
    companion object {
        const val PURGE_TTL_MS: Long = OFFLINE_RETENTION_MS

        /** One sender at a time per register in this process (UI, worker, sign-out). */
        private val locks = ConcurrentHashMap<String, Mutex>()

        /** Rises each time the school answered for a register's marks, asked by a screen or by the background job. */
        val answered: StateFlow<Int> get() = answers
        private val answers = MutableStateFlow(0)

        /** Answers that mean "this register is no longer yours to send to". */
        private val ACCESS_ENDED = setOf(401, 403, 404, 410)
    }

    private suspend fun <T> locked(sessionId: String, block: suspend () -> T): T =
        locks.getOrPut("${scope.accountKey}/${scope.membershipId}/$sessionId") { Mutex() }.withLock { block() }

    private fun nowIso(): String = Instant.ofEpochMilli(nowMs()).toString()

    private fun markRow(sessionId: String, studentId: String, mark: String?, markedAt: String, fromMark: String?) = LocalMarkEntity(
        accountKey = scope.accountKey,
        schoolId = scope.schoolId,
        membershipId = scope.membershipId,
        sessionId = sessionId,
        studentId = studentId,
        mark = mark,
        markedAtIso = markedAt,
        opId = newId(),
        batchId = null,
        fromMark = fromMark,
    )

    /** Stores one tap; it waits on the phone for the next batch (004 R3). [shown] is the mark it replaces. */
    suspend fun recordMark(sessionId: String, studentId: String, mark: String?, shown: String? = null) =
        recordMarks(sessionId, mapOf(studentId to mark), mapOf(studentId to shown))

    /**
     * Stores several taps in one transaction ("mark remaining present", undo). It never waits for
     * a send in progress: a tap must reach the disk at once. A pupil's row is replaced by the new
     * tap (new op id, waiting); a batch already sealed keeps the earlier op.
     *
     * Each tap names the mark it replaces (FR-026): what the school was last told or, when nothing
     * is on its way, what the screen showed ([shown], unmarked when absent).
     */
    suspend fun recordMarks(sessionId: String, marks: Map<String, String?>, shown: Map<String, String?> = emptyMap()) {
        if (marks.isEmpty()) return
        val at = nowIso()
        store.transaction {
            val live = liveBatches(sessionId)
            val rows = store.marks(scope, sessionId).associateBy { it.studentId }
            store.putMarks(
                marks.map { (student, mark) ->
                    val row = rows[student]
                    val from = when {
                        row == null -> shown[student]
                        row.batchId == null -> row.fromMark
                        row.batchId in live -> row.mark
                        else -> shown[student]
                    }
                    markRow(sessionId, student, mark, at, from)
                },
            )
            // Marked again: the person has dealt with what the school kept for these pupils.
            keepConflicts(sessionId) { it.studentId !in marks }
        }
    }

    /** Batches still on their way to the school. */
    private suspend fun liveBatches(sessionId: String): Set<String> = store.batches(scope, sessionId)
        .filter { it.state == BatchState.QUEUED || it.state == BatchState.NEEDS_SIGN_IN }
        .mapTo(mutableSetOf()) { it.batchId }

    private suspend fun conflicts(sessionId: String): List<SyncConflictDto> = decodeConflicts(store.register(scope, sessionId)?.conflictsJson)

    private suspend fun keepConflicts(sessionId: String, keep: (SyncConflictDto) -> Boolean) {
        val row = store.register(scope, sessionId) ?: return
        val left = encodeConflicts(decodeConflicts(row.conflictsJson).filter(keep))
        if (left != row.conflictsJson) store.putRegister(row.copy(conflictsJson = left))
    }

    /** Marks of the register waiting on the phone for their batch. */
    suspend fun hasWaitingMarks(sessionId: String): Boolean = store.marks(scope, sessionId).any { it.batchId == null }

    /**
     * The marks this phone holds for the register that the school has not acknowledged and that
     * are still on their way: they override the school's marks when the register opens.
     */
    suspend fun pendingMarks(sessionId: String): Map<String, String?> {
        val live = liveBatches(sessionId)
        return store.marks(scope, sessionId)
            .filter { it.batchId == null || it.batchId in live }
            .associate { it.studentId to it.mark }
    }

    /** Seals the waiting marks (and the submission, if any) into one batch. Null when nothing waits. */
    suspend fun sealCurrentBatch(
        sessionId: String,
        submitRosterIds: List<String>? = null,
        baseRevision: Int? = null,
        lateReason: String? = null,
    ): OutboxBatchEntity? = locked(sessionId) { seal(sessionId, submitRosterIds, baseRevision, lateReason) }

    /**
     * Seals the submission, unless the school refused a change the person has not been shown
     * ([seen]): false then, and nothing is submitted (FR-026).
     */
    suspend fun sealSubmission(
        sessionId: String,
        rosterIds: List<String>,
        baseRevision: Int?,
        lateReason: String?,
        seen: List<SyncConflictDto>,
    ): Boolean = locked(sessionId) {
        if (conflicts(sessionId).any { it !in seen }) return@locked false
        keepConflicts(sessionId) { false }
        seal(sessionId, rosterIds, baseRevision, lateReason)
        true
    }

    private suspend fun seal(
        sessionId: String,
        submitRosterIds: List<String>?,
        baseRevision: Int?,
        lateReason: String?,
    ): OutboxBatchEntity? =
        store.transaction {
            val waiting = store.marks(scope, sessionId).filter { it.batchId == null }
            if (waiting.isEmpty() && submitRosterIds == null) return@transaction null
            // Strictly after every batch already sealed for the register, even within one millisecond.
            val after = store.batches(scope, sessionId).maxOfOrNull { it.createdAtMs }
            val createdAt = if (after == null) nowMs() else maxOf(nowMs(), after + 1)
            val batchId = newId()
            val request = SyncRequestDto(
                batchId = batchId,
                baseRevision = baseRevision,
                ops = waiting.map { MarkOpDto(it.opId, it.studentId, it.mark, it.markedAtIso, it.fromMark) },
                submit = submitRosterIds?.let { SubmitIntentDto(nowIso(), it, lateReason) },
            )
            val batch = OutboxBatchEntity(
                batchId = batchId,
                accountKey = scope.accountKey,
                schoolId = scope.schoolId,
                membershipId = scope.membershipId,
                sessionId = sessionId,
                sealedBodyJson = encodeSyncRequest(request),
                isSubmit = submitRosterIds != null,
                createdAtMs = createdAt,
                attempts = 0,
                state = BatchState.QUEUED,
            )
            store.putBatch(batch)
            store.putMarks(waiting.map { it.copy(batchId = batchId) })
            batch
        }

    private class Progress {
        var receivedAt: String? = null
        var schoolStatus: String? = null
        var missing = emptyList<String>()
        var refusal: ApiProblem? = null
    }

    /**
     * Seals the marks waiting on the phone into a draft batch, sends the register's queued batches
     * in order and returns where its marks stand. Marks an incomplete submission puts back in the
     * queue are sent as a draft in the same call, so they reach the school before the teacher
     * completes the register.
     */
    suspend fun flush(sessionId: String): FlushOutcome = locked(sessionId) {
        val progress = Progress()
        for (pass in 0..1) {
            seal(sessionId, submitRosterIds = null, baseRevision = null, lateReason = null)
            if (!sendQueued(sessionId, progress)) break
        }
        sendNotes(sessionId) // 040 behaviour notes
        val outcome = outcome(sessionId, progress.receivedAt, progress.missing)
        if (progress.receivedAt != null || progress.refusal != null) answers.update { it + 1 }
        outcome.copy(lastProblem = progress.refusal, schoolStatus = progress.schoolStatus ?: outcome.schoolStatus)
    }

    // 040 behaviour notes ------------------------------------------------------------------------

    /** Stores one sealed note for the register's sync (FR-003); a note already stored keeps its row. */
    suspend fun queueNote(sessionId: String, notes: BehaviourNewNotes) {
        val at = nowMs()
        store.transaction {
            val known = store.notes(scope, sessionId).mapTo(mutableSetOf()) { it.clientNoteId }
            // One row per pupil, each its own sealed body: a refusal concerns one pupil's note only.
            notes.notes.filter { it.clientNoteId !in known }.forEachIndexed { i, target ->
                store.putNote(
                    OutboxNoteEntity(
                        clientNoteId = target.clientNoteId,
                        accountKey = scope.accountKey,
                        schoolId = scope.schoolId,
                        membershipId = scope.membershipId,
                        sessionId = sessionId,
                        studentId = target.studentId,
                        bodyJson = notes.copy(notes = listOf(target)).toJson().toString(),
                        createdAtMs = at + i,
                        attempts = 0,
                        state = BatchState.QUEUED,
                    ),
                )
            }
        }
    }

    /** The register's notes still on this phone (queued or refused), oldest first. */
    suspend fun queuedNotes(sessionId: String): List<OutboxNoteEntity> = store.notes(scope, sessionId)

    /** The teacher confirmed it: forgets one refused or queued note. */
    suspend fun discardNote(clientNoteId: String) = store.deleteNote(clientNoteId)

    /**
     * Sends the register's queued notes oldest first, only once its marks have left the phone, so a note
     * never reaches the school before the marks written before it. An answer removes the note; no answer
     * keeps it for a retry; a refusal keeps it with its reason (spec edge case: assignment ended).
     */
    private suspend fun sendNotes(sessionId: String) {
        val api = notesApi ?: return
        val batches = store.batches(scope, sessionId)
        if (batches.any { it.state == BatchState.QUEUED || it.state == BatchState.NEEDS_SIGN_IN }) return
        if (store.marks(scope, sessionId).any { it.batchId == null }) return
        for (note in store.notes(scope, sessionId)) {
            if (note.state == BatchState.NEEDS_SIGN_IN) return
            if (note.state != BatchState.QUEUED) continue
            val body = runCatching { parseNewNotes(JSONObject(note.bodyJson)) }.getOrNull()
            if (body == null) {
                store.putNote(note.copy(state = BatchState.BLOCKED, problemCode = "unreadable_note"))
                continue
            }
            val problem = try {
                api.send(body)
                null
            } catch (e: CancellationException) {
                throw e
            } catch (e: ProblemException) {
                e.problem
            } catch (e: Exception) {
                if (transportFailureOf(e) == null) throw e
                TransportFailure.Offline.problem()
            }
            when {
                problem == null -> store.deleteNote(note.clientNoteId)
                problem.isRetryable -> {
                    store.putNote(note.copy(attempts = note.attempts + 1))
                    return
                }
                problem.status == 401 -> {
                    store.putNote(note.copy(state = BatchState.NEEDS_SIGN_IN, problemCode = problem.code))
                    return
                }
                else -> store.putNote(
                    note.copy(
                        state = BatchState.BLOCKED, problemCode = problem.code,
                        problemTitle = problem.title.ifBlank { null }, problemStatus = problem.status,
                    ),
                )
            }
        }
    }

    /** Sends queued batches oldest first; true when a submission went back to the queue as a draft. */
    private suspend fun sendQueued(sessionId: String, progress: Progress): Boolean {
        for (batch in store.batches(scope, sessionId)) {
            // An expired sign-in holds the queue: later batches wait so the order is kept.
            if (batch.state == BatchState.NEEDS_SIGN_IN) return false
            if (batch.state != BatchState.QUEUED) continue
            val request = decodeSyncRequest(batch.sealedBodyJson)
            if (request == null) {
                store.putBatch(batch.copy(state = BatchState.BLOCKED, problemCode = "unreadable_batch"))
                continue
            }
            // A batch before this submission was refused a change: the person has not seen it, so the
            // register is not submitted. This batch never left the phone; its marks go as a draft.
            if (batch.isSubmit && conflicts(sessionId).isNotEmpty()) {
                requeue(sessionId, batch, request, roster = emptyList())
                return true
            }
            val answer = try {
                Result.success(api.syncRegister(sessionId, request))
            } catch (e: CancellationException) {
                throw e
            } catch (e: ProblemException) {
                Result.failure(e)
            } catch (e: Exception) {
                // A client that did not translate its I/O failure: still no answer from the school.
                if (transportFailureOf(e) == null) throw e
                Result.failure(e)
            }
            val result = answer.getOrNull()
            if (result != null) {
                acknowledge(sessionId, batch, request, result)
                progress.receivedAt = result.receivedAt
                progress.schoolStatus = result.register.status
                continue
            }
            val problem = (answer.exceptionOrNull() as? ProblemException)?.problem
            if (problem == null || problem.isRetryable) {
                store.putBatch(batch.copy(attempts = batch.attempts + 1))
                return false
            }
            progress.refusal = problem
            when {
                problem.status == 401 -> {
                    store.putBatch(batch.copy(state = BatchState.NEEDS_SIGN_IN, problemCode = problem.code))
                    return false
                }
                problem.status in ACCESS_ENDED -> {
                    blockRemaining(sessionId, BatchState.BLOCKED, problem.code)
                    forgetRoster(sessionId)
                    return false
                }
                problem.code == "register_submitted" -> {
                    val school = try {
                        api.getRegister(sessionId)
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        val p = (e as? ProblemException)?.problem
                        if (p == null && transportFailureOf(e) == null) throw e
                        // Not compared yet: the batch stays queued and is asked about again (FR-030).
                        if (p == null || p.isRetryable) {
                            progress.refusal = null
                            store.putBatch(batch.copy(attempts = batch.attempts + 1))
                            return false
                        }
                        if (p.status == 401) {
                            progress.refusal = p
                            store.putBatch(batch.copy(state = BatchState.NEEDS_SIGN_IN, problemCode = p.code))
                            return false
                        }
                        null
                    }
                    blockRemaining(sessionId, BatchState.SUPERSEDED, problem.code)
                    markSubmittedElsewhere(sessionId)
                    school?.let { cacheView(it) }
                    return false
                }
                problem.code == "session_cancelled" -> {
                    blockRemaining(sessionId, BatchState.BLOCKED, problem.code)
                    return false
                }
                problem.code == "roster_incomplete" && batch.isSubmit -> {
                    // The school applied nothing (an incomplete submission is atomic): the marks
                    // wait again with their own op ids, and the roster shows who is still missing.
                    requeue(sessionId, batch, request, problem.roster)
                    progress.missing = problem.missing
                    return true
                }
                else -> store.putBatch(batch.copy(state = BatchState.BLOCKED, problemCode = problem.code))
            }
        }
        return false
    }

    private suspend fun acknowledge(sessionId: String, batch: OutboxBatchEntity, request: SyncRequestDto, result: SyncResultDto) {
        store.transaction {
            store.deleteBatch(batch.batchId)
            store.deleteMarks(store.marks(scope, sessionId).filter { it.batchId == batch.batchId })
            // The receipt is kept even for a register the phone has no copy of (no names).
            val row = store.register(scope, sessionId) ?: LocalRegisterEntity(
                accountKey = scope.accountKey,
                schoolId = scope.schoolId,
                membershipId = scope.membershipId,
                sessionId = sessionId,
                groupLabel = "",
                sessionDate = "",
                startTime = "",
                itemJson = null,
                viewJson = null,
                fetchedAtMs = nowMs(),
                usableUntilMs = 0,
            )
            val view = decodeRegisterView(row.viewJson)
            val status = result.register.status
            val updatedView = view?.let { v ->
                val applied = result.applied.toSet()
                val sent = request.ops.filter { it.opId in applied }.associate { it.studentId to it.mark }
                val theirs = result.conflicts.associate { it.studentId to it.serverMark }
                val roster = result.roster ?: v.roster.map { entry ->
                    when (entry.studentId) {
                        in theirs -> entry.copy(mark = theirs[entry.studentId])
                        in sent -> entry.copy(mark = sent[entry.studentId])
                        else -> entry
                    }
                }
                val submitted = status == "submitted"
                v.copy(
                    status = status,
                    revision = result.register.revision,
                    submittedAt = result.register.submittedAt ?: v.submittedAt,
                    roster = roster,
                    can = if (submitted) v.can.copy(write = false, submit = false) else v.can,
                )
            }
            store.putRegister(
                row.copy(
                    viewJson = updatedView?.let(::encodeRegisterView) ?: row.viewJson,
                    itemJson = row.itemJson?.let { decodeRegisterItem(it)?.copy(status = status)?.let(::encodeRegisterItem) },
                    schoolStatus = status,
                    receivedAtIso = result.receivedAt,
                    conflictsJson = if (status == "submitted") null else encodeConflicts(
                        decodeConflicts(row.conflictsJson).filter { old -> result.conflicts.none { it.studentId == old.studentId } } + result.conflicts,
                    ),
                ),
            )
        }
    }

    /** A submission that was not applied: its marks wait again, with their own op ids, as a draft. */
    private suspend fun requeue(sessionId: String, batch: OutboxBatchEntity, request: SyncRequestDto, roster: List<RosterEntryDto>) {
        store.transaction {
            val rows = store.marks(scope, sessionId).associateBy { it.studentId }
            // The school never got these marks, so a newer tap takes over what they replaced (FR-026).
            // It may sit in a later batch, which has not been sent yet: batches leave in order.
            val replaced = request.ops.associate { it.studentId to it.fromMark }.toMutableMap()
            for (later in store.batches(scope, sessionId)) {
                if (later.createdAtMs <= batch.createdAtMs || later.state != BatchState.QUEUED) continue
                val body = decodeSyncRequest(later.sealedBodyJson) ?: continue
                val ops = body.ops.map { if (it.studentId in replaced) it.copy(fromMark = replaced.remove(it.studentId)) else it }
                if (ops != body.ops) store.putBatch(later.copy(sealedBodyJson = encodeSyncRequest(body.copy(ops = ops))))
            }
            val again = request.ops.mapNotNull { op ->
                val row = rows[op.studentId]
                when {
                    row == null -> markRow(sessionId, op.studentId, op.mark, op.markedAt, op.fromMark).copy(opId = op.opId)
                    row.batchId == batch.batchId -> row.copy(batchId = null)
                    row.batchId == null && op.studentId in replaced -> row.copy(fromMark = op.fromMark)
                    else -> null // a newer tap already carries this pupil
                }
            }
            store.putMarks(again)
            store.deleteBatch(batch.batchId)
            if (roster.isNotEmpty()) {
                val row = store.register(scope, sessionId)
                val view = decodeRegisterView(row?.viewJson)
                if (row != null && view != null) {
                    val known = view.roster.associateBy { it.studentId }
                    // Names and order from the school; marks stay the school's own, not this batch's.
                    val merged = roster.map { entry -> entry.copy(mark = known[entry.studentId]?.mark) }
                    store.putRegister(row.copy(viewJson = encodeRegisterView(view.copy(roster = merged))))
                }
            }
        }
    }

    private suspend fun blockRemaining(sessionId: String, state: String, code: String) {
        store.batches(scope, sessionId)
            .filter { it.state == BatchState.QUEUED }
            .forEach { store.putBatch(it.copy(state = state, problemCode = code)) }
    }

    private suspend fun markSubmittedElsewhere(sessionId: String) {
        val row = store.register(scope, sessionId) ?: return
        val view = decodeRegisterView(row.viewJson)
        val updated = view?.copy(status = "submitted", can = view.can.copy(write = false, submit = false))
        store.putRegister(row.copy(viewJson = updated?.let(::encodeRegisterView) ?: row.viewJson, schoolStatus = "submitted", conflictsJson = null))
    }

    /** Marks of a register sent elsewhere that the school has too are no longer unsent; the rest wait for the person (FR-030). */
    private suspend fun dropMatching(sessionId: String, view: RegisterViewDto) = store.transaction {
        val superseded = store.batches(scope, sessionId).filter { it.state == BatchState.SUPERSEDED }
        val ids = superseded.mapTo(mutableSetOf()) { it.batchId }
        val school = view.roster.associate { it.studentId to it.mark }
        val (same, differing) = store.marks(scope, sessionId).filter { it.batchId in ids }
            .partition { it.studentId in school && it.mark == school[it.studentId] }
        store.deleteMarks(same)
        val kept = differing.mapTo(mutableSetOf()) { it.batchId }
        superseded.filter { it.batchId !in kept }.forEach { store.deleteBatch(it.batchId) }
    }

    /**
     * The school refused this register to its owner on a refresh (403/404/410: an ended cover or
     * role). The roster leaves the phone; queued and waiting marks become blocked work: never sent
     * again, never deleted until the owner confirms a discard.
     */
    suspend fun refused(sessionId: String, code: String) {
        locked(sessionId) {
            seal(sessionId, submitRosterIds = null, baseRevision = null, lateReason = null)
            blockRemaining(sessionId, BatchState.BLOCKED, code)
            forgetRoster(sessionId)
        }
    }

    /**
     * Stops showing a register this owner may no longer open (403/404, ended cover): the roster
     * with its names goes; unsent marks stay, hidden, until the owner confirms a discard.
     */
    suspend fun forgetRoster(sessionId: String) {
        val row = store.register(scope, sessionId) ?: return
        val unsent = store.marks(scope, sessionId).isNotEmpty() || store.batches(scope, sessionId).isNotEmpty()
        if (unsent) {
            store.putRegister(row.copy(viewJson = null, itemJson = null, usableUntilMs = 0))
        } else {
            store.deleteRegisters(listOf(row))
        }
    }

    /** Where the register's marks stand, read from the store. */
    suspend fun state(sessionId: String): FlushOutcome = outcome(sessionId, null, emptyList())

    private suspend fun outcome(
        sessionId: String,
        receivedAt: String?,
        missing: List<String>,
    ): FlushOutcome {
        val batches = store.batches(scope, sessionId)
        val marks = store.marks(scope, sessionId)
        val row = store.register(scope, sessionId)
        val now = nowMs()
        val superseded = batches.filter { it.state == BatchState.SUPERSEDED }.mapTo(mutableSetOf()) { it.batchId }
        // Marks of a register sent elsewhere have their own notice: they can no longer be "sent now".
        val stale = batches.any { it.batchId !in superseded && now - it.createdAtMs > PURGE_TTL_MS } ||
            marks.any { m ->
                m.batchId !in superseded &&
                    runCatching { now - Instant.parse(m.markedAtIso).toEpochMilli() > PURGE_TTL_MS }.getOrDefault(false)
            }
        val proposals = marks.filter { it.batchId in superseded }.map { ProposedCorrection(it.studentId, it.mark) }
        val queued = batches.filter { it.state == BatchState.QUEUED }
        val waiting = marks.any { it.batchId == null }
        val blocked = batches.firstOrNull { it.state == BatchState.BLOCKED }
        val indicator = when {
            batches.any { it.state == BatchState.NEEDS_SIGN_IN } -> SyncIndicatorState.NEEDS_SIGN_IN
            blocked != null -> SyncIndicatorState.NEEDS_DISCARD_CONFIRM
            queued.any { it.attempts >= 3 } -> SyncIndicatorState.FAILED
            queued.any { it.isSubmit } -> SyncIndicatorState.SUBMITTED_LOCAL
            queued.isNotEmpty() || waiting -> SyncIndicatorState.SAVED_LOCAL
            else -> SyncIndicatorState.SENT
        }
        return FlushOutcome(
            indicator = indicator,
            receivedAt = receivedAt ?: row?.receivedAtIso,
            conflicts = decodeConflicts(row?.conflictsJson),
            proposedCorrections = proposals,
            hasStaleUnsent = stale,
            missing = missing,
            problemCode = blocked?.problemCode ?: batches.firstOrNull { it.state != BatchState.QUEUED }?.problemCode,
            retryable = (queued.isNotEmpty() || waiting) && blocked == null &&
                batches.none { it.state == BatchState.NEEDS_SIGN_IN } ||
                // 040 behaviour notes: a queued note keeps the background job alive.
                notesApi != null && batches.none { it.state == BatchState.NEEDS_SIGN_IN } &&
                store.notes(scope, sessionId).any { it.state == BatchState.QUEUED },
            unsentMarks = marks.size,
            schoolStatus = row?.schoolStatus,
        )
    }

    /** After the owner confirmed it: deletes every unsent mark and batch of the register. */
    suspend fun discardConfirmed(sessionId: String) {
        locked(sessionId) {
            store.transaction {
                store.batches(scope, sessionId).forEach { store.deleteBatch(it.batchId) }
                store.deleteMarks(store.marks(scope, sessionId))
                val row = store.register(scope, sessionId)
                if (row != null && row.viewJson == null) store.deleteRegisters(listOf(row))
            }
        }
    }

    /**
     * True for a roster this teacher holds only through cover (004 R7): the cover can end at any
     * moment and the API gives no end the phone could check offline, so such a roster is shown
     * only from the school, never from the phone's copy. Other readers are unaffected.
     */
    fun isSubstituteRoster(view: RegisterViewDto): Boolean =
        scope.role == "teacher" && view.teacherOfRecord.source == "cover" &&
            (view.can.write || view.can.submit || view.can.correct || view.can.submitLate)

    /**
     * Keeps the school's answer for showing the register without a connection (015 FR-030). A
     * substitute's roster is not kept: only the register's identity and receipts are.
     */
    suspend fun cacheView(view: RegisterViewDto) {
        val now = nowMs()
        val existing = store.register(scope, view.session.id)
        val windowEnd = runCatching { Instant.parse(view.correctionWindowEndsAt).toEpochMilli() }.getOrNull()
        val substitute = isSubstituteRoster(view)
        if (view.status == "submitted") dropMatching(view.session.id, view)
        // Asked for before an acknowledgment and answered after it: the copy keeps the acknowledged marks (FR-027).
        val kept = decodeRegisterView(existing?.viewJson)
        if (!substitute && kept != null && kept.revision > view.revision) return
        store.putRegister(
            LocalRegisterEntity(
                accountKey = scope.accountKey,
                schoolId = scope.schoolId,
                membershipId = scope.membershipId,
                sessionId = view.session.id,
                groupLabel = view.session.group.label,
                sessionDate = view.session.sessionDate,
                startTime = view.session.startTime,
                itemJson = existing?.itemJson,
                viewJson = if (substitute) null else encodeRegisterView(view),
                fetchedAtMs = now,
                usableUntilMs = if (substitute) 0 else minOf(now + PURGE_TTL_MS, windowEnd ?: Long.MAX_VALUE),
                schoolStatus = view.status,
                receivedAtIso = existing?.receivedAtIso,
                conflictsJson = existing?.conflictsJson.takeIf { view.status != "submitted" },
            ),
        )
    }

    /** The cached register while it may still be shown, else null; never a substitute's roster. */
    suspend fun cachedView(sessionId: String): CachedRegister? {
        val row = store.register(scope, sessionId) ?: return null
        if (row.usableUntilMs <= nowMs()) return null
        val view = decodeRegisterView(row.viewJson) ?: return null
        if (isSubstituteRoster(view)) return null
        return CachedRegister(view, row.fetchedAtMs)
    }

    /** Keeps the "my registers" rows the school returned. */
    suspend fun cacheList(items: List<MyRegisterItemDto>) {
        val now = nowMs()
        store.transaction {
            items.forEach { item ->
                val existing = store.register(scope, item.session.id)
                // A cached roster keeps its own limit; a list row alone may be shown for 72 h.
                val limit = if (existing?.viewJson != null) existing.usableUntilMs else now + PURGE_TTL_MS
                store.putRegister(
                    LocalRegisterEntity(
                        accountKey = scope.accountKey,
                        schoolId = scope.schoolId,
                        membershipId = scope.membershipId,
                        sessionId = item.session.id,
                        groupLabel = item.session.group.label,
                        sessionDate = item.session.sessionDate,
                        startTime = item.session.startTime,
                        itemJson = encodeRegisterItem(item),
                        viewJson = existing?.viewJson,
                        fetchedAtMs = existing?.fetchedAtMs ?: now,
                        usableUntilMs = limit,
                        schoolStatus = existing?.schoolStatus,
                        receivedAtIso = existing?.receivedAtIso,
                        conflictsJson = existing?.conflictsJson,
                    ),
                )
            }
        }
    }

    /** Cached "my registers" rows that may still be shown; cover rows only online. */
    suspend fun cachedList(): List<MyRegisterItemDto> {
        val now = nowMs()
        return store.registers(scope)
            .filter { it.usableUntilMs > now }
            .mapNotNull { decodeRegisterItem(it.itemJson) }
            .filterNot { it.cover }
    }

    /** How fresh the cached register is: used to skip a prefetch made minutes ago. */
    suspend fun cachedAtMs(sessionId: String): Long? =
        store.register(scope, sessionId)?.takeIf { it.viewJson != null }?.fetchedAtMs

    /** Registers of this owner with marks or batches still waiting to be sent. */
    suspend fun sessionsToSend(): List<String> {
        val batches = store.allBatches()
            .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId && it.state == BatchState.QUEUED }
            .map { it.sessionId }
        val waiting = store.allMarks()
            .filter { it.accountKey == scope.accountKey && it.membershipId == scope.membershipId && it.batchId == null }
            .map { it.sessionId }
        return (batches + waiting).distinct()
    }
}
