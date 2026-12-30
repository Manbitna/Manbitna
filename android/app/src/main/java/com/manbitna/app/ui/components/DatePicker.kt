package com.manbitna.app.ui.components

import android.icu.util.IslamicCalendar
import android.icu.util.ULocale
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.error
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.formatFullDate
import com.manbitna.app.ui.formatMonthYear
import com.manbitna.app.ui.monthName
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneOffset
import java.time.format.TextStyle
import java.util.Date
import java.util.Locale
import androidx.annotation.DrawableRes
import java.time.LocalTime

enum class MbMonthStyle {
    Maghreb,
    Mashreq,
    EgyptianGulf,
}

private val MONTHS_MAGHREB = listOf(
    "جانفي", "فيفري", "مارس", "أفريل", "ماي", "جوان",
    "جويلية", "أوت", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر",
)
private val MONTHS_MASHREQ = listOf(
    "كانون الثاني", "شباط", "آذار", "نيسان", "أيار", "حزيران",
    "تموز", "آب", "أيلول", "تشرين الأول", "تشرين الثاني", "كانون الأول",
)
private val MONTHS_EGYPT_GULF = listOf(
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو",
    "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر",
)

private val DAY_SHORT_AR = mapOf(
    DayOfWeek.SUNDAY to "أح",
    DayOfWeek.MONDAY to "إث",
    DayOfWeek.TUESDAY to "ثل",
    DayOfWeek.WEDNESDAY to "أر",
    DayOfWeek.THURSDAY to "خم",
    DayOfWeek.FRIDAY to "جم",
    DayOfWeek.SATURDAY to "سب",
)

fun formatMonthTitleAr(month: YearMonth, style: MbMonthStyle): String =
    "${arabicMonthName(month.monthValue, style)} ${month.year}"

/** The school's `month_names` setting value for a month style. */
fun MbMonthStyle.setting(): String = when (this) {
    MbMonthStyle.Maghreb -> "maghreb"
    MbMonthStyle.Mashreq -> "mashreq"
    MbMonthStyle.EgyptianGulf -> "egyptian"
}

/** Arabic month name (1–12) in the school's month-name style. */
fun arabicMonthName(monthValue: Int, style: MbMonthStyle): String = when (style) {
    MbMonthStyle.Maghreb -> MONTHS_MAGHREB
    MbMonthStyle.Mashreq -> MONTHS_MASHREQ
    MbMonthStyle.EgyptianGulf -> MONTHS_EGYPT_GULF
}[monthValue - 1]

/** School setting `month_names` (maghreb, mashreq, egyptian) to a month style; Maghreb when unknown. */
fun monthStyleOf(setting: String?): MbMonthStyle = when (setting) {
    "mashreq" -> MbMonthStyle.Mashreq
    "egyptian" -> MbMonthStyle.EgyptianGulf
    else -> MbMonthStyle.Maghreb
}

fun hijriDayOfMonth(date: LocalDate): Int = try {
    val cal = IslamicCalendar(ULocale("ar@calendar=islamic-umalqura"))
    cal.time = Date.from(date.atStartOfDay(ZoneOffset.UTC).toInstant())
    cal.get(IslamicCalendar.DAY_OF_MONTH)
} catch (_: Throwable) {
    date.dayOfMonth
}

/**
 * #9 Date picker · منتقي التاريخ (custom, research R6).
 * Supports school first teaching day, school weekends in `fg2` on `surface`,
 * school month-name style, Hijri day under Gregorian, and single/range selection.
 */
