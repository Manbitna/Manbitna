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
import com.manbitna.app.attendance.sync.ProposedCorrection
import com.manbitna.app.attendance.sync.SyncEngine
import com.manbitna.app.attendance.sync.SyncIndicatorState
import java.time.Instant
import java.util.UUID

/** State holder for MyRegistersScreen, RegisterScreen and CorrectionSheet (T109, T150). */
class RegisterViewModel(
    private val api: AttendanceApi,
    private val syncEngine: SyncEngine? = null,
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

    fun scopeHeaderKey(): String = if (register?.scope == "day") "register_scope_day" else "register_scope_session"

    suspend fun loadMine(from: String, to: String): Boolean = runCatchingProblem {
        myRegisters = api.listMyRegisters(from, to)
    }

    suspend fun open(sessionId: String): Boolean = runCatchingProblem {
        val v = api.getRegister(sessionId)
        register = v
        marks = v.roster.associate { it.studentId to it.mark }
        undoIds = emptyList()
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
        val next = marks.toMutableMap()
        unmarked.forEach { id ->
            next[id] = "present"
            syncEngine?.recordMark(v.session.id, id, "present")
        }
        marks = next
        undoIds = unmarked
        syncState = SyncIndicatorState.SAVED_LOCAL
        return unmarked
    }

    /** Reverts the last "mark remaining present" action only. */
    suspend fun undoMarkRemaining() {
        val v = register ?: return
        if (undoIds.isEmpty()) return
        val next = marks.toMutableMap()
        undoIds.forEach { id ->
            next[id] = null
            syncEngine?.recordMark(v.session.id, id, null)
        }
        marks = next
        undoIds = emptyList()
        syncState = SyncIndicatorState.SAVED_LOCAL
    }

    suspend fun submit(lateReason: String? = null): Boolean {
        val v = register ?: return false
        val missing = v.roster.map { it.studentId }.filter { marks[it] == null }
        if (missing.isNotEmpty()) {
            problem = ApiProblem(422, "roster_incomplete", "")
            return false
        }
        val engine = syncEngine ?: return false
        syncState = SyncIndicatorState.SUBMITTED_LOCAL
        engine.sealCurrentBatch(v.session.id, v.roster.map { it.studentId }, v.revision, lateReason)
        val outcome = engine.flush(v.session.id)
        syncState = outcome.indicator
        lastReceivedAt = outcome.receivedAt
        proposedCorrections = outcome.proposedCorrections
        return outcome.indicator == SyncIndicatorState.SENT
    }

    suspend fun correct(sessionId: String, studentId: String, fromMark: String?, toMark: String, reason: String): Boolean {
        if (reason.trim().length < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        return runCatchingProblem {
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
            if (res.rejected.isNotEmpty()) {
                problem = ApiProblem(409, res.rejected.first().reason, "")
            } else {
                marks = marks + (studentId to toMark)
            }
        }
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        problem = null
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        }
    }
}
