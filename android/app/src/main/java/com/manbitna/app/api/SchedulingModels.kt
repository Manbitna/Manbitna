package com.manbitna.app.api

/**
 * Localized RFC 7807 / Manbitna problem returned by the server (`application/problem+json`).
 * Android screens display `title`, field `errors` and `clashes` verbatim — no rule is re-implemented in Kotlin.
 */
data class ApiProblem(
    val status: Int,
    val code: String,
    val title: String,
    val detail: String? = null,
    val errors: Map<String, String> = emptyMap(),
    val clashes: List<TimetableClash> = emptyList(),
    val canOverride: Boolean = false,
    /** `roster_incomplete` (004 R3): the pupils still without a mark and the roster the school holds. */
    val missing: List<String> = emptyList(),
    val roster: List<RosterEntryDto> = emptyList(),
)

class ProblemException(val problem: ApiProblem) : Exception(problem.title)

data class NamedRef(val id: String, val name: String)
data class GroupRef(val id: String, val label: String)

// ── US1: Calendar ────────────────────────────────────────────────────────────

data class Term(
    val id: String,
    val academicYearId: String,
    val label: String,
    val startsOn: String,
    val endsOn: String,
)

data class AcademicYear(
    val id: String,
    val label: String,
    val startsOn: String,
    val endsOn: String,
    val terms: List<Term> = emptyList(),
)

data class Programme(
    val id: String,
    val name: String,
    val teachingDays: List<Int>?,
    val effectiveTeachingDays: List<Int>,
    val enabled: Boolean,
)

data class Room(
    val id: String,
    val name: String,
    val campusId: String?,
    val archived: Boolean,
)

data class CalendarException(
    val id: String,
    val kind: String,
    val label: String,
    val startsOn: String,
    val endsOn: String,
    val programmeId: String?,
    val status: String,
    val publicationId: String? = null,
)

// ── US2: Staff ───────────────────────────────────────────────────────────────

data class AvailabilityWindow(
    val weekday: Int,
    val startTime: String,
    val endTime: String,
)

data class StaffContact(
    val phoneE164: String,
    val phoneDisplay: String,
    val phoneVerified: Boolean,
)

enum class StaffDirectory(val value: String) {
    Teachers("teachers"),
    Employees("employees"),
}

data class StaffSummary(
    val id: String,
    val personId: String,
    val name: String,
    val kind: String,
    val title: String?,
    val startsOn: String,
    val endsOn: String?,
    val hasAccount: Boolean,
    val roles: List<String> = emptyList(),
    val currentGroups: List<GroupRef> = emptyList(),
)

data class TeachingAssignment(
    val id: String,
    val groupId: String,
    val groupLabel: String,
    val staffId: String,
    val staffName: String,
    val startsOn: String,
    val endsOn: String?,
    val endedReason: String? = null,
)

data class StaffDetail(
    val id: String,
    val personId: String,
    val name: String,
    val kind: String,
    val title: String?,
    val startsOn: String,
    val endsOn: String?,
    val endedReason: String?,
    val hasAccount: Boolean,
    val roles: List<String>,
    val assignments: List<TeachingAssignment>,
    val availability: List<AvailabilityWindow>,
    /** Present ONLY when the API returned `contact` (holder of `contact_visibility` or self). */
    val contact: StaffContact? = null,
    val photo: String? = null,
    val invitationStatus: String? = null,
)

data class StaffPersonCandidate(val id: String, val name: String)

data class StaffCreationOptions(
    val submissionId: String? = null,
    val personId: String? = null,
    val email: String? = null,
    val sendInvitation: Boolean = false,
    val accessRole: String? = null,
)

data class StaffEndResult(
    val staff: StaffDetail,
    val assignmentsEnded: Int,
    val futureSessionsNeedingTeacher: Int,
)

// ── US3: Groups & Enrolments ─────────────────────────────────────────────────

data class GroupSummary(
    val id: String,
    val programmeId: String,
    val programmeName: String,
    val termId: String?,
    val termLabel: String?,
    val label: String,
    val capacity: Int?,
    val studentCount: Int,
    val archived: Boolean,
    val teachers: List<NamedRef> = emptyList(),
    val academicYearLabel: String? = null,
) {
    val periodLabel: String get() = listOfNotNull(academicYearLabel, termLabel).joinToString(" · ")
}

data class GroupEnrolment(
    val id: String,
    val groupId: String,
    val groupLabel: String,
    val programmeName: String,
    val studentId: String,
    val studentName: String,
    val startsOn: String,
    val endsOn: String?,
    val endedReason: String?,
    val transferredFromId: String?,
    val capacityOverrideReason: String? = null,
)

data class RosterEntry(val studentId: String, val name: String)

data class GroupRoster(
    val groupId: String,
    val on: String,
    val entries: List<RosterEntry>,
)

// ── US4: Timetables ──────────────────────────────────────────────────────────

data class TimetableSummary(
    val id: String,
    val kind: String,
    val label: String,
    val status: String,
    val effectiveFrom: String,
    val effectiveTo: String?,
    val basedOnId: String?,
    val slotCount: Int,
    val publishedAt: String?,
    val publicationId: String?,
)

data class TimetableSlot(
    val id: String,
    val slotKey: String,
    val timetableId: String,
    val groupId: String,
    val groupLabel: String,
    val weekday: Int,
    val startTime: String,
    val endTime: String,
    val teacherId: String?,
    val teacherName: String?,
    val roomId: String?,
    val roomName: String?,
    val revision: Int,
)

