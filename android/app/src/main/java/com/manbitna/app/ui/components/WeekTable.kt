package com.manbitna.app.ui.components

import androidx.compose.ui.unit.sp
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.material3.Icon
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlin.math.ceil

/** A day of the week a table shows, in the school's week order. */
data class MbWeekTableDay(
    /** The full day name, never abbreviated: it is what the switcher and the headers read. */
    val label: String,
    /** The date in a dated week, in the school's digits; null for a recurring week. */
    val dateLabel: String? = null,
    /** The day of the month alone, for the one-row switcher; the full date stays in the spoken label. */
    val dayNumber: String? = null,
    val isToday: Boolean = false,
    /** A weekly rest day, shaded with its reason. Lessons on it (a weekend programme) still show. */
    val restDay: Boolean = false,
    /** Number of non-holiday lessons on this day (067 FR-025). Falls back to counting placed lessons when null. */
    val lessonCount: Int? = null,
)

private val WIDE_FROM = 600.dp
private val TARGET = 44.dp
private val MIN_LANE = 96.dp
private val HOUR = 64.dp

/**
 * Week table · جدول الأسبوع (013 FR-001..FR-007; 015 FR-033): all seven days on one time axis.
 * From 600 dp up every day is a column. Below it, one day is shown on the axis with a switcher
 * of the seven days (full names, dates, shaded rest days; today selected first), which wraps
 * instead of scrolling so no day is hidden. Overlapping lessons sit side by side and each is a
 * 44 dp target that opens its details; when more overlap than fit, the cell says how many and
 * opens them all. The axis grows with the user's text size so nothing is cut off.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbWeekTable(
    days: List<MbWeekTableDay>,
    lessons: List<MbLesson>,
    modifier: Modifier = Modifier,
    /** Identifies the week; changing it resets the selected day and lesson. */
    weekKey: String = "",
    initialDay: Int? = null,
    /** When set, a tap on a lesson opens it (028 FR-005); only an overflow cell still expands. */
    onOpen: ((String) -> Unit)? = null,
) {
    if (days.isEmpty()) return
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val fontScale = LocalDensity.current.fontScale.coerceIn(1f, 2f)
    val hourHeight = HOUR * fontScale
    val minMinutes = ceil(TARGET.value / (hourHeight.value / 60f)).toInt()
    val byDay = remember(days.size, lessons, minMinutes) {
        days.indices.associateWith { d -> placeLessons(lessons.filter { it.dayIndex == d }, minMinutes) }
    }
    val hours = remember(byDay) { axisHours(byDay.values.flatten()) }
    val firstShown = initialDay
        ?: days.indexOfFirst { it.isToday }.takeIf { it >= 0 }
        ?: days.indices.firstOrNull { byDay[it].orEmpty().isNotEmpty() }
        ?: 0
    var dayIndex by rememberSaveable(weekKey) { mutableIntStateOf(firstShown.coerceIn(days.indices)) }
    var selection by rememberSaveable(weekKey) { mutableStateOf<String?>(null) }
    val select: (String?) -> Unit = { id ->
        if (onOpen != null && id != null && !id.startsWith(CLUSTER_PREFIX)) onOpen(id) else selection = id
    }

    BoxWithConstraints(modifier.fillMaxWidth()) {
        val wide = maxWidth >= WIDE_FROM
        Column(verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (wide) {
                WideTable(days, byDay, hours, hourHeight, selection, select)
            } else {
                BasicText(
                    stringResource(R.string.wg_choose_day),
                    modifier = Modifier.semantics { heading() },
                    style = type.caption.copy(color = colors.fg2),
                )
                DaySwitcher(days, byDay.mapValues { it.value.size }, dayIndex) { dayIndex = it; selection = null }
                val day = days[dayIndex.coerceIn(days.indices)]
                val placed = byDay[dayIndex].orEmpty()
                if (placed.isEmpty()) {
                    EmptyDay(day)
                } else {
                    Row(Modifier.fillMaxWidth()) {
                        TimeAxis(hours, hourHeight)
                        DayBody(
                            dayIndex = dayIndex,
                            placed = placed,
                            hours = hours,
                            hourHeight = hourHeight,
                            shaded = day.restDay,
                            selection = selection,
                            onSelect = select,
                            modifier = Modifier.weight(1f),
                        )
                    }
                }
            }
            val shown = selectedLessons(selection, byDay)
            if (shown.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    shown.forEach { lesson -> LessonDetails(lesson, onOpen?.let { open -> { open(lesson.id) } }) }
                }
            }
        }
    }
}

