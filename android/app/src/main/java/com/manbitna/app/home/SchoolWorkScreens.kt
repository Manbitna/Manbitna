package com.manbitna.app.home

import androidx.compose.foundation.layout.fillMaxSize
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbColors
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.draw.clip
import androidx.compose.ui.Alignment
import androidx.compose.material3.Icon
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.clickable
import androidx.compose.foundation.background
import java.time.ZoneId
import java.time.LocalDateTime
import com.manbitna.app.schedule.WeekAgendaScreen
import com.manbitna.app.api.SessionView
import com.manbitna.app.attendance.UpcomingLesson
import com.manbitna.app.api.OutstandingItemDto
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.annotation.StringRes
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.api.students.ApiResult
import com.manbitna.api.students.StudentDetail
import com.manbitna.api.students.StudentStatus
import com.manbitna.api.students.StudentsApi
import com.manbitna.app.R
import com.manbitna.app.absence.AbsenceDetailScreen
import com.manbitna.app.absence.AbsencesViewModel
import com.manbitna.app.absence.MyAbsencesScreen
import com.manbitna.app.absence.ReportAbsenceScreen
import com.manbitna.app.absence.ReportAbsenceViewModel
import com.manbitna.app.admin.attendance.AttendanceSettingsScreen
import com.manbitna.app.admin.attendance.AttendanceSettingsViewModel
import com.manbitna.app.api.AttendanceApi
import com.manbitna.app.api.DeskItemDto
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.api.WeekSubject
import com.manbitna.app.calendar.CalendarScreen
import com.manbitna.app.calendar.CalendarViewModel
import com.manbitna.app.changes.ChangesScreen
import com.manbitna.app.changes.ChangesViewModel
import com.manbitna.app.cover.CoverHistoryScreen
import com.manbitna.app.cover.CoverOptionsSheet
import com.manbitna.app.cover.CoverOptionsViewModel
import com.manbitna.app.followup.AbsentPupilsList
import com.manbitna.app.followup.AffectedSessionsList
import com.manbitna.app.followup.CoverDeskList
import com.manbitna.app.followup.TeacherAbsencesList
import com.manbitna.app.followup.CallSheet
import com.manbitna.app.followup.CallSheetViewModel
import com.manbitna.app.followup.LateRegistersScreen
import com.manbitna.app.followup.PupilAttendanceScreen
import com.manbitna.app.followup.PupilAttendanceViewModel
import com.manbitna.app.followup.ReleaseQueueList
import com.manbitna.app.groups.GroupDetailScreen
import com.manbitna.app.groups.GroupsListScreen
import com.manbitna.app.groups.GroupsViewModel
import com.manbitna.app.schedule.SubjectHeading
import com.manbitna.app.schedule.SubjectWeekScreen
import com.manbitna.app.schedule.SubjectWeekViewModel
import com.manbitna.app.staff.StaffDetailScreen
import com.manbitna.app.staff.StaffDirectoryScreen
import com.manbitna.app.staff.StaffViewModel
import com.manbitna.app.api.StaffDirectory
import com.manbitna.app.timetable.TimetableEditorScreen
import com.manbitna.app.timetable.TimetableEditorViewModel
import com.manbitna.app.timetable.TimetableVersionsScreen
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTopBar
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope

internal val schedulingPages = setOf(
    SchoolPage.Today, SchoolPage.Staff, SchoolPage.Employees, SchoolPage.StaffDetail, SchoolPage.OwnStaff,
    SchoolPage.Calendar, SchoolPage.Groups, SchoolPage.GroupDetail, SchoolPage.Timetables,
    SchoolPage.Timetable, SchoolPage.Changes, SchoolPage.SubjectWeek, SchoolPage.Week,
)

