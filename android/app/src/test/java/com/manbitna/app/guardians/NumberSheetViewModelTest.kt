package com.manbitna.app.guardians

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ConflictMatch
import com.manbitna.api.students.GuardianDetail
import com.manbitna.api.students.GuardianSummary
import com.manbitna.api.students.GuardianVerify
import com.manbitna.api.students.NumberChange
import com.manbitna.api.students.VerificationDocument
import com.manbitna.app.students.FakeStudentsApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for [NumberSheetViewModel] (002 T093): shared-phone 409, reason, contact_visibility gate. */
class NumberSheetViewModelTest {

    private fun guardian(id: String = "g-1") =
        GuardianDetail(guardianId = id, personId = "gp-1", nameAr = "فاطمة")

    @Test
    fun sharedPhone409PromptsConfirmationAndResends() {
        val sent = mutableListOf<NumberChange>()
        val api = object : FakeStudentsApi() {
            override fun changeGuardianNumber(
                membershipId: String,
                guardianId: String,
                request: NumberChange,
            ): ApiResult<GuardianDetail> {
                sent.add(request)
                return if (request.confirmations?.sharedPhone != true) {
                    ApiResult.Err(
                        ApiProblem(
                            title = "رقم مشترك",
                            status = 409,
                            code = "phone_in_use",
                            needs = listOf("shared_phone"),
                            matches = listOf(
                                ConflictMatch(
                                    kind = "guardian",
                                    basis = "phone",
                                    guardian = GuardianSummary("g-2", "gp-2", nameAr = "حكيم"),
                                ),
                            ),
                        ),
                    )
                } else {
                    ApiResult.Ok(guardian(guardianId))
                }
            }
        }

        val vm = NumberSheetViewModel(api, "m-desk", canManageNumber = true)
        vm.update(phone = "0555660077", reason = "رقم جديد للأسرة")
        vm.submitNumberChange("g-1")

        assertTrue(vm.uiState.needsSharedPhoneConfirmation)
        assertEquals(1, vm.uiState.sharedMatches.size)

        vm.submitNumberChange("g-1", confirmSharedPhone = true)
        assertFalse(vm.uiState.needsSharedPhoneConfirmation)
        assertNotNull(vm.uiState.updatedGuardian)
        assertEquals(true, sent.last().confirmations?.sharedPhone)
    }

    @Test
    fun withoutContactVisibilityNumberActionsAreRefusedButIdentityVerifyWorks() {
        var verifySent: GuardianVerify? = null
        val api = object : FakeStudentsApi() {
            override fun verifyGuardian(
                membershipId: String,
                guardianId: String,
                request: GuardianVerify,
            ): ApiResult<GuardianDetail> {
                verifySent = request
                return ApiResult.Ok(guardian(guardianId))
            }
        }

        val vm = NumberSheetViewModel(api, "m-nour-admin", canManageNumber = false)
        vm.update(phone = "0555112233", reason = "رقم جديد")
        vm.submitNumberChange("g-1")
        assertEquals("forbidden", vm.uiState.errorCode)

        vm.submitDeskVerification("g-1", VerificationDocument.FamilyBooklet, verifyNumber = true)
        assertEquals("forbidden", vm.uiState.errorCode)
        assertEquals(null, verifySent)

        vm.submitDeskVerification("g-1", VerificationDocument.FamilyBooklet, verifyNumber = false)
        assertEquals(VerificationDocument.FamilyBooklet, verifySent?.document)
        assertEquals(false, verifySent?.verifyNumber)
    }
}
