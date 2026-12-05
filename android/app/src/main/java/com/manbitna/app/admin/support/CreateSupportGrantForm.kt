package com.manbitna.app.admin.support

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.absence.QUARTER_HOURS
import com.manbitna.app.absence.zoneLabel
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.monthStyleOf
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.theme.MbTokens
import com.manbitna.app.ui.uiLanguage
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

/**
 * The form that lets a school allow one platform operator to read its records for a limited time
 * (001 FR-021; 015 FR-039, FR-041).
 *
 * The window is chosen on calendars and clocks in the school's own time zone, never typed as ISO
 * instants. The form is not closed by the request: while it is out, and after the school refuses
 * it, everything entered is still here, the school's sentence is shown beside the button and its
 * explanation of a field beside that field. The seven-day limit and every other check stay with
 * the school, which rechecks each grant; the form only states the limit.
 */
@Composable
internal fun CreateSupportGrantForm(
    zone: ZoneId,
    submitting: Boolean,
    failure: Throwable?,
    onCancel: () -> Unit,
    onSubmit: (operatorEmail: String, purpose: String, window: SupportWindow) -> Unit,
    modifier: Modifier = Modifier,
    monthNames: String? = null,
    weekendDays: List<Int> = emptyList(),
    now: Instant = Instant.now(),
) {
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val first = remember(now, zone) { defaultSupportWindow(now, zone) }
    val today = remember(now, zone) { LocalDate.ofInstant(now, zone) }
    var operatorEmail by rememberSaveable { mutableStateOf("") }
    var purpose by rememberSaveable { mutableStateOf("") }
    var startDay by rememberSaveable { mutableStateOf(first.start.toLocalDate().toString()) }
    var startClock by rememberSaveable { mutableStateOf(first.start.toLocalTime().toString()) }
    var endDay by rememberSaveable { mutableStateOf(first.end.toLocalDate().toString()) }
    var endClock by rememberSaveable { mutableStateOf(first.end.toLocalTime().toString()) }

    val startDate = runCatching { LocalDate.parse(startDay) }.getOrNull()
    val endDate = runCatching { LocalDate.parse(endDay) }.getOrNull()
    val startTime = runCatching { LocalTime.parse(startClock) }.getOrNull()
    val endTime = runCatching { LocalTime.parse(endClock) }.getOrNull()
    val startChoice = clockChoice(startDate, startTime, zone)
    val endChoice = clockChoice(endDate, endTime, zone)
    val window = supportWindow(startDate, startTime, endDate, endTime, zone)
    // A time the school's clocks skip or repeat that day names no single moment. It is never moved
    // or guessed: the person is asked to choose another time, and the form cannot be sent meanwhile.
    val unclearTime = stringResource(R.string.android_support_time_unclear)
    val orderError = stringResource(R.string.support_error_window)
    val timeOptions = remember(digits) { QUARTER_HOURS.map { MbOption(it.toString(), digits.format(it.toString())) } }
    val pickerWeekend = remember(weekendDays) {
        weekendDays.mapNotNull { runCatching { DayOfWeek.of(it) }.getOrNull() }.toSet()
            .ifEmpty { setOf(DayOfWeek.FRIDAY, DayOfWeek.SATURDAY) }
    }
    // The school's explanation of each field it refused, in the person's language.
    val refused = (failure as? ProblemException)?.problem?.errors.orEmpty()
    val operatorError = refused["operator_email"] ?: refused["operator"]

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .imePadding()
            .padding(MbTokens.Space.s4),
        verticalArrangement = Arrangement.spacedBy(MbTokens.Space.s3),
    ) {
        Text(
            stringResource(R.string.support_submit),
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            stringResource(R.string.support_max_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
            OutlinedTextField(
                value = operatorEmail,
                onValueChange = { operatorEmail = it },
                label = { Text(stringResource(R.string.support_operator_label)) },
                singleLine = true,
                isError = operatorError != null,
                supportingText = operatorError?.let { message -> { Text(message) } },
                modifier = Modifier.fillMaxWidth(),
            )
        }
        OutlinedTextField(
            value = purpose,
            onValueChange = { purpose = it },
            label = { Text(stringResource(R.string.support_purpose_label)) },
            isError = refused["purpose"] != null,
            supportingText = refused["purpose"]?.let { message -> { Text(message) } },
            modifier = Modifier.fillMaxWidth(),
        )

        MbDatePicker(
            label = stringResource(R.string.support_starts_label),
            value = startDate,
            onChange = {
                startDay = it.toString()
                if (endDate == null || endDate.isBefore(it)) endDay = it.toString()
            },
            today = today,
            weekendDays = pickerWeekend,
            monthStyle = monthStyleOf(monthNames),
            error = refused["starts_at"],
        )
        MbSelect(
            options = timeOptions,
            selectedId = startClock,
            onSelect = { startClock = it },
            label = stringResource(R.string.android_absence_start_time),
            error = unclearTime.takeIf { startChoice is ClockChoice.Unclear },
        )
        MbDatePicker(
            label = stringResource(R.string.support_ends_label),
            value = endDate,
            onChange = { endDay = it.toString() },
            today = today,
            weekendDays = pickerWeekend,
            monthStyle = monthStyleOf(monthNames),
            error = refused["ends_at"],
        )
        MbSelect(
            options = timeOptions,
            selectedId = endClock,
            onSelect = { endClock = it },
            label = stringResource(R.string.android_absence_end_time),
            error = when {
                endChoice is ClockChoice.Unclear -> unclearTime
                // Only the order is checked here, so a mistake is seen at once; the school checks the rest.
                window == null && startChoice is ClockChoice.At && endChoice is ClockChoice.At -> orderError
                else -> null
            },
        )
        Text(
            stringResource(R.string.android_absence_zone_note, zoneLabel(zone, language, digits.arabicIndic)),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        // The outcome of the request sits right above the button that made it.
        failure?.let { MbBanner(kind = MbBannerKind.Error, text = failureText(it)) }
        MbButton(
            text = stringResource(R.string.support_submit),
            size = MbButtonSize.Wide,
            loading = submitting,
            enabled = operatorEmail.isNotBlank() && purpose.trim().length >= 3 && window != null,
            onClick = { window?.let { onSubmit(operatorEmail.trim(), purpose.trim(), it) } },
        )
        MbButton(
            text = stringResource(R.string.action_cancel),
            size = MbButtonSize.Wide,
            variant = MbButtonVariant.Secondary,
            enabled = !submitting,
            onClick = onCancel,
        )
    }
}
