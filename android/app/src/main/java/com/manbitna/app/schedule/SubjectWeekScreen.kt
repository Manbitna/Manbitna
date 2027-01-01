package com.manbitna.app.schedule

import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.ui.unit.dp
import androidx.compose.ui.res.painterResource
import androidx.compose.material3.Icon
import androidx.compose.foundation.layout.size
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.api.WeekSubject
import com.manbitna.app.timetable.LessonChangeSheets
import com.manbitna.app.timetable.LessonChangeViewModel
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbToastBar
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/**
 * 019 US1 to US3: the week of one group, teacher, room or student, as on the web. The office can
 * switch to an open draft read as that week; the week links to the other subjects the viewer may
 * open; overlapping sessions carry the overlap word; holidays and closures are listed under the
 * table. A refused or unknown subject reads as unavailable, never as an empty week.
 */
@Composable
fun SubjectWeekScreen(
    vm: SubjectWeekViewModel,
    subject: WeekSubject,
    office: Boolean,
    today: LocalDate,
    week: LocalDate? = null,
    weekendDays: List<Int> = emptyList(),
    arabicIndic: Boolean = false,
    monthNames: String? = null,
    loadHeading: suspend () -> SubjectHeading? = { null },
    onOpenSubject: (WeekSubject) -> Unit = {},
    onOpenSession: ((com.manbitna.app.api.SessionView) -> Unit)? = null,
    /** The office fills an empty week from it: the open draft, or none yet. */
    onAddLesson: ((draftId: String?) -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    /** 067 FR-025: editable 066 bottom sheet for office group, teacher, and room timetables. */
    editVm: LessonChangeViewModel? = null,
    onCancelOnce: ((sessionId: String) -> Unit)? = null,
    onReportAbsence: ((teacherId: String) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    val baseAnchor = week ?: today
    val baseDays = remember(baseAnchor, weekendDays) { schoolWeekDays(baseAnchor, weekendDays) }
    val todayWeekFirst = remember(today, weekendDays) { schoolWeekDays(today, weekendDays).first() }
    val todayOffset = remember(baseDays, todayWeekFirst) {
        ((todayWeekFirst.toEpochDay() - baseDays.first().toEpochDay()) / 7L).toInt()
    }
    var weekOffset by rememberSaveable(subject) { mutableIntStateOf(0) }
    var draftId by rememberSaveable(subject) { mutableStateOf<String?>(null) }
    var attempt by rememberKept("subject-attempt", subject) { mutableIntStateOf(0) }
    var heading by rememberKept("subject-heading", subject) { mutableStateOf<SubjectHeading?>(null) }
    val weekDays = remember(baseDays, weekOffset) { baseDays.map { it.plusDays(7L * weekOffset) } }
    val isCurrent = today in weekDays
    val editableSubject = when (subject.kind) {
        SubjectKind.Group -> "group"
        SubjectKind.Teacher -> "teacher"
        SubjectKind.Room -> "room"
        SubjectKind.Student -> null
    }
    val activeEdit = editVm?.takeIf { office && draftId == null && editableSubject != null }

    LoadEffect("subject-context", vm, subject, office) {
        vm.loadContext(office)
        try {
            heading = loadHeading()
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            markFailed()
        }
    }
    LoadEffect("subject-week", vm, subject, weekDays, draftId, attempt) {
        if (!vm.load(subject, weekDays.first().toString(), weekDays.last().plusDays(1).toString(), draftId)) markFailed()
    }
    LaunchedEffect(activeEdit, editableSubject, subject.id, weekDays) {
        if (activeEdit != null && editableSubject != null) {
            activeEdit.show(editableSubject, subject.id, weekDays.first().toString())
        }
    }
    LaunchedEffect(activeEdit?.made?.id, activeEdit?.undone) {
        if (activeEdit != null && (activeEdit.made != null || activeEdit.undone)) attempt++
    }

    val title = heading?.name?.let { name ->
        when (subject.kind) {
            SubjectKind.Group -> stringResource(R.string.subject_week_title_group, name)
            SubjectKind.Teacher -> stringResource(R.string.subject_week_title_teacher, name)
            SubjectKind.Room -> stringResource(R.string.subject_week_title_room, name)
            SubjectKind.Student -> stringResource(R.string.subject_week_title_student, name)
        }
    } ?: stringResource(R.string.subject_timetable_action)
    val draft = vm.drafts.firstOrNull { it.id == draftId }
    // The office's version switch is offered only when a draft is open (019 FR-013, 048 FR-021).
    val versions = office && vm.drafts.isNotEmpty()
    var choosing by remember { mutableStateOf(false) }
    fun startOf(effectiveFrom: String) = runCatching { LocalDate.parse(effectiveFrom) }.getOrNull()
    @Composable fun dateOf(effectiveFrom: String) =
        startOf(effectiveFrom)?.let { formatShortDate(it, language, monthNames, digits) } ?: effectiveFrom

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = title,
            subtitle = when {
                draft != null -> stringResource(R.string.subject_week_draft) + " · " + draft.label
                versions -> stringResource(R.string.subject_week_in_force)
                else -> null
            },
            onSubtitle = { choosing = true }.takeIf { versions },
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = problemText(p),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        Column(
            modifier = Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(top = space.s3, bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (heading?.active == false) {
                MbBanner(
                    kind = MbBannerKind.Info,
                    text = stringResource(R.string.subject_week_inactive),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
            draft?.let {
                MbBanner(
                    kind = MbBannerKind.Warning,
                    text = stringResource(R.string.subject_week_draft_warning, dateOf(it.effectiveFrom)),
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
            WeekNavigator(
                isCurrent = isCurrent,
                monthTag = if (isCurrent) null else weekMonthTag(weekDays.first(), weekDays.last(), language, monthNames, digits),
                onPrevious = { weekOffset-- },
                onNext = { weekOffset++ },
                onCurrent = { weekOffset = todayOffset },
                modifier = Modifier.padding(horizontal = space.s4),
            )
            when {
                vm.sessions.isNotEmpty() -> SessionWeekTable(
                    sessions = vm.sessions,
                    days = weekDays,
                    today = today,
                    weekendDays = weekendDays,
                    monthNames = monthNames,
                    digits = digits,
                    markOverlaps = true,
                    // A draft's lessons are not dated sessions yet, so nothing opens from them.
                    onOpenSession = if (draftId != null) null else if (activeEdit != null) {
                        { s ->
                            val lesson = activeEdit.week?.lessons?.firstOrNull { it.sessionId == s.id }
                            if (lesson != null) activeEdit.open(lesson) else onOpenSession?.invoke(s)
                            Unit
                        }
                    } else onOpenSession,
                    modifier = Modifier.padding(horizontal = space.s4),
                    selectedDay = week,
                    markDeparted = office,
                )
                vm.answer == Answer.Received -> {
                    val add = onAddLesson?.takeIf { office && heading?.active != false && subject.kind in setOf(SubjectKind.Group, SubjectKind.Teacher) }
                    MbEmptyState(
                        text = stringResource(R.string.subject_week_empty),
                        detail = if (add == null) null else stringResource(R.string.subject_week_add_help),
                        actionLabel = if (add == null) null else stringResource(R.string.timetable_slot_add),
                        onAction = add?.let { open -> { open(draftId ?: vm.drafts.firstOrNull()?.id) } },
                    )
                }
                vm.answer == Answer.Unavailable -> MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                else -> MbSkeleton(rows = 4, modifier = Modifier.padding(horizontal = space.s4))
            }
            // Holidays and closures of the programmes this subject meets in.
            vm.days.filter { it.exceptions.isNotEmpty() }.forEach { day ->
                val date = runCatching { LocalDate.parse(day.date) }.getOrNull() ?: return@forEach
                MbListRow(
                    primary = day.exceptions.joinToString(" · ") { it.name },
                    secondary = "${weekdayName(date, language)} ${formatShortDate(date, language, monthNames, digits)}",
                )
            }
            // The other weeks this one leads to, each said to be a group, a teacher or a room (048 FR-020).
            val links = subjectLinks(vm.sessions, if (office) null else vm.linkableGroups, office).filter { it.first != subject }
            if (links.isNotEmpty()) {
                MbSectionHeader(text = stringResource(R.string.subject_week_other))
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    links.forEachIndexed { i, (target, name) ->
                        val (kind, icon) = when (target.kind) {
                            SubjectKind.Teacher -> R.string.timetable_field_teacher to R.drawable.ic_user
                            SubjectKind.Room -> R.string.timetable_field_room to R.drawable.ic_school
                            else -> R.string.timetable_field_group to R.drawable.ic_users
                        }
                        MbListRow(
                            primary = name, secondary = stringResource(kind), icon = icon, chevron = true,
                            showDivider = i < links.lastIndex, onClick = { onOpenSubject(target) },
                        )
                    }
                }
            }
        }
        val made = activeEdit?.made
        if (activeEdit != null && made != null) MbToastBar(
            stringResource(R.string.change_done),
            actionLabel = stringResource(R.string.change_undo).takeIf { made.canUndo },
            onAction = { scope.launch { activeEdit.undo(made.id) } },
        ) else if (activeEdit?.undone == true) MbToastBar(stringResource(R.string.change_undone))
    }

    if (activeEdit != null) {
        LessonChangeSheets(
            activeEdit,
            onOpenLesson = { l -> vm.sessions.firstOrNull { it.id == l.sessionId }?.let { onOpenSession?.invoke(it) } },
            onCancelOnce = { id -> onCancelOnce?.invoke(id) },
            onReportAbsence = onReportAbsence,
        )
    }

    if (choosing) {
        MbBottomSheet(onDismiss = { choosing = false }, title = stringResource(R.string.subject_week_versions)) {
            val check: @Composable () -> Unit = {
                Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = colors.mainText, modifier = Modifier.size(20.dp))
            }
            MbListCard(Modifier.padding(start = space.s4, end = space.s4, bottom = space.s4)) {
                MbListRow(
                    primary = stringResource(R.string.subject_week_in_force),
                    secondary = stringResource(R.string.subject_week_in_force_now),
                    selected = draftId == null,
                    trailing = check.takeIf { draftId == null },
                    onClick = {
                        draftId = null
                        choosing = false
                    },
                )
                vm.drafts.forEachIndexed { i, d ->
                    MbListRow(
                        primary = d.label,
                        secondary = stringResource(R.string.subject_week_draft_starts, dateOf(d.effectiveFrom)),
                        selected = draftId == d.id,
                        trailing = check.takeIf { draftId == d.id },
                        showDivider = i < vm.drafts.lastIndex,
                        onClick = {
                            // A draft that starts after the week shown opens on its own first week.
                            val start = startOf(d.effectiveFrom)
                            if (start != null && start > weekDays.last()) {
                                weekOffset += ((start.toEpochDay() - weekDays.first().toEpochDay()) / 7).toInt()
                            }
                            draftId = d.id
                            choosing = false
                        },
                    )
                }
            }
        }
    }
}