/** The lessons a selection stands for: one lesson, or every lesson of an overflow cell. */
private fun selectedLessons(selection: String?, byDay: Map<Int, List<PlacedLesson>>): List<MbLesson> {
    if (selection == null) return emptyList()
    if (selection.startsWith(CLUSTER_PREFIX)) {
        val parts = selection.removePrefix(CLUSTER_PREFIX).split(':')
        val day = parts.getOrNull(0)?.toIntOrNull() ?: return emptyList()
        val cluster = parts.getOrNull(1)?.toIntOrNull() ?: return emptyList()
        return clusterOf(byDay[day].orEmpty(), cluster)
    }
    return byDay.values.flatten().firstOrNull { it.lesson.id == selection }?.lesson?.let(::listOf).orEmpty()
}

private const val CLUSTER_PREFIX = "cluster:"

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun DaySwitcher(days: List<MbWeekTableDay>, counts: Map<Int, Int>, selectedIndex: Int, onSelect: (Int) -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusControl)
    val digits = LocalMbDigits.current
    val today = stringResource(R.string.wg_today)
    val rest = stringResource(R.string.wg_rest_day)
    val none = stringResource(R.string.wg_day_empty)
    // One row of equal cells: weekday, day of the month, and lesson count (067 FR-025).
    val labelStyle = type.caption.copy(fontWeight = FontWeight(600))
    MbDayStrip(days.size, selectedIndex, 4.dp, widestText(days.map { it.label }, labelStyle) + 4.dp) { index, cell ->
            val day = days[index]
            val on = index == selectedIndex
            val lessonsToday = day.lessonCount ?: (counts[index] ?: 0)
            val spoken = listOfNotNull(
                day.label, day.dateLabel,
                today.takeIf { day.isToday },
                rest.takeIf { day.restDay },
                if (lessonsToday == 0) none else digits.format(lessonsToday),
            ).joinToString("، ")
            Column(
                modifier = cell
                    .defaultMinSize(minHeight = TARGET)
                    .clip(shape)
                    .background(
                        when {
                            on -> colors.main
                            day.restDay -> colors.surface
                            else -> colors.raised
                        },
                    )
                    .border(if (day.isToday) 2.dp else space.hair, if (day.isToday) colors.main else colors.line, shape)
                    .clickable(role = Role.Tab) { onSelect(index) }
                    .semantics(mergeDescendants = true) {
                        selected = on
                        contentDescription = spoken
                    }
                    .padding(horizontal = 2.dp, vertical = 6.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                BasicText(
                    day.label,
                    style = labelStyle.copy(color = if (on) colors.onMain else if (day.restDay) colors.fg2 else colors.fg),
                    maxLines = 1,
                    softWrap = false,
                )
                (day.dayNumber ?: day.dateLabel)?.let {
                    BasicText(it, style = type.bodyStrong.copy(color = if (on) colors.onMain else colors.fg2), maxLines = 1)
                }
                BasicText(
                    digits.format(lessonsToday),
                    style = type.caption.copy(
                        color = if (on) colors.onMain else colors.fg2,
                        fontFeatureSettings = "tnum",
                    ),
                    maxLines = 1,
                )
            }
    }
}

