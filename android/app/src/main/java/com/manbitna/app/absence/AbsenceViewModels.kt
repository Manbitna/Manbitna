package com.manbitna.app.absence

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.AbsenceDto
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.ProblemException
import java.time.Instant

/** State holder for teacher self-report and office on-behalf absence entry (feature 004 US1 T059, T060). */
class ReportAbsenceViewModel(private val api: AttendanceApi) {
    var submitting by mutableStateOf(false)
        private set
    var created by mutableStateOf<AbsenceDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set
    /** An affected session has started: only the school knows, so it says so once and the form then asks why (FR-011). */
    var lateReasonNeeded by mutableStateOf(false)
        private set

    suspend fun submit(
        staffId: String? = null,
        startsAt: String,
        endsAt: String,
        reason: String? = null,
        lateReason: String? = null,
        /** The teacher's own report being changed while nobody confirmed it (FR-043). */
        absenceId: String? = null,
    ): Boolean {
        val start = runCatching { Instant.parse(startsAt) }.getOrNull()
        val end = runCatching { Instant.parse(endsAt) }.getOrNull()
        if (start == null || end == null || !end.isAfter(start)) {
            problem = ApiProblem(422, "validation_failed", "")
            return false
        }
        if (lateReasonNeeded && (lateReason?.trim()?.length ?: 0) < 3) {
            problem = ApiProblem(422, "late_reason_required", "")
            return false
        }
        submitting = true
        problem = null
        return try {
            created = if (absenceId != null) api.updateAbsence(absenceId, startsAt, endsAt, reason?.trim().orEmpty())
            else api.reportAbsence(staffId, startsAt, endsAt, reason?.trim()?.takeIf { it.isNotEmpty() }, lateReason?.trim()?.takeIf { it.isNotEmpty() })
            true
        } catch (e: ProblemException) {
            problem = e.problem
            if (e.problem.code == "late_reason_required" || "late_reason" in e.problem.errors) lateReasonNeeded = true
            false
        } finally {
            submitting = false
        }
    }
}

/** State holder for teacher "My absences" and office/coordinator absences list & detail (T059, T060). */
class AbsencesViewModel(private val api: AttendanceApi) {
    var loading by mutableStateOf(false)
        private set
    var items by mutableStateOf<List<AbsenceDto>>(emptyList())
        private set
    var detail by mutableStateOf<AbsenceDto?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    suspend fun loadList(status: String? = null, staffId: String? = null): Boolean = runCatchingProblem {
        items = api.listAbsences(status, staffId)
    }

    suspend fun loadDetail(absenceId: String): Boolean = runCatchingProblem {
        detail = api.getAbsence(absenceId)
    }

    suspend fun confirm(absenceId: String): Boolean {
        val confirmed = runCatchingProblem { detail = api.confirmAbsence(absenceId) }
        val refusal = problem
        if (!confirmed && (refusal?.code == "absence_status_invalid" || refusal?.status == 403)) {
            detail = null
            loadDetail(absenceId)
            problem = refusal
        }
        return confirmed
    }

    suspend fun withdraw(absenceId: String, reason: String): Boolean {
        if (reason.trim().length < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        return runCatchingProblem { detail = api.withdrawAbsence(absenceId, reason.trim()) }
    }

    suspend fun amend(absenceId: String, startsAt: String, endsAt: String, reason: String?, changeReason: String): Boolean {
        if (changeReason.trim().length < 3) {
            problem = ApiProblem(422, "reason_required", "")
            return false
        }
        return runCatchingProblem { detail = api.amendAbsence(absenceId, startsAt, endsAt, reason, changeReason.trim()) }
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
