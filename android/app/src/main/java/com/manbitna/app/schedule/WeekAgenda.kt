package com.manbitna.app.schedule

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.CalendarException
import com.manbitna.app.api.OutstandingItemDto
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.home.OUTSTANDING_PAGE
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.*
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.formatMonthYear
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.YearMonth
import kotlinx.coroutines.CancellationException

/** What a dated lesson's row says about itself. */
internal enum class SessionTag { Cancelled, Late, Now, Done }

/**
 * [outstanding] is the registers not yet sent for the days shown, or null when unknown: then nothing is
 * claimed late or done. A daily register keeps its group's other lessons of that day untagged.
 */
internal fun sessionTag(s: SessionView, now: LocalDateTime, outstanding: List<OutstandingItemDto>?): SessionTag? {
    if (s.status == "cancelled") return SessionTag.Cancelled
    val own = outstanding?.firstOrNull { it.session.id == s.id }
    if (own?.overdue == true) return SessionTag.Late
    val today = now.toLocalDate().toString()
    val time = "%02d:%02d".format(now.hour, now.minute)
    if (s.sessionDate == today && s.startTime.take(5) <= time && time < s.endTime.take(5)) return SessionTag.Now
    val ended = s.sessionDate < today || s.sessionDate == today && s.endTime.take(5) <= time
    val pending = outstanding?.any { it.session.group.id == s.group.id && it.session.sessionDate == s.sessionDate }
    // A full page may have left registers out, so absence from it proves nothing.
    val complete = (outstanding?.size ?: 0) < OUTSTANDING_PAGE
    return if (ended && pending == false && complete) SessionTag.Done else null
}

/** One block per exact interval, in time order, so partly overlapping lessons keep their own headings (M03). */
@Composable
internal fun SessionBlocks(sessions: List<SessionView>, tag: (SessionView) -> SessionTag?, onOpen: (SessionView) -> Unit) {
    val space = LocalMbSpacing.current
    val colors = LocalMbColors.current
    val digits = LocalMbDigits.current
    sessions.groupBy { it.startTime.take(5) to it.endTime.take(5) }
        .toSortedMap(compareBy<Pair<String, String>> { it.first }.thenBy { it.second })
        .forEach { (interval, block) ->
            Column(Modifier.padding(horizontal = space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                    BasicText(
                        "${isolate(digits.format("${interval.first} – ${interval.second}"))} · " +
                            digits.format(pluralStringResource(R.plurals.sessions_count, block.size, block.size)),
                        Modifier.semantics { heading() },
                        style = LocalMbType.current.bodyStrong.copy(color = colors.mainText),
                    )
                    Box(Modifier.weight(1f).height(space.hair).background(colors.line))
                }
                MbListCard {
                    block.sortedBy { it.group.label }.forEachIndexed { i, s ->
                        SessionLine(s, tag(s), i < block.lastIndex) { onOpen(s) }
                    }
                }
            }
        }
}

@Composable
private fun SessionLine(s: SessionView, tag: SessionTag?, divider: Boolean, onClick: () -> Unit) {
    val notes = buildList {
        add((s.cover ?: s.teacher)?.name ?: stringResource(R.string.schedule_no_teacher))
        s.room?.name?.let { add(it) }
        s.extraSession?.type?.takeIf { s.extra && it.isNotBlank() }?.let { add(it) }
        s.changes.forEach { add(formatMark(s, it)) }
        if (s.status == "cancelled") s.cancelNote?.takeIf { it.isNotBlank() }?.let { add(stringResource(R.string.schedule_cancel_note, it)) }
    }
    MbListRow(
        primary = s.group.label,
        secondary = notes.joinToString(" · "),
        // 039 FR-017: a live extra session carries its mark; a cancelled one keeps the cancelled tag alone.
        trailing = if (tag == null && !(s.extra && s.status != "cancelled")) null else {
            {
                Row(horizontalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s1), verticalAlignment = Alignment.CenterVertically) {
                    if (s.extra && s.status != "cancelled") com.manbitna.app.extrasessions.ExtraSessionChip()
                    when (tag) {
                        SessionTag.Cancelled -> MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.schedule_chip_cancelled), showIcon = false)
                        SessionTag.Late -> MbStatusChip(MbStatusKind.Late, stringResource(R.string.mark_late), showIcon = false)
                        SessionTag.Now -> MbStatusChip(MbStatusKind.Present, stringResource(R.string.home_running_tag), showIcon = false)
                        SessionTag.Done -> MbStatusChip(MbStatusKind.Neutral, stringResource(R.string.session_done), showIcon = false)
                        null -> Unit
                    }
                }
            }
        },
        chevron = true,
        showDivider = divider,
        onClick = onClick,
    )
}

