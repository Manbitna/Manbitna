package com.manbitna.app.students

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.Confirmations
import com.manbitna.api.students.ContactLanguage
import com.manbitna.api.students.GuardianAttach
import com.manbitna.api.students.GuardianCandidate
import com.manbitna.api.students.GuardianCreate
import com.manbitna.api.students.LinkSettings
import com.manbitna.api.students.Relationship
import com.manbitna.api.students.Sex
import com.manbitna.api.students.StudentCreate
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentSummary
import com.manbitna.api.students.StudentsApi
import com.manbitna.api.students.VerificationDocument

data class GuardianDraft(
    val existingGuardianId: String? = null,
    val existingPersonId: String? = null,
    val existingLabel: String? = null,
    val nameAr: String = "",
    val nameLatin: String = "",
    val phone: String = "",
    val email: String = "",
    val sendInvitation: Boolean = true,
    val language: ContactLanguage = ContactLanguage.Ar,
    val relationship: Relationship = Relationship.Mother,
    val receivesAttendance: Boolean = true,
    val canSeeCharges: Boolean = false,
    val isPayer: Boolean = false,
    val verificationDocument: VerificationDocument? = null,
) {
    fun isBlank(): Boolean =
        existingGuardianId == null && existingPersonId == null &&
            nameAr.isBlank() && nameLatin.isBlank() && phone.isBlank() && email.isBlank()
}

data class EnrolStudentUiState(
    val nameMatches: List<StudentSummary> = emptyList(),
    val searchQuery: String = "",
    val searchStudents: List<StudentSummary> = emptyList(),
    val searchCandidates: List<GuardianCandidate> = emptyList(),
    val nameAr: String = "",
    val nameLatin: String = "",
    val sex: Sex = Sex.Male,
    val dateOfBirth: String = "",
    val schoolNumber: String = "",
    val adultLearner: Boolean = false,
    val status: StudentStatus = StudentStatus.Enrolled,
    val enrolledOn: String = "",
    val guardians: List<GuardianDraft> = listOf(GuardianDraft(isPayer = true)),
    val canEnterPhone: Boolean = true,
    val submitting: Boolean = false,
    val fieldErrors: Map<String, String> = emptyMap(),
    val errorBanner: String? = null,
    val pendingConflict: ApiProblem? = null,
    val confirmDistinct: Boolean = false,
    val confirmSharedPhone: Boolean = false,
    val created: StudentDetail? = null,
)

/**
 * State holder for student enrolment (002 T033, T045): search before add, guardian slots,
 * 409 advisory conflict (`needs`/`matches`) confirmation and resend, and 422 field errors.
 */