@Composable
fun MbDatePicker(
    label: String,
    value: LocalDate?,
    onChange: (LocalDate) -> Unit,
    modifier: Modifier = Modifier,
    range: Boolean = false,
    rangeEnd: LocalDate? = null,
    onRangeChange: ((LocalDate, LocalDate?) -> Unit)? = null,
    today: LocalDate = LocalDate.now(LocalMbDateSettings.current.zoneId),
    firstDayOfWeek: DayOfWeek = DayOfWeek.SUNDAY,
    weekendDays: Set<DayOfWeek> = setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY),
    monthStyle: MbMonthStyle = monthStyleOf(LocalMbDateSettings.current.monthNames),
    showHijri: Boolean = true,
    expandedInitially: Boolean = false,
    error: String? = null,
    required: Boolean = false,
    enabled: Boolean = true,
    help: String? = null,
    /** Set when the date may stay empty: a quiet button under the field empties it. */
    onClear: (() -> Unit)? = null,
    /** Days before it cannot be picked (039 FR-008). */
    minDate: LocalDate? = null,
) {
    val space = LocalMbSpacing.current
    var expanded by remember { mutableStateOf(expandedInitially) }
    var visibleMonth by remember(value) { mutableStateOf(YearMonth.from(value ?: today)) }
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val setting = monthStyle.setting()

    // A picked date is shown as a date in the school's language and digits, never as ISO syntax.
    val formatted = when {
        value == null -> stringResource(R.string.date_choose)
        range && rangeEnd != null ->
            "${formatFullDate(value, language, setting, digits)} — ${formatFullDate(rangeEnd, language, setting, digits)}"
        else -> formatFullDate(value, language, setting, digits)
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        PickerField(label, formatted, value == null, R.drawable.ic_calendar, error, required, enabled) { expanded = !expanded }
        if (error.isNullOrEmpty() && !help.isNullOrEmpty()) MbFieldMessage(text = help)
        if (enabled && value != null && onClear != null) {
            MbButton(stringResource(R.string.date_clear), onClear, variant = MbButtonVariant.Quiet)
        }
        if (expanded && enabled) {
            MbCalendarPanel(
                modifier = Modifier.showWhenOpened(),
                month = visibleMonth,
                onMonthChange = { visibleMonth = it },
                selected = value,
                rangeEnd = rangeEnd,
                today = today,
                firstDayOfWeek = firstDayOfWeek,
                weekendDays = weekendDays,
                monthStyle = monthStyle,
                showHijri = showHijri,
                minDate = minDate,
                onPickDay = { picked ->
                    if (range && onRangeChange != null) {
                        if (value == null || rangeEnd != null || picked.isBefore(value)) {
                            onRangeChange(picked, null)
                        } else {
                            onRangeChange(value, picked)
                        }
                    } else {
                        onChange(picked)
                        expanded = false
                    }
                },
            )
        }
    }
}

/** The date picker for a form that keeps its day as the API's ISO text; blank is no day, which [optional] allows. */
@Composable
fun MbDateField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    help: String? = null,
    error: String? = null,
    required: Boolean = false,
    optional: Boolean = false,
    enabled: Boolean = true,
) = MbDatePicker(
    label, runCatching { LocalDate.parse(value) }.getOrNull(), { onValueChange(it.toString()) }, modifier,
    error = error, required = required, enabled = enabled, help = help, onClear = if (optional) ({ onValueChange("") }) else null,
)

/** The closed control of both pickers: the label, then the chosen value or what to choose. */
@Composable
private fun PickerField(
    label: String,
    text: String,
    empty: Boolean,
    @DrawableRes icon: Int,
    error: String?,
    required: Boolean,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusControl)
    val hasError = !error.isNullOrEmpty()
    BasicText(text = if (required) "$label *" else label, style = type.caption.copy(color = colors.fg))
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = space.control)
            .clip(shape)
            .background(if (enabled) colors.bg else colors.surface)
            .border(if (hasError) 2.dp else space.hair, if (hasError) colors.absent else colors.stone, shape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .semantics {
                contentDescription = "$label: $text"
                if (hasError) this.error(error!!)
            }
            .padding(horizontal = space.s3, vertical = space.s2),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        BasicText(
            text = text,
            style = type.body.copy(
                color = if (!enabled) colors.stone else if (empty) colors.fg2 else colors.fg,
                fontFeatureSettings = "tnum",
            ),
        )
        Icon(painterResource(icon), contentDescription = null, tint = colors.fg2, modifier = Modifier.size(MbTokens.Size.iconMd))
    }
    if (hasError) MbFieldMessage(text = error!!, isError = true)
}

/** The minutes offered: every five, plus the stored one when it is off that grid (009 FR-038). */
internal fun minuteChoices(current: Int?): List<Int> = ((0..55 step 5) + listOfNotNull(current)).distinct().sorted()

