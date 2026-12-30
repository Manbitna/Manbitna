package com.manbitna.app.students

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.api.students.ApiProblem
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.ConflictMatch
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
import com.manbitna.app.groups.GroupPick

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
    /** Nobody chose it yet: the form never guesses. */
    val relationship: Relationship? = null,
    val receivesAttendance: Boolean = true,
    val canSeeCharges: Boolean = false,
    val isPayer: Boolean = false,
    val verificationDocument: VerificationDocument? = null,
) {
    fun isBlank(): Boolean =
        existingGuardianId == null && existingPersonId == null &&
            nameAr.isBlank() && nameLatin.isBlank() && phone.isBlank() && email.isBlank()
}

/** The fields of the form from top to bottom: the first refused one is shown (002, a refused enrolment). */
private val STUDENT_FIELDS = listOf(
    "name_ar", "name_latin", "sex", "date_of_birth", "school_number", "status", "group_id", "capacity_override_reason",
)
private val GUARDIAN_FIELDS = listOf("name_ar", "name_latin", "phone", "email", "language", "relationship", "verification")

/** Where the form shows a conflict: not a field, but the box with what the school already has. */
const val CONFLICT = "conflict"

data class EnrolStudentUiState(
    val nameMatches: List<StudentSummary> = emptyList(),
    val searchQuery: String = "",
    val searchStudents: List<StudentSummary> = emptyList(),
    val searchCandidates: List<GuardianCandidate> = emptyList(),
    val nameAr: String = "",
    val nameLatin: String = "",
    val sex: Sex? = null,
    val dateOfBirth: String = "",
    val schoolNumber: String = "",
    val adultLearner: Boolean = false,
    val status: StudentStatus = StudentStatus.Enrolled,
    val enrolledOn: String = "",
    val guardians: List<GuardianDraft> = listOf(GuardianDraft()),
    val canEnterPhone: Boolean = true,
    val submitting: Boolean = false,
    val fieldErrors: Map<String, String> = emptyMap(),
    val errorBanner: String? = null,
    val pendingConflict: ApiProblem? = null,
    val confirmDistinct: Boolean = false,
    val confirmSharedPhone: Boolean = false,
    val created: StudentDetail? = null,
    val group: GroupPick = GroupPick(),
    /** FR-025: who the school already has under the name typed in each guardian section. */
    val guardianMatches: Map<Int, List<GuardianCandidate>> = emptyMap(),
    /** Counts the refusals, so that the same field is shown again. */
    val attempt: Int = 0,
) {
    /** Leaving the form now would lose something. */
    val typed: Boolean get() = nameAr.isNotBlank() || nameLatin.isNotBlank() || sex != null || dateOfBirth.isNotBlank() ||
        schoolNumber.isNotBlank() || adultLearner || guardians != listOf(GuardianDraft()) || group != GroupPick()

    private val places: List<String> get() =
        STUDENT_FIELDS + guardians.indices.flatMap { i -> GUARDIAN_FIELDS.map { "guardians.$i.$it" } }

    /** What to bring into view after a refusal: the first refused field in the order of the form, or the conflict. */
    val firstProblem: String? get() = places.firstOrNull { it in fieldErrors } ?: CONFLICT.takeIf { pendingConflict != null }

    /** What the button's own message says: every refusal no field of the form shows. */
    val elsewhere: List<String> get() = fieldErrors.filterKeys { it !in places }.values.distinct()
}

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
        sex: Sex? = uiState.sex,
        dateOfBirth: String = uiState.dateOfBirth,
        schoolNumber: String = uiState.schoolNumber,
        adultLearner: Boolean = uiState.adultLearner,
        status: StudentStatus = uiState.status,
        enrolledOn: String = uiState.enrolledOn,
    ) {
        val edited = listOfNotNull(
            "name_ar".takeIf { nameAr != uiState.nameAr || nameLatin != uiState.nameLatin }, "name_latin".takeIf { nameLatin != uiState.nameLatin },
            "sex".takeIf { sex != uiState.sex }, "date_of_birth".takeIf { dateOfBirth != uiState.dateOfBirth },
            "school_number".takeIf { schoolNumber != uiState.schoolNumber },
        )
        uiState = uiState.copy(
            fieldErrors = uiState.fieldErrors - edited.toSet(),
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
        val before = list[index]
        val after = transform(before)
        // Who pays sees what there is to pay; the office can still untick it.
        list[index] = if (after.isPayer && !before.isPayer) after.copy(canSeeCharges = true) else after
        uiState = uiState.copy(guardians = list, pendingConflict = null)
    }

    fun addGuardianSlot() {
        if (uiState.guardians.size >= 3) return
        uiState = uiState.copy(guardians = uiState.guardians + GuardianDraft())
    }

    /** Looks up the Arabic name typed in a guardian section, so the same parent is not created twice (FR-025). */
    fun searchGuardian(index: Int, query: String) {
        val typed = { uiState.guardians.getOrNull(index)?.takeIf { it.existingLabel == null }?.nameAr }
        if (query != typed()) return
        val found = if (query.trim().length < 2) emptyList() else (api.listGuardianCandidates(membershipId, q = query.trim()) as? ApiResult.Ok)?.value.orEmpty()
        if (query == typed()) uiState = uiState.copy(guardianMatches = uiState.guardianMatches + (index to found))
    }

    /** Puts an existing person in section [at], or in the first empty one. */
    fun linkCandidate(candidate: GuardianCandidate, at: Int? = null) {
        val typed = at?.let { uiState.guardians.getOrNull(it) } ?: GuardianDraft()
        val draft = GuardianDraft(
            existingGuardianId = candidate.guardianId,
            existingPersonId = if (candidate.guardianId == null) candidate.personId else null,
            existingLabel = candidate.displayName,
            relationship = typed.relationship, receivesAttendance = typed.receivesAttendance,
            canSeeCharges = typed.canSeeCharges, isPayer = typed.isPayer, verificationDocument = typed.verificationDocument,
        )
        val list = uiState.guardians.toMutableList()
        val blankIndex = at ?: list.indexOfFirst { it.isBlank() }
        if (blankIndex >= 0) list[blankIndex] = draft else if (list.size < 3) list.add(draft)
        uiState = uiState.copy(guardians = list, pendingConflict = null, guardianMatches = emptyMap())
    }

    fun setConflictConfirmations(distinct: Boolean = uiState.confirmDistinct, sharedPhone: Boolean = uiState.confirmSharedPhone) {
        uiState = uiState.copy(confirmDistinct = distinct, confirmSharedPhone = sharedPhone)
    }

    fun pickGroup(pick: GroupPick) {
        uiState = uiState.copy(group = pick, fieldErrors = uiState.fieldErrors - setOf("group_id", "capacity_override_reason"))
    }

    /** The drafts the last request carried: the server counts those, not the empty ones. */
    private fun sent(): List<Int> = uiState.guardians.indices.filter { !uiState.guardians[it].isBlank() }

    /** The draft a match of the conflict is about (FR-025). */
    fun draftOf(match: ConflictMatch): GuardianDraft? = match.guardianIndex?.let { sent().getOrNull(it) }?.let { uiState.guardians[it] }

    /** «هي نفس الشخص»: the draft becomes that guardian and what was typed about a new person goes, then the form is sent again. */
    fun linkMatch(match: ConflictMatch, photo: String? = null) {
        val guardian = match.guardian ?: return
        val conflict = uiState.pendingConflict ?: return
        val index = match.guardianIndex?.let { sent().getOrNull(it) } ?: return
        val left = conflict.matches.filterNot { it.kind == "guardian" && it.guardianIndex == match.guardianIndex }
        uiState = uiState.copy(
            guardians = uiState.guardians.mapIndexed { i, g ->
                if (i != index) g else GuardianDraft(
                    existingGuardianId = guardian.guardianId, existingLabel = guardian.displayName, relationship = g.relationship,
                    receivesAttendance = g.receivesAttendance, canSeeCharges = g.canSeeCharges, isPayer = g.isPayer,
                    verificationDocument = g.verificationDocument,
                )
            },
            pendingConflict = conflict.copy(
                matches = left,
                needs = if (left.any { it.kind == "guardian" }) conflict.needs else conflict.needs - "shared_phone",
            ),
        )
        submit(photo)
    }

    /** One pupil, however often the button is pressed: a second press waits, and every try carries [submissionId]. */
    @Synchronized
    fun submit(photo: String? = null) {
        if (uiState.created != null) return
        val sentAt = sent()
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
            groupId = uiState.group.groupId.ifEmpty { null },
            capacityOverrideReason = uiState.group.reason.trim().ifEmpty { null },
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
                if (p.code == "capacity_exceeded" && p.canOverride) {
                    uiState = uiState.copy(
                        submitting = false, errorBanner = p.title, attempt = uiState.attempt + 1,
                        fieldErrors = mapOf("capacity_override_reason" to p.title),
                    )
                } else if (p.status == 409 && p.needs.isNotEmpty()) {
                    uiState = uiState.copy(
                        submitting = false,
                        pendingConflict = p,
                        confirmDistinct = false,
                        confirmSharedPhone = false,
                        attempt = uiState.attempt + 1,
                        errorBanner = p.title,
                    )
                } else {
                    uiState = uiState.copy(
                        submitting = false,
                        fieldErrors = p.errors.mapKeys { (key, _) -> atDraft(key, sentAt) },
                        attempt = uiState.attempt + 1,
                        errorBanner = p.title,
                    )
                }
            }
        }
    }

    /** `guardians.0.phone` of the request, at the place of that draft in the form. */
    private fun atDraft(key: String, sentAt: List<Int>): String {
        val parts = key.split('.', limit = 3)
        val index = parts.getOrNull(1)?.toIntOrNull()?.let(sentAt::getOrNull)
        return if (parts.size == 3 && parts[0] == "guardians" && index != null) "guardians.$index.${parts[2]}" else key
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
