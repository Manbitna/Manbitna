package com.manbitna.app.students

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Confirmations
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.LinkChange
import com.manbitna.api.students.LinkEnd
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentsApi

data class LinkSheetsUiState(
    val busy: Boolean = false,
    val needsLastGuardianConfirmation: Boolean = false,
    /** 409 `no_payer_left` (FR-028): the sheet asks who pays, though it did not expect to. */
    val needsPayer: Boolean = false,
    val errorCode: String? = null,
    val errorMessage: String? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
    val updatedStudent: StudentDetail? = null,
)

/** Who pays once the only payer stops (FR-028): another guardian, nobody on purpose, or not said yet. */
data class PayerChoice(val guardianId: String? = null, val nobody: Boolean = false) {
    val said: Boolean get() = guardianId != null || nobody

    companion object {
        val Ask = PayerChoice()
    }
}

/** The guardians who could pay instead when [link] is the only payer; null when somebody else pays already. */
fun payersAfter(link: GuardianLinkView, all: List<GuardianLinkView>): List<GuardianLinkView>? {
    val others = all.filter { it.guardianId != link.guardianId }
    return others.takeIf { link.flags?.isPayer == true && others.none { it.flags?.isPayer == true } }
}

/**
 * State holder for guardian link operations (002 T093, T103; FR-007, US4):
 * effective-dated change, end (with 409 `last_guardian` confirmation resend), and priority reorder.
 */
class LinkSheetsViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
) {
    var uiState by mutableStateOf(LinkSheetsUiState())
        private set

    /** A sheet opens clean: what an earlier one said or did is not about this link. */
    fun open() {
        uiState = LinkSheetsUiState()
    }

    fun changeLink(
        studentId: String,
        guardianId: String,
        effectiveOn: String,
        reason: String,
        relationship: Relationship? = null,
        priority: Int? = null,
        receivesAttendance: Boolean? = null,
        canSeeCharges: Boolean? = null,
        isPayer: Boolean? = null,
        payer: PayerChoice = PayerChoice.Ask,
    ) {
        if (reason.trim().length < 3) {
            uiState = uiState.copy(fieldErrors = mapOf("reason" to "validation_reason_required"))
            return
        }
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null, fieldErrors = emptyMap())
        when (
            val r = api.changeGuardianLink(
                membershipId,
                studentId,
                guardianId,
                LinkChange(
                    effectiveOn = effectiveOn.trim(),
                    reason = reason.trim(),
                    relationship = relationship,
                    priority = priority,
                    receivesAttendance = receivesAttendance,
                    canSeeCharges = canSeeCharges,
                    isPayer = isPayer,
                    newPayerId = payer.guardianId,
                    confirmations = if (payer.nobody) Confirmations(leaveWithoutPayer = true) else null,
                ),
            )
        ) {
            is ApiResult.Ok -> uiState = uiState.copy(busy = false, updatedStudent = r.value)
            is ApiResult.Err -> uiState = uiState.copy(
                busy = false,
                needsPayer = uiState.needsPayer || r.problem.code == "no_payer_left",
                errorCode = r.problem.code,
                errorMessage = r.problem.title,
                fieldErrors = r.problem.errors,
            )
        }
    }

    fun endLink(
        studentId: String,
        guardianId: String,
        endsOn: String,
        reason: String,
        confirmLeaveWithoutGuardian: Boolean = false,
        payer: PayerChoice = PayerChoice.Ask,
    ) {
        if (reason.trim().length < 3) {
            uiState = uiState.copy(fieldErrors = mapOf("reason" to "validation_reason_required"))
            return
        }
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null, fieldErrors = emptyMap())
        val confirmations = Confirmations(
            leaveWithoutGuardian = true.takeIf { confirmLeaveWithoutGuardian },
            leaveWithoutPayer = true.takeIf { payer.nobody },
        )
        when (
            val r = api.endGuardianLink(
                membershipId,
                studentId,
                guardianId,
                LinkEnd(endsOn = endsOn.trim(), reason = reason.trim(), confirmations = confirmations, newPayerId = payer.guardianId),
            )
        ) {
            is ApiResult.Ok -> uiState = uiState.copy(
                busy = false,
                needsLastGuardianConfirmation = false,
                updatedStudent = r.value,
            )
            is ApiResult.Err -> {
                val needsConfirm = r.problem.status == 409 && "leave_without_guardian" in r.problem.needs
                uiState = uiState.copy(
                    busy = false,
                    needsLastGuardianConfirmation = needsConfirm,
                    needsPayer = uiState.needsPayer || r.problem.code == "no_payer_left",
                    errorCode = r.problem.code,
                    errorMessage = r.problem.title,
                    fieldErrors = r.problem.errors,
                )
            }
        }
    }

    fun moveGuardian(studentId: String, links: List<GuardianLinkView>, index: Int, delta: Int) {
        val target = index + delta
        if (index !in links.indices || target !in links.indices) return
        val reordered = links.map { it.guardianId }.toMutableList()
        val moved = reordered.removeAt(index)
        reordered.add(target, moved)
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null)
        when (val r = api.reorderGuardianLinks(membershipId, studentId, reordered)) {
            is ApiResult.Ok -> uiState = uiState.copy(busy = false, updatedStudent = r.value)
            is ApiResult.Err -> uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
        }
    }
}
