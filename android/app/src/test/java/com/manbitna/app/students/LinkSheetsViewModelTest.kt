package com.manbitna.app.students

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.LinkChange
import com.manbitna.api.students.LinkEnd
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for [LinkSheetsViewModel] (002 T093): change, end + last_guardian 409, reorder. */
class LinkSheetsViewModelTest {

    private fun detail(id: String = "s-1") =
        StudentDetail(studentId = id, personId = "p-1", schoolNumber = "S1", status = StudentStatus.Enrolled)

    @Test
    fun endLastGuardianRequiresConfirmationAndResends() {
        val sent = mutableListOf<LinkEnd>()
        val api = object : FakeStudentsApi() {
            override fun endGuardianLink(
                membershipId: String,
                studentId: String,
                guardianId: String,
                request: LinkEnd,
            ): ApiResult<StudentDetail> {
                sent.add(request)
                return if (request.confirmations?.leaveWithoutGuardian != true) {
                    ApiResult.Err(
                        ApiProblem(
                            title = "آخر وليّ أمر",
                            status = 409,
                            code = "last_guardian",
                            needs = listOf("leave_without_guardian"),
                        ),
                    )
                } else {
                    ApiResult.Ok(detail(studentId))
                }
            }
        }

        val vm = LinkSheetsViewModel(api, "m-1")
        vm.endLink("s-1", "g-1", "2026-12-01", "انتهاء الوصاية")
        assertTrue(vm.uiState.needsLastGuardianConfirmation)
        assertEquals("last_guardian", vm.uiState.errorCode)

        vm.endLink("s-1", "g-1", "2026-12-01", "انتهاء الوصاية", confirmLeaveWithoutGuardian = true)
        assertFalse(vm.uiState.needsLastGuardianConfirmation)
        assertNotNull(vm.uiState.updatedStudent)
        assertEquals(true, sent.last().confirmations?.leaveWithoutGuardian)
    }

    @Test
    fun changeLinkRejectsShortReasonAndSendsValidPayerUpdate() {
        var sent: LinkChange? = null
        val api = object : FakeStudentsApi() {
            override fun changeGuardianLink(
                membershipId: String,
                studentId: String,
                guardianId: String,
                request: LinkChange,
            ): ApiResult<StudentDetail> {
                sent = request
                return ApiResult.Ok(detail(studentId))
            }
        }
        val vm = LinkSheetsViewModel(api, "m-1")
        vm.changeLink("s-1", "g-1", "2027-01-01", "لا", isPayer = true)
        assertTrue(vm.uiState.fieldErrors.containsKey("reason"))
        assertEquals(null, sent)

        vm.changeLink("s-1", "g-1", "2027-01-01", "تغيير الدافع للفصل القادم", isPayer = true)
        assertEquals(true, sent?.isPayer)
        assertEquals("2027-01-01", sent?.effectiveOn)
    }

    @Test
    fun reorderMovesGuardianUpAndPostsFullOrder() {
        var postedOrder: List<String>? = null
        val api = object : FakeStudentsApi() {
            override fun reorderGuardianLinks(
                membershipId: String,
                studentId: String,
                guardianIds: List<String>,
            ): ApiResult<StudentDetail> {
                postedOrder = guardianIds
                return ApiResult.Ok(detail(studentId))
            }
        }
        val links = listOf(
            GuardianLinkView("l-1", "g-1", "gp-1", nameAr = "الأم", relationship = Relationship.Mother, priority = 1, startsOn = "2026-09-01"),
            GuardianLinkView("l-2", "g-2", "gp-2", nameAr = "الأب", relationship = Relationship.Father, priority = 2, startsOn = "2026-09-01"),
        )
        val vm = LinkSheetsViewModel(api, "m-1")
        vm.moveGuardian("s-1", links, index = 1, delta = -1)
        assertEquals(listOf("g-2", "g-1"), postedOrder)
    }

    private fun link(id: String, payer: Boolean) = GuardianLinkView(
        "l-$id", id, "p-$id", nameAr = id, relationship = Relationship.Father, priority = 1, startsOn = "2026-09-01",
        flags = com.manbitna.api.students.LinkFlags(isPayer = payer),
    )

    /** FR-028: the only payer leaves: another guardian pays, or nobody on purpose; never without a word. */
    @Test
    fun theOnlyPayerHandsOverOrNobodyPaysOnPurpose() {
        val father = link("g-1", true)
        val mother = link("g-2", false)
        assertEquals(listOf(mother), payersAfter(father, listOf(father, mother)))
        assertEquals(null, payersAfter(mother, listOf(father, mother)))
        assertEquals(null, payersAfter(father, listOf(father, link("g-2", true))))

        val sent = mutableListOf<LinkEnd>()
        val api = object : FakeStudentsApi() {
            override fun endGuardianLink(membershipId: String, studentId: String, guardianId: String, request: LinkEnd): ApiResult<StudentDetail> {
                sent += request
                val answered = request.newPayerId != null || request.confirmations?.leaveWithoutPayer == true
                return if (answered) ApiResult.Ok(detail(studentId)) else ApiResult.Err(ApiProblem(title = "لن يبقى دافع", status = 409, code = "no_payer_left"))
            }
        }
        val vm = LinkSheetsViewModel(api, "m-1")
        vm.endLink("s-1", "g-1", "2026-12-01", "انفصال")
        assertTrue(vm.uiState.needsPayer)
        vm.endLink("s-1", "g-1", "2026-12-01", "انفصال", payer = PayerChoice("g-2"))
        assertEquals("g-2", sent.last().newPayerId)
        vm.endLink("s-1", "g-1", "2026-12-01", "انفصال", payer = PayerChoice(nobody = true))
        assertEquals(true, sent.last().confirmations?.leaveWithoutPayer)
        assertEquals(null, sent.last().confirmations?.leaveWithoutGuardian)
    }
}