@Composable
internal fun OfficeWorkShortcuts(access: SchoolAccess, open: (SchoolRoute) -> Unit) {
    val sections = listOf(
        R.string.daily_ops_nav_label to listOf(
            SchoolPage.Today to R.string.today_title,
            SchoolPage.OfficeAbsences to R.string.absence_office_title,
            SchoolPage.CoverDesk to R.string.cover_desk_title,
            SchoolPage.AbsentPupils to R.string.contact_absent_title,
            SchoolPage.Outstanding to R.string.outstanding_title,
            SchoolPage.ReleaseQueue to R.string.release_queue_title,
        ),
        R.string.nav_section_community to listOf(
            SchoolPage.Students to R.string.students_directory_title,
            SchoolPage.Guardians to R.string.guardians_directory_title,
            SchoolPage.Staff to R.string.teachers_directory_title,
            SchoolPage.Groups to R.string.groups_title,
        ),
        R.string.nav_section_today to listOf(
            SchoolPage.Timetables to R.string.timetable_title,
            SchoolPage.Calendar to R.string.calendar_title,
            SchoolPage.Changes to R.string.changes_title,
            SchoolPage.AttendanceSettings to R.string.attendance_settings_title,
        ),
    )
    sections.forEach { (label, entries) ->
        val visible = entries.filter { access.allows(it.first) }
        if (visible.isNotEmpty()) {
            MbSectionHeader(text = stringResource(label))
            WorkLinks(visible, open)
        }
    }
    if (access.role == "finance_officer") WorkLinks(listOf(SchoolPage.OwnStaff to R.string.android_own_staff_record), open)
}

@Composable
internal fun TeacherWorkShortcuts(access: SchoolAccess, open: (SchoolRoute) -> Unit) {
    WorkTiles(
        listOf(
            Triple(SchoolPage.ReportMyAbsence, R.string.android_report_my_absence, R.drawable.ic_calendar),
            Triple(SchoolPage.MyAbsences, R.string.absence_my_title, R.drawable.ic_clock),
            Triple(SchoolPage.Groups, R.string.groups_teacher_title, R.drawable.ic_users),
            Triple(SchoolPage.OwnStaff, R.string.android_own_staff_record, R.drawable.ic_id_card),
            Triple(SchoolPage.CoverDesk, R.string.cover_desk_title, R.drawable.ic_arrow_up_down),
            Triple(SchoolPage.OfficeAbsences, R.string.absence_office_title, R.drawable.ic_file_text),
        ).filter { access.allows(it.first) },
        open,
    )
}

/** The teacher home's shortcuts as tinted tiles, two by two (048 FR-019). */
@Composable
private fun WorkTiles(entries: List<Triple<SchoolPage, Int, Int>>, open: (SchoolRoute) -> Unit) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        entries.chunked(2).forEach { pair ->
            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Max), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                pair.forEach { (page, name, icon) ->
                    Row(
                        Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .clip(RoundedCornerShape(space.radiusControl))
                            .background(colors.mainTint)
                            .defaultMinSize(minHeight = 56.dp)
                            .clickable(role = Role.Button) { open(SchoolRoute(page)) }
                            .padding(horizontal = space.s3, vertical = space.s2),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        Icon(painterResource(icon), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(22.dp))
                        BasicText(stringResource(name), Modifier.weight(1f), style = type.small.copy(color = colors.mainText, fontWeight = FontWeight.SemiBold))
                    }
                }
                if (pair.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

@Composable
@OptIn(ExperimentalLayoutApi::class)
internal fun WorkLinks(entries: List<Pair<SchoolPage, Int>>, open: (SchoolRoute) -> Unit) {
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        entries.forEach { (page, name) ->
            MbButton(
                text = stringResource(name),
                onClick = { open(SchoolRoute(page)) },
                variant = MbButtonVariant.Quiet,
            )
        }
    }
}

