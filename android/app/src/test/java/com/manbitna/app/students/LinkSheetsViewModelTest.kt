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
}
