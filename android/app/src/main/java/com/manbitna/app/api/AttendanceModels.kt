package com.manbitna.app.api

/** Models for feature 004 (`specs/004-attendance-and-cover/contracts/openapi.yaml`). */

data class StaffRef(val id: String, val name: String)

data class StudentRef(val id: String, val name: String)

data class RoomRef(val id: String, val name: String)

data class AttendanceSessionRef(
    val id: String,
    val group: GroupRef,
    val sessionDate: String,
    val startTime: String,
    val endTime: String,
    val room: RoomRef? = null,
    val status: String = "scheduled",
    /** 039: set on an extra session (the server adds it to the register's session ref); absent means no mark. */
    val extraSession: ExtraSessionInfo? = null,
)

data class MarkLabelsDto(
    val present: String,
    val absent: String,
    val late: String,
    val excused: String,
)

data class CoordinatorRef(
    val membershipId: String,
    val personName: String,
    val startsOn: String,
)

data class AttendanceSettingsDto(
    val attendanceMode: String,
    val releasePolicy: String,
    val correctionWindowTeachingDays: Int,
    val dailyCutoffTime: String,
    val sessionGraceMinutes: Int,
    val excuseConversionRoles: List<String>,
    val markLabels: MarkLabelsDto? = null,
    val coverCoordinator: CoordinatorRef? = null,
    val selfCheckIn: Boolean = true,
    val arrivalNotifications: Boolean = true,
    val checkInLeadMinutes: Int = 15,
)

data class AttendanceSettingsUpdate(
    val releasePolicy: String? = null,
    val correctionWindowTeachingDays: Int? = null,
    val dailyCutoffTime: String? = null,
    val sessionGraceMinutes: Int? = null,
    val excuseConversionRoles: List<String>? = null,
    val markLabels: Map<String, String>? = null,
    val coverCoordinatorMembershipId: String? = null,
    val updateCoordinator: Boolean = false,
    val coordinatorChangeReason: String? = null,
    val selfCheckIn: Boolean? = null,
    val arrivalNotifications: Boolean? = null,
    val checkInLeadMinutes: Int? = null,
)

data class SubstituteDto(
    val staffId: String,
    val name: String,
    val overrideFlags: List<String> = emptyList(),
    val overrideReason: String? = null,
    val invited: Boolean = false,
)

data class CoverDecisionDto(
    val id: String,
    val sessionId: String,
    val absenceId: String,
    val kind: String,
    val note: String? = null,
    val changeReason: String? = null,
    val late: Boolean = false,
    val decidedBy: String,
    val decidedAt: String,
    val substitute: SubstituteDto? = null,
    val supersededAt: String? = null,
    val endCause: String? = null,
)

data class DeskItemDto(
    val session: AttendanceSessionRef,
    val absenceId: String,
    val absenceStatus: String,
    val absentTeacher: StaffRef,
    val state: String,
    val decision: CoverDecisionDto? = null,
)

data class AbsenceDto(
    val id: String,
    val staff: StaffRef,
    val startsAt: String,
    val endsAt: String,
    val reason: String? = null,
    val status: String,
    val reportedBy: String,
    val reportedAt: String,
    val onBehalf: Boolean = false,
    val enteredAfterStart: Boolean = false,
    val lateReason: String? = null,
    val confirmedBy: String? = null,
    val confirmedAt: String? = null,
    val withdrawnReason: String? = null,
    val replacesAbsenceId: String? = null,
    val affectedSessions: List<DeskItemDto> = emptyList(),
)

data class AttendanceTodayDto(
    val date: String,
    val pendingConfirmation: Int,
    val pending: Int,
    val uncoveredDecided: Int,
    val registersExpected: Int,
    val registersSubmitted: Int,
    val registersOutstanding: Int,
    val deskPreview: List<DeskItemDto> = emptyList(),
)

data class CandidateDto(
    val staffId: String,
    val name: String,
    val kind: String,
    val hasAccount: Boolean,
    /** A teacher (018 FR-002); the other employees come after them, in a group of their own (004 FR-006). */
    val teaching: Boolean = true,
    val overrideFlags: List<String> = emptyList(),
    val blockedReasons: List<String> = emptyList(),
)

