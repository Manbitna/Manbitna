package com.manbitna.app.timetable

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.LessonChoice
import com.manbitna.app.api.LessonFinding
import com.manbitna.app.api.LessonPlace
import com.manbitna.app.api.TimetableLesson
import com.manbitna.app.api.transportFailure
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDateField
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.timeRange
import java.time.Duration
import java.time.LocalTime
import kotlinx.coroutines.launch

/** The server's sentence, which names who is in the way; our words for the codes when it has none. */
@Composable
internal fun changeProblemText(problem: ApiProblem): String {
    val code = when (problem.code) {
        "lesson_changed" -> R.string.change_error_lesson_changed
        "place_taken" -> R.string.change_error_place_taken
        "lesson_started" -> R.string.change_error_lesson_started
        "register_marked" -> R.string.change_error_register_marked
        "already_undone" -> R.string.change_error_already_undone
        else -> null
    }
    return if (code != null && (problem.code == "lesson_changed" || problem.title.isBlank())) stringResource(code) else problemText(problem)
}

/** The lesson's bottom sheet (066 FR-007, FR-010, FR-014): the choices, the lists and the confirmation. */
@Composable
internal fun LessonChangeSheets(
    vm: LessonChangeViewModel,
    onOpenLesson: (TimetableLesson) -> Unit,
    onCancelOnce: (sessionId: String) -> Unit,
    onReportAbsence: ((teacherId: String) -> Unit)?,
) {
    val step = vm.step ?: return
    val lesson = vm.lesson ?: return
    val title = when (step) {
        LessonStep.Menu -> lesson.group.name
        LessonStep.Times -> stringResource(R.string.change_times_title)
        LessonStep.Typed -> stringResource(R.string.change_other_time)
        LessonStep.Teachers -> stringResource(R.string.change_teacher)
        LessonStep.Rooms -> stringResource(R.string.change_room)
        LessonStep.Confirm -> stringResource(R.string.change_when)
    }
    MbBottomSheet(onDismiss = vm::close, title = title) {
        val space = LocalMbSpacing.current
        Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            vm.problem?.let {
                // While confirming, no answer means nothing was saved.
                val offline = step == LessonStep.Confirm && it.transportFailure != null
                MbBanner(MbBannerKind.Error, if (offline) stringResource(R.string.change_not_saved) else changeProblemText(it))
            }
            when (step) {
                LessonStep.Menu -> Menu(vm, lesson, onOpenLesson)
                LessonStep.Times -> Times(vm)
                LessonStep.Typed -> Typed(vm, lesson)
                LessonStep.Teachers -> {
                    Choices(vm.options?.teachers.orEmpty(), rooms = false) { vm.chooseTeacher(it) }
                    val teacher = lesson.teacher
                    if (onReportAbsence != null && teacher != null) MbListRow(
                        stringResource(R.string.absence_record), secondary = teacher.name, icon = R.drawable.ic_calendar, chevron = true,
                        showDivider = false, onClick = { vm.close(); onReportAbsence(teacher.id) },
                    )
                    Back(vm)
                }
                LessonStep.Rooms -> Choices(vm.options?.rooms.orEmpty(), rooms = true) { vm.chooseRoom(it) }.also { Back(vm) }
                LessonStep.Confirm -> Confirm(vm, lesson, onCancelOnce)
            }
        }
    }
}

@Composable
private fun facts(date: String, start: String, end: String, teacher: String?, room: String?): String =
    listOfNotNull(schoolDates().day(date), timeRange(start, end, LocalMbDigits.current), teacher, room).joinToString(" · ")

@Composable
private fun Quiet(text: String) {
    BasicText(text, style = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2))
}

@Composable
private fun Back(vm: LessonChangeViewModel) {
    MbButton(stringResource(R.string.action_back), vm::back, variant = MbButtonVariant.Quiet)
}

@Composable
private fun Menu(vm: LessonChangeViewModel, lesson: TimetableLesson, onOpenLesson: (TimetableLesson) -> Unit) {
    val scope = rememberCoroutineScope()
    Quiet(facts(lesson.date, lesson.start, lesson.end, lesson.teacher?.name, lesson.room?.name))
    lesson.mark?.let { Quiet(it) }
    if (lesson.canChange && lesson.status != "cancelled") Column {
        val time = timeRange(lesson.start, lesson.end, LocalMbDigits.current)
        MbListRow(
            stringResource(R.string.change_time), secondary = stringResource(R.string.change_now, time),
            icon = R.drawable.ic_clock, chevron = true, onClick = { scope.launch { vm.pick(LessonStep.Times) } },
        )
        MbListRow(
            stringResource(R.string.change_teacher), secondary = lesson.teacher?.let { stringResource(R.string.change_now, it.name) },
            icon = R.drawable.ic_user, chevron = true, onClick = { scope.launch { vm.pick(LessonStep.Teachers) } },
        )
        MbListRow(
            stringResource(R.string.change_room), secondary = lesson.room?.let { stringResource(R.string.change_now, it.name) },
            icon = R.drawable.ic_house, chevron = true, onClick = { scope.launch { vm.pick(LessonStep.Rooms) } },
        )
        MbListRow(
            stringResource(R.string.change_cancel), icon = R.drawable.ic_circle_x, danger = true, showDivider = false,
            onClick = { scope.launch { vm.cancelLesson() } },
        )
    }
    MbButton(stringResource(R.string.change_open_lesson), { vm.close(); onOpenLesson(lesson) }, variant = MbButtonVariant.Quiet)
}

