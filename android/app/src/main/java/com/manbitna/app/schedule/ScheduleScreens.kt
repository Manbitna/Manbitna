package com.manbitna.app.schedule

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.SessionChangeMark
import com.manbitna.app.api.SessionView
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
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.MbWeekGrid
import com.manbitna.app.ui.components.MbWeekGridBlock
import com.manbitna.app.ui.components.MbWeekGridDay
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/**
 * US6 Teacher home screen (SC-005, FR-018):
 * - Next session card FIRST (group, time, room)
 * - Week list with room/time/teacher changes and cancellations visibly marked with usual values
 * - Read-only [MbWeekGrid] on tablets (≥ 600 dp)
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
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current

    LaunchedEffect(vm, from, to) {
        if (vm.teacherSessions.isEmpty()) {
            vm.loadTeacherSchedule(from, to, nowDate, nowTime)
        }
    }

    BoxWithConstraints(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val isTablet = maxWidth >= 600.dp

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

            vm.problem?.let { p ->
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = p.title,
                    onClose = vm::clearProblem,
                    closeLabel = stringResource(R.string.action_close),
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
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = space.s4)
                            .mbCard()
                            .padding(space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        BasicText(text = next.group.label, style = type.title.copy(color = colors.fg))
                        BidiTimeText("${next.startTime}–${next.endTime}", arabicIndic = arabicIndic)
                        next.room?.name?.let { room ->
                            BasicText(text = room, style = type.body.copy(color = colors.fg2))
                        }
                    }
                } else {
                    MbEmptyState(text = stringResource(R.string.schedule_teacher_empty))
                }

                registersDue?.invoke()

                if (isTablet && vm.teacherSessions.isNotEmpty()) {
                    SessionsTabletGrid(sessions = vm.teacherSessions, arabicIndic = arabicIndic)
                }

                MbSectionHeader(text = stringResource(R.string.schedule_week_link))
                if (vm.teacherSessions.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.schedule_teacher_empty))
                } else {
                    vm.teacherSessions.forEach { s ->
                        SessionRowItem(session = s, arabicIndic = arabicIndic)
                    }
                }
            }
        }
    }
}

/** US6 Student or Guardian child week screen with changes marked and tablet read-only grid. */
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
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current

    LaunchedEffect(vm, studentId, from, to) {
        vm.loadChildWeek(studentId, from, to)
    }

    BoxWithConstraints(modifier = modifier.fillMaxSize().background(colors.bg)) {
        val isTablet = maxWidth >= 600.dp

        Column(modifier = Modifier.fillMaxSize()) {
            MbTopBar(
                title = stringResource(R.string.schedule_family_title),
                subtitle = studentName,
                onBack = onBack,
                backLabel = stringResource(R.string.action_back),
            )
            vm.problem?.let { p ->
                MbBanner(
                    kind = MbBannerKind.Error,
                    text = p.title,
                    onClose = vm::clearProblem,
                    closeLabel = stringResource(R.string.action_close),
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
                if (isTablet && vm.childSessions.isNotEmpty()) {
                    SessionsTabletGrid(sessions = vm.childSessions, arabicIndic = arabicIndic)
                }
                if (vm.childSessions.isEmpty()) {
                    MbEmptyState(text = stringResource(R.string.schedule_family_empty))
                } else {
                    vm.childSessions.forEach { s ->
                        SessionRowItem(session = s, arabicIndic = arabicIndic)
                    }
                }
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
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current

    LaunchedEffect(vm, date) { vm.loadOfficeToday(date) }

    val today = vm.officeToday

    Column(modifier = modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.today_title),
            subtitle = today?.date,
            onBack = onBack,
            backLabel = stringResource(R.string.action_back),
        )
        vm.problem?.let { p ->
            MbBanner(
                kind = MbBannerKind.Error,
                text = p.title,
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
private fun formatMark(session: SessionView, mark: SessionChangeMark): String = when (mark.field) {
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

@Composable
private fun SessionsTabletGrid(sessions: List<SessionView>, arabicIndic: Boolean) {
    val space = LocalMbSpacing.current
    val days = sessions.groupBy { it.sessionDate }.entries.mapIndexed { idx, (date, list) ->
        MbWeekGridDay(
            weekday = idx + 1,
            label = date,
            blocks = list.map { s ->
                MbWeekGridBlock(
                    id = s.id,
                    title = s.group.label,
                    subtitle = listOfNotNull(s.room?.name, s.teacher?.name).joinToString(" · "),
                    timeRange = "${s.startTime}–${s.endTime}",
                    flagged = s.changes.isNotEmpty() || s.status == "cancelled",
                )
            },
        )
    }
    MbWeekGrid(days = days, arabicIndic = arabicIndic, modifier = Modifier.padding(horizontal = space.s4))
}
