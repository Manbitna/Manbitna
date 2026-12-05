package com.manbitna.app.schedule

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.SessionChangeMark
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbBandButton
import com.manbitna.app.ui.components.MbBandMeta
import com.manbitna.app.ui.components.MbBandTitle
import com.manbitna.app.ui.components.MbHeaderBand
import com.manbitna.app.ui.components.mbCard
import androidx.compose.ui.Alignment
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatFullDate
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException

/**
 * US6 Teacher home screen (SC-005, FR-018; 015 FR-033):
 * - Next session card FIRST (group, date, time, room)
 * - The week as a seven-day time-axis table (never a list grouped by weekday), with changes and
 *   cancellations marked by a word and each lesson selectable for its details
 * - [scheduleActions]: the shell's links (report an absence, my absences, …) right under it
 */
@Composable
fun TeacherHomeScreen(
    vm: ScheduleViewModel,
    from: String,
    to: String,
    nowDate: String = from,
    nowTime: String = "00:00",
    arabicIndic: Boolean = false,
    onOpenRosters: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    greeting: String? = null,
    roleTitle: String? = null,
    onOpenAccount: (() -> Unit)? = null,
    registersDue: (@Composable () -> Unit)? = null,
    onSwitchContext: (() -> Unit)? = null,
    scheduleActions: (@Composable () -> Unit)? = null,
    weekendDays: List<Int>? = null,
    monthNames: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    val today = remember(nowDate) { runCatching { LocalDate.parse(nowDate) }.getOrNull() }
    // The week the table shows: the school week that holds today, when the school's week is known.
    val weekDays = remember(today, from, weekendDays) {
        val anchor = today ?: runCatching { LocalDate.parse(from) }.getOrNull()
        when {
            anchor != null && weekendDays != null -> schoolWeekDays(anchor, weekendDays)
            anchor != null -> (0L until 7L).map { anchor.plusDays(it) }
            else -> emptyList()
        }
    }
    var failure by remember(vm) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(vm) { mutableStateOf(0) }

    LaunchedEffect(vm, from, to, weekDays, attempt) {
        failure = null
        try {
            if (vm.teacherSessions.isEmpty() || attempt > 0) vm.loadTeacherSchedule(from, to, nowDate, nowTime)
            if (weekendDays != null && weekDays.isNotEmpty()) {
                vm.loadTeacherWeek(weekDays.first().toString(), weekDays.last().plusDays(1).toString())
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    Box(modifier = modifier.fillMaxSize().background(colors.bg)) {
        Column(modifier = Modifier.fillMaxSize()) {
            // 012 FR-022: header band with greeting, then next session, registers due and the week.
            MbHeaderBand {
                Row(
                    Modifier.fillMaxWidth().padding(top = space.s1),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    Column(Modifier.weight(1f)) {
                        roleTitle?.let { MbBandMeta(it) }
                        MbBandTitle(greeting ?: stringResource(R.string.schedule_teacher_title))
                    }
                    if (onOpenRosters != null) {
                        MbBandButton(icon = R.drawable.ic_users, contentDescription = stringResource(R.string.groups_teacher_title), onClick = onOpenRosters)
                    }
                    if (onSwitchContext != null) {
                        MbBandButton(icon = R.drawable.ic_arrow_up_down, contentDescription = stringResource(R.string.nav_switch_context), onClick = onSwitchContext)
                    }
                    if (onOpenAccount != null) {
                        MbBandButton(icon = R.drawable.ic_user, contentDescription = stringResource(R.string.nav_account), onClick = onOpenAccount)
                    }
                }
            }

            // One banner for any failure, with the retry beside it. What the sections below can say
            // about a week the school never answered for is decided by the answers, not by this banner.
            val unavailable = vm.teacherScheduleAnswer == Answer.Unavailable ||
                (weekendDays != null && vm.teacherWeekAnswer == Answer.Unavailable)
            if (vm.problem != null || failure != null || unavailable) {
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = vm.problem?.let { problemText(it) }
                        ?: failure?.let { failureText(it) }
                        ?: stringResource(R.string.android_schedule_unavailable),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = { attempt++ },
                    modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
                )
            }

            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = space.s6),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                // Next session FIRST (FR-018, SC-005).
                MbSectionHeader(text = stringResource(R.string.section_next_session))
                val next = vm.nextSession
                if (next != null) {
                    val nextDate = runCatching { LocalDate.parse(next.sessionDate) }.getOrNull()
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = space.s4)
                            .mbCard()
                            .padding(space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        BasicText(text = next.group.label, style = type.title.copy(color = colors.fg))
                        if (nextDate != null && nextDate != today) {
                            BasicText(
                                text = formatDayDate(nextDate, language, monthNames, digits),
                                style = type.body.copy(color = colors.fg),
                            )
                        }
                        BidiTimeText("${next.startTime}–${next.endTime}", arabicIndic = digits.arabicIndic)
                        next.room?.name?.let { room ->
                            BasicText(text = room, style = type.body.copy(color = colors.fg2))
                        }
                    }
                } else if (vm.teacherScheduleAnswer == Answer.Received) {
                    // The school answered and there is nothing: the only case that may say so.
                    MbEmptyState(text = stringResource(R.string.schedule_teacher_empty))
                } else if (vm.teacherScheduleAnswer == Answer.Unavailable) {
                    // No answer and nothing known (for example the first start without a connection):
                    // unavailable, never "no sessions". The retry is in the banner above.
                    MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                } else {
                    MbSkeleton(rows = 1, modifier = Modifier.padding(horizontal = space.s4))
                }

                // The shell's own links (report my absence, my absences, …), where the teacher looks first.
                scheduleActions?.let { actions ->
                    Column(Modifier.fillMaxWidth().padding(horizontal = space.s4)) { actions() }
                }

                registersDue?.invoke()

                MbSectionHeader(text = stringResource(R.string.schedule_week_link))
                val weekSessions = if (weekendDays != null) vm.teacherWeek else vm.teacherSessions
                val weekAnswer = if (weekendDays != null) vm.teacherWeekAnswer else vm.teacherScheduleAnswer
                when {
                    weekSessions.isNotEmpty() && weekDays.isNotEmpty() -> SessionWeekTable(
                        sessions = weekSessions,
                        days = weekDays,
                        today = today,
                        weekendDays = weekendDays.orEmpty(),
                        monthNames = monthNames,
                        digits = digits,
                        modifier = Modifier.padding(horizontal = space.s4),
                    )
                    weekAnswer == Answer.Received -> MbEmptyState(text = stringResource(R.string.schedule_teacher_empty))
                    weekAnswer == Answer.Unavailable -> MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                    else -> MbSkeleton(rows = 3, modifier = Modifier.padding(horizontal = space.s4))
                }
            }
        }
    }
}