/** A warning said once, with the groups and weekdays it touches. */
internal data class PlanningWarning(val message: String, val places: List<String>)

internal data class WeekAgendaData(
    val sessions: List<SessionView>,
    val outstanding: List<OutstandingItemDto>? = null,
    val closures: List<CalendarException> = emptyList(),
    val yearLabel: String? = null,
    val publishedOn: LocalDate? = null,
    val timetableId: String? = null,
    val warnings: List<PlanningWarning> = emptyList(),
)

/** A read beside the lessons: refused or unreachable leaves its line out rather than failing the page. */
private suspend fun <T> optional(read: suspend () -> T): T? = try {
    read()
} catch (cancelled: CancellationException) {
    throw cancelled
} catch (_: Exception) {
    null
}

private suspend fun loadWeek(
    api: SchedulingApi,
    days: List<LocalDate>,
    language: String,
    monthNames: String?,
    outstanding: suspend (String, String) -> List<OutstandingItemDto>,
): WeekAgendaData {
    val from = days.first().toString()
    val to = days.last().plusDays(1).toString()
    val sessions = api.listSessions(from, to)
    val timetable = optional { api.listTimetables() }
        ?.filter { it.status == "published" && it.effectiveFrom < to && (it.effectiveTo == null || it.effectiveTo >= from) }
        ?.maxByOrNull { it.effectiveFrom }
    val year = optional { api.listAcademicYears() }?.firstOrNull { it.startsOn < to && it.endsOn >= from }
    val check = timetable?.let { optional { api.checkTimetable(it.id) } }
    val slots = timetable?.takeIf { check?.warnings?.isNotEmpty() == true }
        ?.let { optional { api.getTimetable(it.id) } }?.slots.orEmpty().associateBy { it.id }
    val warnings = check?.warnings.orEmpty().groupBy { it.code to it.message }.map { (key, same) ->
        val places = same.flatMap { it.slotIds }.mapNotNull { slots[it] }.map { slot ->
            // Weekdays are ISO: 1 is Monday.
            val day = days.firstOrNull { it.dayOfWeek.value == slot.weekday }
            listOfNotNull(slot.groupLabel, day?.let { weekdayName(it, language) }, isolate(slot.startTime.take(5))).joinToString(" · ")
        }.distinct()
        PlanningWarning(key.second, places)
    }
    return WeekAgendaData(
        sessions = sessions,
        outstanding = optional { outstanding(from, to) },
        closures = optional { api.listCalendarExceptions("published") }.orEmpty(),
        yearLabel = year?.label,
        publishedOn = timetable?.publishedAt?.let { runCatching { LocalDate.parse(it.take(10)) }.getOrNull() },
        timetableId = timetable?.id,
        warnings = warnings,
    )
}