/**
 * One row of equal day cells. When large text needs cells wider than [minCell] times the room allows, the row
 * scrolls sideways instead of cutting a name, with [current] in view (009 FR-031).
 */
@Composable
internal fun MbDayStrip(count: Int, current: Int, gap: Dp, minCell: Dp, modifier: Modifier = Modifier, content: @Composable (Int, Modifier) -> Unit) {
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val equal = (maxWidth - gap * (count - 1)) / count
        if (minCell <= equal) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                repeat(count) { content(it, Modifier.weight(1f)) }
            }
        } else {
            val cell = minCell + 8.dp
            val target = with(LocalDensity.current) { ((cell + gap) * current - (maxWidth - cell) / 2).roundToPx() }
            // It opens there; the effect follows a later choice.
            val scroll = rememberScrollState(target.coerceAtLeast(0))
            LaunchedEffect(target) { scroll.scrollTo(target.coerceAtLeast(0)) }
            Row(Modifier.horizontalScroll(scroll), horizontalArrangement = Arrangement.spacedBy(gap)) {
                repeat(count) { content(it, Modifier.width(cell)) }
            }
        }
    }
}

/** The width of the widest of [texts] on one line, at the person's text size. */
@Composable
internal fun widestText(texts: List<String>, style: TextStyle): Dp {
    val measurer = rememberTextMeasurer()
    val widest = texts.maxOfOrNull { measurer.measure(it, style, softWrap = false, maxLines = 1).size.width } ?: 0
    return with(LocalDensity.current) { (widest + 1).toDp() }
}

@Composable
private fun EmptyDay(day: MbWeekTableDay) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(space.radiusControl))
            .background(if (day.restDay) colors.surface else colors.raised)
            .border(space.hair, colors.line, RoundedCornerShape(space.radiusControl))
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        BasicText(day.label, style = type.bodyStrong.copy(color = colors.fg))
        BasicText(
            stringResource(if (day.restDay) R.string.wg_rest_day else R.string.wg_day_empty),
            style = type.small.copy(color = colors.fg2),
        )
    }
}

@Composable
private fun TimeAxis(hours: IntRange, hourHeight: Dp) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val fontScale = LocalDensity.current.fontScale.coerceIn(1f, 2f)
    val axisLabel = stringResource(R.string.wg_time_axis)
    Box(
        Modifier
            .width((44f * fontScale).dp)
            .height(hourHeight * (hours.last - hours.first))
            .semantics { contentDescription = axisLabel },
    ) {
        for (h in hours.first until hours.last) {
            BasicText(
                digits.format("%02d:00".format(h)),
                modifier = Modifier.offset(y = hourHeight * (h - hours.first)).padding(top = 2.dp),
                style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
                maxLines = 1,
                softWrap = false,
            )
        }
    }
}

@Composable
private fun WideTable(
    days: List<MbWeekTableDay>,
    byDay: Map<Int, List<PlacedLesson>>,
    hours: IntRange,
    hourHeight: Dp,
    selection: String?,
    onSelect: (String?) -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val fontScale = LocalDensity.current.fontScale.coerceIn(1f, 2f)
    val today = stringResource(R.string.wg_today)
    val rest = stringResource(R.string.wg_rest_day)
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth()) {
            Spacer(Modifier.width((44f * fontScale).dp))
            days.forEachIndexed { index, day ->
                Column(
                    Modifier
                        .weight(1f)
                        .background(if (day.restDay) colors.surface else colors.bg)
                        .padding(horizontal = 2.dp, vertical = 4.dp)
                        .semantics(mergeDescendants = true) {
                            contentDescription = listOfNotNull(day.label, day.dateLabel, today.takeIf { day.isToday }, rest.takeIf { day.restDay })
                                .joinToString("، ")
                        },
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    BasicText(
                        day.label,
                        style = type.small.copy(color = if (day.isToday) colors.mainText else colors.fg, fontWeight = FontWeight(600), textAlign = TextAlign.Center),
                        maxLines = 2,
                    )
                    day.dateLabel?.let { BasicText(it, style = type.caption.copy(color = colors.fg2), maxLines = 1) }
                    if (day.isToday) BasicText(today, style = type.caption.copy(color = colors.mainText), maxLines = 1)
                }
            }
        }
        Row(Modifier.fillMaxWidth()) {
            TimeAxis(hours, hourHeight)
            days.forEachIndexed { index, day ->
                DayBody(
                    dayIndex = index,
                    placed = byDay[index].orEmpty(),
                    hours = hours,
                    hourHeight = hourHeight,
                    shaded = day.restDay,
                    selection = selection,
                    onSelect = onSelect,
                    modifier = Modifier.weight(1f),
                )
            }
        }
        Spacer(Modifier.height(space.s1))
    }
}