class EnrolStudentViewModel(
    private val api: StudentsApi,
    private val membershipId: String,
    canEnterPhone: Boolean = true,
    val canInvite: Boolean = false,
) {
    private val submissionId = java.util.UUID.randomUUID().toString()
    var uiState by mutableStateOf(EnrolStudentUiState(canEnterPhone = canEnterPhone))
        private set

    fun updateSearch(query: String) {
        setSearchQuery(query)
        search(query)
    }

    fun setSearchQuery(query: String) {
        if (query != uiState.searchQuery) uiState = uiState.copy(searchQuery = query, searchStudents = emptyList(), searchCandidates = emptyList())
    }

    fun search(query: String) {
        if (query != uiState.searchQuery) return
        if (query.trim().isEmpty()) {
            uiState = uiState.copy(searchStudents = emptyList(), searchCandidates = emptyList())
            return
        }
        val students = when (val r = api.listStudents(membershipId, q = query.trim(), statuses = StudentStatus.entries, limit = 10)) {
            is ApiResult.Ok -> r.value.items
            is ApiResult.Err -> emptyList()
        }
        val people = when (val r = api.listGuardianCandidates(membershipId, q = query.trim())) {
            is ApiResult.Ok -> r.value
            is ApiResult.Err -> emptyList()
        }
        if (query == uiState.searchQuery) uiState = uiState.copy(searchStudents = students, searchCandidates = people)
    }

    fun searchName(query: String) {
        if (query != uiState.nameAr) return
        val items = if (query.trim().length < 2) emptyList() else {
            when (val result = api.listStudents(membershipId, q = query.trim(), statuses = StudentStatus.entries, limit = 8)) {
                is ApiResult.Ok -> result.value.items
                is ApiResult.Err -> emptyList()
            }
        }
        if (query == uiState.nameAr) uiState = uiState.copy(nameMatches = items)
    }

    fun updateStudent(
        nameAr: String = uiState.nameAr,
        nameLatin: String = uiState.nameLatin,
        sex: Sex = uiState.sex,
        dateOfBirth: String = uiState.dateOfBirth,
        schoolNumber: String = uiState.schoolNumber,
        adultLearner: Boolean = uiState.adultLearner,
        status: StudentStatus = uiState.status,
        enrolledOn: String = uiState.enrolledOn,
    ) {
        uiState = uiState.copy(
            nameAr = nameAr,
            nameMatches = if (nameAr == uiState.nameAr) uiState.nameMatches else emptyList(),
            nameLatin = nameLatin,
            sex = sex,
            dateOfBirth = dateOfBirth,
            schoolNumber = schoolNumber,
            adultLearner = adultLearner,
            status = status,
            enrolledOn = enrolledOn,
            pendingConflict = null,
        )
    }

    fun updateGuardian(index: Int, transform: (GuardianDraft) -> GuardianDraft) {
        val list = uiState.guardians.toMutableList()
        if (index !in list.indices) return
        list[index] = transform(list[index])
        uiState = uiState.copy(guardians = list, pendingConflict = null)
    }

    fun addGuardianSlot() {
        if (uiState.guardians.size >= 3) return
        uiState = uiState.copy(guardians = uiState.guardians + GuardianDraft())
    }

    fun linkCandidate(candidate: GuardianCandidate) {
        val draft = GuardianDraft(
            existingGuardianId = candidate.guardianId,
            existingPersonId = if (candidate.guardianId == null) candidate.personId else null,
            existingLabel = candidate.displayName,
            relationship = Relationship.Mother,
            isPayer = uiState.guardians.none { it.isPayer },
        )
        val list = uiState.guardians.toMutableList()
        val blankIndex = list.indexOfFirst { it.isBlank() }
        if (blankIndex >= 0) list[blankIndex] = draft else if (list.size < 3) list.add(draft)
        uiState = uiState.copy(guardians = list, pendingConflict = null)
    }

    fun setConflictConfirmations(distinct: Boolean = uiState.confirmDistinct, sharedPhone: Boolean = uiState.confirmSharedPhone) {
        uiState = uiState.copy(confirmDistinct = distinct, confirmSharedPhone = sharedPhone)
    }

    fun submit(photo: String? = null) {
        val conflict = uiState.pendingConflict
        val confirmations = buildConfirmations(conflict)
        val attaches = uiState.guardians
            .filter { !it.isBlank() }
            .mapIndexed { idx, g ->
                val link = LinkSettings(
                    relationship = g.relationship,
                    priority = idx + 1,
                    receivesAttendance = g.receivesAttendance,
                    canSeeCharges = g.canSeeCharges,
                    isPayer = g.isPayer,
                )
                if (g.existingGuardianId != null) {
                    GuardianAttach(
                        guardianId = g.existingGuardianId,
                        link = link,
                        verificationDocument = g.verificationDocument,
                    )
                } else {
                    GuardianAttach(
                        sendInvitation = canInvite && g.existingPersonId == null && g.email.isNotBlank() && g.sendInvitation,
                        newGuardian = GuardianCreate(
                            nameAr = g.nameAr.trim().ifEmpty { null },
                            nameLatin = g.nameLatin.trim().ifEmpty { null },
                            personId = g.existingPersonId,
                            phone = if (uiState.canEnterPhone) g.phone.trim().ifEmpty { null } else null,
                            email = g.email.trim().ifEmpty { null },
                            contactLanguage = g.language,
                        ),
                        link = link,
                        verificationDocument = g.verificationDocument,
                    )
                }
            }

        val req = StudentCreate(
            submissionId = submissionId,
            nameAr = uiState.nameAr.trim().ifEmpty { null },
            nameLatin = uiState.nameLatin.trim().ifEmpty { null },
            sex = uiState.sex,
            dateOfBirth = uiState.dateOfBirth.trim(),
            schoolNumber = uiState.schoolNumber.trim().ifEmpty { null },
            adultLearner = uiState.adultLearner,
            status = uiState.status,
            enrolledOn = uiState.enrolledOn.trim().ifEmpty { null },
            guardians = attaches,
            confirmations = confirmations,
            photo = photo,
        )

        uiState = uiState.copy(submitting = true, fieldErrors = emptyMap(), errorBanner = null)
        when (val result = api.enrolStudent(membershipId, req)) {
            is ApiResult.Ok -> {
                uiState = uiState.copy(
                    submitting = false,
                    pendingConflict = null,
                    confirmDistinct = false,
                    confirmSharedPhone = false,
                    created = result.value,
                )
            }
            is ApiResult.Err -> {
                val p = result.problem
                if (p.status == 409 && p.needs.isNotEmpty()) {
                    uiState = uiState.copy(
                        submitting = false,
                        pendingConflict = p,
                        confirmDistinct = false,
                        confirmSharedPhone = false,
                        errorBanner = p.title,
                    )
                } else {
                    uiState = uiState.copy(
                        submitting = false,
                        fieldErrors = p.errors,
                        errorBanner = p.title,
                    )
                }
            }
        }
    }

    private fun buildConfirmations(conflict: ApiProblem?): Confirmations? {
        if (conflict == null) return null
        val distinctIds = if ("distinct_from" in conflict.needs && uiState.confirmDistinct) {
            conflict.matches.mapNotNull { it.student?.studentId }
        } else {
            emptyList()
        }
        val shared = if ("shared_phone" in conflict.needs && uiState.confirmSharedPhone) true else null
        val conf = Confirmations(distinctFrom = distinctIds, sharedPhone = shared)
        return conf.takeIf { !it.isEmpty() }
    }
}