@Composable
internal fun SchedulingDestination(
    api: SchedulingApi,
    students: StudentsApi,
    membershipId: String,
    route: SchoolRoute,
    access: SchoolAccess,
    today: LocalDate,
    arabicIndic: Boolean,
    open: (SchoolRoute) -> Unit,
    back: () -> Unit,
    modifier: Modifier = Modifier,
    weekendDays: List<Int> = emptyList(),
    attendance: AttendanceApi? = null,
    zone: ZoneId = ZoneId.systemDefault(),
    monthNames: String? = null,
    behaviour: com.manbitna.app.api.BehaviourNotesApi? = null, // 040 behaviour notes
    print: suspend (path: String, body: org.json.JSONObject) -> ByteArray = { _, _ -> ByteArray(0) }, // 046
    paper: com.manbitna.app.api.PaperApi? = null, // 059
) {
    val outstanding: suspend (String, String) -> List<OutstandingItemDto> = { from, to ->
        requireNotNull(attendance).listOutstandingRegisters(from, to).items
    }
    when (route.page) {
        // The header carries the section tabs of «اليوم» (051), «المتابعة الورقية» among them.
        SchoolPage.Today -> Column(modifier.fillMaxSize()) {
            MbTopBar(title = stringResource(R.string.today_sessions_title), onBack = back)
            com.manbitna.app.schedule.OfficeTodayList(
                requireNotNull(attendance),
                onOpenSession = { open(sessionRoute(it)) },
                onCancelSession = { open(SchoolRoute(SchoolPage.SessionCancellation, it)) },
                modifier = Modifier.weight(1f),
            )
        }
        SchoolPage.Week -> if (!access.office) {
            val vm = rememberKept("teacher-week", api) { com.manbitna.app.schedule.ScheduleViewModel(api) }
            com.manbitna.app.schedule.TeacherWeekScreen(
                vm, today, weekendDays, monthNames, arabicIndic, onOpenSession = { open(sessionRoute(it)) }, modifier = modifier,
            )
        } else WeekAgendaScreen(
            api, now = { LocalDateTime.now(zone) }, weekendDays = weekendDays, monthNames = monthNames,
            loadOutstanding = outstanding,
            onOpenSession = { open(sessionRoute(it)) },
            onOpenTimetable = { open(SchoolRoute(SchoolPage.Timetable, it)) },
            modifier = modifier,
            onBack = back,
            onAddExtra = { day: LocalDate -> open(com.manbitna.app.extrasessions.extraSessionAddRoute(date = day.toString())) }
                .takeIf { access.allows(SchoolPage.ExtraSessionForm) },
        )
        SchoolPage.Staff, SchoolPage.Employees -> {
            val directory = if (route.page == SchoolPage.Staff) StaffDirectory.Teachers else StaffDirectory.Employees
            val vm = rememberScreenDraft("staff-$directory") { StaffViewModel(api, directory, canInvite = access.canInvite, canCreate = access.office) }
            StaffDirectoryScreen(
                vm, { open(SchoolRoute(SchoolPage.StaffDetail, it)) }, back, modifier, print = print,
                onOpenWeek = { open(subjectWeek(SubjectKind.Teacher, it)) },
            )
        }
        SchoolPage.StaffDetail, SchoolPage.OwnStaff -> {
            val vm = rememberKept("staff-detail", api) { StaffViewModel(api) }
            StaffDetailScreen(
                vm, route.id, route.page == SchoolPage.OwnStaff, back, modifier, today = today,
                paper = paper.takeIf { route.page == SchoolPage.StaffDetail && access.allows(SchoolPage.Paper) },
                onOpenWeek = route.id?.takeIf { route.page == SchoolPage.StaffDetail }?.let { id ->
                    { open(subjectWeek(SubjectKind.Teacher, id)) }
                },
            )
        }
        SchoolPage.Groups -> {
            val vm = rememberScreenDraft("groups") { GroupsViewModel(api) }
            GroupsListScreen(
                vm, !access.office, { open(SchoolRoute(SchoolPage.GroupDetail, it)) }, back, modifier, print = print,
                onOpenWeek = { open(subjectWeek(SubjectKind.Group, it)) },
            )
        }
        SchoolPage.GroupDetail -> {
            val vm = rememberKept("group-detail", api) { GroupsViewModel(api) }
            GroupDetailScreen(
                vm, route.requiredId, !access.office, back, modifier,
                onOpenStudent = { open(SchoolRoute(SchoolPage.StudentRecord, it)) },
                onOpenWeek = { open(subjectWeek(SubjectKind.Group, route.requiredId)) },
                monthNames = monthNames,
                onAddExtra = { open(com.manbitna.app.extrasessions.extraSessionAddRoute(route.requiredId)) }
                    .takeIf { access.allows(SchoolPage.ExtraSessionForm) },
                behaviour = behaviour?.takeIf { access.role == "teacher" || access.role == "director" }, // 040 behaviour notes
                print = print,
                searchStudents = if (!access.office) null else { query ->
                    val result = studentRequest { students.listStudents(membershipId, q = query, statuses = listOf(StudentStatus.Enrolled), limit = 25) }
                    when (result) {
                        is ApiResult.Ok -> result.value.items.map { NamedRef(it.studentId, "${it.displayName} · \u2066${it.schoolNumber}\u2069") }
                        is ApiResult.Err -> null
                    }
                },
            )
        }
        SchoolPage.Calendar -> {
            val vm = rememberKept("calendar", api) { CalendarViewModel(api) }
            CalendarScreen(vm, requireNotNull(attendance), back, modifier, onOpenRoomWeek = { open(subjectWeek(SubjectKind.Room, it)) }, section = route.relatedId)
        }
        SchoolPage.SubjectWeek -> {
            val kind = requireNotNull(SubjectKindRoute.of(route.relatedId))
            val subject = WeekSubject(kind, route.requiredId)
            val vm = rememberKept("subject-week", api, subject) { SubjectWeekViewModel(api) }
            SubjectWeekScreen(
                vm = vm,
                subject = subject,
                office = access.office,
                today = today,
                week = route.date?.let { runCatching { LocalDate.parse(it) }.getOrNull() },
                weekendDays = weekendDays,
                arabicIndic = arabicIndic,
                loadHeading = {
                    when (kind) {
                        SubjectKind.Group -> api.getGroup(subject.id).let { SubjectHeading(it.label, !it.archived) }
                        SubjectKind.Teacher -> api.getStaff(subject.id).let { SubjectHeading(it.name, it.endsOn == null || it.endsOn > today.toString()) }
                        SubjectKind.Room -> api.listRooms(includeArchived = true).firstOrNull { it.id == subject.id }?.let { SubjectHeading(it.name, !it.archived) }
                        SubjectKind.Student -> (studentRequest { students.getStudent(membershipId, subject.id) } as? ApiResult.Ok)
                            ?.value?.let { SubjectHeading(it.displayName, it.status == StudentStatus.Enrolled) }
                    }
                },
                onOpenSubject = { open(subjectWeek(it.kind, it.id)) },
                onOpenSession = if (access.allows(SchoolPage.Register)) ({ open(sessionRoute(it)) }) else null,
                onBack = back,
                modifier = modifier,
            )
        }
        SchoolPage.Timetables -> {
            val vm = rememberKept("timetables", api) { TimetableEditorViewModel(api) }
            TimetableVersionsScreen(vm, requireNotNull(attendance), { open(SchoolRoute(SchoolPage.Timetable, it)) }, back, modifier)
        }
        SchoolPage.Timetable, SchoolPage.Changes -> LoadForRoute(
            key = api,
            load = { loadSchedulingChoices(api) },
            onBack = back,
            title = if (route.page == SchoolPage.Timetable) R.string.timetable_title else R.string.changes_title,
        ) { choices ->
            if (route.page == SchoolPage.Timetable) {
                val vm = rememberKept("timetable", api) { TimetableEditorViewModel(api) }
                TimetableEditorScreen(
                    vm, route.requiredId, choices.groups, choices.teachers, choices.rooms, arabicIndic, back, modifier,
                )
            } else {
                val vm = rememberKept("changes", api) { ChangesViewModel(api) }
                val from = route.date?.let(LocalDate::parse) ?: today
                ChangesScreen(
                    vm, from.toString(), from.plusDays(7).toString(),
                    choices.groups, choices.teachers, choices.rooms, back, modifier,
                    initialSessionId = route.id,
                    onCancelSession = { open(SchoolRoute(SchoolPage.SessionCancellation, it)) },
                )
            }
        }
        else -> error("Not a scheduling destination: ${route.page}")
    }
}