data class TimetableDetail(
    val summary: TimetableSummary,
    val slots: List<TimetableSlot>,
    val weekOrder: List<Int>,
)

data class TimetableWarning(
    val code: String,
    val message: String,
    val slotIds: List<String> = emptyList(),
    val studentCount: Int? = null,
)

data class TimetableClash(
    val resource: String,
    val resourceId: String? = null,
    val resourceName: String? = null,
    val slotId: String? = null,
    val sessionId: String? = null,
    val groupLabel: String = "",
    val weekday: Int = 0,
    val date: String? = null,
    val startTime: String = "",
    val endTime: String = "",
    val code: String? = null,
)

data class SavedSlot(
    val slot: TimetableSlot,
    val warnings: List<TimetableWarning>,
)

data class TimetableCheck(
    val blocking: List<TimetableClash>,
    val warnings: List<TimetableWarning>,
)

data class SlotDiffRow(
    val kind: String,
    val slotKey: String,
    val groupId: String,
    val groupLabel: String,
    val before: TimetableSlot?,
    val after: TimetableSlot?,
)

data class SessionCounts(
    val toCreate: Int = 0,
    val toUpdate: Int = 0,
    val toWithdraw: Int = 0,
    val toCancel: Int = 0,
    val keptOneOffs: Int = 0,
    val orphanedOneOffs: Int = 0,
)

data class PublishPreview(
    val timetableId: String,
    val replacesId: String?,
    val effectiveFrom: String,
    val effectiveTo: String?,
    val slotChanges: List<SlotDiffRow>,
    val teachers: List<NamedRef>,
    val groups: List<GroupRef>,
    val studentCount: Int,
    val guardianCount: Int,
    val sessions: SessionCounts,
    val blocking: List<TimetableClash> = emptyList(),
    val warnings: List<TimetableWarning> = emptyList(),
)

data class Publication(
    val id: String,
    val kind: String,
    val timetableId: String?,
    val timetableLabel: String?,
    val publishedByName: String,
    val publishedAt: String,
    val affectedFrom: String,
    val affectedTo: String,
    val materialisedUntil: String?,
    val materialisedAt: String?,
) {
    val done: Boolean get() = materialisedAt != null
}

// ── US5: One-off Changes & Holidays ──────────────────────────────────────────

data class SessionChangeSession(
    val id: String,
    val group: GroupRef,
    val sessionDate: String?,
)

data class SessionChange(
    val id: String,
    val kind: String,
    val status: String,
    val reason: String,
    val session: SessionChangeSession?,
    val publicationId: String?,
    val createdByName: String,
    val createdAt: String,
)

data class ChangesPreview(
    val publication: Publication?,
    val sessionChanges: List<SessionChange>,
    val calendarExceptions: List<CalendarException>,
    val teachers: List<NamedRef>,
    val groups: List<GroupRef>,
    val studentCount: Int,
    val guardianCount: Int,
    val sessions: SessionCounts,
    val affectedFrom: String,
    val affectedTo: String,
)

// ── US6: Schedules & Today ───────────────────────────────────────────────────

data class SessionChangeMark(
    val field: String,
    val usualRoom: String? = null,
    val usualStartTime: String? = null,
    val usualEndTime: String? = null,
    val usualTeacher: String? = null,
)

data class SessionView(
    val id: String,
    val group: GroupRef,
    val sessionDate: String,
    val startTime: String,
    val endTime: String,
    val status: String,
    val cancelReason: String? = null,
    val cancelNote: String? = null,
    val room: NamedRef? = null,
    val teacher: NamedRef? = null,
    val extra: Boolean = false,
    val changes: List<SessionChangeMark> = emptyList(),
    val needsTeacher: String = "none",
    /** The substitute when the teacher shown comes from cover (004; shown with the cover word in 019). */
    val cover: NamedRef? = null,
    /** Pupils marked and on the roster, only for registers the reader may see (028 R7). */
    val marked: Int? = null,
    val total: Int? = null,
)

data class TodayGroup(
    val group: GroupRef,
    val sessions: List<SessionView>,
)

data class TodayCounts(
    val scheduled: Int = 0,
    val changed: Int = 0,
    val cancelled: Int = 0,
)

data class OfficeToday(
    val date: String,
    val isTeachingDay: Boolean,
    val closure: CalendarException?,
    val groups: List<TodayGroup>,
    val needsTeacher: List<SessionView>,
    val counts: TodayCounts,
)

// 019: subject weeks.
enum class SubjectKind(val query: String) { Group("group_id"), Teacher("teacher_id"), Room("room_id"), Student("student_id") }

data class WeekSubject(val kind: SubjectKind, val id: String)

data class CalendarDayException(val kind: String, val name: String, val programmeId: String?)

/** One day of a subject's week: a weekend day, a teaching day of one of its programmes, and its holidays and closures. */
data class CalendarDay(val date: String, val rest: Boolean, val teaching: Boolean, val exceptions: List<CalendarDayException>)

/** A slot of an open draft on one date of the window (or of the timetable in force on the dates the draft leaves). */
data class ProjectedSlot(
    val date: String,
    val start: String,
    val end: String,
    val group: GroupRef,
    val teacher: NamedRef?,
    val room: NamedRef?,
)