/** One day's lessons on the shared axis: hour lines, then each lesson in its lane or its overflow cell. */
@Composable
private fun DayBody(
    dayIndex: Int,
    placed: List<PlacedLesson>,
    hours: IntRange,
    hourHeight: Dp,
    shaded: Boolean,
    selection: String?,
    onSelect: (String?) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val space = LocalMbSpacing.current
    val totalHeight = hourHeight * (hours.last - hours.first)
    val perMinute = hourHeight / 60f
    val shape = RoundedCornerShape(space.radiusControl)
    BoxWithConstraints(
        modifier
            .height(totalHeight)
            .background(if (shaded) colors.surface else colors.bg)
            // Today is marked on its day chip and column header, not by a frame around the body (as on iPhone).
            .border(space.hair, colors.line),
    ) {
        val fit = (maxWidth / MIN_LANE).toInt().coerceAtLeast(1)
        for (h in hours.first until hours.last) {
            Box(
                Modifier
                    .offset(y = hourHeight * (h - hours.first))
                    .fillMaxWidth()
                    .height(space.hair)
                    .background(colors.line),
            )
        }
        val clusters = placed.groupBy { it.cluster }
        clusters.forEach { (cluster, members) ->
            val lanes = members.first().lanes
            if (lanes <= fit) {
                members.forEach { p ->
                    val laneWidth = maxWidth / lanes
                    LessonBlock(
                        placed = p,
                        selected = selection == p.lesson.id,
                        onClick = { onSelect(if (selection == p.lesson.id) null else p.lesson.id) },
                        modifier = Modifier
                            .offset(x = laneWidth * p.lane, y = perMinute * (p.lesson.startMinute - hours.first * 60))
                            .size(laneWidth, perMinute * (p.visualEnd - p.lesson.startMinute)),
                    )
                }
            } else {
                val start = members.minOf { it.lesson.startMinute }
                val end = members.maxOf { it.visualEnd }
                val key = "$CLUSTER_PREFIX$dayIndex:$cluster"
                OverflowCell(
                    count = members.size,
                    selected = selection == key,
                    shape = shape,
                    onClick = { onSelect(if (selection == key) null else key) },
                    modifier = Modifier
                        .offset(y = perMinute * (start - hours.first * 60))
                        .fillMaxWidth()
                        .height(perMinute * (end - start)),
                )
            }
        }
    }
}