data class CoverOptionsDto(
    val session: AttendanceSessionRef,
    val free: List<CandidateDto>,
    val override: List<CandidateDto>,
    val blocked: List<CandidateDto>,
    /** `reported` until the office confirms it: no decision before that (FR-042). */
    val absenceStatus: String? = null,
    /** A decision now needs `change_reason`: the session has started, or a decision is replaced (FR-011). */
    val changeReasonRequired: Boolean = false,
    /** Cancelling is the direction's (038 FR-048), through its own confirmation. */
    val canCancel: Boolean = false,
)

data class CoverDecisionRequestDto(
    val absenceId: String,
    val expectedDecisionId: String?,
    val kind: String,
    val substituteStaffId: String? = null,
    val overrideReason: String? = null,
    val note: String? = null,
    val changeReason: String? = null,
    val inviteEmail: String? = null,
    val allowAnnouncements: Boolean = false,
)

data class RosterEntryDto(
    val studentId: String,
    val name: String,
    val mark: String? = null,
    val submittedMark: String? = null,
    val corrected: Boolean = false,
    val markedAt: String? = null,
    /** `teacher`, `check_in_phone` or `check_in_print` (feature 020); null without a mark. */
    val source: String? = null,
    /** Takes part in a school activity overlapping the session (047 FR-025); it marks nothing. */
    val activity: Boolean = false,
    /** The family announced an absence for the session's day (059 FR-007): no mark, and never the reason. */
    val announced: Boolean = false,
)

data class RegisterSummaryDto(
    val sessionId: String,
    val status: String,
    val revision: Int,
    val submittedAt: String? = null,
    val releasedAt: String? = null,
)

data class RegisterCanDto(
    val write: Boolean,
    val submit: Boolean,
    val correct: Boolean,
    val release: Boolean,
    val submitLate: Boolean,
    /** May change an absence into an excused one (004 FR-029). */
    val excuse: Boolean = false,
)

data class TeacherOfRecordDto(
    val staffId: String,
    val name: String,
    val source: String,
)

/** The teacher's key for this session's changing code (feature 020), sent only to the teacher of record. */
data class CheckInResultDto(
    val outcome: String,
    val studentName: String? = null,
    val target: ScanTargetDto? = null,
    val choices: List<ScanChoiceDto> = emptyList(),
)

/** The register an accepted scan marked (027 entrance-scan). */
data class ScanTargetDto(val sessionId: String, val group: String, val room: String?, val startsAt: String, val endsAt: String)

/** One register a card could belong to; the operator picks (M05). */
data class ScanChoiceDto(val sessionId: String, val group: String, val teacher: String?, val room: String?, val startsAt: String, val endsAt: String)

data class ScanCapabilitiesDto(val entrance: Boolean, val sessionScope: Boolean, val scanEnabled: Boolean)

data class RecentScanDto(val studentName: String, val group: String?, val operator: String?, val at: String, val sessionId: String?)

data class RecentScansDto(val count: Int, val items: List<RecentScanDto>)

data class AttendanceCardDto(
    val schoolName: String,
    val studentName: String,
    val qrRows: List<String>,
    val photo: String? = null,
)

data class RegisterViewDto(
    val session: AttendanceSessionRef,
    val scope: String,
    val status: String,
    val revision: Int,
    val dueAt: String,
    val overdue: Boolean,
    val teacherOfRecord: TeacherOfRecordDto,
    val labels: MarkLabelsDto,
    val roster: List<RosterEntryDto>,
    val submittedAt: String? = null,
    val releasedAt: String? = null,
    val correctionWindowEndsAt: String,
    val can: RegisterCanDto,
    val serverTime: String,
    val canScanCards: Boolean = false,
    /** No arrival alert is sent for a scan after this moment (RFC 3339); null when the server sends none. */
    val arrivalAlertUntil: String? = null,
)

data class MyRegisterItemDto(
    val session: AttendanceSessionRef,
    val scope: String,
    val status: String,
    val dueAt: String,
    val cover: Boolean,
    val rosterSize: Int,
    val canWrite: Boolean,
    /** `todo`, `upcoming`, `closed` or `sent`, as the school sorts it (004 FR-028); null in a copy saved before that. */
    val view: String? = null,
)

data class MarkOpDto(
    val opId: String,
    val studentId: String,
    val mark: String?,
    val markedAt: String,
    /** The mark the phone showed when the person acted (004 FR-026); null when the pupil was unmarked. */
    val fromMark: String? = null,
)

data class SubmitIntentDto(
    val submittedAt: String,
    val studentIds: List<String>,
    val lateReason: String? = null,
)

