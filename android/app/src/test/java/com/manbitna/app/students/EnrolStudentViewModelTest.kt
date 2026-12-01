package com.manbitna.app.students

import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ConflictMatch
import com.manbitna.api.students.GuardianSummary
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentCreate
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Unit tests for [EnrolStudentViewModel] (002 T033): 409 needs, confirmations resend, 422 validation. */
class EnrolStudentViewModelTest {

    @Test
    fun conflict409ExposesNeedsAndResendsWithConfirmations() {
        val sent = mutableListOf<StudentCreate>()
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
                sent.add(request)
                return if (request.confirmations == null) {
                    ApiResult.Err(
                        ApiProblem(
                            title = "يوجد طالب مطابق",
                            status = 409,
                            code = "possible_duplicate",
                            needs = listOf("distinct_from", "shared_phone"),
                            matches = listOf(
                                ConflictMatch(
                                    kind = "student",
                                    basis = "name_dob",
                                    student = StudentSummary(
                                        studentId = "s-existing-1",
                                        personId = "p-existing-1",
                                        schoolNumber = "S26-001",
                                        nameAr = "نور الدين",
                                        status = StudentStatus.Enrolled,
                                    ),
                                ),
                                ConflictMatch(
                                    kind = "guardian",
                                    basis = "phone",
                                    guardian = GuardianSummary(guardianId = "g-1", personId = "gp-1", nameAr = "حكيم"),
                                ),
                            ),
                        ),
                    )
                } else {
                    ApiResult.Ok(
                        StudentDetail(
                            studentId = "s-new-1",
                            personId = "p-new-1",
                            schoolNumber = "S26-099",
                            nameAr = request.nameAr,
                            status = StudentStatus.Enrolled,
                        ),
                    )
                }
            }
        }

        val vm = EnrolStudentViewModel(api, "m-1")
        vm.updateStudent(nameAr = "نور الدين", sex = Sex.Male, dateOfBirth = "2015-03-02")
        vm.updateGuardian(0) { it.copy(nameAr = "سامية", phone = "0555660077") }

        vm.submit()
        assertNull(vm.uiState.created)
        assertEquals(listOf("distinct_from", "shared_phone"), vm.uiState.pendingConflict?.needs)
        assertEquals(1, sent.size)
        assertNull(sent[0].confirmations)

        vm.setConflictConfirmations(distinct = true, sharedPhone = true)
        vm.submit()

        assertNotNull(vm.uiState.created)
        assertNull(vm.uiState.pendingConflict)
        assertEquals(2, sent.size)
        assertEquals(listOf("s-existing-1"), sent[1].confirmations?.distinctFrom)
        assertEquals(true, sent[1].confirmations?.sharedPhone)
    }

    @Test
    fun validation422MapsFieldErrorsAndPreservesInput() {
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> =
                ApiResult.Err(
                    ApiProblem(
                        title = "تحقّق من الحقول",
                        status = 422,
                        code = "validation_failed",
                        errors = mapOf(
                            "name_ar" to "أدخل الاسم بالعربية أو بالحروف اللاتينية.",
                            "guardians.0.phone" to "رقم الهاتف غير صحيح.",
                        ),
                    ),
                )
        }
        val vm = EnrolStudentViewModel(api, "m-1")
        vm.updateGuardian(0) { it.copy(nameAr = "فاطمة", phone = "123") }
        vm.submit()

        assertNull(vm.uiState.created)
        assertEquals("تحقّق من الحقول", vm.uiState.errorBanner)
        assertTrue(vm.uiState.fieldErrors.containsKey("name_ar"))
        assertTrue(vm.uiState.fieldErrors.containsKey("guardians.0.phone"))
    }

    @Test
    fun stripsPhoneWhenCallerLacksContactVisibility() {
        var captured: StudentCreate? = null
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
                captured = request
                return ApiResult.Ok(
                    StudentDetail(studentId = "s-1", personId = "p-1", schoolNumber = "S1", status = StudentStatus.Enrolled),
                )
            }
        }
        val vm = EnrolStudentViewModel(api, "m-nour-admin", canEnterPhone = false)
        vm.updateStudent(nameAr = "أمين", dateOfBirth = "2016-01-01")
        vm.updateGuardian(0) { it.copy(nameAr = "فاطمة", phone = "0555112233") }
        vm.submit()
        assertNull("phone must never be sent without contact_visibility", captured?.guardians?.firstOrNull()?.newGuardian?.phone)
    }
}