/** The lesson and pupils behind a route that names its group and date, for a day with no register yet (028 R3). */
internal fun upcomingLesson(
    api: SchedulingApi,
    route: SchoolRoute,
    role: String,
    today: LocalDate = LocalDate.now(),
): (suspend () -> UpcomingLesson?)? {
    val date = route.date
    val group = route.relatedId
    // 039: a staff alert names only the session; a teacher's own coming lessons are searched for it.
    if ((date == null || group == null) && role != "teacher") return null
    return {
        val found = if (date != null) {
            val next = LocalDate.parse(date).plusDays(1).toString()
            val sessions = if (role == "teacher") api.getMySessions(date, next) else api.listSessions(date, next, group)
            sessions.firstOrNull { it.id == route.id }
        } else {
            // `/my/sessions` answers at most 31 days at a time.
            var hit: SessionView? = null
            for (w in 0 until UPCOMING_SEARCH_WINDOWS) {
                val from = today.plusDays(31L * w)
                hit = api.getMySessions(from.toString(), from.plusDays(31).toString()).firstOrNull { it.id == route.id }
                if (hit != null) break
            }
            hit
        }
        found?.let { session ->
            val roster = try {
                api.getGroupRoster(session.group.id, session.sessionDate).entries
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                null
            }
            UpcomingLesson(session, roster)
        }
    }
}