@Composable
private fun Times(vm: LessonChangeViewModel) {
    val scope = rememberCoroutineScope()
    val digits = LocalMbDigits.current
    val options = vm.options ?: return
    if (options.times.isEmpty()) MbEmptyState(stringResource(R.string.change_times_empty))
    vm.timesByDay.forEach { (date, places) ->
        Column {
            MbSectionHeader(schoolDates().day(date))
            places.forEach { p ->
                MbListRow(timeRange(p.start, p.end, digits), secondary = placeNote(p), onClick = { scope.launch { vm.moveTo(p.date, p.start, p.end) } })
            }
        }
    }
    if (options.swaps.isNotEmpty()) Column {
        MbSectionHeader(stringResource(R.string.change_swaps_title))
        options.swaps.forEach { p ->
            val other = p.swapWith ?: return@forEach
            MbListRow(
                stringResource(R.string.change_swap_with, other.group.name),
                secondary = facts(p.date, p.start, p.end, other.teacher?.name, null),
                onClick = { scope.launch { vm.swapWith(other.sessionId) } },
            )
        }
    }
    MbButtonRow { button ->
        MbButton(stringResource(R.string.action_back), vm::back, button, MbButtonVariant.Secondary)
        MbButton(stringResource(R.string.change_other_time), { scope.launch { vm.pick(LessonStep.Typed) } }, button, MbButtonVariant.Secondary)
    }
}

@Composable
private fun placeNote(p: LessonPlace): String? = listOfNotNull(
    p.room?.takeIf { p.roomChanged }?.let { stringResource(R.string.change_moved_room, it.name) },
    p.warnings.joinToString(" · ") { it.text }.ifEmpty { null },
).joinToString(" · ").ifEmpty { null }

@Composable
private fun Typed(vm: LessonChangeViewModel, lesson: TimetableLesson) {
    val scope = rememberCoroutineScope()
    var date by remember { mutableStateOf(lesson.date) }
    var start by remember { mutableStateOf(lesson.start) }
    var end by remember { mutableStateOf(lesson.end) }
    MbDateField(date, { date = it }, stringResource(R.string.change_field_date))
    // A new start keeps the lesson's length.
    MbTimePicker(stringResource(R.string.change_field_start), start, {
        end = LocalTime.parse(it).plus(Duration.between(LocalTime.parse(start), LocalTime.parse(end))).toString()
        start = it
    })
    MbTimePicker(stringResource(R.string.change_field_end), end, { end = it })
    MbButtonRow { button ->
        MbButton(stringResource(R.string.action_back), vm::back, button, MbButtonVariant.Secondary)
        MbButton(
            stringResource(R.string.change_continue), { scope.launch { vm.moveTo(date, start, end) } }, button,
            enabled = start < end, loading = vm.busy,
        )
    }
}