@Composable
private fun LessonBlock(placed: PlacedLesson, selected: Boolean, onClick: () -> Unit, modifier: Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val lesson = placed.lesson
    val shape = RoundedCornerShape(space.radiusControl)
    val spoken = listOfNotNull(lesson.group, lesson.timeLabel, lesson.room, lesson.teacher, lesson.statusWord, lesson.subLine).joinToString("، ")
    val extra = lesson.extra && !lesson.cancelled
    val flagged = lesson.statusWord != null
    Column(
        modifier = modifier
            .padding(1.dp)
            .clip(shape)
            // 039: an extra session takes the school's second colour, so the late edge keeps meaning "flagged".
            .background(if (lesson.cancelled) colors.surface else if (extra) colors.second.copy(alpha = 0.16f).compositeOver(colors.raised) else colors.mainTint)
            .border(
                if (selected) 2.dp else if (flagged) 1.5.dp else space.hair,
                if (selected) colors.main else if (extra) colors.secondUi else if (flagged) colors.late else colors.line,
                shape,
            )
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                this.selected = selected
                contentDescription = spoken
            }
            .padding(horizontal = 4.dp, vertical = 2.dp),
    ) {
        BasicText(
            lesson.group,
            style = type.small.copy(
                color = if (lesson.cancelled) colors.fg2 else colors.mainText,
                fontWeight = FontWeight(600),
                textDecoration = if (lesson.cancelled) TextDecoration.LineThrough else TextDecoration.None,
            ),
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        BasicText(
            isolate(lesson.timeLabel),
            style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
            maxLines = 1,
        )
        // The status word comes before the room, so an hour-long block still shows it.
        lesson.statusWord?.let { word ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                if (extra) Icon(painterResource(R.drawable.ic_plus), contentDescription = null, tint = colors.fg, modifier = Modifier.size(12.dp))
                BasicText(word, style = type.caption.copy(color = colors.fg, fontWeight = FontWeight(600)), maxLines = 1)
            }
        }
        lesson.room?.let { BasicText(it, style = type.caption.copy(color = colors.fg2), maxLines = 1, overflow = TextOverflow.Ellipsis) }
        lesson.subLine?.let { BasicText(it, style = type.caption.copy(color = colors.fg2), maxLines = 1, overflow = TextOverflow.Ellipsis) }
    }
}

@Composable
private fun OverflowCell(count: Int, selected: Boolean, shape: RoundedCornerShape, onClick: () -> Unit, modifier: Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val label = pluralStringResource(R.plurals.wg_overflow, count, count)
    Box(
        modifier = modifier
            .padding(1.dp)
            .clip(shape)
            .background(colors.mainTint)
            .border(if (selected) 2.dp else 1.5.dp, if (selected) colors.main else colors.late, shape)
            .clickable(role = Role.Button, onClick = onClick)
            .semantics(mergeDescendants = true) {
                this.selected = selected
                contentDescription = label
            }
            .padding(4.dp),
        contentAlignment = Alignment.Center,
    ) {
        BasicText(label, style = type.small.copy(color = colors.mainText, fontWeight = FontWeight(600), textAlign = TextAlign.Center))
    }
}

@Composable
private fun LessonDetails(lesson: MbLesson, onOpen: (() -> Unit)? = null) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(
        Modifier
            .fillMaxWidth()
            .mbCard()
            .then(if (onOpen != null) Modifier.clickable(role = Role.Button, onClick = onOpen) else Modifier)
            .padding(space.s4),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        BasicText(
            stringResource(R.string.wg_session_details),
            modifier = Modifier.semantics { heading() },
            style = type.caption.copy(color = colors.fg2),
        )
        BasicText(lesson.group, style = type.heading.copy(color = colors.fg))
        lesson.statusWord?.let { MbStatusChip(MbStatusKind.Neutral, it) }
        lesson.subLine?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
        BasicText(isolate(lesson.timeLabel), style = type.body.copy(color = colors.fg, fontFeatureSettings = "tnum"))
        lesson.room?.let { DetailLine(stringResource(R.string.timetable_field_room), it) }
        lesson.teacher?.let { DetailLine(stringResource(R.string.timetable_field_teacher), it) }
        lesson.notes.forEach { BasicText(it, style = type.small.copy(color = colors.fg2)) }
    }
}

@Composable
private fun DetailLine(label: String, value: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        BasicText(label, style = type.small.copy(color = colors.fg2))
        BasicText(value, style = type.small.copy(color = colors.fg, fontWeight = FontWeight(600)))
    }
}
