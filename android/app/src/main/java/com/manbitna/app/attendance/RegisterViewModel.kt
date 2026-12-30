package com.manbitna.app.attendance

import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.action
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.BehaviourNewNotes
import com.manbitna.app.attendance.local.BatchState
import com.manbitna.app.behaviour.NoteDelivery
import com.manbitna.app.behaviour.OutboxNoteEntity
import com.manbitna.app.behaviour.problem
import com.manbitna.app.checkin.CheckInViewModel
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
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.time.Instant
import java.time.LocalDateTime
import java.time.OffsetDateTime
import java.util.UUID

/** The list a register belongs to (004 FR-028): `todo`, `upcoming`, `closed` or `sent`. */
val MyRegisterItemDto.listView: String
    get() = when {
        status == "submitted" -> "sent"
        view != null -> view
        else -> if (canWrite) "todo" else "closed"
    }

/** A row saved earlier, as it reads at [now]: a session that has started since is no longer upcoming. */
internal fun MyRegisterItemDto.at(now: LocalDateTime): MyRegisterItemDto {
    if (view != "upcoming" || !canWrite) return this
    val start = runCatching { LocalDateTime.parse("${session.sessionDate}T${session.startTime.take(5)}") }.getOrNull()
    return if (start != null && start <= now) copy(view = "todo") else this
}

/** Unsent, and the time to write it is over (004 FR-028): the page says that the administration records it. */
val RegisterViewDto.closed: Boolean
    get() = !can.write && status != "submitted" && runCatching {
        !OffsetDateTime.parse(correctionWindowEndsAt).isAfter(OffsetDateTime.parse(serverTime))
    }.getOrDefault(false)

/**
 * State holder for MyRegistersScreen, RegisterScreen and CorrectionSheet (004 T109, T150).
 *
 * With a [syncEngine] (015 FR-024, FR-030, FR-031, FR-038), every tap is stored on the phone under
 * the owner's scope, so marks survive leaving the screen, rotation and a restart, and is then
 * delivered to the school as a draft: in this screen's [deliveryScope] after a short pause, and
 * by a background job that survives the app closing. [open] merges the marks still waiting on the
 * phone into the school's register and falls back to the copy saved on the phone when the school
 * cannot be reached. [syncState], [lastReceivedAt] and [schoolStatus] are read back from the store,
 * so "saved on this phone", "draft received by the school" and "final register accepted" stay
 * true after a restart; the register is final only when the school says `submitted`.
 */
