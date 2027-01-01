package com.manbitna.app.api

import com.manbitna.api.students.Relationship
import com.manbitna.api.students.StudentStatus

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
    /** 039: a 409 on adding or editing an extra session carries the findings that blocked it. */
    val check: CheckResult? = null,
    /** 059: the report a 409 names, to change instead or as it is now. */
    val absence: AbsenceNotice? = null,
    /** `absence_overlaps` (004): the absence already there. */
    val existingAbsenceId: String? = null,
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
    /** Sessions still to come that keep the room when it is archived (003 FR-027). */
    val futureSessions: Int = 0,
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
    val insured: Boolean? = null,
    val invite: com.manbitna.api.InviteAccount? = null,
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
    val insured: Boolean? = null,
    val invite: com.manbitna.api.InviteAccount? = null,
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

/** How an add to a group ended (003 FR-010a). */
data class GroupPlacement(val added: Int, val already: Int)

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

data class RosterEntry(
    val studentId: String,
    val name: String,
    /** This month's results, as words: only in a teacher's class roster (046). */
    val absence: String = "",
    val memorization: String = "",
    // The office's roster list (046) alone: the membership behind the row.
    val enrolmentId: String? = null,
    val endsOn: String? = null,
    // The pupil as the students list shows them (046 FR-032).
    val dateOfBirth: String? = null,
    val status: StudentStatus? = null,
    val guardianName: String? = null,
    val relationship: Relationship? = null,
    val guardianId: String? = null,
)