/** Time picker · منتقي الوقت (009 FR-038): the hour, then the minute, never typed. [value] is `HH:mm`, or empty. */
@Composable
fun MbTimePicker(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    modifier: Modifier = Modifier,
    error: String? = null,
    required: Boolean = false,
    enabled: Boolean = true,
    expandedInitially: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    var expanded by remember { mutableStateOf(expandedInitially) }
    val time = runCatching { LocalTime.parse(value) }.getOrNull()
    val pick = { hour: Int, minute: Int -> onChange(LocalTime.of(hour, minute).toString()) }
    val two = { number: Int -> digits.format(number.toString().padStart(2, '0')) }

    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        PickerField(
            label, time?.let { digits.format(it.toString()) } ?: stringResource(R.string.time_choose),
            time == null, R.drawable.ic_clock, error, required, enabled,
        ) { expanded = !expanded }
        if (expanded && enabled) {
            val shape = RoundedCornerShape(space.radiusPanel)
            Column(
                Modifier.showWhenOpened().fillMaxWidth().clip(shape).background(colors.raised).border(space.hair, colors.line, shape).padding(space.s3),
                verticalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                BasicText(stringResource(R.string.time_hour), style = type.caption.copy(color = colors.fg2))
                ChoiceCells((0..23).toList(), 6, time?.hour, two) { pick(it, time?.minute ?: 0) }
                BasicText(stringResource(R.string.time_minute), style = type.caption.copy(color = colors.fg2))
                // A minute alone is no time: the hour comes first.
                ChoiceCells(minuteChoices(time?.minute), 6, time?.minute, two, enabled = time != null) {
                    pick(time!!.hour, it)
                    expanded = false
                }
            }
        }
    }
}

/** A few numbers or names side by side, one of them chosen. */
@Composable
private fun ChoiceCells(
    choices: List<Int>,
    columns: Int,
    chosen: Int?,
    text: (Int) -> String,
    enabled: Boolean = true,
    onPick: (Int) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        choices.chunked(columns).forEach { line ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                line.forEach { ChoiceCell(text(it), it == chosen, Modifier.weight(1f), enabled) { onPick(it) } }
                repeat(columns - line.size) { Box(Modifier.weight(1f)) }
            }
        }
    }
}

@Composable
private fun ChoiceCell(text: String, chosen: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true, onPick: () -> Unit) {
    val colors = LocalMbColors.current
    Box(
        modifier
            .defaultMinSize(minHeight = 48.dp)
            .clip(RoundedCornerShape(LocalMbSpacing.current.radiusControl))
            .background(if (chosen) colors.main else Color.Transparent)
            .clickable(enabled = enabled, role = Role.Button, onClick = onPick)
            .semantics { selected = chosen },
        contentAlignment = Alignment.Center,
    ) {
        BasicText(
            text,
            style = LocalMbType.current.small.copy(
                color = if (!enabled) colors.stone else if (chosen) colors.onMain else colors.fg,
                fontFeatureSettings = "tnum", textAlign = TextAlign.Center,
            ),
        )
    }
}

private const val YEAR_COLUMNS = 4

/** A century back, for a birth date, and ten years on; a date outside that keeps its own year. */
internal fun yearChoices(today: Int, shown: Int): List<Int> = (minOf(today - 100, shown)..maxOf(today + 10, shown)).toList()

/** Any year in a scroll and a tap, then the month (009 FR-038). */
@Composable
private fun YearAndMonth(month: YearMonth, today: LocalDate, setting: String, onYear: (Int) -> Unit, onMonth: (Int) -> Unit) {
    val label = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg2)
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val years = remember(today.year) { yearChoices(today.year, month.year) }
    // The chosen year sits two rows down, so the years before it show too.
    val grid = rememberLazyGridState((years.indexOf(month.year) - 2 * YEAR_COLUMNS).coerceAtLeast(0))
    BasicText(stringResource(R.string.date_year), style = label)
    // Cut mid-row, so that it shows there is more.
    LazyVerticalGrid(GridCells.Fixed(YEAR_COLUMNS), Modifier.fillMaxWidth().height(216.dp), state = grid) {
        items(years) { year -> ChoiceCell(digits.format(year), year == month.year, Modifier.fillMaxWidth()) { onYear(year) } }
    }
    BasicText(stringResource(R.string.date_month), style = label)
    ChoiceCells((1..12).toList(), 3, month.monthValue, { monthName(it, language, setting) }, onPick = onMonth)
}

