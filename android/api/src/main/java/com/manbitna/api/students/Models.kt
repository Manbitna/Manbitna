package com.manbitna.api.students

/**
 * Typed DTOs and RFC 9457 problem models for feature 002 (`specs/002-student-family-records/contracts/openapi.yaml`).
 * Plain Kotlin data classes with zero external serialization library dependencies.
 */

enum class Sex(val wire: String) {
    Male("male"),
    Female("female"),
    ;

    companion object {
        fun fromWire(value: String?): Sex? = entries.firstOrNull { it.wire == value }
    }
}

enum class StudentStatus(val wire: String) {
    Applicant("applicant"),
    Enrolled("enrolled"),
    Withdrawn("withdrawn"),
    Graduated("graduated"),
    ;

    val isArchived: Boolean get() = this == Withdrawn || this == Graduated

    companion object {
        fun fromWire(value: String?): StudentStatus? = entries.firstOrNull { it.wire == value }
    }
}

enum class Relationship(val wire: String) {
    Mother("mother"),
    Father("father"),
    Grandmother("grandmother"),
    Grandfather("grandfather"),
    Aunt("aunt"),
    Uncle("uncle"),
    Sibling("sibling"),
    LegalGuardian("legal_guardian"),
    Other("other"),
    Self("self"),
    ;

    companion object {
        val assignable: List<Relationship> = entries.filter { it != Self }
        fun fromWire(value: String?): Relationship? = entries.firstOrNull { it.wire == value }
    }
}

enum class ContactLanguage(val wire: String) {
    Ar("ar"),
    Fr("fr"),
    En("en"),
    ;

    companion object {
        fun fromWire(value: String?): ContactLanguage? = entries.firstOrNull { it.wire == value }
    }
}

enum class VerificationDocument(val wire: String) {
    IdCard("id_card"),
    FamilyBooklet("family_booklet"),
    ;

    companion object {
        fun fromWire(value: String?): VerificationDocument? = entries.firstOrNull { it.wire == value }
    }
}

enum class Attention(val wire: String) {
    NoGuardian("no_guardian"),
    NoPhone("no_phone"),
    UnverifiedPhone("unverified_phone"),
    UnverifiedLink("unverified_link"),
    NoPayer("no_payer"),
    ;

    companion object {
        fun fromWire(value: String?): Attention? = entries.firstOrNull { it.wire == value }
    }
}

enum class ImportDateFormat(val wire: String) {
    Auto("auto"),
    Dmy("dmy"),
    Mdy("mdy"),
    Ymd("ymd"),
    ;

    companion object {
        fun fromWire(value: String?): ImportDateFormat = entries.firstOrNull { it.wire == value } ?: Auto
    }
}

data class ApiProblem(
    val type: String = "about:blank",
    val title: String,
    val status: Int,
    val code: String,
    val errors: Map<String, String> = emptyMap(),
    val needs: List<String> = emptyList(),
    val matches: List<ConflictMatch> = emptyList(),
    /** `capacity_exceeded` (003 FR-010a): the same request with an override reason goes through. */
    val canOverride: Boolean = false,
)

sealed interface ApiResult<out T> {
    data class Ok<T>(val value: T) : ApiResult<T>
    data class Err(val problem: ApiProblem) : ApiResult<Nothing>
}

data class ConflictMatch(
    val kind: String,
    val basis: String,
    val student: StudentSummary? = null,
    val guardian: GuardianSummary? = null,
    /** FR-025: the index in the sent `guardians` whose typed number they hold. */
    val guardianIndex: Int? = null,
)

data class Confirmations(
    val distinctFrom: List<String> = emptyList(),
    val sharedPhone: Boolean? = null,
    val leaveWithoutGuardian: Boolean? = null,
    /** FR-028: nobody is billed from that date. */
    val leaveWithoutPayer: Boolean? = null,
) {
    fun isEmpty(): Boolean =
        distinctFrom.isEmpty() && sharedPhone == null && leaveWithoutGuardian == null && leaveWithoutPayer == null
}

data class GuardianBrief(
    val guardianId: String,
    val name: String,
    val relationship: Relationship? = null,
)

/** 057 FR-023: [state] is `none`, `no_email`, `sent` or `account`; [toInvite] those without an account or an invitation. */
data class GuardiansAccount(val state: String, val toInvite: List<PersonToInvite> = emptyList())

data class PersonToInvite(val personId: String, val name: String, val state: String)

