package com.manbitna.app.attendance

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.CorrectionOpDto
import com.manbitna.app.api.CorrectionRequestDto
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.RegisterViewDto
import com.manbitna.app.api.SyncConflictDto
import com.manbitna.app.api.isRetryable
import com.manbitna.app.attendance.sync.FlushOutcome
import com.manbitna.app.attendance.sync.ProposedCorrection
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import com.manbitna.app.attendance.sync.SyncScheduler
import com.manbitna.app.attendance.sync.prefetchRosters
import kotlinx.coroutines.CancellationException
import java.time.Instant
import java.util.UUID

/**
 * State holder for MyRegistersScreen, RegisterScreen and CorrectionSheet (004 T109, T150).
 *
 * With a [syncEngine] (015 FR-030, FR-031, FR-038), every tap is stored on the phone under the
 * owner's scope before the screen changes, so marks survive leaving the screen, rotation and a
 * restart: [open] merges the marks still waiting on the phone into the school's register, and
 * falls back to the copy saved on the phone when the school cannot be reached. [syncState] is
 * read back from the store, so "saved on this phone", "submitted from this phone" and "received"
 * stay true after a restart.
 */
class RegisterViewModel(
    private val api: AttendanceApi,
    private val syncEngine: SyncEngine? = null,
    private val scheduler: SyncScheduler = SyncScheduler.None,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
) {
    var myRegisters by mutableStateOf<List<MyRegisterItemDto>>(emptyList())
        private set
    var register by mutableStateOf<RegisterViewDto?>(null)
        private set
    var marks by mutableStateOf<Map<String, String?>>(emptyMap())
        private set
    var undoIds by mutableStateOf<List<String>>(emptyList())
        private set
    var syncState by mutableStateOf(SyncIndicatorState.SENT)
        private set
    var lastReceivedAt by mutableStateOf<String?>(null)
        private set
    var proposedCorrections by mutableStateOf<List<ProposedCorrection>>(emptyList())
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    /** Set while [register] is the copy saved on this phone (school unreachable): when it was fetched. */
    var savedCopyAtMs by mutableStateOf<Long?>(null)
        private set

    /** [myRegisters] is the list saved on this phone (school unreachable). */
    var listFromSavedCopy by mutableStateOf(false)
        private set

    /** Pupils the school still needs before it accepts the submission (004 R3 `roster_incomplete`). */
    var missingStudentIds by mutableStateOf<List<String>>(emptyList())
        private set

    /** Marks the school changed while this phone's were on their way; the school's marks were adopted. */
    var conflicts by mutableStateOf<List<SyncConflictDto>>(emptyList())
        private set

    /** Some unsent marks are older than 72 hours: send them or discard them (004 R4). */
    var staleUnsent by mutableStateOf(false)
        private set

    /** Marks of the open register the school has not acknowledged (any state). */
    var unsentMarks by mutableStateOf(0)
        private set

    /** For [myRegisters] rows: where each register's marks stand on this phone. */
    var localStates by mutableStateOf<Map<String, SyncIndicatorState>>(emptyMap())
        private set

    fun scopeHeaderKey(): String = if (register?.scope == "day") "register_scope_day" else "register_scope_session"

    /**
     * Loads the owner's registers. Without a connection, shows the list saved on this phone; the
     * open registers' rosters are then saved for offline use in the background of this call.
     */
    suspend fun loadMine(from: String, to: String): Boolean {
        problem = null
        val engine = syncEngine
        val items = try {
            api.listMyRegisters(from, to)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            if (engine != null && e.problem.isRetryable) {
                val saved = engine.cachedList(from, to)
                if (saved.isNotEmpty()) {
                    myRegisters = saved
                    listFromSavedCopy = true
                    localStates = statesOf(saved)
                    return true
                }
            }
            problem = e.problem
            return false
        }
        myRegisters = items
        listFromSavedCopy = false
        if (engine != null) {
            localStates = statesOf(items)
            engine.cacheList(items)
            prefetchRosters(engine, api, items, nowMs())
        }
        return true
    }

    /**
     * Opens a register: the school's copy with this phone's waiting marks on top; without a
     * connection, the copy saved on this phone (if still usable). A refusal removes the saved
     * roster and keeps unsent marks hidden until the owner decides.
     */
    suspend fun open(sessionId: String): Boolean {
        problem = null
        missingStudentIds = emptyList()
        conflicts = emptyList()
        val engine = syncEngine
        val fresh = try {
            api.getRegister(sessionId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            val p = e.problem
            if (engine != null && p.isRetryable) {
                val saved = engine.cachedView(sessionId)
                if (saved != null) {
                    show(saved.view, savedAt = saved.fetchedAtMs)
                    return true
                }
            }
            if (engine != null && p.status in ACCESS_ENDED) engine.forgetRoster(sessionId)
            if (register?.session?.id == sessionId) register = null
            problem = p
            refreshState(sessionId)
            return false
        }
        engine?.cacheView(fresh)
        show(fresh, savedAt = null)
        return true
    }

    private suspend fun show(view: RegisterViewDto, savedAt: Long?) {
        val onRoster = view.roster.mapTo(mutableSetOf()) { it.studentId }
        val school = view.roster.associate { it.studentId to it.mark }
        // A submitted register shows the school's marks; this phone's differing ones become proposals.
        val waiting = if (view.status == "submitted") emptyMap() else syncEngine?.pendingMarks(view.session.id).orEmpty()
        register = view
        marks = school + waiting.filterKeys { it in onRoster }
        undoIds = emptyList()
        savedCopyAtMs = savedAt
        refreshState(view.session.id)
    }

    /** Reads where the register's marks stand from the store (after a restart, or a background send). */
    suspend fun refreshState(sessionId: String? = register?.session?.id) {
        val engine = syncEngine ?: return
        val id = sessionId ?: return
        apply(engine.state(id))
    }

    private fun apply(outcome: FlushOutcome) {
        syncState = outcome.indicator
        outcome.receivedAt?.let { lastReceivedAt = it }
        proposedCorrections = outcome.proposedCorrections
        staleUnsent = outcome.hasStaleUnsent
        unsentMarks = outcome.unsentMarks
        if (outcome.conflicts.isNotEmpty()) conflicts = outcome.conflicts
    }

    suspend fun setMark(studentId: String, mark: String?) {
        val sid = register?.session?.id ?: return
        marks = marks + (studentId to mark)
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMark(sid, studentId, mark)
    }

    /** "Mark remaining present" touches ONLY unmarked pupils and stores their ids for undo (FR-014). */
    suspend fun markRemainingPresent(): List<String> {
        val v = register ?: return emptyList()
        val unmarked = v.roster.map { it.studentId }.filter { marks[it] == null }
        if (unmarked.isEmpty()) return emptyList()
        marks = marks + unmarked.associateWith { "present" }
        undoIds = unmarked
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMarks(v.session.id, unmarked.associateWith { "present" })
        return unmarked
    }

    /** Reverts the last "mark remaining present" action only. */
    suspend fun undoMarkRemaining() {
        val v = register ?: return
        if (undoIds.isEmpty()) return
        val reverted = undoIds.associateWith { null as String? }
        marks = marks + reverted
        undoIds = emptyList()
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMarks(v.session.id, reverted)
    }

    /**
     * Submits the register: one sealed batch with every waiting mark and the roster, queued for
     * the background job and tried at once. True only when the school accepted it (004 R3).
     */
    suspend fun submit(lateReason: String? = null): Boolean {
        val v = register ?: return false
        val missing = v.roster.map { it.studentId }.filter { marks[it] == null }
        if (missing.isNotEmpty()) {
            missingStudentIds = missing
            problem = ApiProblem(422, "roster_incomplete", "")
            return false
        }
        val engine = syncEngine ?: return false
        problem = null
        missingStudentIds = emptyList()
        syncState = SyncIndicatorState.SUBMITTED_LOCAL
        engine.sealCurrentBatch(v.session.id, v.roster.map { it.studentId }, v.revision, lateReason)
        scheduler.enqueue(engine.scope, v.session.id, expedited = true)
        return deliver(v.session.id)
    }

    /** "Try again": sends the register's queued marks now. */
    suspend fun retrySend(): Boolean {
        val sid = register?.session?.id ?: return false
        if (syncEngine == null) return false
        problem = null
        return deliver(sid)
    }

    /** The owner confirmed it: deletes this register's unsent marks from the phone and reloads it. */
    suspend fun discardUnsent() {
        val sid = register?.session?.id ?: return
        val engine = syncEngine ?: return
        engine.discardConfirmed(sid)
        proposedCorrections = emptyList()
        open(sid)
    }

    /** The app is in the foreground again: sends the open register's queued marks, refreshes its state. */
    suspend fun onResume() {
        val sid = register?.session?.id ?: return
        val engine = syncEngine ?: return
        if (engine.state(sid).retryable) deliver(sid) else refreshState(sid)
    }

    private suspend fun deliver(sessionId: String): Boolean {
        val engine = syncEngine ?: return false
        val outcome = engine.flush(sessionId)
        apply(outcome)
        conflicts = outcome.conflicts
        when {
            outcome.missing.isNotEmpty() -> {
                // The school's roster grew: show it (new pupils unmarked) with the marks waiting here.
                engine.cachedView(sessionId)?.let { show(it.view, savedCopyAtMs) }
                missingStudentIds = outcome.missing
                problem = outcome.lastProblem ?: ApiProblem(422, "roster_incomplete", "")
            }
            outcome.indicator == SyncIndicatorState.NEEDS_SIGN_IN ->
                problem = outcome.lastProblem ?: ApiProblem(401, outcome.problemCode ?: "unauthenticated", "")
            outcome.indicator == SyncIndicatorState.NEEDS_DISCARD_CONFIRM ->
                problem = outcome.lastProblem ?: ApiProblem(403, outcome.problemCode ?: "forbidden", "")
            outcome.proposedCorrections.isNotEmpty() -> {
                // Submitted elsewhere: show the school's register; this phone's marks are proposals.
                val proposals = outcome.proposedCorrections
                open(sessionId)
                proposedCorrections = proposals
                problem = outcome.lastProblem ?: ApiProblem(409, "register_submitted", "")
            }
        }
        return outcome.indicator == SyncIndicatorState.SENT
    }

    /**
     * Records one correction (004 R3). False with [problem] set when it was not recorded: a
     * refused op keeps its reason as the code (`mark_changed`, `correction_window_closed`, …) and,
     * when the school sent it, the current mark in `errors["current_mark"]`, which [marks] adopts.
     */
    suspend fun correct(sessionId: String, studentId: String, fromMark: String?, toMark: String, reason: String): Boolean {
        if (reason.trim().length < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        var recorded = false
        val reached = runCatchingProblem {
            val res = api.correctRegister(
                sessionId,
                CorrectionRequestDto(
                    batchId = UUID.randomUUID().toString(),
                    corrections = listOf(
                        CorrectionOpDto(
                            opId = UUID.randomUUID().toString(),
                            studentId = studentId,
                            fromMark = fromMark,
                            toMark = toMark,
                            reason = reason.trim(),
                            markedAt = Instant.now().toString(),
                        )
                    ),
                ),
            )
            val refusal = res.rejected.firstOrNull()
            if (refusal != null) {
                problem = ApiProblem(
                    status = 409,
                    code = refusal.reason,
                    title = "",
                    errors = refusal.currentMark?.let { mapOf("current_mark" to it) }.orEmpty(),
                )
                if (refusal.currentMark != null) marks = marks + (studentId to refusal.currentMark)
            } else {
                marks = marks + (studentId to toMark)
                recorded = true
            }
        }
        return reached && recorded
    }

    private suspend fun statesOf(items: List<MyRegisterItemDto>): Map<String, SyncIndicatorState> {
        val engine = syncEngine ?: return emptyMap()
        return items.associate { it.session.id to engine.state(it.session.id).indicator }
            .filterValues { it != SyncIndicatorState.SENT }
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        return try {
            block()
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            problem = e.problem
            false
        }
    }

    private companion object {
        val ACCESS_ENDED = setOf(403, 404, 410)
    }
}
