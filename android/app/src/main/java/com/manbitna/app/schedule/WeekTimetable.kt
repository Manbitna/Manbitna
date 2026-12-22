package com.manbitna.app.schedule

import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.SessionView
import com.manbitna.app.home.family.weekStart
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbLesson
import com.manbitna.app.ui.components.MbWeekTable
import com.manbitna.app.ui.components.MbWeekTableDay
import com.manbitna.app.ui.components.minutesOf
import com.manbitna.app.ui.formatShortDate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.weekdayName
import java.time.LocalDate

/**
 * The seven days of the school week that holds [anchor], starting on the school's first day of
 * the week (the day after the longest weekend block), weekend days included (013 FR-002).
 */
internal fun schoolWeekDays(anchor: LocalDate, weekendDays: List<Int>): List<LocalDate> {
    val offset = (anchor.dayOfWeek.value - weekStart(weekendDays) + 7) % 7
    val first = anchor.minusDays(offset.toLong())
    return (0L until 7L).map { first.plusDays(it) }
}

/**
 * Sessions as a week table: [days] in the school's order, weekly rest days shaded, today marked,
 * a cancelled, changed or extra session carrying that word. Sessions outside [days] or without a
 * readable date or time are left out rather than guessed.
 */
@Composable
internal fun SessionWeekTable(
    sessions: List<SessionView>,
    days: List<LocalDate>,
    today: LocalDate?,
    weekendDays: List<Int>,
    monthNames: String?,
    digits: MbDigits,
    modifier: Modifier = Modifier,
    markOverlaps: Boolean = false,
    onOpenSession: ((SessionView) -> Unit)? = null,
    /** 044: the day shown first on a phone when it is in [days] (a date typed in Spotlight); otherwise today's. */
    selectedDay: LocalDate? = null,
) {
    val language = uiLanguage()
    val overlap = stringResource(R.string.subject_week_overlap)
    val coverWord = stringResource(R.string.cover_badge)
    val overlapping = if (markOverlaps) overlappingIds(sessions) else emptySet()
    val cancelled = stringResource(R.string.schedule_chip_cancelled)
    val extra = stringResource(R.string.extra_mark)
    val changed = stringResource(R.string.schedule_chip_changed)
    val tableDays = days.map { day ->
        MbWeekTableDay(
            label = weekdayName(day, language),
            dateLabel = formatShortDate(day, language, monthNames, digits),
            dayNumber = digits.format(day.dayOfMonth.toString()),
            isToday = day == today,
            restDay = day.dayOfWeek.value in weekendDays,
        )
    }
    val lessons = sessions.mapNotNull { s ->
        val date = runCatching { LocalDate.parse(s.sessionDate) }.getOrNull() ?: return@mapNotNull null
        val index = days.indexOf(date).takeIf { it >= 0 } ?: return@mapNotNull null
        val start = minutesOf(s.startTime) ?: return@mapNotNull null
        val end = minutesOf(s.endTime) ?: return@mapNotNull null
        val isCancelled = s.status == "cancelled"
        val notes = buildList {
            if (isCancelled && !s.cancelNote.isNullOrBlank()) add(stringResource(R.string.schedule_cancel_note, s.cancelNote))
            s.changes.forEach { add(formatMark(s, it)) }
            // 039 FR-018: the teacher's note to pupils travels with the extra session.
            s.extraSession?.note?.takeIf { it.isNotBlank() }?.let { add(it) }
            // The status word says overlap only when nothing else claims it; otherwise it is a note.
            val claimed = isCancelled || s.extra || s.changes.isNotEmpty() || s.status == "changed"
            if (s.cover != null && claimed) add(coverWord)
            if (s.id in overlapping && (claimed || s.cover != null)) add(overlap)
        }
        MbLesson(
            id = s.id,
            dayIndex = index,
            startMinute = start,
            endMinute = end,
            group = s.group.label,
            timeLabel = digits.format("${s.startTime}–${s.endTime}"),
            room = s.room?.name,
            teacher = s.teacher?.name,
            cancelled = isCancelled,
            statusWord = when {
                isCancelled -> cancelled
                s.extra -> extra
                s.changes.isNotEmpty() || s.status == "changed" -> changed
                s.cover != null -> coverWord
                s.id in overlapping -> overlap
                else -> null
            },
            notes = notes,
            extra = s.extra,
            subLine = s.extraSession?.type?.takeIf { s.extra && it.isNotBlank() },
        )
    }
    MbWeekTable(
        days = tableDays, lessons = lessons, modifier = modifier, weekKey = days.firstOrNull()?.toString().orEmpty(),
        initialDay = selectedDay?.let { days.indexOf(it) }?.takeIf { it >= 0 },
        onOpen = onOpenSession?.let { open -> { id -> sessions.firstOrNull { it.id == id }?.let(open) } },
    )
}

/**
 * The sessions that meet at the same time as another session of the same day, neither cancelled
 * (019: a pupil in two groups, or a room or teacher booked twice). Times are `HH:mm`, so text order is time order.
 */
internal fun overlappingIds(sessions: List<SessionView>): Set<String> {
    val live = sessions.filter { it.status != "cancelled" }
    return live.filter { a ->
        live.any { b -> b !== a && b.sessionDate == a.sessionDate && b.startTime < a.endTime && a.startTime < b.endTime }
    }.mapTo(mutableSetOf()) { it.id }
}

/** Previous, current and next week, with the dates of the week shown (013 FR-004). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun WeekNavigator(
    label: String,
    onPrevious: () -> Unit,
    onNext: () -> Unit,
    onCurrent: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    // Previous and next at the two ends; the days below carry the dates, so the week's range is only spoken.
    Row(
        modifier.fillMaxWidth().semantics { contentDescription = label },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        MbButton(stringResource(R.string.schedule_week_prev), onPrevious, variant = MbButtonVariant.Secondary)
        Spacer(Modifier.weight(1f))
        onCurrent?.let { MbButton(stringResource(R.string.wg_current_week), it, variant = MbButtonVariant.Quiet) }
        Spacer(Modifier.weight(1f))
        MbButton(stringResource(R.string.schedule_week_next), onNext, variant = MbButtonVariant.Secondary)
    }
}
