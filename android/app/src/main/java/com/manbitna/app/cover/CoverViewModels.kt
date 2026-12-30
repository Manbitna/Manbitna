package com.manbitna.app.cover

import com.manbitna.app.obs.Obs
import com.manbitna.app.obs.action
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.CandidateDto
import com.manbitna.app.api.CoverDecisionDto
import com.manbitna.app.api.CoverDecisionRequestDto
import com.manbitna.app.api.CoverOptionsDto
import com.manbitna.app.api.ProblemException

/** State holder for CoverOptionsSheet and CoverHistoryScreen (feature 004 US2 T079, T068). */
class CoverOptionsViewModel(private val api: AttendanceApi) {
    var loading by mutableStateOf(false)
        private set
    var options by mutableStateOf<CoverOptionsDto?>(null)
        private set
    var latestDecision by mutableStateOf<CoverDecisionDto?>(null)
        private set
    var conflictDetected by mutableStateOf(false)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    fun needsOverrideReason(candidate: CandidateDto): Boolean = candidate.overrideFlags.isNotEmpty()

    suspend fun loadOptions(sessionId: String): Boolean = runCatchingProblem {
        options = api.getCoverOptions(sessionId)
    }

    /** Confirms the absence, then reads the choices it opens (FR-042). */
    suspend fun confirmAbsence(absenceId: String, sessionId: String): Boolean = runCatchingProblem {
        api.confirmAbsence(absenceId)
        options = api.getCoverOptions(sessionId)
    }

    suspend fun decide(sessionId: String, request: CoverDecisionRequestDto, selectedCandidate: CandidateDto? = null): Boolean {
        Obs.telemetry.action("decide")
        conflictDetected = false
        if (request.kind == "assigned" && selectedCandidate != null) {
            if (selectedCandidate.blockedReasons.isNotEmpty()) {
                problem = ApiProblem(422, "substitute_unavailable", "")
                return false
            }
            if (needsOverrideReason(selectedCandidate) && (request.overrideReason?.trim()?.length ?: 0) < 3) {
                problem = ApiProblem(422, "override_reason_required", "")
                return false
            }
        }
        if (request.kind == "uncovered" && (request.note?.trim()?.length ?: 0) < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        if ((request.expectedDecisionId != null || options?.changeReasonRequired == true) && (request.changeReason?.trim()?.length ?: 0) < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        loading = true
        problem = null
        return try {
            latestDecision = api.decideCover(sessionId, request)
            true
        } catch (e: ProblemException) {
            problem = e.problem
            if (e.problem.code == "cover_conflict") {
                conflictDetected = true
                runCatching { options = api.getCoverOptions(sessionId) }
            }
            false
        } finally {
            loading = false
        }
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
}
