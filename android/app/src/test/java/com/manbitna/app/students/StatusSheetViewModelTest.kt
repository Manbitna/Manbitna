package com.manbitna.app.students

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StatusChange
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for [StatusSheetViewModel] (002 T109): transitions, mandatory reason, guardian_required. */
class StatusSheetViewModelTest {

    @Test
    fun allowedTransitionsFollowStateDiagram() {
        val vm = StatusSheetViewModel(FakeStudentsApi(), "m-1")
        assertEquals(listOf(StudentStatus.Enrolled, StudentStatus.Withdrawn), vm.allowedTargets(StudentStatus.Applicant))
        assertEquals(listOf(StudentStatus.Withdrawn, StudentStatus.Graduated), vm.allowedTargets(StudentStatus.Enrolled))
        assertEquals(listOf(StudentStatus.Enrolled), vm.allowedTargets(StudentStatus.Withdrawn))
        assertEquals(listOf(StudentStatus.Enrolled), vm.allowedTargets(StudentStatus.Graduated))
    }

    @Test
    fun requiresReasonAndSurfacesGuardianRequired() {
        var sent: StatusChange? = null
        val api = object : FakeStudentsApi() {
            override fun changeStudentStatus(
                membershipId: String,
                studentId: String,
                request: StatusChange,
            ): ApiResult<StudentDetail> {
                sent = request
                return if (request.to == StudentStatus.Enrolled && studentId == "s-no-guardian") {
                    ApiResult.Err(ApiProblem(title = "يحتاج إلى وليّ أمر", status = 422, code = "guardian_required"))
                } else {
                    ApiResult.Ok(StudentDetail(studentId, "p-1", "S1", status = request.to))
                }
            }
        }
        val vm = StatusSheetViewModel(api, "m-1")
        vm.submit("s-1", StudentStatus.Withdrawn, "2026-12-01", "لا")
        assertTrue(vm.uiState.fieldErrors.containsKey("reason"))
        assertEquals(null, sent)

        vm.submit("s-no-guardian", StudentStatus.Enrolled, "2026-12-01", "تفعيل التسجيل")
        assertEquals("guardian_required", vm.uiState.errorCode)

        vm.submit("s-1", StudentStatus.Withdrawn, "2026-12-01", "انتقال الأسرة إلى مدينة أخرى")
        assertNotNull(vm.uiState.updatedStudent)
        assertEquals(StudentStatus.Withdrawn, vm.uiState.updatedStudent?.status)
    }
}
