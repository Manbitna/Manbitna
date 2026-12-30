package com.manbitna.app.students

import com.manbitna.app.groups.GroupPick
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

    private fun created(id: String = "s-new") = StudentDetail(studentId = id, personId = "p", schoolNumber = "S1", status = StudentStatus.Enrolled)

    /** 002, decisions 5 and 6: the form guesses nothing; ticking «الدافع» ticks «يرى الرسوم», which can be unticked. */
    @Test
    fun nothingIsPreselectedAndAPayerSeesCharges() {
        val vm = EnrolStudentViewModel(FakeStudentsApi(), "m-1")
        assertNull(vm.uiState.sex)
        assertEquals("", vm.uiState.group.groupId)
        val first = vm.uiState.guardians.single()
        assertNull(first.relationship)
        assertEquals(false, first.isPayer)
        vm.updateGuardian(0) { it.copy(isPayer = true) }
        assertTrue(vm.uiState.guardians[0].canSeeCharges)
        vm.updateGuardian(0) { it.copy(canSeeCharges = false) }
        assertEquals(false, vm.uiState.guardians[0].canSeeCharges)
    }

    /** A refusal names the first refused field in the order of the form, at the section the person filled. */
    @Test
    fun aRefusalPointsAtTheFirstFieldAndKeepsWhatWasTyped() {
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> = ApiResult.Err(
                ApiProblem(
                    title = "تحقّق من الحقول", status = 422, code = "validation_failed",
                    errors = mapOf("guardians.0.phone" to "رقم غير صحيح", "sex" to "مطلوب", "photo" to "الصورة كبيرة"),
                ),
            )
        }
        val vm = EnrolStudentViewModel(api, "m-1")
        vm.updateStudent(nameAr = "أمين")
        vm.addGuardianSlot()
        vm.updateGuardian(1) { it.copy(nameAr = "فاطمة", phone = "12") }
        vm.submit()
        assertEquals("sex", vm.uiState.firstProblem)
        assertEquals("رقم غير صحيح", vm.uiState.fieldErrors["guardians.1.phone"])
        assertEquals(listOf("الصورة كبيرة"), vm.uiState.elsewhere)
        assertEquals("أمين", vm.uiState.nameAr)
        assertEquals("12", vm.uiState.guardians[1].phone)
        vm.submit()
        assertEquals("the same field is shown again", 2, vm.uiState.attempt)
    }

    /** FR-024: the chosen group goes with the pupil, and a full one asks why at its own field. */
    @Test
    fun aFullGroupAsksForTheReasonAtTheGroup() {
        val sent = mutableListOf<StudentCreate>()
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
                sent += request
                return if (request.capacityOverrideReason != null) ApiResult.Ok(created()) else {
                    ApiResult.Err(ApiProblem(title = "المجموعة ممتلئة", status = 409, code = "capacity_exceeded", canOverride = true))
                }
            }
        }
        val vm = EnrolStudentViewModel(api, "m-1")
        vm.pickGroup(GroupPick("g-1"))
        vm.submit()
        assertEquals("capacity_override_reason", vm.uiState.firstProblem)
        vm.pickGroup(GroupPick("g-1", "موافقة المدير"))
        vm.submit()
        assertEquals(listOf("g-1", "g-1"), sent.map { it.groupId })
        assertNotNull(vm.uiState.created)
    }

    /** FR-025: «هي نفس الشخص» links the holder of the number and drops the typed person: one guardian, no second record. */
    @Test
    fun linkingTheHolderOfTheNumberSendsTheirIdAndNoNewGuardian() {
        val sent = mutableListOf<StudentCreate>()
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
                sent += request
                return if (request.guardians.all { it.guardianId != null }) ApiResult.Ok(created()) else ApiResult.Err(
                    ApiProblem(
                        title = "الرقم مسجّل", status = 409, code = "phone_shared", needs = listOf("shared_phone"),
                        matches = listOf(ConflictMatch("guardian", "phone", guardian = GuardianSummary("g-1", "gp-1", "سامية"), guardianIndex = 0)),
                    ),
                )
            }
        }
        val vm = EnrolStudentViewModel(api, "m-1")
        vm.addGuardianSlot()
        // The first section is empty: the server's index counts the ones that were sent.
        vm.updateGuardian(1) { it.copy(nameAr = "ساميه", phone = "0555660077", relationship = com.manbitna.api.students.Relationship.Mother, isPayer = true) }
        vm.submit()
        assertEquals(CONFLICT, vm.uiState.firstProblem)
        vm.linkMatch(vm.uiState.pendingConflict!!.matches.single())
        val guardian = sent.last().guardians.single()
        assertEquals("g-1", guardian.guardianId)
        assertNull(guardian.newGuardian)
        assertNull(sent.last().confirmations)
        assertEquals(com.manbitna.api.students.Relationship.Mother, guardian.link.relationship)
        assertTrue(guardian.link.isPayer)
        assertNotNull(vm.uiState.created)
    }

    /** A failed or repeated enrolment never makes a second pupil: one id for every try, and none after success. */
    @Test
    fun everyTryCarriesOneSubmissionIdAndNoneFollowsSuccess() {
        val sent = mutableListOf<StudentCreate>()
        val school = mutableMapOf<String, StudentDetail>()
        val api = object : FakeStudentsApi() {
            override fun enrolStudent(membershipId: String, request: StudentCreate): ApiResult<StudentDetail> {
                sent += request
                val known = school[request.submissionId!!]
                val pupil = school.getOrPut(request.submissionId!!) { created("s-${school.size}") }
                // The first answer is lost on the way back.
                return if (known == null) ApiResult.Err(ApiProblem(title = "لا اتصال", status = 0, code = "network_error")) else ApiResult.Ok(pupil)
            }
        }
        val vm = EnrolStudentViewModel(api, "m-1")
        vm.updateStudent(nameAr = "أمين")
        vm.submit()
        assertEquals("لا اتصال", vm.uiState.errorBanner)
        assertEquals("أمين", vm.uiState.nameAr)
        vm.submit()
        vm.submit()
        assertEquals(2, sent.size)
        assertEquals(1, school.size)
        assertEquals("s-0", vm.uiState.created?.studentId)
    }
}
