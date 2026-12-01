package com.manbitna.app.guardians

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ConflictMatch
import com.manbitna.api.students.Confirmations
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.GuardianVerify
import com.manbitna.api.students.NumberChange
import com.manbitna.api.students.StudentsApi
import com.manbitna.api.students.VerificationDocument

data class NumberSheetUiState(
    val phone: String = "",
    val reason: String = "",
    val busy: Boolean = false,
    val needsSharedPhoneConfirmation: Boolean = false,
    val sharedMatches: List<ConflictMatch> = emptyList(),
    val errorCode: String? = null,
    val errorMessage: String? = null,
    val fieldErrors: Map<String, String> = emptyMap(),
    val updatedGuardian: GuardianDetail? = null,
)

/**
 * State holder for guardian number changes and desk verification (002 T093, T103; FR-007, FR-008):
 * shared-phone 409 confirmation flow, reason enforcement, and permission-gated number verification
 * (never accepting a document number).
 */
class NumberSheetViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
    private val canManageNumber: Boolean = true,
) {
    var uiState by mutableStateOf(NumberSheetUiState())
        private set

    fun update(phone: String = uiState.phone, reason: String = uiState.reason) {
        uiState = uiState.copy(
            phone = phone,
            reason = reason,
            needsSharedPhoneConfirmation = false,
            sharedMatches = emptyList(),
            errorCode = null,
            errorMessage = null,
            fieldErrors = emptyMap(),
        )
    }

    fun submitNumberChange(guardianId: String, confirmSharedPhone: Boolean = false) {
        if (!canManageNumber) {
            uiState = uiState.copy(errorCode = "forbidden", errorMessage = "forbidden")
            return
        }
        val errors = linkedMapOf<String, String>()
        if (uiState.phone.trim().isEmpty()) errors["phone"] = "validation_required"
        if (uiState.reason.trim().length < 3) errors["reason"] = "validation_reason_required"
        if (errors.isNotEmpty()) {
            uiState = uiState.copy(fieldErrors = errors)
            return
        }

        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null, fieldErrors = emptyMap())
        val confirmations = if (confirmSharedPhone) Confirmations(sharedPhone = true) else null
        when (
            val r = api.changeGuardianNumber(
                membershipId,
                guardianId,
                NumberChange(phone = uiState.phone.trim(), reason = uiState.reason.trim(), confirmations = confirmations),
            )
        ) {
            is ApiResult.Ok -> uiState = uiState.copy(
                busy = false,
                needsSharedPhoneConfirmation = false,
                sharedMatches = emptyList(),
                updatedGuardian = r.value,
            )
            is ApiResult.Err -> {
                val shared = r.problem.status == 409 && "shared_phone" in r.problem.needs
                uiState = uiState.copy(
                    busy = false,
                    needsSharedPhoneConfirmation = shared,
                    sharedMatches = if (shared) r.problem.matches else emptyList(),
                    errorCode = r.problem.code,
                    errorMessage = r.problem.title,
                    fieldErrors = r.problem.errors,
                )
            }
        }
    }

    fun submitDeskVerification(
        guardianId: String,
        document: VerificationDocument,
        verifyNumber: Boolean,
        studentIds: List<String>? = null,
    ) {
        if (verifyNumber && !canManageNumber) {
            uiState = uiState.copy(errorCode = "forbidden", errorMessage = "forbidden")
            return
        }
        uiState = uiState.copy(busy = true, errorCode = null, errorMessage = null)
        when (
            val r = api.verifyGuardian(
                membershipId,
                guardianId,
                GuardianVerify(
                    document = document,
                    verifyNumber = verifyNumber && canManageNumber,
                    studentIds = studentIds,
                ),
            )
        ) {
            is ApiResult.Ok -> uiState = uiState.copy(busy = false, updatedGuardian = r.value)
            is ApiResult.Err -> uiState = uiState.copy(busy = false, errorCode = r.problem.code, errorMessage = r.problem.title)
        }
    }
}