/** shortcut: a teacher's link without a date looks this many 31-day windows ahead (about a term) for its session. */
private const val UPCOMING_SEARCH_WINDOWS = 7

/** A dated lesson opens its own screen; the date and group describe it before its register exists. */
internal fun sessionRoute(s: SessionView) = SchoolRoute(SchoolPage.Register, s.id, s.group.id, s.sessionDate)

internal fun subjectWeek(kind: SubjectKind, id: String) = SchoolRoute(SchoolPage.SubjectWeek, id, SubjectKindRoute.name(kind))

private data class SchedulingChoices(val groups: List<GroupRef>, val teachers: List<NamedRef>, val rooms: List<NamedRef>)

private suspend fun loadSchedulingChoices(api: SchedulingApi): SchedulingChoices = coroutineScope {
    val groups = async { api.listGroups().map { GroupRef(it.id, it.label) } }
    val teachers = async { api.listStaff().map { NamedRef(it.id, it.name) } }
    val rooms = async { api.listRooms().map { NamedRef(it.id, it.name) } }
    SchedulingChoices(groups.await(), teachers.await(), rooms.await())
}

@Composable
internal fun AttendanceWorkDestination(
    api: AttendanceApi,
    scheduling: SchedulingApi,
    schoolTimeZone: String,
    route: SchoolRoute,
    access: SchoolAccess,
    open: (SchoolRoute) -> Unit,
    back: () -> Unit,
    replace: (SchoolRoute) -> Unit,
    modifier: Modifier = Modifier,
    weekendDays: List<Int> = emptyList(),
    monthNames: String? = null,
    loadStudentContact: suspend (String) -> ApiResult<StudentDetail>,
    /** 038: the group request option on the cancel confirmation, for request handlers only (FR-009, FR-005). */
    presence: com.manbitna.app.presence.PresenceApi? = null,
) {
    val reviewCover: (DeskItemDto) -> Unit = {
        open(
            if (it.absenceStatus == "confirmed") SchoolRoute(SchoolPage.CoverOptions, it.session.id, it.absenceId, it.session.sessionDate)
            else SchoolRoute(SchoolPage.CoverHistory, it.session.id),
        )
    }
    // The same decision from a row of the cover desk or of an absence (046).
    val decideCover: (org.json.JSONObject) -> Unit = {
        val session = it.getJSONObject("session")
        open(
            if (it.getString("absence_status") == "confirmed") {
                SchoolRoute(SchoolPage.CoverOptions, session.getString("id"), it.getString("absence_id"), session.getString("session_date"))
            } else {
                SchoolRoute(SchoolPage.CoverHistory, session.getString("id"))
            },
        )
    }
    val coverHistory: (String) -> Unit = { open(SchoolRoute(SchoolPage.CoverHistory, it)) }
    when (route.page) {
        SchoolPage.ReportMyAbsence, SchoolPage.ReportTeacherAbsence -> {
            val vm = remember(api) { ReportAbsenceViewModel(api) }
            val reported: (String) -> Unit = { id ->
                replace(SchoolRoute(if (route.id == null) SchoolPage.MyAbsence else SchoolPage.OfficeAbsence, id))
            }
            if (route.id == null) {
                ReportAbsenceScreen(
                    vm, onReported = reported, modifier = modifier, schoolTimeZone = schoolTimeZone,
                    weekendDays = weekendDays, monthNames = monthNames,
                )
            } else if (route.prefill["staffName"] != null) {
                // From Spotlight: the server names the teacher, since a coordinator may not read her staff record.
                ReportAbsenceScreen(
                    vm, route.requiredId, reported, modifier, staffName = route.prefill.getValue("staffName"),
                    schoolTimeZone = schoolTimeZone, weekendDays = weekendDays, monthNames = monthNames, initialDate = route.date,
                )
            } else {
                LoadForRoute(route.requiredId, { scheduling.getStaff(route.requiredId) }) { staff ->
                    ReportAbsenceScreen(
                        vm, staff.id, reported, modifier, staffName = staff.name, schoolTimeZone = schoolTimeZone,
                        weekendDays = weekendDays, monthNames = monthNames, initialDate = route.date,
                    )
                }
            }
        }
        SchoolPage.MyAbsences -> MyAbsencesScreen(
            api, { open(SchoolRoute(SchoolPage.MyAbsence, it)) }, { open(SchoolRoute(SchoolPage.ReportMyAbsence)) }, modifier,
        )
        SchoolPage.OfficeAbsences -> TeacherAbsencesList(
            api, schoolTimeZone, monthNames,
            { open(SchoolRoute(SchoolPage.OfficeAbsence, it)) },
            onEnterOnBehalf = if (access.office) ({ open(SchoolRoute(SchoolPage.PickAbsentTeacher)) }) else null,
            modifier = modifier,
        )
        SchoolPage.PickAbsentTeacher -> {
            val vm = rememberKept("pick-teacher", scheduling) { StaffViewModel(scheduling) }
            StaffDirectoryScreen(
                vm, { open(SchoolRoute(SchoolPage.ReportTeacherAbsence, it)) }, back, modifier, selectionOnly = true,
            )
        }
        SchoolPage.MyAbsence, SchoolPage.OfficeAbsence -> {
            val vm = rememberKept("absence", api) { AbsencesViewModel(api) }
            AbsenceDetailScreen(
                vm, route.requiredId, canConfirm = route.page == SchoolPage.OfficeAbsence,
                onOpenCoverDesk = null,
                modifier = modifier,
                onReviewCover = reviewCover.takeIf { access.coverDesk },
                zone = schoolTimeZone,
                monthNames = monthNames,
                sessions = if (route.page == SchoolPage.OfficeAbsence && access.coverDesk) {
                    { status, header ->
                        AffectedSessionsList(api, route.requiredId, status, decideCover, coverHistory, header, modifier, monthNames)
                    }
                } else {
                    null
                },
            )
        }
        SchoolPage.CoverDesk -> CoverDeskList(api, route.date, decideCover, coverHistory, modifier)
        SchoolPage.CoverOptions -> LoadForRoute(route, {
            api.getCoverDesk(route.date).firstOrNull {
                it.session.id == route.id && it.absenceId == route.relatedId && it.absenceStatus == "confirmed"
            } ?: throw NoSuchElementException()
        }) { item ->
            val vm = rememberKept("cover-options", api) { CoverOptionsViewModel(api) }
            val option = rememberKept("cover-presence", presence) { presence?.takeIf { access.office }?.let { com.manbitna.app.presence.CoverPresenceOption(it) } }
            CoverOptionsSheet(vm, item, back, modifier, option)
        }
        SchoolPage.CoverHistory -> CoverHistoryScreen(api, route.requiredId, modifier)
        SchoolPage.Outstanding -> LateRegistersScreen(
            api, { session, group, date -> open(SchoolRoute(SchoolPage.Register, session, group, date)) }, modifier,
        )
        SchoolPage.ReleaseQueue -> ReleaseQueueList(api, { open(SchoolRoute(SchoolPage.Register, it)) }, modifier)
        SchoolPage.AbsentPupils -> AbsentPupilsList(
            api,
            { student, mark ->
                open(if (access.allows(SchoolPage.CallGuardian)) SchoolRoute(SchoolPage.CallGuardian, student, mark)
                else SchoolRoute(SchoolPage.PupilAttendance, student))
            },
            { open(SchoolRoute(SchoolPage.PupilAttendance, it)) },
            modifier,
        )
        SchoolPage.CallGuardian -> {
            val androidContext = LocalContext.current
            val vm = rememberScreenDraft("call") { CallSheetViewModel(api) }
            val dial: (String) -> Unit = { uri ->
                val target = Uri.parse(uri)
                if (target.scheme == "tel") {
                    try {
                        androidContext.startActivity(Intent(Intent.ACTION_DIAL, target))
                    } catch (_: ActivityNotFoundException) {
                        Toast.makeText(androidContext, R.string.inbox_dialer_unavailable, Toast.LENGTH_SHORT).show()
                    }
                }
            }
            LoadForRoute(route.requiredId, {
                when (val result = loadStudentContact(route.requiredId)) {
                    is ApiResult.Ok -> result.value.takeIf { it.permissions.canCall } ?: throw NoSuchElementException()
                    is ApiResult.Err -> throw NoSuchElementException()
                }
            }) { student ->
                CallSheet(vm, route.requiredId, route.relatedId, dial, modifier, student)
            }
        }
        SchoolPage.PupilAttendance -> {
            val vm = rememberKept("pupil-attendance", api) { PupilAttendanceViewModel(api, loadContactAttempts = access.office && access.contacts) }
            PupilAttendanceScreen(vm, route.requiredId, modifier, showContactAttempts = access.office && access.contacts)
        }
        SchoolPage.AttendanceSettings -> {
            val vm = remember(api) { AttendanceSettingsViewModel(api) }
            AttendanceSettingsScreen(vm, modifier)
        }
        else -> error("Not an attendance destination: ${route.page}")
    }
}