data class StudentSummary(
    val studentId: String,
    val personId: String,
    val schoolNumber: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val status: StudentStatus,
    val adultLearner: Boolean = false,
    val dateOfBirth: String? = null,
    val matchedVia: String? = null,
    val viaGuardian: GuardianBrief? = null,
    val primaryGuardian: GuardianBrief? = null,
    val attention: List<Attention> = emptyList(),
    val groups: List<String> = emptyList(),
    /** 049: office only; null for everyone else. */
    val insured: Boolean? = null,
    /** 057 FR-023: the accounts of the guardians in one word; null for someone who may not invite. */
    val guardiansAccount: GuardiansAccount? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

data class StudentPage(
    val items: List<StudentSummary>,
    val nextCursor: String? = null,
    /** Each view of the list with its count (046). */
    val views: List<Pair<String, Int>> = emptyList(),
    val total: Int = items.size,
    /** Id and label of each choice of the group filter, on the first page. */
    val groupChoices: List<Pair<String, String>> = emptyList(),
)

data class LinkSettings(
    /** Null when nobody chose it: the server says it is required. */
    val relationship: Relationship?,
    val priority: Int? = null,
    val receivesAttendance: Boolean = true,
    val canSeeCharges: Boolean = false,
    val isPayer: Boolean = false,
)

data class GuardianCreate(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val personId: String? = null,
    val phone: String? = null,
    val email: String? = null,
    val contactLanguage: ContactLanguage? = null,
)

data class GuardianAttach(
    val guardianId: String? = null,
    val newGuardian: GuardianCreate? = null,
    val link: LinkSettings,
    val startsOn: String? = null,
    val verificationDocument: VerificationDocument? = null,
    val confirmations: Confirmations? = null,
    val sendInvitation: Boolean = false,
)

data class StudentCreate(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    /** Null when nobody chose it: the server says it is required. */
    val sex: Sex?,
    val dateOfBirth: String,
    val schoolNumber: String? = null,
    val adultLearner: Boolean = false,
    val status: StudentStatus = StudentStatus.Enrolled,
    val enrolledOn: String? = null,
    val guardians: List<GuardianAttach> = emptyList(),
    val confirmations: Confirmations? = null,
    val photo: String? = null,
    val submissionId: String? = null,
    /** FR-024: the group to start in, from today, and why when it is full. */
    val groupId: String? = null,
    val capacityOverrideReason: String? = null,
)

data class StudentUpdate(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val clearNameLatin: Boolean = false,
    val sex: Sex? = null,
    val dateOfBirth: String? = null,
    val schoolNumber: String? = null,
    val adultLearner: Boolean? = null,
    val reason: String? = null,
)

data class StatusChange(
    val to: StudentStatus,
    val effectiveOn: String,
    /** Blank only to approve an applicant (FR-029). */
    val reason: String,
    val confirmations: Confirmations? = null,
    val groupId: String? = null,
    val capacityOverrideReason: String? = null,
)

data class ContactInfo(
    val phoneE164: String? = null,
    val phoneDisplay: String? = null,
    val phoneVerified: Boolean = false,
    val phoneVerifiedAt: String? = null,
    val email: String? = null,
    val contactLanguage: ContactLanguage? = null,
)

data class LinkFlags(
    val receivesAttendance: Boolean? = null,
    val canSeeCharges: Boolean = false,
    val isPayer: Boolean = false,
)

data class VerificationInfo(
    val verified: Boolean = false,
    val verifiedAt: String? = null,
    val document: VerificationDocument? = null,
    val verifiedByName: String? = null,
)

data class ScheduledChange(
    val effectiveOn: String,
    val ends: Boolean = false,
    val relationship: Relationship? = null,
    val priority: Int? = null,
    val flags: LinkFlags? = null,
)

data class GuardianLinkView(
    val linkId: String,
    val guardianId: String,
    val personId: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val relationship: Relationship,
    val priority: Int,
    val startsOn: String,
    val flags: LinkFlags? = null,
    val verification: VerificationInfo? = null,
    val scheduledChange: ScheduledChange? = null,
    val contact: ContactInfo? = null,
    val invite: com.manbitna.api.InviteAccount? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

data class AccountState(
    val membershipId: String? = null,
    val status: String = "none",
)

data class GroupEnrolmentSummary(
    val id: String,
    val groupId: String,
    val groupLabel: String,
    val programmeName: String,
    val startsOn: String,
    val endsOn: String? = null,
    val endedReason: String? = null,
)

data class StudentPermissions(
    val canEdit: Boolean = false,
    val canViewContacts: Boolean = false,
    val canVerify: Boolean = false,
    val canCall: Boolean = false,
)

data class StudentDetail(
    val studentId: String,
    val personId: String,
    val schoolNumber: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val status: StudentStatus,
    val adultLearner: Boolean = false,
    val dateOfBirth: String? = null,
    val sex: Sex? = null,
    val statusSince: String? = null,
    val guardians: List<GuardianLinkView> = emptyList(),
    val account: AccountState? = null,
    val groups: List<GroupEnrolmentSummary> = emptyList(),
    val permissions: StudentPermissions = StudentPermissions(),
    val warnings: List<String> = emptyList(),
    val photo: String? = null,
    val invitationStatus: String? = null,
    /** 049: office only; null for everyone else. */
    val insured: Boolean? = null,
    val invite: com.manbitna.api.InviteAccount? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

data class HistoryEvent(
    val kind: String,
    val occurredAt: String,
    val effectiveOn: String? = null,
    val actorName: String? = null,
    val action: String,
    val summary: String,
    val reason: String? = null,
)

data class HistoryPage(
    val items: List<HistoryEvent>,
    val nextCursor: String? = null,
)

data class LinkChange(
    val effectiveOn: String,
    val reason: String,
    val relationship: Relationship? = null,
    val priority: Int? = null,
    val receivesAttendance: Boolean? = null,
    val canSeeCharges: Boolean? = null,
    val isPayer: Boolean? = null,
    /** FR-028: who pays when this takes the flag from the only payer. */
    val newPayerId: String? = null,
    val confirmations: Confirmations? = null,
)

data class LinkEnd(
    val endsOn: String,
    val reason: String,
    val confirmations: Confirmations? = null,
    val newPayerId: String? = null,
)

data class GuardianSummary(
    val guardianId: String,
    val personId: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val childrenCount: Int = 0,
    val identityVerified: Boolean = false,
    val phoneDisplay: String? = null,
    val phoneVerified: Boolean? = null,
    val invite: com.manbitna.api.InviteAccount? = null,
    /** In a conflict match: at most three of their children (FR-025). */
    val childrenNames: List<String> = emptyList(),
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

data class GuardianPage(
    val items: List<GuardianSummary>,
    val nextCursor: String? = null,
    /** Each view of the list with its count (046). */
    val views: List<Pair<String, Int>> = emptyList(),
    val total: Int = items.size,
)

data class GuardianChild(
    val student: StudentSummary,
    val linkId: String,
    val relationship: Relationship,
    val priority: Int,
    val startsOn: String,
    val flags: LinkFlags? = null,
    val verification: VerificationInfo? = null,
    val scheduledChange: ScheduledChange? = null,
)

data class NumberHistoryEntry(
    val phoneMasked: String,
    val startsOn: String,
    val endsOn: String? = null,
    val endedReason: String? = null,
    val verified: Boolean = false,
)

data class GuardianDetail(
    val guardianId: String,
    val personId: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val childrenCount: Int = 0,
    val identityVerified: Boolean = false,
    val phoneDisplay: String? = null,
    val phoneVerified: Boolean? = null,
    val children: List<GuardianChild> = emptyList(),
    val contact: ContactInfo? = null,
    val identityVerification: VerificationInfo? = null,
    val account: AccountState? = null,
    val otherGuardiansOnNumber: List<GuardianBrief> = emptyList(),
    val numberHistory: List<NumberHistoryEntry> = emptyList(),
    val invite: com.manbitna.api.InviteAccount? = null,
    /** The record this duplicate was merged into (FR-026). */
    val mergedInto: GuardianBrief? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

data class GuardianUpdate(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val email: String? = null,
    val contactLanguage: ContactLanguage? = null,
)

data class NumberChange(
    val phone: String,
    val reason: String,
    val confirmations: Confirmations? = null,
)

data class GuardianVerify(
    val document: VerificationDocument,
    val verifyNumber: Boolean? = null,
    val studentIds: List<String>? = null,
)

data class GuardianCandidate(
    val personId: String,
    val guardianId: String? = null,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val roles: List<String> = emptyList(),
    val alreadyGuardian: Boolean = false,
    val childrenCount: Int = 0,
    /** At most three of their names (FR-025). */
    val childrenNames: List<String> = emptyList(),
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}

/** One child whose link a merge moves (FR-026). */
data class MergeChild(
    val studentId: String,
    val name: String,
    val relationship: Relationship,
    val flags: LinkFlags,
    /** The kept guardian is linked to this child too: only the duplicate's link ends. */
    val shared: Boolean = false,
    /** The duplicate has a flag the kept guardian lacks: `unite_flags` must be sent. */
    val flagsDiffer: Boolean = false,
)

data class GuardianMergeReview(
    val duplicate: GuardianBrief,
    val keep: GuardianBrief,
    val children: List<MergeChild>,
    val duplicateHasAccount: Boolean = false,
    val pendingInvitation: Boolean = false,
    /** Minor units still owed on the duplicate; null without the tuition permission. */
    val outstanding: Long? = null,
)

data class GuardianMerge(
    val intoGuardianId: String,
    val reason: String,
    val uniteFlags: Boolean? = null,
    val verificationDocument: VerificationDocument? = null,
)

data class DuplicatePair(
    val studentA: StudentSummary,
    val studentB: StudentSummary,
    val basis: String,
)

data class DuplicatePage(
    val items: List<DuplicatePair>,
    val nextCursor: String? = null,
    /** Every pair waiting, loaded or not (046 T020). */
    val total: Int = 0,
    val truncated: Boolean = false,
)

data class DuplicateResolve(
    val studentAId: String,
    val studentBId: String,
    val resolution: String,
    val reason: String,
)

data class ImportBatchCreate(
    val fileName: String,
    val sourceFormat: String,
    val dateFormat: ImportDateFormat,
    val rowsExpected: Int,
)

data class ImportBatch(
    val batchId: String,
    val fileName: String,
    val sourceFormat: String,
    val dateFormat: String,
    val status: String,
    val rowsExpected: Int,
    val rowsReceived: Int,
    val rowsReady: Int = 0,
    val rowsNeedsReview: Int = 0,
    val rowsError: Int = 0,
    val rowsApplied: Int = 0,
    val studentsCreated: Int = 0,
    val guardiansCreated: Int = 0,
    val guardiansLinked: Int = 0,
    val linksCreated: Int = 0,
    val rowsSkipped: Int = 0,
    val rowsFailed: Int = 0,
    val createdByName: String? = null,
    val createdAt: String? = null,
    val confirmedAt: String? = null,
    val completedAt: String? = null,
    val payloadPurged: Boolean = false,
)

data class ImportStudentInput(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val dateOfBirth: String? = null,
    val sex: String? = null,
    val schoolNumber: String? = null,
    val enrolledOn: String? = null,
    val adultLearner: String? = null,
    val group: String? = null,
)

data class ImportGuardianInput(
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val relationship: String? = null,
    val phone: String? = null,
    val email: String? = null,
    val priority: String? = null,
    val receivesAttendance: String? = null,
    val canSeeCharges: String? = null,
    val isPayer: String? = null,
)

data class ImportRowInput(
    val rowNo: Int,
    val student: ImportStudentInput,
    val guardians: List<ImportGuardianInput> = emptyList(),
)

data class ImportIssue(
    val code: String,
    val severity: String,
    val field: String? = null,
    val message: String,
    val relatedRowNo: Int? = null,
    val relatedStudentId: String? = null,
    val relatedGuardianId: String? = null,
)

data class ImportRow(
    val rowNo: Int,
    val status: String,
    val studentName: String? = null,
    val issues: List<ImportIssue> = emptyList(),
    val decision: String? = null,
    val outcome: String = "pending",
    val studentId: String? = null,
)

data class ImportRowPage(
    val items: List<ImportRow>,
    val nextCursor: String? = null,
)

data class ImportDecision(
    val rowNo: Int,
    val decision: String,
)

data class ChildSummary(
    val studentId: String,
    val name: String,
    val isPayer: Boolean = false,
    val status: StudentStatus = StudentStatus.Enrolled,
)

data class ChildProfile(
    val studentId: String,
    val nameAr: String? = null,
    val nameLatin: String? = null,
    val schoolNumber: String,
    val dateOfBirth: String? = null,
    val sex: Sex? = null,
    val status: StudentStatus,
    val relationship: Relationship? = null,
    val groups: List<GroupEnrolmentSummary> = emptyList(),
    val photo: String? = null,
) {
    val displayName: String get() = nameAr?.takeIf { it.isNotBlank() } ?: nameLatin.orEmpty()
}