/** Teachers or rooms: free ones first, taken ones apart with a lock and who is inside (FR-014). */
@Composable
private fun Choices(all: List<LessonChoice>, rooms: Boolean, choose: suspend (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var query by remember { mutableStateOf("") }
    MbSearchField(
        query, { query = it }, stringResource(R.string.action_search),
        clearLabel = stringResource(R.string.spotlight_clear), showsLabel = false,
    )
    val found = all.filter { foldedContains(it.name, query) || foldedContains(it.subject.orEmpty(), query) }
    listOf(
        "free" to if (rooms) R.string.change_room_free else R.string.change_section_free,
        "outside_hours" to R.string.change_section_outside,
        "busy" to if (rooms) R.string.change_room_busy else R.string.change_section_busy,
        "other_staff" to R.string.change_section_other,
    ).forEach { (section, heading) ->
        val here = found.filter { it.section == section }
        if (here.isEmpty()) return@forEach
        Column {
            MbSectionHeader(stringResource(heading))
            here.forEach { c ->
                val busy = section == "busy"
                MbListRow(
                    c.name,
                    secondary = if (busy && c.busyWith != null && c.busyUntil != null) {
                        stringResource(R.string.change_busy_until, c.busyWith, LocalMbDigits.current.format(c.busyUntil))
                    } else c.subject,
                    icon = R.drawable.ic_lock.takeIf { busy },
                    enabled = !busy,
                    onClick = if (busy) null else ({ scope.launch { choose(c.id) } }),
                )
            }
        }
    }
}

@Composable
private fun Confirm(vm: LessonChangeViewModel, lesson: TimetableLesson, onCancelOnce: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    val preview = vm.preview ?: return
    val dates = schoolDates()
    val lockedWeekly = vm.isRegular
    val once = !lockedWeekly && vm.scope == "once"
    val chosen = if (once) preview.once else preview.weekly
    // A new teacher is not part of a place: the chosen name stands for it.
    val teacher = vm.options?.teachers.orEmpty().firstOrNull { it.id == vm.pendingTeacherId }?.name
    preview.before.forEachIndexed { i, b ->
        Column {
            Quiet("${stringResource(R.string.change_before)} · ${b.group.name}")
            BasicText(facts(b.date, b.start, b.end, b.teacher?.name, b.room?.name), style = LocalMbType.current.body.copy(color = LocalMbColors.current.fg))
        }
        val a = preview.after.getOrNull(i)
        if (a != null && !vm.cancelling) Column {
            Quiet(stringResource(R.string.change_after))
            BasicText(
                facts(a.date, a.start, a.end, teacher ?: b.teacher?.name, a.room?.name ?: b.room?.name),
                style = LocalMbType.current.bodyStrong.copy(color = LocalMbColors.current.fg),
            )
            if (a.roomChanged) a.room?.let { Quiet(stringResource(R.string.change_moved_room, it.name)) }
        }
    }
    (preview.after.flatMap { it.warnings } + chosen.findings).distinct().forEach { Finding(it) }
    if (!once) chosen.clashWeek?.let { Quiet(dates.day(it)) }

    if (lockedWeekly) {
        MbBanner(MbBannerKind.Info, stringResource(R.string.wg_regular_scope_note))
    } else {
        val first = preview.after.firstOrNull()?.date ?: lesson.date
        MbRadioGroup(
            options = listOf(
                MbOption("once", stringResource(R.string.change_once), stringResource(R.string.change_once_date, dates.day(first))),
                MbOption(
                    "weekly", stringResource(R.string.change_weekly),
                    preview.weekly.until?.let { stringResource(R.string.change_weekly_until, dates.day(preview.weekly.from), dates.day(it)) }
                        ?: stringResource(R.string.change_weekly_from, dates.day(preview.weekly.from)),
                ),
            ),
            selectedId = vm.scope,
            onSelect = { vm.scope = it },
            legend = stringResource(R.string.change_when),
        )
    }
    if (!once) {
        if (preview.weekly.teacherJoinsGroup) Quiet(stringResource(R.string.change_teacher_joins, dates.day(preview.weekly.from)))
        when (preview.weekly.prepared) {
            "also_changed" -> Quiet(stringResource(R.string.change_prepared_also))
            "kept_its_own" -> Quiet(stringResource(R.string.change_prepared_kept))
        }
        if (preview.weekly.singleChanges.isNotEmpty()) {
            MbRadioGroup(
                options = listOf(
                    MbOption("keep", stringResource(R.string.change_single_keep)),
                    MbOption("replace", stringResource(R.string.change_single_replace)),
                ),
                selectedId = if (vm.replaceSingle) "replace" else "keep",
                onSelect = { vm.replaceSingle = it == "replace" },
                legend = stringResource(R.string.change_single_title),
            )
            preview.weekly.singleChanges.forEach { Quiet(facts(it.date, it.start, it.end, it.teacher?.name, it.room?.name)) }
        }
    }
    // Once, a cancellation goes on to the 038 confirmation, which says who is told.
    val leaves = vm.cancelling && once
    if (!leaves) {
        if (preview.groups.isNotEmpty()) MbCheckbox(
            vm.notifyFamilies, { vm.notifyFamilies = it },
            stringResource(R.string.change_notify_families, preview.groups.joinToString("، ") { it.name }, preview.pupils),
        )
        if (preview.teachers.isNotEmpty()) Quiet(stringResource(R.string.change_teachers_told, preview.teachers.joinToString("، ") { it.name }))
    }
    MbButtonRow { button ->
        MbButton(stringResource(R.string.action_back), vm::back, button, MbButtonVariant.Secondary)
        MbButton(
            stringResource(
                when {
                    leaves -> R.string.change_continue
                    once -> R.string.change_confirm_once
                    else -> R.string.change_confirm_weekly
                },
            ),
            { scope.launch { vm.confirm()?.let(onCancelOnce) } },
            button,
            if (vm.cancelling) MbButtonVariant.DangerFill else MbButtonVariant.Primary,
            loading = vm.busy, enabled = vm.canConfirm,
        )
    }
}

@Composable
private fun Finding(f: LessonFinding) {
    MbBanner(if (f.severity == "block") MbBannerKind.Error else MbBannerKind.Warning, f.text)
}