data class GroupRoster(
    val groupId: String,
    val on: String,
    val entries: List<RosterEntry>,
    /** Count of each view of a teacher's class roster (046). */
    val views: Map<String, Int> = emptyMap(),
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
    /** 039 R13: the type (in the reader's language) and note of an extra session; null for any other session. */
    val extraSession: ExtraSessionInfo? = null,
    val changes: List<SessionChangeMark> = emptyList(),
    /** 066 FR-032c: the day a moved lesson was on. */
    val movedFrom: String? = null,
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

// ── 039: exceptional extra sessions ──────────────────────────────────────────

data class ExtraSessionInfo(val type: String, val note: String?)

/** What the add form sends (and the check reads). [teacherId] is the direction's choice; a teacher is always herself. */
data class ExtraSessionInput(
    val groupId: String,
    val date: String,
    val start: String,
    val end: String,
    val typeId: String,
    val teacherId: String? = null,
    val roomId: String? = null,
    val note: String? = null,
    val reason: String? = null,
    val draft: Boolean = false,
    /** The session being edited, so the check leaves it out (check only). */
    val sessionId: String? = null,
)

/** One line of the availability check, already translated and redacted for the viewer (FR-013). */
data class CheckFinding(
    val kind: String,
    val severity: String,
    val text: String,
    val field: String? = null,
    val pupils: List<String> = emptyList(),
)

data class FreeTeacher(
    val id: String, val name: String, val free: Boolean, val whyNot: String?,
    /** A teacher (018 FR-002); the other employees come last. */
    val teaching: Boolean = true,
    /** Teaches the group on the date: chosen until the person chooses (039 FR-014). */
    val groupTeacher: Boolean = false,
)

data class CheckResult(
    val findings: List<CheckFinding>,
    val freeRooms: List<NamedRef>,
    /** Direction only (FR-014), free first. */
    val freeTeachers: List<FreeTeacher> = emptyList(),
) {
    val blocked: Boolean get() = findings.any { it.severity == "block" }
}

data class SessionType(val id: String, val label: String, val defaultKey: String?, val active: Boolean)

data class ExtraSession(
    val sessionId: String,
    val group: GroupRef,
    val date: String,
    val start: String,
    val end: String,
    val room: NamedRef?,
    val teacher: NamedRef,
    val type: SessionType,
    val note: String?,
    /** scheduled, changed, cancelled or taught. */
    val status: String,
    /** teacher or office. */
    val addedByRole: String,
    val addedByName: String,
    /** Direction only; null for a teacher. */
    val seen: Boolean? = null,
    val needsDecision: Boolean? = null,
    val editable: Boolean,
)

data class ExtraSessionEvent(val kind: String, val actor: String?, val channel: String, val at: String, val reason: String?)

data class ExtraSessionDetail(
    val session: ExtraSession,
    val reason: String?,
    val check: CheckResult?,
    val history: List<ExtraSessionEvent>,
)

data class ExtraSessionSummary(val count: Int, val byTeachers: Int, val minutes: Int)

data class ExtraSessionList(val items: List<ExtraSession>, val summary: ExtraSessionSummary)

/** An add is live at once (201), or a direction draft (202) published later from «مسودّات للنشر». */
sealed interface ExtraSessionAdded {
    data class Live(val session: ExtraSession) : ExtraSessionAdded
    data class Draft(val changeId: String) : ExtraSessionAdded
}

// ── 066 easy timetable changes (openapi.yaml of specs/066) ──

data class TimetableLesson(
    val sessionId: String,
    val date: String,
    val start: String,
    val end: String,
    val group: NamedRef,
    val teacher: NamedRef? = null,
    val room: NamedRef? = null,
    /** scheduled, changed, cancelled or taught. */
    val status: String,
    val canChange: Boolean,
    val fingerprint: String,
    /** The school's word such as «معدّلة». */
    val mark: String? = null,
    /** The planned day of a lesson moved to another one. */
    val movedFrom: String? = null,
)

data class WeekDay(val date: String, val name: String, val off: String? = null, val lessonCount: Int? = null)

data class TimetableWeek(
    val from: String,
    val openDay: String?,
    val days: List<WeekDay>,
    val lessons: List<TimetableLesson>,
    val movedAway: List<TimetableLesson>,
    /** A timetable is being prepared on the web (FR-046). */
    val preparing: Boolean,
    /** `"weekly"` when showing the governing regular timetable (067 FR-020, FR-025). */
    val scopeLocked: String? = null,
)

data class LessonFinding(val code: String, val severity: String, val text: String)

data class LessonPlace(
    val date: String,
    val start: String,
    val end: String,
    val room: NamedRef? = null,
    val roomChanged: Boolean = false,
    val warnings: List<LessonFinding> = emptyList(),
    val swapWith: TimetableLesson? = null,
)

data class LessonChoice(
    val id: String,
    val name: String,
    /** free, outside_hours, busy or other_staff. */
    val section: String,
    val subject: String? = null,
    val busyWith: String? = null,
    val busyUntil: String? = null,
)

data class LessonOptions(
    val lesson: TimetableLesson,
    val times: List<LessonPlace>,
    val swaps: List<LessonPlace>,
    val teachers: List<LessonChoice>,
    val rooms: List<LessonChoice>,
)

/** openapi `ChangeRequest`: [action] is move, teacher, room, swap, cancel or add. */
data class LessonChange(
    val action: String,
    /** The lesson changed; none for `add`. */
    val sessionId: String? = null,
    val withSessionId: String? = null,
    val date: String? = null,
    val start: String? = null,
    val end: String? = null,
    val teacherId: String? = null,
    val roomId: String? = null,
    val groupId: String? = null,
    /** True when previewing against the governing regular timetable (067 FR-020). */
    val regular: Boolean? = null,
)

data class ScopePreview(
    val allowed: Boolean,
    val from: String,
    val until: String? = null,
    val findings: List<LessonFinding> = emptyList(),
    val singleChanges: List<TimetableLesson> = emptyList(),
    val teacherJoinsGroup: Boolean = false,
    /** none, also_changed or kept_its_own. */
    val prepared: String = "none",
    /** The first later week that clashes (FR-017). */
    val clashWeek: String? = null,
)

data class ChangePreview(
    val before: List<TimetableLesson>,
    val after: List<LessonPlace>,
    val once: ScopePreview,
    val weekly: ScopePreview,
    val teachers: List<NamedRef> = emptyList(),
    val groups: List<NamedRef> = emptyList(),
    val pupils: Int = 0,
    val fingerprints: Map<String, String> = emptyMap(),
)

data class ConfirmChange(
    val change: LessonChange,
    val clientId: String,
    /** once or weekly. */
    val scope: String,
    val fingerprints: Map<String, String>,
    val notifyFamilies: Boolean = true,
    /** keep or replace. */
    val singleChanges: String = "keep",
    /** True when applying directly to the governing regular timetable (067 FR-020). */
    val regular: Boolean? = null,
)

data class TimetableChange(
    val id: String,
    val action: String,
    val scope: String,
    val sentence: String,
    val byName: String,
    val at: String,
    val canUndo: Boolean,
    val undone: Boolean = false,
)

data class FamilyCardItem(
    /** timetable_change, session_cancellation or extra_session. */
    val source: String,
    val id: String,
    val group: String,
    val now: String,
    /** once or weekly. */
    val scope: String,
    val before: String? = null,
    val room: String? = null,
    val from: String? = null,
)

data class FamilyCard(val studentId: String, val childName: String, val items: List<FamilyCardItem>, val more: Int)
