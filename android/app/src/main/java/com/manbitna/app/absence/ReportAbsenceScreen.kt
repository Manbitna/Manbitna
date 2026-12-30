package com.manbitna.app.absence

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.AbsenceDto
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.home.AskBeforeLeaving
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTimePicker
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.problemText
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import kotlinx.coroutines.launch
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Locale

/** How an absence is entered: whole days, or from one time to another (015 FR-041). */
internal enum class AbsenceSpan { AllDay, Hours }

/** The absence window as two instants, in the school's time zone (never the phone's). */
internal data class AbsenceWindow(val startsAt: Instant, val endsAt: Instant)

/**
 * Builds the window the server receives. A whole-day absence runs from the start of its first
 * day to the start of the day after its last; an hours absence keeps the chosen start and end
 * times, so a two-hour absence is never widened to a whole day. Null when the dates or times
 * cannot be read or the end does not come after the start.
 */
internal fun absenceWindow(
    span: AbsenceSpan,
    startDate: LocalDate?,
    endDate: LocalDate?,
    startTime: LocalTime?,
    endTime: LocalTime?,
    zone: ZoneId,
): AbsenceWindow? {
    if (startDate == null || endDate == null) return null
    val window = when (span) {
        AbsenceSpan.AllDay -> AbsenceWindow(
            startDate.atStartOfDay(zone).toInstant(),
            endDate.plusDays(1).atStartOfDay(zone).toInstant(),
        )
        AbsenceSpan.Hours -> {
            if (startTime == null || endTime == null) return null
            AbsenceWindow(
                LocalDateTime.of(startDate, startTime).atZone(zone).toInstant(),
                LocalDateTime.of(endDate, endTime).atZone(zone).toInstant(),
            )
        }
    }
    return window.takeIf { it.endsAt.isAfter(it.startsAt) }
}

/**
 * Teacher and on-behalf absence entry (feature 004 US1 T059, T060; 015 FR-041).
 *
 * Dates come from the localized date control and times from the time control, in the school's time zone,
 * which the screen names. Dates, times and the span survive rotation; the free-text reasons are
 * kept for the screen's life only, not in the OS bundle. A refusal is shown beside the action.
 */
