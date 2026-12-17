package com.manbitna.app.checkin

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.RecentScanDto
import com.manbitna.app.api.ScanChoiceDto
import com.manbitna.app.api.ScanTargetDto
import java.util.UUID
import kotlinx.coroutines.CancellationException

sealed interface CheckInState {
    data object Ready : CheckInState
    data object Sending : CheckInState
    data object Unavailable : CheckInState
    /** The grant to scan is gone: the camera stops and the screen explains (M05). */
    data object Revoked : CheckInState
    data class Answered(val outcome: String, val studentName: String?, val target: ScanTargetDto? = null) : CheckInState
    /** Two or more registers fit the card: nothing is written until the operator picks one. */
    data class Choose(val choices: List<ScanChoiceDto>, val studentName: String?, val stale: Boolean) : CheckInState
    /** The answer never arrived: repeating the same scan id asks what the school recorded. */
    data object Uncertain : CheckInState
    data class Failed(val problem: ApiProblem) : CheckInState
}

/** One scanner: the entrance when [sessionId] is null, otherwise one register (027 entrance-scan, 028 M05). */
class CheckInViewModel(
    private val api: AttendanceApi,
    private val sessionId: String?,
    private val onSignInExpired: () -> Unit = {},
) {
    var state by mutableStateOf<CheckInState>(CheckInState.Ready)
        private set
    var recent by mutableStateOf<List<RecentScanDto>>(emptyList())
        private set
    var recentCount by mutableStateOf(0)
        private set

    private var pending: Pending? = null
    private var lastCode: String? = null

    private data class Pending(val scanId: String, val code: String, val session: String?)

    val entrance: Boolean get() = sessionId == null
    /** Whether the camera should be looking: not while a result needs the operator or the grant is gone. */
    val capturing: Boolean get() = state is CheckInState.Ready || state is CheckInState.Answered || state is CheckInState.Failed

    fun unavailable() {
        state = CheckInState.Unavailable
    }

    /** Dismissing a choice writes nothing. */
    fun dismiss() {
        pending = null
        state = CheckInState.Ready
    }

    suspend fun scanned(code: String) {
        if (!capturing) return
        send(Pending(UUID.randomUUID().toString(), code, null))
    }

    suspend fun choose(choice: ScanChoiceDto) {
        val code = lastCode ?: return
        if (state !is CheckInState.Choose) return
        send(Pending(UUID.randomUUID().toString(), code, choice.sessionId))
    }

    /** Asks again with the scan id that got no answer; the school answers with what it stored. */
    suspend fun reconcile() {
        pending?.let { send(it) }
    }

    private suspend fun send(request: Pending) {
        state = CheckInState.Sending
        lastCode = request.code
        pending = request
        try {
            val result = if (sessionId != null) api.checkIn(request.scanId, sessionId, request.code)
            else api.entranceCheckIn(request.scanId, request.code, request.session)
            pending = null
            state = when (result.outcome) {
                "not_authorised" -> { recent = emptyList(); recentCount = 0; CheckInState.Revoked }
                "choose" -> CheckInState.Choose(result.choices, result.studentName, stale = false)
                "stale_choice" ->
                    if (result.choices.isEmpty()) CheckInState.Answered("no_session", null)
                    else CheckInState.Choose(result.choices, result.studentName, stale = true)
                else -> CheckInState.Answered(result.outcome, result.studentName, result.target)
            }
            if (result.outcome == "accepted" || result.outcome == "already_recorded") loadRecent()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (e: ProblemException) {
            pending = null
            state = CheckInState.Failed(e.problem)
            if (e.problem.status == 401) onSignInExpired()
        } catch (_: Exception) {
            state = CheckInState.Uncertain
        }
    }

    /** The recent accepted scans of this context only; a refusal just leaves the list empty. */
    suspend fun loadRecent() {
        try {
            val page = api.recentScans(entrance, sessionId)
            recent = page.items
            recentCount = page.count
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            // The list is a convenience; the scan result above is the truth.
        }
    }

    /** Identity or grant change: nothing protected stays on screen. */
    fun clear() {
        pending = null
        lastCode = null
        recent = emptyList()
        recentCount = 0
        state = CheckInState.Ready
    }
}