/** Required route input is fetched within the active membership, including on restoration. */
@Composable
internal fun <T> LoadForRoute(
    key: Any,
    load: suspend () -> T,
    onBack: (() -> Unit)? = null,
    @StringRes title: Int = R.string.home_title,
    content: @Composable (T) -> Unit,
) {
    var retry by rememberKept("route-retry", key) { mutableIntStateOf(0) }
    var result by rememberKept("route", key) { mutableStateOf<Result<T>?>(null) }
    var lastFailed by rememberKept("route-failed", key) { mutableStateOf(false) }
    LoadEffect("route", key, retry, failed = { lastFailed }) {
        // A reload keeps what is on screen; only a first load that fails shows the failure.
        if (result?.isFailure == true) result = null
        val next = try {
            Result.success(load())
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            Result.failure(error)
        }
        lastFailed = next.isFailure
        if (next.isSuccess || result == null) result = next
    }
    val loaded = result
    // A placeholder keeps the page's header, so Back is the same control while it loads or fails.
    if (loaded == null) {
        Column {
            onBack?.let { MbTopBar(title = stringResource(title), onBack = it) }
            Box(Modifier.padding(16.dp)) { CircularProgressIndicator() }
        }
    } else if (loaded.isFailure) {
        Column {
            onBack?.let { MbTopBar(title = stringResource(title), onBack = it) }
            Column(Modifier.padding(16.dp)) {
                MbEmptyState(text = stringResource(R.string.android_school_work_unavailable))
                MbButton(text = stringResource(R.string.sync_retry), onClick = { retry++ })
            }
        }
    } else {
        content(loaded.getOrThrow())
    }
}