@Composable
internal fun MbCalendarPanel(
    month: YearMonth,
    onMonthChange: (YearMonth) -> Unit,
    selected: LocalDate?,
    rangeEnd: LocalDate?,
    today: LocalDate,
    firstDayOfWeek: DayOfWeek,
    weekendDays: Set<DayOfWeek>,
    monthStyle: MbMonthStyle,
    showHijri: Boolean,
    onPickDay: (LocalDate) -> Unit,
    modifier: Modifier = Modifier,
    minDate: LocalDate? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val panelShape = RoundedCornerShape(LocalMbSpacing.current.radiusPanel)
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val setting = monthStyle.setting()
    val dayHeaders: Map<DayOfWeek, String> = remember(language) {
        if (language == "ar") DAY_SHORT_AR
        else DayOfWeek.entries.associateWith { it.getDisplayName(TextStyle.SHORT, Locale.forLanguageTag(language)) }
    }

    val orderedDays = remember(firstDayOfWeek) {
        (0..6).map { offset ->
            DayOfWeek.of(((firstDayOfWeek.value - 1 + offset) % 7) + 1)
        }
    }
    val firstOfMonth = month.atDay(1)
    val leadingBlanks = (firstOfMonth.dayOfWeek.value - firstDayOfWeek.value + 7) % 7
    val totalDays = month.lengthOfMonth()
    var choosing by remember { mutableStateOf(false) }
    val cells: List<LocalDate?> = List(leadingBlanks) { null } + (1..totalDays).map { month.atDay(it) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(panelShape)
            .background(colors.raised)
            .border(space.hair, colors.line, panelShape)
            .padding(space.s3),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            MbIconButton(
                icon = R.drawable.ic_chevron_left,
                contentDescription = stringResource(R.string.date_prev_month),
                onClick = { onMonthChange(month.minusMonths(1)) },
            )
            val shown = formatMonthYear(month, language, setting, digits)
            val choose = stringResource(R.string.date_choose_month)
            Row(
                Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = 48.dp)
                    .clip(RoundedCornerShape(space.radiusControl))
                    .clickable(role = Role.Button) { choosing = !choosing }
                    .semantics { contentDescription = "$choose: $shown" },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(space.s1, Alignment.CenterHorizontally),
            ) {
                BasicText(shown, style = type.bodyStrong.copy(color = colors.fg))
                Icon(
                    painterResource(R.drawable.ic_chevron_down), contentDescription = null, tint = colors.fg2,
                    modifier = Modifier.size(MbTokens.Size.iconMd).rotate(if (choosing) 180f else 0f),
                )
            }
            MbIconButton(
                icon = R.drawable.ic_chevron_right,
                contentDescription = stringResource(R.string.date_next_month),
                onClick = { onMonthChange(month.plusMonths(1)) },
            )
        }
        if (choosing) {
            YearAndMonth(month, today, setting, { onMonthChange(month.withYear(it)) }) {
                onMonthChange(month.withMonth(it))
                choosing = false
            }
            return@Column
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            orderedDays.forEach { dow ->
                BasicText(
                    text = dayHeaders[dow] ?: "",
                    style = type.caption.copy(color = colors.fg2, textAlign = TextAlign.Center),
                    modifier = Modifier.weight(1f),
                )
            }
        }
        cells.chunked(7).forEach { week ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                for (i in 0 until 7) {
                    val day = week.getOrNull(i)
                    if (day == null) {
                        Box(Modifier.weight(1f).defaultMinSize(minHeight = 48.dp))
                    } else {
                        val isSelected = day == selected || day == rangeEnd
                        val inRange = selected != null && rangeEnd != null &&
                            day.isAfter(selected) && day.isBefore(rangeEnd)
                        val isToday = day == today
                        val isWeekend = day.dayOfWeek in weekendDays
                        val cellShape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

                        val cellBg = when {
                            isSelected -> colors.main
                            inRange -> colors.mainTint
                            isWeekend -> colors.surface
                            else -> Color.Transparent
                        }
                        val open = minDate == null || !day.isBefore(minDate)
                        val dayFg = when {
                            !open -> colors.stone
                            isSelected -> colors.onMain
                            isWeekend -> colors.fg2
                            else -> colors.fg
                        }
                        val cellBorder = if (isToday && !isSelected) colors.main else Color.Transparent

                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .defaultMinSize(minHeight = 48.dp)
                                .clip(cellShape)
                                .background(cellBg)
                                .then(
                                    if (cellBorder != Color.Transparent) {
                                        Modifier.border(2.dp, cellBorder, cellShape)
                                    } else {
                                        Modifier
                                    },
                                )
                                .clickable(enabled = open, role = Role.Button) { onPickDay(day) }
                                .semantics {
                                    this.selected = isSelected
                                    contentDescription = formatFullDate(day, language, setting, digits)
                                },
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            BasicText(
                                text = digits.format(day.dayOfMonth),
                                style = type.small.copy(
                                    color = dayFg,
                                    fontFeatureSettings = "tnum",
                                ),
                            )
                            // The Hijri day beside a Gregorian one is an Arabic-calendar convention only.
                            if (showHijri && language == "ar") {
                                BasicText(
                                    text = digits.format(hijriDayOfMonth(day)),
                                    style = type.caption.copy(
                                        color = if (isSelected) colors.onMain else colors.fg2,
                                        fontFeatureSettings = "tnum",
                                    ),
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}
