package com.manbitna.app.students

import com.manbitna.app.groups.GroupPick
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
        vm.submit(pupil("s-1"), StudentStatus.Withdrawn, "2026-12-01", "لا")
        assertTrue(vm.uiState.fieldErrors.containsKey("reason"))
        assertEquals(null, sent)

        vm.submit(pupil("s-no-guardian"), StudentStatus.Enrolled, "2026-12-01", "تفعيل التسجيل")
        assertEquals("guardian_required", vm.uiState.errorCode)

        vm.submit(pupil("s-1"), StudentStatus.Withdrawn, "2026-12-01", "انتقال الأسرة إلى مدينة أخرى")
        assertNotNull(vm.uiState.updatedStudent)
        assertEquals(StudentStatus.Withdrawn, vm.uiState.updatedStudent?.status)
    }

    private fun pupil(id: String, status: StudentStatus = StudentStatus.Enrolled) = StudentDetail(id, "p-1", "S1", status = status)

    /** FR-024, FR-029: an applicant is approved without a reason, into a group; a full group asks why. */
    @Test
    fun approvesAnApplicantIntoAGroupWithoutAReason() {
        val sent = mutableListOf<StatusChange>()
        val api = object : FakeStudentsApi() {
            override fun changeStudentStatus(membershipId: String, studentId: String, request: StatusChange): ApiResult<StudentDetail> {
                sent += request
                return if (request.capacityOverrideReason == null) {
                    ApiResult.Err(ApiProblem(title = "المجموعة ممتلئة", status = 409, code = "capacity_exceeded", canOverride = true))
                } else {
                    ApiResult.Ok(pupil(studentId))
                }
            }
        }
        val vm = StatusSheetViewModel(api, "m-1")
        val applicant = pupil("s-1", StudentStatus.Applicant)
        assertTrue(vm.reasonAccepted(StudentStatus.Applicant, StudentStatus.Enrolled, ""))
        assertEquals(false, vm.reasonAccepted(StudentStatus.Applicant, StudentStatus.Withdrawn, ""))
        assertEquals(false, vm.reasonAccepted(StudentStatus.Withdrawn, StudentStatus.Enrolled, ""))

        vm.submit(applicant, StudentStatus.Enrolled, "2026-12-01", "", GroupPick("g-1"))
        assertEquals("g-1", sent.single().groupId)
        assertEquals("المجموعة ممتلئة", vm.uiState.fieldErrors["capacity_override_reason"])
        assertEquals(null, vm.uiState.updatedStudent)

        vm.submit(applicant, StudentStatus.Enrolled, "2026-12-01", "", GroupPick("g-1", "موافقة المدير"))
        assertEquals("موافقة المدير", sent.last().capacityOverrideReason)
        assertNotNull(vm.uiState.updatedStudent)
    }
}
