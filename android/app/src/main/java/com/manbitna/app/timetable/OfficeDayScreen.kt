package com.manbitna.app.timetable

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.TimetableLesson
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.presence.PresenceUnloaded
import com.manbitna.app.schedule.WeekNavigator
import com.manbitna.app.schedule.weekMonthTag
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDayStrip
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbToastBar
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.grouped
import com.manbitna.app.ui.components.widestText
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate
import kotlinx.coroutines.launch

/** «الجدول» for the office on a phone (066 FR-045): one day at a time, and a lesson opens its sheet. */
@Composable
internal fun OfficeDayScreen(
    vm: LessonChangeViewModel,
    groups: List<GroupRef>,
    staff: SlotChoices,
    onOpenLesson: (TimetableLesson) -> Unit,
    onCancelOnce: (sessionId: String) -> Unit,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    /** 004: replacing an absent teacher stays there (FR-015). */
    onReportAbsence: ((teacherId: String) -> Unit)? = null,
    /** 039: the scheduling calls behind «+»; the add form is its own view model. */
    newLesson: ((date: String) -> LessonAddViewModel)? = null,
    today: LocalDate = LocalDate.now(),
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val scope = rememberCoroutineScope()
    val dates = schoolDates()
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val monthNames = LocalMbDateSettings.current.monthNames

    LoadEffect("office-day", vm) { if (!vm.load()) markFailed() }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.nav_timetable), onBack = onBack, backLabel = stringResource(R.string.action_back),
            actions = newLesson?.let {
                { MbIconButton(R.drawable.ic_plus, stringResource(R.string.change_add_title), { vm.adding = true }) }
            },
        )
        val week = vm.week
        if (week == null) {
            vm.problem?.let { PresenceUnloaded(it) { vm.load() } } ?: MbSkeleton(modifier = Modifier.padding(space.s4))
            return@Column
        }
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            val school = stringResource(R.string.conversations_audience_school)
            MbSelect(
                options = listOf(MbOption("school", school))
                    .grouped(stringResource(R.string.groups_title), groups.map { MbOption("group:${it.id}", it.label) })
                    .grouped(stringResource(R.string.teachers_directory_title), staff.teachers.map { MbOption("teacher:${it.id}", it.name) })
                    .grouped(stringResource(R.string.calendar_tab_rooms), staff.rooms.map { MbOption("room:${it.id}", it.name) }),
                selectedId = vm.subjectId?.let { "${vm.subject}:$it" } ?: "school",
                onSelect = { id -> scope.launch { vm.show(id.substringBefore(':'), id.substringAfter(':', "").ifEmpty { null }) } },
                label = stringResource(R.string.change_show),
            )
            if (vm.isRegular) {
                MbBanner(MbBannerKind.Info, stringResource(R.string.wg_regular_scope_note))
            } else {
                val firstDate = runCatching { LocalDate.parse(week.from) }.getOrNull()
                val lastDate = week.days.lastOrNull()?.let { runCatching { LocalDate.parse(it.date) }.getOrNull() }
                    ?: firstDate?.plusDays(6)
                val isCurrent = firstDate != null && lastDate != null && today in firstDate..lastDate
                WeekNavigator(
                    isCurrent = isCurrent,
                    monthTag = if (!isCurrent && firstDate != null && lastDate != null) {
                        weekMonthTag(firstDate, lastDate, language, monthNames, digits)
                    } else null,
                    onPrevious = { scope.launch { vm.moveWeek(-1) } },
                    onNext = { scope.launch { vm.moveWeek(1) } },
                    onCurrent = { scope.launch { vm.goToCurrentWeek() } },
                )
            }
            if (week.days.isNotEmpty()) {
                val dayLabels = week.days.map { d ->
                    runCatching { LocalDate.parse(d.date) }.getOrNull()?.let { weekdayName(it, language) } ?: d.name
                }
                val labelStyle = type.caption.copy(fontWeight = FontWeight(600))
                val currentIdx = week.days.indexOfFirst { it.date == vm.day }.coerceAtLeast(0)
                val emptyLabel = stringResource(R.string.wg_day_empty)
                MbDayStrip(week.days.size, currentIdx, 4.dp, widestText(dayLabels, labelStyle) + 4.dp) { index, cell ->
                    val d = week.days[index]
                    val on = d.date == vm.day
                    val parsed = runCatching { LocalDate.parse(d.date) }.getOrNull()
                    val count = d.lessonCount ?: week.lessons.count { it.date == d.date && (vm.isRegular || it.status != "cancelled") }
                    val spoken = listOfNotNull(
                        d.name,
                        d.off,
                        if (count == 0) emptyLabel else digits.format(count),
                    ).joinToString("، ")
                    Column(
                        cell
                            .clip(RoundedCornerShape(space.radiusControl))
                            .background(if (on) colors.main else if (d.off != null) colors.surface else colors.bg)
                            .clickable(role = Role.Tab) { vm.selectDay(d.date) }
                            .semantics(mergeDescendants = true) {
                                selected = on
                                contentDescription = spoken
                            }
                            .defaultMinSize(minHeight = 56.dp)
                            .padding(horizontal = 2.dp, vertical = space.s2),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        val ink = if (on) colors.onMain else if (d.off != null) colors.fg2 else colors.fg
                        BasicText(dayLabels[index], style = labelStyle.copy(color = ink), maxLines = 1, softWrap = false)
                        if (!vm.isRegular && parsed != null) {
                            BasicText(digits.format(parsed.dayOfMonth), style = type.bodyStrong.copy(color = ink), maxLines = 1)
                        }
                        BasicText(
                            digits.format(count),
                            style = type.caption.copy(color = if (on) colors.onMain else colors.fg2, fontFeatureSettings = "tnum"),
                            maxLines = 1,
                        )
                    }
                }
            }
            if (week.preparing) MbBanner(MbBannerKind.Info, stringResource(R.string.change_preparing))
            if (vm.step == null) vm.problem?.let { MbBanner(MbBannerKind.Error, changeProblemText(it)) }
            week.days.firstOrNull { it.date == vm.day }?.off?.let { MbBanner(MbBannerKind.Info, it) }
            val lessons = vm.lessons
            val gone = vm.movedAway
            if (lessons.isEmpty() && gone.isEmpty()) MbEmptyState(stringResource(R.string.wg_day_empty)) else MbListCard {
                lessons.forEachIndexed { i, l ->
                    MbListRow(
                        primary = "${timeRange(l.start, l.end, digits)} · ${l.group.name}",
                        secondary = listOfNotNull(l.teacher?.name, l.room?.name, l.mark).joinToString(" · "),
                        chevron = true,
                        showDivider = i < lessons.lastIndex || gone.isNotEmpty(),
                        onClick = { vm.open(l) },
                    )
                }
                // The place a lesson left says where it went.
                gone.forEachIndexed { i, l ->
                    MbListRow(
                        primary = l.group.name,
                        secondary = listOfNotNull(dates.day(l.date), timeRange(l.start, l.end, digits), l.mark).joinToString(" · "),
                        enabled = false,
                        showDivider = i < gone.lastIndex,
                    )
                }
            }
            MbSectionHeader(stringResource(R.string.change_recent_title), horizontalPadding = 0.dp)
            if (vm.changes.isEmpty()) BasicText(stringResource(R.string.change_recent_empty), style = type.small.copy(color = colors.fg2))
            else MbListCard {
                vm.changes.forEachIndexed { i, c ->
                    MbListRow(
                        primary = c.sentence,
                        secondary = "${c.byName} · ${dates.moment(c.at)}",
                        showDivider = i < vm.changes.lastIndex,
                        trailing = if (!c.canUndo) null else {
                            { MbButton(stringResource(R.string.change_undo), { scope.launch { vm.undo(c.id) } }, variant = MbButtonVariant.Quiet, enabled = !vm.busy) }
                        },
                    )
                }
            }
        }
        val made = vm.made
        if (made != null) MbToastBar(
            stringResource(if (vm.added) R.string.change_add_done else R.string.change_done),
            actionLabel = stringResource(R.string.change_undo).takeIf { made.canUndo },
            onAction = { scope.launch { vm.undo(made.id) } },
        ) else if (vm.added) MbToastBar(stringResource(R.string.change_add_done))
        else if (vm.undone) MbToastBar(stringResource(R.string.change_undone))
    }
    LessonChangeSheets(vm, onOpenLesson, onCancelOnce, onReportAbsence)
    val day = vm.day
    if (vm.adding && newLesson != null && day != null) {
        // The form starts from what the timetable shows (FR-026).
        val form = remember(vm) { newLesson(day) }
        LessonAddSheet(form, groups, staff, onDismiss = { vm.adding = false }) { added ->
            scope.launch { vm.added(added.date, added.change) }
        }
    }
}