/** الجدول for the office (028 M03): the school week, one selected day, occupied intervals only. */
@Composable
internal fun WeekAgendaScreen(
    api: SchedulingApi,
    now: () -> LocalDateTime,
    weekendDays: List<Int>,
    monthNames: String?,
    loadOutstanding: suspend (String, String) -> List<OutstandingItemDto>,
    onOpenSession: (SessionView) -> Unit,
    onOpenTimetable: (String) -> Unit,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    onAddExtra: ((LocalDate) -> Unit)? = null,
) {
    val language = uiLanguage()
    // The selected day lives with the page's drafts: opening a lesson and coming back keeps it.
    val selected = rememberScreenDraft("week") { mutableStateOf(now().toLocalDate()) }
    val days = schoolWeekDays(selected.value, weekendDays)
    var data by rememberKept("week", api, days.first()) { mutableStateOf<WeekAgendaData?>(null) }
    var failure by rememberKept("week-failure", api, days.first()) { mutableStateOf<Throwable?>(null) }
    var attempt by rememberKept("week-attempt") { mutableIntStateOf(0) }
    LoadEffect("week", api, days.first(), attempt, failed = { failure != null }) {
        try {
            data = loadWeek(api, days, language, monthNames, loadOutstanding)
            failure = null
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            failure = error
        }
    }
    WeekAgendaContent(
        data = data,
        days = days,
        selected = selected.value,
        now = now(),
        monthNames = monthNames,
        failure = failure?.let { failureText(it) },
        onRetry = { attempt++ },
        onSelect = { selected.value = it },
        onToday = { selected.value = now().toLocalDate() },
        onOpenSession = onOpenSession,
        onOpenTimetable = onOpenTimetable,
        modifier = modifier,
        onBack = onBack,
        onAddExtra = onAddExtra,
    )
}

