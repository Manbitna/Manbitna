package com.manbitna.app.schedule

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import java.time.LocalDateTime
import com.manbitna.app.home.MbNotice
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.OutstandingItemDto
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.runtime.CompositionLocalProvider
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
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate
import kotlinx.coroutines.CancellationException

/**
 * US6 Teacher home screen (SC-005, FR-018; 015 FR-033), in the order of 012 FR-022:
 * - [registersDue]: the registers she has to take, first, when there is one
 * - The next session that is not cancelled (group, date, time, room), then [announcements]
 * - The week as a seven-day time-axis table (never a list grouped by weekday), with changes and
 *   cancellations marked by a word and each lesson selectable for its details
 * - [scheduleActions]: the shell's links (report an absence, my absences, …) above the week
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
    announcements: (@Composable () -> Unit)? = null,
    onSwitchContext: (() -> Unit)? = null,
    scheduleActions: (@Composable () -> Unit)? = null,
    weekendDays: List<Int>? = null,
    monthNames: String? = null,
    /** 039 FR-006: «+» in the band opens the extra-session form. */
    onAddExtra: (() -> Unit)? = null,
    /** When set, a lesson of the week opens its dated page (028 FR-005) instead of its details. */
    onOpenSession: ((SessionView) -> Unit)? = null,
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
    var failure by rememberKept("teacher-schedule-failure", vm) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("teacher-schedule-attempt", vm) { mutableStateOf(0) }

    LoadEffect("teacher-schedule", vm, from, to, weekDays, attempt, failed = { failure != null || vm.problem != null }) {
        failure = null
        try {
            vm.loadTeacherSchedule(from, to, nowDate, nowTime)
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
            // 012 FR-022: header band with greeting, then registers due, next session and the week.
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
                    if (onAddExtra != null) {
                        MbBandButton(icon = R.drawable.ic_plus, contentDescription = stringResource(R.string.extra_add_action), onClick = onAddExtra)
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
                    .padding(top = space.s3, bottom = space.s6),
                verticalArrangement = Arrangement.spacedBy(space.s3),
            ) {
                registersDue?.invoke()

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
                        BidiTimeText(timeRange(next.startTime, next.endTime), arabicIndic = digits.arabicIndic)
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

                announcements?.invoke()

                // The shell's own links (report my absence, my absences, …).
                scheduleActions?.let { actions ->
                    Column(Modifier.fillMaxWidth().padding(horizontal = space.s4)) { actions() }
                }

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
                        onOpenSession = onOpenSession,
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
 * time-axis table (a day switcher on phones), previous, next and current week (the family band
 * above it names the child), and loading, empty and unavailable told apart.
 */
@Composable
fun FamilyWeekScreen(
    vm: ScheduleViewModel,
    studentId: String,
    from: String,
    to: String,
    arabicIndic: Boolean = false,
    modifier: Modifier = Modifier,
    today: LocalDate? = null,
    weekendDays: List<Int>? = null,
    monthNames: String? = null,
    /** 044: the week holding this day is shown, with the day chosen on a phone (FR-013). */
    selectedDay: LocalDate? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = if (arabicIndic) MbDigits(arabicIndic = true) else LocalMbDigits.current
    var weekOffset by rememberSaveable(studentId) { mutableIntStateOf(0) }
    val anchor = remember(selectedDay, today, from) { selectedDay ?: today ?: runCatching { LocalDate.parse(from) }.getOrNull() }
    val weekDays = remember(anchor, weekendDays, weekOffset) {
        val base = when {
            anchor == null -> emptyList()
            weekendDays != null -> schoolWeekDays(anchor, weekendDays)
            else -> (0L until 7L).map { anchor.plusDays(it) }
        }
        base.map { it.plusDays(7L * weekOffset) }
    }
    var failure by rememberKept("child-week-failure", vm, studentId) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("child-week-attempt", vm, studentId) { mutableStateOf(0) }

    LoadEffect("child-week", vm, studentId, weekDays, attempt, failed = { failure != null || vm.problem != null }) {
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
                .padding(top = space.s3, bottom = space.s6),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            if (weekDays.isNotEmpty()) {
                val isCurrent = today != null && today in weekDays
                val todayOffset = if (today != null && anchor != null) {
                    val baseFirst = if (weekendDays != null) schoolWeekDays(anchor, weekendDays).first() else anchor
                    val todayFirst = if (weekendDays != null) schoolWeekDays(today, weekendDays).first() else today
                    ((todayFirst.toEpochDay() - baseFirst.toEpochDay()) / 7L).toInt()
                } else 0
                WeekNavigator(
                    isCurrent = isCurrent,
                    monthTag = if (isCurrent) null else weekMonthTag(weekDays.first(), weekDays.last(), language, monthNames, digits),
                    onPrevious = { weekOffset-- },
                    onNext = { weekOffset++ },
                    onCurrent = { weekOffset = todayOffset },
                    modifier = Modifier.padding(horizontal = space.s4),
                )
            }
            when {
                vm.childSessions.isNotEmpty() && weekDays.isNotEmpty() -> SessionWeekTable(
                    sessions = vm.childSessions,
                    days = weekDays,
                    today = today,
                    selectedDay = selectedDay,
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
        timeRange(session.startTime, session.endTime, LocalMbDigits.current),
        timeRange(mark.usualStartTime.orEmpty(), mark.usualEndTime.orEmpty(), LocalMbDigits.current),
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
