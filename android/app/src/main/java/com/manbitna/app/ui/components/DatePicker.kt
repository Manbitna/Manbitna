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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens
import java.time.DayOfWeek
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneOffset
import java.util.Date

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
    today: LocalDate = LocalDate.now(),
    firstDayOfWeek: DayOfWeek = DayOfWeek.SUNDAY,
    weekendDays: Set<DayOfWeek> = setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY),
    monthStyle: MbMonthStyle = MbMonthStyle.Maghreb,
    showHijri: Boolean = true,
    expandedInitially: Boolean = false,
    error: String? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    var expanded by remember { mutableStateOf(expandedInitially) }
    var visibleMonth by remember(value) { mutableStateOf(YearMonth.from(value ?: today)) }
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)

    val formatted = when {
        value == null -> "اختر تاريخًا"
        range && rangeEnd != null -> "${value} — ${rangeEnd}"
        else -> value.toString()
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(text = label, style = type.caption.copy(color = colors.fg))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = space.control)
                .clip(shape)
                .background(colors.bg)
                .border(if (!error.isNullOrEmpty()) 2.dp else space.hair, if (!error.isNullOrEmpty()) colors.absent else colors.stone, shape)
                .clickable(role = Role.Button) { expanded = !expanded }
                .semantics { contentDescription = "$label: $formatted" }
                .padding(horizontal = space.s3, vertical = space.s2),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            BasicText(
                text = formatted,
                style = type.body.copy(
                    color = if (value == null) colors.fg2 else colors.fg,
                    fontFeatureSettings = "tnum",
                ),
            )
            Icon(
                painter = painterResource(R.drawable.ic_calendar),
                contentDescription = null,
                tint = colors.fg2,
                modifier = Modifier.size(MbTokens.Size.iconMd),
            )
        }
        if (!error.isNullOrEmpty()) {
            MbFieldMessage(text = error, isError = true)
        }

        if (expanded) {
            MbCalendarPanel(
                month = visibleMonth,
                onMonthChange = { visibleMonth = it },
                selected = value,
                rangeEnd = rangeEnd,
                today = today,
                firstDayOfWeek = firstDayOfWeek,
                weekendDays = weekendDays,
                monthStyle = monthStyle,
                showHijri = showHijri,
                onPickDay = { picked ->
                    if (range && onRangeChange != null) {
                        if (value == null || rangeEnd != null || picked.isBefore(value)) {
                            onRangeChange(picked, null)
                        } else {
                            onRangeChange(value, picked)
                        }
                    } else {
                        onChange(picked)
                    }
                },
            )
        }
    }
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
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val panelShape = RoundedCornerShape(LocalMbSpacing.current.radiusPanel)

    val orderedDays = remember(firstDayOfWeek) {
        (0..6).map { offset ->
            DayOfWeek.of(((firstDayOfWeek.value - 1 + offset) % 7) + 1)
        }
    }
    val firstOfMonth = month.atDay(1)
    val leadingBlanks = (firstOfMonth.dayOfWeek.value - firstDayOfWeek.value + 7) % 7
    val totalDays = month.lengthOfMonth()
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
                contentDescription = "الشهر السابق",
                onClick = { onMonthChange(month.minusMonths(1)) },
            )
            BasicText(
                text = formatMonthTitleAr(month, monthStyle),
                style = type.bodyStrong.copy(color = colors.fg),
            )
            MbIconButton(
                icon = R.drawable.ic_chevron_right,
                contentDescription = "الشهر التالي",
                onClick = { onMonthChange(month.plusMonths(1)) },
            )
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            orderedDays.forEach { dow ->
                BasicText(
                    text = DAY_SHORT_AR[dow] ?: "",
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
                        val dayFg = when {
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
                                .clickable(role = Role.Button) { onPickDay(day) }
                                .semantics {
                                    this.selected = isSelected
                                    contentDescription = day.toString()
                                },
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            BasicText(
                                text = day.dayOfMonth.toString(),
                                style = type.small.copy(
                                    color = dayFg,
                                    fontFeatureSettings = "tnum",
                                ),
                            )
                            if (showHijri) {
                                BasicText(
                                    text = hijriDayOfMonth(day).toString(),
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
