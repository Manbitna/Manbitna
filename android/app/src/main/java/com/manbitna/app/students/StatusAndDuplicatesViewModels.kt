package com.manbitna.app.students

import com.manbitna.app.groups.GroupPick
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.DuplicatePair
import com.manbitna.api.students.DuplicateResolve
import com.manbitna.api.students.StatusChange
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentsApi

data class StatusSheetUiState(
    val busy: Boolean = false,
    val errorCode: String? = null,
    val errorMessage: String? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
    val updatedStudent: StudentDetail? = null,
)

/**
 * State holder for student status transitions (002 T109, T116; US5, FR-017, FR-018).
 */
class StatusSheetViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
) {
    var uiState by mutableStateOf(StatusSheetUiState())
        private set

    fun allowedTargets(current: StudentStatus): List<StudentStatus> = when (current) {
        StudentStatus.Applicant -> listOf(StudentStatus.Enrolled, StudentStatus.Withdrawn)
        StudentStatus.Enrolled -> listOf(StudentStatus.Withdrawn, StudentStatus.Graduated)
        StudentStatus.Withdrawn, StudentStatus.Graduated -> listOf(StudentStatus.Enrolled)
    }

    /** A sheet opens clean: what an earlier one said or did is not about this pupil. */
    fun open() {
        uiState = StatusSheetUiState()
    }

    /** Every move needs a reason but the approval of an applicant (FR-029). */
    fun reasonAccepted(from: StudentStatus, to: StudentStatus, reason: String): Boolean = reason.trim().length >= 3 ||
        (from == StudentStatus.Applicant && to == StudentStatus.Enrolled && reason.isBlank())

    fun submit(student: StudentDetail, to: StudentStatus, effectiveOn: String, reason: String, group: GroupPick = GroupPick()) {
        if (uiState.busy) return
        val errors = linkedMapOf<String, String>()
        if (effectiveOn.trim().isEmpty()) errors["effective_on"] = "validation_required"
        if (!reasonAccepted(student.status, to, reason)) errors["reason"] = "validation_reason_required"
        if (errors.isNotEmpty()) {
            uiState = uiState.copy(fieldErrors = errors)
            return
        }
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null, fieldErrors = emptyMap())
        when (
            val r = api.changeStudentStatus(
                membershipId,
                student.studentId,
                StatusChange(
                    to = to, effectiveOn = effectiveOn.trim(), reason = reason.trim(),
                    groupId = group.groupId.ifEmpty { null }, capacityOverrideReason = group.reason.trim().ifEmpty { null },
                ),
            )
        ) {
            is ApiResult.Ok -> uiState = uiState.copy(busy = false, updatedStudent = r.value)
            is ApiResult.Err -> uiState = uiState.copy(
                busy = false,
                errorCode = r.problem.code,
                errorMessage = r.problem.title,
                fieldErrors = if (r.problem.canOverride) mapOf("capacity_override_reason" to r.problem.title) else r.problem.errors,
            )
        }
    }
}

data class DuplicatesUiState(
    val pairs: List<DuplicatePair> = emptyList(),
    val nextCursor: String? = null,
    val total: Int = 0,
    val truncated: Boolean = false,
    val loading: Boolean = false,
    val resolving: Boolean = false,
    val errorCode: String? = null,
    val errorMessage: String? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
)

/**
 * State holder for advisory duplicate review (002 T109, T116; US5, FR-014, research R7).
 */
class DuplicatesViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
) {
    var uiState by mutableStateOf(DuplicatesUiState())
        private set

    fun load(cursor: String? = null) {
        uiState = uiState.copy(loading = true, errorCode = null, errorMessage = null)
        when (val r = api.listDuplicates(membershipId, cursor = cursor, limit = 25)) {
            is ApiResult.Ok -> {
                val items = if (cursor == null) r.value.items else uiState.pairs + r.value.items
                uiState = uiState.copy(pairs = items, nextCursor = r.value.nextCursor, total = r.value.total, truncated = r.value.truncated, loading = false)
            }
            is ApiResult.Err -> uiState = uiState.copy(loading = false, errorCode = r.problem.code, errorMessage = r.problem.title)
        }
    }

    fun resolve(pair: DuplicatePair, resolution: String, reason: String) {
        if (reason.trim().length < 3) {
            uiState = uiState.copy(fieldErrors = mapOf("reason" to "validation_reason_required"))
            return
        }
        uiState = uiState.copy(resolving = true, errorCode = null, errorMessage = null, fieldErrors = emptyMap())
        val req = DuplicateResolve(
            studentAId = pair.studentA.studentId,
            studentBId = pair.studentB.studentId,
            resolution = resolution,
            reason = reason.trim(),
        )
        when (val r = api.resolveDuplicate(membershipId, req)) {
            is ApiResult.Ok -> {
                val remaining = uiState.pairs.filterNot {
                    it.studentA.studentId == pair.studentA.studentId && it.studentB.studentId == pair.studentB.studentId
                }
                uiState = uiState.copy(resolving = false, pairs = remaining, total = uiState.total - (uiState.pairs.size - remaining.size))
            }
            is ApiResult.Err -> uiState = uiState.copy(
                resolving = false,
                errorCode = r.problem.code,
                errorMessage = r.problem.title,
                fieldErrors = r.problem.errors,
            )
        }
    }
}