data class SyncRequestDto(
    val batchId: String,
    val baseRevision: Int? = null,
    val ops: List<MarkOpDto>,
    val submit: SubmitIntentDto? = null,
)

data class SyncConflictDto(
    val studentId: String,
    val serverMark: String?,
    val setByName: String? = null,
    val setAt: String,
)

data class SyncRejectedDto(
    val opId: String,
    val studentId: String,
    val reason: String,
)

data class SyncResultDto(
    val register: RegisterSummaryDto,
    val applied: List<String>,
    val rejected: List<SyncRejectedDto> = emptyList(),
    val conflicts: List<SyncConflictDto> = emptyList(),
    val roster: List<RosterEntryDto>? = null,
    val receivedAt: String,
    val replayed: Boolean = false,
)

data class CorrectionOpDto(
    val opId: String,
    val studentId: String,
    val fromMark: String?,
    val toMark: String,
    val reason: String,
    val markedAt: String,
)

data class CorrectionRequestDto(
    val batchId: String,
    val corrections: List<CorrectionOpDto>,
)

data class CorrectionAppliedDto(
    val opId: String,
    val correctionId: String,
    val effectiveMark: String,
)

data class CorrectionRejectedDto(
    val opId: String,
    val reason: String,
    val currentMark: String? = null,
)

data class CorrectionResultDto(
    val register: RegisterSummaryDto,
    val applied: List<CorrectionAppliedDto>,
    val rejected: List<CorrectionRejectedDto>,
    val receivedAt: String,
    val replayed: Boolean = false,
)

data class CorrectionItemDto(
    val correctionId: String,
    val student: StudentRef,
    val submittedMark: String?,
    val fromMark: String?,
    val toMark: String,
    val reason: String,
    val correctedBy: String,
    val correctedAt: String,
)

data class OutstandingItemDto(
    val session: AttendanceSessionRef,
    val scope: String,
    val status: String,
    val dueAt: String,
    val overdue: Boolean,
    /** Null when the session has no teacher of record to remind (the API sends `teacher.id: null`). */
    val teacher: StaffRef?,
    val cover: Boolean,
    val lastRemindedAt: String? = null,
)

data class OutstandingTotalsDto(
    val expected: Int,
    val submittedOnTime: Int,
)

data class OutstandingPageDto(
    val items: List<OutstandingItemDto>,
    val totals: OutstandingTotalsDto,
)

data class AwaitingReleaseItemDto(
    val session: AttendanceSessionRef,
    val scope: String,
    val submittedAt: String,
    val present: Int,
    val absent: Int,
    val late: Int,
    val excused: Int,
)

data class FamilyEntryDto(
    val registerDate: String,
    val scope: String,
    val groupLabel: String,
    val startTime: String? = null,
    val endTime: String? = null,
    val mark: String,
    val corrected: Boolean,
)

data class FamilyAttendanceDto(
    val student: StudentRef,
    val labels: MarkLabelsDto,
    val entries: List<FamilyEntryDto>,
)

data class AbsentPupilItemDto(
    val student: StudentRef,
    val group: GroupRef,
    val session: AttendanceSessionRef,
    val mark: String,
    val markId: String,
    val attempts: Int,
    val lastAttemptAt: String? = null,
    val lastOutcome: String? = null,
)

data class GuardianCallOptionDto(
    val guardianId: String,
    val guardianName: String,
    val relationship: String,
    val priority: Int,
    val numberVerified: Boolean,
)

data class ContactAttemptDto(
    val id: String,
    val studentId: String,
    val guardianId: String,
    val attendanceMarkId: String? = null,
    val purpose: String,
    val startedBy: String,
    val startedAt: String,
    val outcome: String? = null,
    val outcomeAt: String? = null,
    val note: String? = null,
)

data class ContactOptionsDto(
    val guardians: List<GuardianCallOptionDto>,
    val attempts: List<ContactAttemptDto>,
)

data class ContactAttemptStartedDto(
    val attempt: ContactAttemptDto,
    val tel: String? = null,
)

data class StudentAttendanceEntryDto(
    val registerDate: String,
    val scope: String,
    val group: GroupRef,
    val mark: String,
    val submittedMark: String,
    val corrected: Boolean,
    val releasedAt: String? = null,
    val corrections: List<CorrectionItemDto> = emptyList(),
)

data class StudentAttendanceDto(
    val student: StudentRef,
    val entries: List<StudentAttendanceEntryDto>,
)
