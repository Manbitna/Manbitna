package com.manbitna.app.schedule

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
) {
    val language = uiLanguage()
    val cancelled = stringResource(R.string.schedule_chip_cancelled)
    val extra = stringResource(R.string.schedule_chip_extra)
    val changed = stringResource(R.string.schedule_chip_changed)
    val tableDays = days.map { day ->
        MbWeekTableDay(
            label = weekdayName(day, language),
            dateLabel = formatShortDate(day, language, monthNames, digits),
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
                else -> null
            },
            notes = notes,
        )
    }
    MbWeekTable(days = tableDays, lessons = lessons, modifier = modifier, weekKey = days.firstOrNull()?.toString().orEmpty())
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
    Column(modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        BasicText(
            label,
            modifier = Modifier.semantics { heading() },
            style = type.bodyStrong.copy(color = colors.fg, fontWeight = FontWeight(600)),
        )
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            MbButton(stringResource(R.string.schedule_week_prev), onPrevious, variant = MbButtonVariant.Secondary)
            onCurrent?.let { MbButton(stringResource(R.string.wg_current_week), it, variant = MbButtonVariant.Secondary) }
            MbButton(stringResource(R.string.schedule_week_next), onNext, variant = MbButtonVariant.Secondary)
        }
    }
}