@Composable
internal fun WeekAgendaContent(
    data: WeekAgendaData?,
    days: List<LocalDate>,
    selected: LocalDate,
    now: LocalDateTime,
    monthNames: String?,
    failure: String?,
    onRetry: () -> Unit,
    onSelect: (LocalDate) -> Unit,
    onToday: () -> Unit,
    onOpenSession: (SessionView) -> Unit,
    onOpenTimetable: (String) -> Unit,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
    /** 039: «+» opens the extra-session form, the date shown prefilled. */
    onAddExtra: ((LocalDate) -> Unit)? = null,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    var warnings by rememberSaveable { mutableStateOf(false) }

    Column(modifier.fillMaxSize().background(colors.bg)) {
        MbTopBar(
            title = stringResource(R.string.week_schedule_title), onBack = onBack, backLabel = stringResource(R.string.action_back),
            actions = onAddExtra?.let { add -> { MbIconButton(R.drawable.ic_plus, stringResource(R.string.extra_add_action), { add(selected) }) } },
        )
        Column(
            Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = space.s3),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            Row(Modifier.padding(horizontal = space.s4), verticalAlignment = Alignment.CenterVertically) {
                BasicText(
                    formatMonthYear(YearMonth.from(selected), language, monthNames, digits),
                    Modifier.weight(1f),
                    style = type.heading.copy(color = colors.fg),
                )
                WeekStep(R.drawable.ic_chevron_left, stringResource(R.string.schedule_week_prev)) { onSelect(selected.minusWeeks(1)) }
                MbButton(stringResource(R.string.week_today), onToday, variant = MbButtonVariant.Quiet)
                WeekStep(R.drawable.ic_chevron_right, stringResource(R.string.schedule_week_next)) { onSelect(selected.plusWeeks(1)) }
            }
            // Seven equal days; at large text they scroll before their labels shrink (M01).
            BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = space.s4)) {
                val cell = maxOf(maxWidth / 7, 48.dp * LocalFontScale())
                Row(Modifier.horizontalScroll(rememberScrollState())) {
                    days.forEach { day ->
                        val on = day == selected
                        Column(
                            Modifier
                                .width(cell)
                                .clip(RoundedCornerShape(space.radiusControl))
                                .background(if (on) colors.main else colors.bg)
                                .clickable(role = Role.Tab) { onSelect(day) }
                                .semantics(mergeDescendants = true) { this.selected = on }
                                .defaultMinSize(minHeight = 64.dp)
                                .padding(vertical = space.s2),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            BasicText(
                                weekdayName(day, language),
                                style = type.small.copy(color = if (on) colors.onMain else colors.fg2, textAlign = TextAlign.Center),
                                maxLines = 1,
                            )
                            BasicText(digits.format(day.dayOfMonth), style = type.bodyStrong.copy(color = if (on) colors.onMain else colors.fg))
                        }
                    }
                }
            }
            failure?.let {
                MbBanner(MbBannerKind.Error, it, Modifier.padding(horizontal = space.s4), actionLabel = stringResource(R.string.sync_retry), onAction = onRetry)
            }
            Row(Modifier.padding(horizontal = space.s4), verticalAlignment = Alignment.CenterVertically) {
                BasicText(
                    formatDayDate(selected, language, monthNames, digits),
                    Modifier.weight(1f).semantics { heading() },
                    style = type.heading.copy(color = colors.fg),
                )
                if (data?.timetableId != null) MbStatusChip(MbStatusKind.Present, stringResource(R.string.week_published), showIcon = false)
            }
            if (data == null) {
                if (failure == null) MbSkeleton(rows = 4, modifier = Modifier.padding(horizontal = space.s4))
                return@Column
            }
            val date = selected.toString()
            data.closures.filter { it.startsOn <= date && date <= it.endsOn }.forEach {
                val key = if (it.kind == "closure") R.string.schedule_banner_closure else R.string.schedule_banner_holiday
                MbBanner(MbBannerKind.Info, stringResource(key, it.label), Modifier.padding(horizontal = space.s4))
            }
            val sessions = data.sessions.filter { it.sessionDate == date }
            if (sessions.isEmpty()) {
                MbEmptyState(
                    text = stringResource(R.string.week_no_sessions),
                    actionLabel = stringResource(R.string.week_back_to_today).takeIf { selected != now.toLocalDate() },
                    onAction = onToday.takeIf { selected != now.toLocalDate() },
                )
            } else {
                SessionBlocks(sessions, { sessionTag(it, now, data.outstanding) }, onOpenSession)
            }
            if (data.warnings.isNotEmpty()) {
                MbListCard(Modifier.padding(horizontal = space.s4)) {
                    MbListRow(
                        primary = stringResource(R.string.week_warnings),
                        secondary = stringResource(R.string.week_warnings_count, digits.format(data.warnings.size)),
                        icon = R.drawable.ic_triangle_alert,
                        chevron = true,
                        showDivider = false,
                        onClick = { warnings = true },
                    )
                }
            }
            if (data.yearLabel != null && data.publishedOn != null) {
                BasicText(
                    stringResource(
                        R.string.week_year_published, digits.format(data.yearLabel),
                        formatShortDate(data.publishedOn, language, monthNames, digits),
                    ),
                    Modifier.padding(horizontal = space.s4),
                    style = type.small.copy(color = colors.fg2),
                )
            }
        }
    }
    val timetable = data?.timetableId
    if (warnings && timetable != null) {
        MbBottomSheet(onDismiss = { warnings = false }, title = stringResource(R.string.week_warnings)) {
            Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                MbListCard {
                    data.warnings.forEachIndexed { i, w ->
                        MbListRow(
                            primary = w.message,
                            secondary = w.places.joinToString("\n").ifEmpty { null },
                            chevron = true,
                            showDivider = i < data.warnings.lastIndex,
                            onClick = { warnings = false; onOpenTimetable(timetable) },
                        )
                    }
                }
                BasicText(stringResource(R.string.week_warnings_note), style = type.small.copy(color = colors.fg2))
            }
        }
    }
}

@Composable
private fun LocalFontScale(): Float = androidx.compose.ui.platform.LocalDensity.current.fontScale

@Composable
private fun WeekStep(icon: Int, label: String, onClick: () -> Unit) {
    Box(
        Modifier.defaultMinSize(minWidth = 48.dp, minHeight = 48.dp)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = LocalMbColors.current.mainText)
    }
}