/**
 * US6 Student or Guardian child week (015 FR-033, FR-035): the child's week as a seven-day
 * time-axis table (a day switcher on phones), previous, next and current week, the child's full
 * stored name on the destination, and loading, empty and unavailable told apart.
 */
@Composable
fun FamilyWeekScreen(
    vm: ScheduleViewModel,
    studentId: String,
    studentName: String,
    from: String,
    to: String,
    arabicIndic: Boolean = false,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    today: LocalDate? = null,
    weekendDays: List<Int>? = null,
    monthNames: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    var weekOffset by rememberSaveable(studentId) { mutableIntStateOf(0) }
    val anchor = remember(today, from) { today ?: runCatching { LocalDate.parse(from) }.getOrNull() }
    val weekDays = remember(anchor, weekendDays, weekOffset) {
        val base = when {
            anchor == null -> emptyList()
            weekendDays != null -> schoolWeekDays(anchor, weekendDays)
            else -> (0L until 7L).map { anchor.plusDays(it) }
        }
        base.map { it.plusDays(7L * weekOffset) }
    }
    var failure by remember(vm, studentId) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(vm, studentId) { mutableStateOf(0) }

    LaunchedEffect(vm, studentId, weekDays, attempt) {
        failure = null
        val first = weekDays.firstOrNull()?.toString() ?: from
        val after = weekDays.lastOrNull()?.plusDays(1)?.toString() ?: to
        try {
            vm.loadChildWeek(studentId, first, after)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.schedule_family_title),
            subtitle = studentName,
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        if (vm.problem != null || failure != null) {
            MbBanner(
                kind = MbBannerKind.Error,
                text = vm.problem?.let { problemText(it) }
                    ?: failure?.let { failureText(it) }
                    ?: stringResource(R.string.android_schedule_unavailable),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        Column(
            modifier = Modifier
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (weekDays.isNotEmpty()) {
                WeekNavigator(
                    label = stringResource(
                        R.string.schedule_week_label,
                        formatShortDate(weekDays.first(), language, monthNames, digits),
                        formatShortDate(weekDays.last(), language, monthNames, digits),
                    ),
                    onPrevious = { weekOffset-- },
                    onNext = { weekOffset++ },
                    onCurrent = { weekOffset = 0 }.takeIf { weekOffset != 0 },
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
            when {
                vm.childSessions.isNotEmpty() && weekDays.isNotEmpty() -> SessionWeekTable(
                    sessions = vm.childSessions,
                    days = weekDays,
                    today = today,
                    weekendDays = weekendDays.orEmpty(),
                    monthNames = monthNames,
                    digits = digits,
                    modifier = Modifier.padding(horizontal = space.s4),
                )
                // Only an answer from the school may say the week is empty; no answer says unavailable.
                vm.childWeekAnswer == Answer.Received -> MbEmptyState(text = stringResource(R.string.schedule_family_empty))
                vm.childWeekAnswer == Answer.Unavailable -> MbEmptyState(text = stringResource(R.string.android_schedule_unavailable))
                else -> MbSkeleton(rows = 4, modifier = Modifier.padding(horizontal = space.s4))
            }
        }
    }
}

/** US6 Office today screen: closure banner, needs-a-teacher list, groups meeting today in time order. */
@Composable
fun OfficeTodayScreen(
    vm: ScheduleViewModel,
    date: String? = null,
    arabicIndic: Boolean = false,
    onOpenSessionChange: ((String) -> Unit)? = null,
    onBack: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    var failure by remember(vm) { mutableStateOf<Throwable?>(null) }
    var attempt by remember(vm) { mutableStateOf(0) }

    LaunchedEffect(vm, date, attempt) {
        failure = null
        try {
            vm.loadOfficeToday(date)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }

    val today = vm.officeToday

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.today_title),
            // The day as a date in the school's language and digits, not `2026-12-04`.
            subtitle = today?.date?.let { raw ->
                runCatching { LocalDate.parse(raw) }.getOrNull()?.let { formatFullDate(it, language, monthNames, digits) }
            },
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        failure?.let { error ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = failureText(error),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = problemText(p),
                onClose = vm::clearProblem,
                closeLabel = stringResource(R.string.action_close),
                modifier = Modifier.padding(horizontal = space.s4, vertical = space.s2),
            )
        }
        if (today != null) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .verticalScroll(rememberScrollState())
                    .padding(bottom = space.s6),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                today.closure?.let { ex ->
                    val bannerKey = if (ex.kind == "closure") R.string.schedule_banner_closure else R.string.schedule_banner_holiday
                    MbBanner(
                        kind = MbBannerKind.Info,
                        text = stringResource(bannerKey, ex.label),
                        modifier = Modifier.padding(horizontal = space.s4),
                    )
                }

                MbSectionHeader(text = stringResource(R.string.today_needs_teacher))
                if (today.needsTeacher.isEmpty()) {
                    MbListRow(primary = stringResource(R.string.today_needs_none), showDivider = false)
                } else {
                    today.needsTeacher.forEach { s ->
                        val needsRes = if (s.needsTeacher == "teacher_ended") {
                            R.string.schedule_needs_teacher_ended
                        } else {
                            R.string.schedule_needs_unassigned
                        }
                        MbListRow(
                            primary = s.group.label,
                            secondary = stringResource(needsRes),
                            trailing = { BidiTimeText("${s.startTime}–${s.endTime}", arabicIndic = arabicIndic) },
                            onClick = onOpenSessionChange?.let { cb -> { cb(s.id) } },
                        )
                    }
                }

                MbSectionHeader(text = stringResource(R.string.today_groups))
                if (today.groups.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.today_empty))
                } else {
                    today.groups.forEach { grp ->
                        grp.sessions.forEach { s ->
                            SessionRowItem(
                                session = s,
                                arabicIndic = arabicIndic,
                                onClick = onOpenSessionChange?.let { cb -> { cb(s.id) } },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SessionRowItem(
    session: SessionView,
    arabicIndic: Boolean,
    onClick: (() -> Unit)? = null,
) {
    val notes = buildList {
        session.room?.name?.let { add(it) }
        session.teacher?.name?.let { add(it) }
        if (session.status == "cancelled" && !session.cancelNote.isNullOrBlank()) {
            add(stringResource(R.string.schedule_cancel_note, session.cancelNote))
        }
        session.changes.forEach { mark ->
            add(formatMark(session, mark))
        }
    }
    val chipRes = when {
        session.status == "cancelled" -> R.string.schedule_chip_cancelled
        session.extra -> R.string.schedule_chip_extra
        session.changes.isNotEmpty() || session.status == "changed" -> R.string.schedule_chip_changed
        else -> null
    }
    MbListRow(
        primary = session.group.label,
        secondary = notes.joinToString(" · "),
        trailing = {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                chipRes?.let { MbStatusChip(MbStatusKind.Neutral, stringResource(it)) }
                BidiTimeText("${session.startTime}–${session.endTime}", arabicIndic = arabicIndic)
            }
        },
        onClick = onClick,
    )
}

@Composable
internal fun formatMark(session: SessionView, mark: SessionChangeMark): String = when (mark.field) {
    "room" -> {
        val now = session.room?.name
        val usual = mark.usualRoom
        when {
            now != null && usual != null -> stringResource(R.string.schedule_mark_room, now, usual)
            now != null -> stringResource(R.string.schedule_mark_room_new, now)
            usual != null -> stringResource(R.string.schedule_mark_room_removed, usual)
            else -> stringResource(R.string.schedule_no_room)
        }
    }
    "time" -> stringResource(
        R.string.schedule_mark_time,
        "${session.startTime}–${session.endTime}",
        "${mark.usualStartTime.orEmpty()}–${mark.usualEndTime.orEmpty()}",
    )
    else -> {
        val now = session.teacher?.name
        val usual = mark.usualTeacher
        when {
            now != null && usual != null -> stringResource(R.string.schedule_mark_teacher, now, usual)
            now != null -> stringResource(R.string.schedule_mark_teacher_new, now)
            usual != null -> stringResource(R.string.schedule_mark_teacher_removed, usual)
            else -> stringResource(R.string.schedule_no_teacher)
        }
    }
}