@Composable
fun ReportAbsenceScreen(
    vm: ReportAbsenceViewModel,
    staffId: String? = null,
    onReported: (String) -> Unit,
    modifier: Modifier = Modifier,
    staffName: String? = null,
    schoolTimeZone: String? = null,
    weekendDays: List<Int> = emptyList(),
    monthNames: String? = null,
    /** 044: the day typed in Spotlight (ISO date), used as the first and last day until changed (FR-013). */
    initialDate: String? = null,
    /** The teacher's own report to change instead of a new one (004 FR-043). */
    editing: AbsenceDto? = null,
    /** The absence that already covers the period, when the school refuses a second one. */
    onOpenExisting: (String) -> Unit = {},
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val digits = LocalMbDigits.current
    val language = uiLanguage()
    val scope = rememberCoroutineScope()
    val zone = remember(schoolTimeZone) {
        schoolTimeZone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: ZoneId.systemDefault()
    }
    val today = remember(zone) { LocalDate.now(zone) }

    val before = remember(editing, zone) {
        editing?.let { a -> runCatching { OffsetDateTime.parse(a.startsAt).atZoneSameInstant(zone) to OffsetDateTime.parse(a.endsAt).atZoneSameInstant(zone) }.getOrNull() }
    }
    val wholeDays = before == null || before.first.toLocalTime() == LocalTime.MIDNIGHT && before.second.toLocalTime() == LocalTime.MIDNIGHT
    var spanName by rememberSaveable { mutableStateOf((if (wholeDays) AbsenceSpan.AllDay else AbsenceSpan.Hours).name) }
    val openingDay = initialDate?.takeIf { runCatching { LocalDate.parse(it) }.isSuccess } ?: today.toString()
    var startDay by rememberSaveable { mutableStateOf(before?.first?.toLocalDate()?.toString() ?: openingDay) }
    // A whole day is kept as midnight to the next midnight.
    var endDay by rememberSaveable { mutableStateOf(before?.second?.toLocalDate()?.minusDays(if (wholeDays) 1 else 0)?.toString() ?: openingDay) }
    var startClock by rememberSaveable { mutableStateOf(before?.first?.takeIf { !wholeDays }?.toLocalTime()?.toString() ?: "08:00") }
    var endClock by rememberSaveable { mutableStateOf(before?.second?.takeIf { !wholeDays }?.toLocalTime()?.toString() ?: "12:00") }
    var reasonDraft by rememberScreenDraft("absence-reason") { mutableStateOf(editing?.reason.orEmpty()) }
    var lateDraft by rememberScreenDraft("absence-late-reason") { mutableStateOf("") }
    AskBeforeLeaving { vm.created == null && (reasonDraft != editing?.reason.orEmpty() || lateDraft.isNotBlank()) }
    var tried by rememberSaveable { mutableStateOf(false) }

    val span = AbsenceSpan.entries.firstOrNull { it.name == spanName } ?: AbsenceSpan.AllDay
    val startDate = runCatching { LocalDate.parse(startDay) }.getOrNull()
    val endDate = runCatching { LocalDate.parse(endDay) }.getOrNull()
    val window = absenceWindow(
        span, startDate, endDate,
        runCatching { LocalTime.parse(startClock) }.getOrNull(),
        runCatching { LocalTime.parse(endClock) }.getOrNull(),
        zone,
    )
    val lateMissing = vm.lateReasonNeeded && lateDraft.trim().length < 3
    val orderError = if (tried && window == null) stringResource(R.string.android_absence_error_order) else null
    val problem = vm.problem
    val fieldErrors = problem?.errors.orEmpty()

    val weekend = remember(weekendDays) { weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet() }
    val pickerWeekend = weekend.ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
    val firstDay = DayOfWeek.SUNDAY

    Column(
        modifier = modifier
            .fillMaxWidth()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        if (!staffName.isNullOrBlank()) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                BasicText(stringResource(R.string.absence_field_teacher), style = type.body.copy(color = colors.fg2))
                BasicText(staffName, style = type.bodyStrong.copy(color = colors.fg))
            }
        }

        BasicText(stringResource(R.string.android_absence_span_label), style = type.caption.copy(color = colors.fg))
        MbSegmented(
            options = listOf(
                MbOption(AbsenceSpan.AllDay.name, stringResource(R.string.android_absence_all_day)),
                MbOption(AbsenceSpan.Hours.name, stringResource(R.string.android_absence_hours)),
            ),
            selectedId = span.name,
            onSelect = { spanName = it },
        )

        MbDatePicker(
            label = stringResource(R.string.android_absence_start_date),
            value = startDate,
            onChange = {
                startDay = it.toString()
                if (endDate == null || endDate.isBefore(it)) endDay = it.toString()
            },
            today = today,
            firstDayOfWeek = firstDay,
            weekendDays = pickerWeekend,
            monthStyle = monthStyleOf(monthNames),
            error = fieldErrors["starts_at"],
        )
        if (span == AbsenceSpan.Hours) {
            MbTimePicker(stringResource(R.string.android_absence_start_time), startClock, { startClock = it })
        }
        MbDatePicker(
            label = stringResource(R.string.android_absence_end_date),
            value = endDate,
            onChange = { endDay = it.toString() },
            today = today,
            firstDayOfWeek = firstDay,
            weekendDays = pickerWeekend,
            monthStyle = monthStyleOf(monthNames),
            error = fieldErrors["ends_at"] ?: orderError.takeIf { span == AbsenceSpan.AllDay },
        )
        if (span == AbsenceSpan.Hours) {
            MbTimePicker(stringResource(R.string.android_absence_end_time), endClock, { endClock = it }, error = orderError)
        }
        MbTextArea(
            value = reasonDraft,
            onValueChange = { reasonDraft = it },
            label = stringResource(R.string.absence_field_reason),
            help = stringResource(R.string.absence_reason_hint),
            error = fieldErrors["reason"],
        )
        if (vm.lateReasonNeeded) {
            MbTextArea(
                value = lateDraft,
                onValueChange = { lateDraft = it },
                label = stringResource(R.string.absence_field_late_reason),
                help = stringResource(R.string.absence_late_reason_hint),
                error = fieldErrors["late_reason"] ?: stringResource(R.string.android_absence_error_late_reason).takeIf { tried && lateMissing },
                required = true,
            )
        }

        // The outcome of the save sits right above the button that caused it.
        problem?.let {
            MbBanner(
                kind = MbBannerKind.Error, text = absenceProblemText(it),
                actionLabel = it.existingAbsenceId?.let { _ -> stringResource(R.string.action_open) },
                onAction = it.existingAbsenceId?.let { id -> { onOpenExisting(id) } },
            )
        }
        MbButton(
            text = stringResource(if (editing != null) R.string.absence_action_save else if (staffId != null) R.string.absence_record else R.string.absence_action_report),
            modifier = Modifier.fillMaxWidth(),
            loading = vm.submitting,
            onClick = {
                tried = true
                val ready = window
                if (ready == null || lateMissing) return@MbButton
                scope.launch {
                    if (vm.submit(staffId, ready.startsAt.toString(), ready.endsAt.toString(), reasonDraft, lateDraft, editing?.id)) {
                        vm.created?.id?.let(onReported)
                    }
                }
            },
        )
    }
}

/** The server's localized title when it sent one; a local, translated sentence otherwise. */
@Composable
private fun absenceProblemText(problem: ApiProblem): String =
    if (problem.code == "late_reason_required" && problem.title.isBlank()) stringResource(R.string.android_absence_error_late_reason)
    else if (problem.code == "validation_failed" && problem.title.isBlank()) stringResource(R.string.android_absence_error_order)
    else problemText(problem)

/** "Central European Time (UTC+01:00)" in the app language and the school's digits. */
internal fun zoneLabel(zone: ZoneId, language: String, arabicIndic: Boolean): String {
    val locale = Locale.forLanguageTag(language)
    val name = zone.getDisplayName(TextStyle.FULL, locale)
    val offset = zone.rules.getOffset(Instant.now()).id.let { if (it == "Z") "+00:00" else it }
    val shown = com.manbitna.app.ui.MbDigits(arabicIndic).format("UTC$offset")
    return "$name · \u2066$shown\u2069"
}