class RegisterViewModel(
    private val api: AttendanceApi,
    private val syncEngine: SyncEngine? = null,
    private val scheduler: SyncScheduler = SyncScheduler.None,
    private val nowMs: () -> Long = { System.currentTimeMillis() },
    /** Where taps are delivered as drafts while the app is open; null leaves it to the scheduler. */
    private val deliveryScope: CoroutineScope? = null,
    /** Pause after a tap before its draft is sent, so the next taps travel in the same batch. */
    private val draftDelayMs: Long = DRAFT_DELAY_MS,
    /** Told when the school answers 401: the app re-checks the session and asks for sign-in. */
    private val onSignInExpired: () -> Unit = {},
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

    /** Changes the school refused (004 FR-026): its marks were adopted, and the person has not marked these pupils again. */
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

    /** The open register's status at the school when it last answered (`in_progress`, `submitted`, …). */
    var schoolStatus by mutableStateOf<String?>(null)
        private set

    /** The school accepted the final register (never true for a draft, FR-024). */
    val finalAccepted: Boolean get() = schoolStatus == "submitted"

    /** Every mark on the phone reached the school, and the register is still open there: a received draft. */
    val draftReceived: Boolean
        get() = syncState == SyncIndicatorState.SENT && lastReceivedAt != null && !finalAccepted

    fun cardScanner(sessionId: String) = CheckInViewModel(api, sessionId, onSignInExpired)

    /** The register last asked for, also when the school refused it (for [discardUnsent]). */
    private var openedSessionId: String? = null

    /** The pending draft delivery of this screen, if any. */
    private var draftJob: Job? = null

    fun scopeHeaderKey(): String = if (register?.scope == "day") "register_scope_daily" else "register_scope_session"

    /**
     * Loads the owner's registers; the school picks the days (FR-028). Without a connection, shows the
     * list saved on this phone, as it reads at [now] (school time); the open registers' rosters are
     * then saved for offline use in the background of this call.
     */
    suspend fun loadMine(now: LocalDateTime): Boolean {
        problem = null
        val engine = syncEngine
        val items = try {
            api.listMyRegisters()
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            if (engine != null && e.problem.isRetryable) {
                val saved = engine.cachedList().map { it.at(now) }
                if (saved.isNotEmpty()) {
                    myRegisters = saved
                    listFromSavedCopy = true
                    localStates = statesOf(saved)
                    return true
                }
            }
            problem = e.problem
            if (e.problem.status == 401) onSignInExpired()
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
        openedSessionId = sessionId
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
            // Lost eligibility (ended cover or role): the roster leaves the phone, the marks stay
            // as blocked work until the owner discards them.
            if (engine != null && p.status in ACCESS_ENDED) engine.refused(sessionId, p.code)
            if (register?.session?.id == sessionId) register = null
            problem = p
            lastReceivedAt = null
            schoolStatus = null
            refreshState(sessionId)
            if (p.status == 401) onSignInExpired()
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
        lastReceivedAt = null
        schoolStatus = view.status
        refreshState(view.session.id)
        // Marks left waiting by a closed app or a restart travel now, as a draft.
        if (syncEngine?.hasWaitingMarks(view.session.id) == true) scheduleDraft(view.session.id)
    }

    /** Reads where the register's marks stand from the store (after a restart, or a background send). */
    suspend fun refreshState(sessionId: String? = register?.session?.id) {
        val engine = syncEngine ?: return
        val id = sessionId ?: return
        apply(engine.state(id))
        adoptConflicts(id)
        refreshNotes(id) // 040 behaviour notes
    }

    private fun apply(outcome: FlushOutcome) {
        syncState = outcome.indicator
        outcome.receivedAt?.let { lastReceivedAt = it }
        proposedCorrections = outcome.proposedCorrections
        staleUnsent = outcome.hasStaleUnsent
        unsentMarks = outcome.unsentMarks
        conflicts = outcome.conflicts
        outcome.schoolStatus?.let { status ->
            schoolStatus = status
            // Only the school's acceptance of the final register makes it read-only (FR-024).
            val open = register
            if (status == "submitted" && open != null && open.status != "submitted") {
                register = open.copy(status = "submitted", can = open.can.copy(write = false, submit = false))
            }
        }
    }

    /** Shows the school's mark where it refused this phone's, unless a newer tap is on its way (FR-026). */
    private suspend fun adoptConflicts(sessionId: String) {
        if (conflicts.isEmpty() || register?.session?.id != sessionId) return
        val pending = syncEngine?.pendingMarks(sessionId).orEmpty()
        val school = conflicts.filter { it.studentId !in pending }.associate { it.studentId to it.serverMark }
        marks = marks + school.filterKeys { it in marks }
        undoIds = undoIds - school.keys
    }

    suspend fun setMark(studentId: String, mark: String?) {
        val sid = register?.session?.id ?: return
        val shown = marks[studentId]
        marks = marks + (studentId to mark)
        conflicts = conflicts.filter { it.studentId != studentId }
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMark(sid, studentId, mark, shown)
        scheduleDraft(sid)
    }

    /**
     * "Mark remaining present" touches ONLY unmarked pupils and stores their ids for undo (FR-014). A pupil whose
     * family announced the absence stays unmarked for the teacher to choose (059 FR-008).
     */
    suspend fun markRemainingPresent(): List<String> {
        val v = register ?: return emptyList()
        val unmarked = v.roster.filter { !it.announced }.map { it.studentId }.filter { marks[it] == null }
        if (unmarked.isEmpty()) return emptyList()
        marks = marks + unmarked.associateWith { "present" }
        undoIds = unmarked
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMarks(v.session.id, unmarked.associateWith { "present" })
        scheduleDraft(v.session.id)
        return unmarked
    }

    /** Reverts the last "mark remaining present" action only. */
    suspend fun undoMarkRemaining() {
        val v = register ?: return
        if (undoIds.isEmpty()) return
        // A card scanned since the fill is the school's mark, not ours to take back (028 FR-026).
        val scanned = v.roster.filter { it.source?.startsWith("check_in_") == true }.mapTo(mutableSetOf()) { it.studentId }
        // Nor is a mark the teacher set since.
        val reverted = undoIds.filter { it !in scanned && marks[it] == "present" }.associateWith { null as String? }
        marks = marks + reverted
        undoIds = emptyList()
        syncState = SyncIndicatorState.SAVED_LOCAL
        syncEngine?.recordMarks(v.session.id, reverted, reverted.mapValues { "present" })
        scheduleDraft(v.session.id)
    }

    /**
     * Makes sure stored taps reach the school as a draft (015 FR-024/FR-031): a background job is
     * always scheduled (it survives the app closing; the worker seals whatever waits, under this
     * owner), and while this screen's scope lives, a delivery runs after a short pause.
     */
    private fun scheduleDraft(sessionId: String) {
        val engine = syncEngine ?: return
        scheduler.enqueue(engine.scope, sessionId)
        val scope = deliveryScope ?: return
        if (draftJob?.isActive == true) return
        draftJob = scope.launch {
            do {
                delay(draftDelayMs)
                val delivered = deliver(sessionId).indicator == SyncIndicatorState.SENT
            } while (delivered && engine.hasWaitingMarks(sessionId))
        }
    }

    /**
     * Submits the register: one sealed batch with every waiting mark and the roster, queued for
     * the background job and tried at once. True only when the school accepted it (004 R3): a
     * refused change the person has not seen yet is shown instead, and nothing is submitted (FR-026).
     */
    suspend fun submit(lateReason: String? = null): Boolean {
        Obs.telemetry.action("register_save")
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
        if (!engine.sealSubmission(v.session.id, v.roster.map { it.studentId }, v.revision, lateReason, seen = conflicts)) {
            refreshState(v.session.id)
            return false
        }
        scheduler.enqueue(engine.scope, v.session.id, expedited = true)
        val outcome = deliver(v.session.id)
        return outcome.schoolStatus == "submitted" && outcome.lastProblem == null && outcome.indicator == SyncIndicatorState.SENT
    }

    /** "Try again": sends the register's queued marks now. */
    suspend fun retrySend(): Boolean {
        val sid = register?.session?.id ?: return false
        if (syncEngine == null) return false
        problem = null
        return deliver(sid).indicator == SyncIndicatorState.SENT
    }

    /**
     * The owner confirmed it: deletes this register's unsent marks from the phone and reloads it.
     * Also works after the school refused the register (ended cover or role).
     */
    suspend fun discardUnsent() {
        val sid = register?.session?.id ?: openedSessionId ?: return
        val engine = syncEngine ?: return
        engine.discardConfirmed(sid)
        proposedCorrections = emptyList()
        unsentMarks = 0
        open(sid)
    }

    /** The school answered for some register: shows what that changed in the open one, without a tap. */
    suspend fun onAnswered() {
        val open = register ?: return
        val status = syncEngine?.state(open.session.id)?.schoolStatus
        if (status == "submitted" && open.status != "submitted") open(open.session.id) else refreshState(open.session.id)
    }

    /** The app is in the foreground again: sends the open register's waiting marks, refreshes its state. */
    suspend fun onResume() {
        val sid = register?.session?.id ?: return
        val engine = syncEngine ?: return
        if (engine.state(sid).retryable) deliver(sid) else refreshState(sid)
    }

    /**
     * Sends the register's waiting marks and batches now. The screen's state follows only while
     * this register is the one shown; a register the teacher left is still delivered.
     */
    private suspend fun deliver(sessionId: String): FlushOutcome {
        val engine = syncEngine ?: return FlushOutcome(SyncIndicatorState.FAILED)
        val outcome = engine.flush(sessionId)
        if (register?.session?.id != sessionId) return outcome
        apply(outcome)
        adoptConflicts(sessionId)
        refreshNotes(sessionId) // 040 behaviour notes
        when {
            outcome.missing.isNotEmpty() -> {
                // The school's roster grew: show it (new pupils unmarked) with the marks waiting
                // here. Its names come from the school's answer itself (no copy for a substitute).
                val schoolRoster = outcome.lastProblem?.roster.orEmpty()
                val current = register
                if (schoolRoster.isNotEmpty() && current != null) {
                    val known = current.roster.associateBy { it.studentId }
                    show(current.copy(roster = schoolRoster.map { it.copy(mark = known[it.studentId]?.mark) }), savedCopyAtMs)
                } else {
                    engine.cachedView(sessionId)?.let { show(it.view, savedCopyAtMs) }
                }
                missingStudentIds = outcome.missing
                problem = outcome.lastProblem ?: ApiProblem(422, "roster_incomplete", "")
            }
            outcome.indicator == SyncIndicatorState.NEEDS_SIGN_IN -> {
                problem = outcome.lastProblem ?: ApiProblem(401, outcome.problemCode ?: "unauthenticated", "")
                onSignInExpired()
            }
            outcome.indicator == SyncIndicatorState.NEEDS_DISCARD_CONFIRM ->
                problem = outcome.lastProblem ?: ApiProblem(403, outcome.problemCode ?: "forbidden", "")
            outcome.lastProblem?.code == "register_submitted" || outcome.proposedCorrections.isNotEmpty() -> {
                // Submitted elsewhere: show the school's register; this phone's marks that differ are proposals.
                open(sessionId)
                problem = outcome.lastProblem ?: ApiProblem(409, "register_submitted", "")
            }
        }
        return outcome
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

    // 040 behaviour notes --------------------------------------------------------------------------

    /** Notes of the open register still on this phone: waiting to be sent, or refused with their reason. */
    var queuedNotes by mutableStateOf<List<OutboxNoteEntity>>(emptyList())
        private set

    /** Notes this phone delivered for the open register, per pupil (FR-002's count on the row). */
    private var sentNoteCounts by mutableStateOf<Map<String, Int>>(emptyMap())
    private var notesSessionId: String? = null

    /** The row's count: notes written for [studentId] in this lesson from this phone, sent or waiting. */
    // The screen prefers the school's per-lesson count (listBehaviourLessonCounts); this is its offline stand-in.
    fun noteCount(studentId: String): Int =
        (sentNoteCounts[studentId] ?: 0) + queuedNotes.count { it.studentId == studentId && it.state != BatchState.BLOCKED }

    /**
     * Sends a note written from the open register (FR-003): it is stored with the register's marks and sent
     * after them, so marks are never lost and the note reaches the school once. A refusal of what was written
     * (422) comes back for the sheet to show and is not kept; any other refusal stays with its reason.
     */
    suspend fun sendBehaviourNotes(notes: BehaviourNewNotes, online: suspend (BehaviourNewNotes) -> Unit): NoteDelivery {
        val sid = register?.session?.id ?: return NoteDelivery.Refused(ApiProblem(404, "not_found", ""))
        val engine = syncEngine
        if (engine == null) {
            return try {
                online(notes)
                notes.notes.forEach { countSent(it.studentId) }
                NoteDelivery.Sent
            } catch (e: CancellationException) {
                throw e
            } catch (e: ProblemException) {
                NoteDelivery.Refused(e.problem)
            }
        }
        engine.queueNote(sid, notes)
        queuedNotes = engine.queuedNotes(sid)
        deliver(sid)
        val ids = notes.notes.mapTo(mutableSetOf()) { it.clientNoteId }
        val left = engine.queuedNotes(sid).filter { it.clientNoteId in ids }
        val blocked = left.firstOrNull { it.state == BatchState.BLOCKED }
        val result = when {
            left.isEmpty() -> NoteDelivery.Sent
            blocked != null && blocked.problemStatus == 422 -> {
                left.forEach { discardBehaviourNote(it.clientNoteId) } // not counted as sent
                NoteDelivery.Refused(blocked.problem())
            }
            blocked != null -> NoteDelivery.Kept(blocked.problem())
            else -> {
                scheduler.enqueue(engine.scope, sid)
                NoteDelivery.Queued
            }
        }
        refreshNotes(sid)
        return result
    }

    /** The teacher confirmed it: forgets a refused note kept on this phone. */
    suspend fun discardBehaviourNote(clientNoteId: String) {
        val engine = syncEngine ?: return
        engine.discardNote(clientNoteId)
        queuedNotes = queuedNotes.filterNot { it.clientNoteId == clientNoteId }
    }

    private fun countSent(studentId: String) {
        sentNoteCounts = sentNoteCounts + (studentId to (sentNoteCounts[studentId] ?: 0) + 1)
    }

    /** Re-reads the open register's notes; the ones that left the queue were sent (by this screen or the job). */
    private suspend fun refreshNotes(sessionId: String) {
        val engine = syncEngine ?: return
        if (register?.session?.id != sessionId) return
        if (notesSessionId != sessionId) {
            notesSessionId = sessionId
            sentNoteCounts = emptyMap()
            queuedNotes = engine.queuedNotes(sessionId)
            return
        }
        val now = engine.queuedNotes(sessionId)
        queuedNotes.filter { old -> now.none { it.clientNoteId == old.clientNoteId } }.forEach { countSent(it.studentId) }
        queuedNotes = now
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
            if (e.problem.status == 401) onSignInExpired()
            false
        }
    }

    private companion object {
        val ACCESS_ENDED = setOf(403, 404, 410)

        /** A short pause gathers a burst of taps into one draft batch (004 R3: no request per tap). */
        const val DRAFT_DELAY_MS = 2_000L
    }
}
