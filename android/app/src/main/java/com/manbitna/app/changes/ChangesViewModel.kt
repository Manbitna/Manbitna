package com.manbitna.app.changes

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CalendarException
import com.manbitna.app.api.ChangesPreview
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionChange
import com.manbitna.app.api.SessionView

/**
 * Thin state holder for US5 one-off session changes (`room`, `time`, `teacher`, `cancel`, `restore`, `add`)
 * and publishing drafted changes & calendar exceptions together or individually.
 */
class ChangesViewModel(private val api: SchedulingApi) {
    var loading by mutableStateOf(false)
        private set
    var sessions by mutableStateOf<List<SessionView>>(emptyList())
        private set
    var draftChanges by mutableStateOf<List<SessionChange>>(emptyList())
        private set
    var draftExceptions by mutableStateOf<List<CalendarException>>(emptyList())
        private set
    var selectedChangeIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var selectedExceptionIds by mutableStateOf<Set<String>>(emptySet())
        private set
    var preview by mutableStateOf<ChangesPreview?>(null)
        private set
    var lastPublished by mutableStateOf<ChangesPreview?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    fun clearProblem() {
        problem = null
    }

    /** True when reason satisfies the required non-trivial minimum before sending a draft change. */
    fun isReasonValid(reason: String): Boolean = reason.trim().length >= 3

    fun toggleChangeSelection(id: String) {
        selectedChangeIds = if (id in selectedChangeIds) selectedChangeIds - id else selectedChangeIds + id
    }

    fun toggleExceptionSelection(id: String) {
        selectedExceptionIds = if (id in selectedExceptionIds) selectedExceptionIds - id else selectedExceptionIds + id
    }

    suspend fun load(from: String, to: String) = runCatchingProblem {
        sessions = api.listSessions(from, to)
        draftChanges = api.listSessionChanges(status = "draft")
        draftExceptions = api.listCalendarExceptions(status = "draft")
        selectedChangeIds = draftChanges.map { it.id }.toSet()
        selectedExceptionIds = draftExceptions.map { it.id }.toSet()
        preview = null
    }

    suspend fun draftChange(
        kind: String,
        sessionId: String?,
        reason: String,
        roomId: String? = null,
        startTime: String? = null,
        endTime: String? = null,
        teacherId: String? = null,
        groupId: String? = null,
        sessionDate: String? = null,
    ): Boolean {
        if (!isReasonValid(reason)) {
            problem = ApiProblem(status = 422, code = "validation_failed", title = "", errors = mapOf("reason" to "required"))
            return false
        }
        return runCatchingProblem {
            val created = api.draftSessionChange(kind, sessionId, reason, roomId, startTime, endTime, teacherId, groupId, sessionDate)
            draftChanges = api.listSessionChanges(status = "draft")
            selectedChangeIds = selectedChangeIds + created.id
        }
    }

    suspend fun discardChange(id: String): Boolean = runCatchingProblem {
        api.discardSessionChange(id)
        draftChanges = api.listSessionChanges(status = "draft")
        selectedChangeIds = selectedChangeIds - id
    }

    suspend fun previewPublish(): Boolean = runCatchingProblem {
        preview = api.previewChangesPublish(selectedChangeIds.toList(), selectedExceptionIds.toList())
    }

    suspend fun publishSelected(): Boolean = runCatchingProblem {
        lastPublished = api.publishChanges(selectedChangeIds.toList(), selectedExceptionIds.toList())
        preview = null
        draftChanges = api.listSessionChanges(status = "draft")
        draftExceptions = api.listCalendarExceptions(status = "draft")
        selectedChangeIds = draftChanges.map { it.id }.toSet()
        selectedExceptionIds = draftExceptions.map { it.id }.toSet()
    }

    suspend fun withdrawException(id: String, reason: String): Boolean = runCatchingProblem {
        api.withdrawCalendarException(id, reason)
        draftExceptions = api.listCalendarExceptions(status = "draft")
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        loading = true
        problem = null
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        } finally {
            loading = false
        }
    }

    companion object {
        val ALL_KINDS = listOf("room", "time", "teacher", "cancel", "restore", "add")
    }
}
