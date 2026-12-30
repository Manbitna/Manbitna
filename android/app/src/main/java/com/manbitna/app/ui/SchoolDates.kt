package com.manbitna.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalConfiguration
import com.manbitna.app.ui.components.arabicMonthName
import com.manbitna.app.ui.components.monthStyleOf
import java.time.LocalDate
import java.time.LocalTime
import java.time.Month
import java.time.OffsetDateTime
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Locale

/** The languages the app ships (ar is the default); anything else reads as Arabic. */
private val SHIPPED_LANGUAGES = setOf("ar", "fr", "en")

/**
 * The language the strings on screen are in. Resources follow the same locale, so a date built
 * from this and a `stringResource` beside it always agree (FR-037).
 */
@Composable
fun uiLanguage(): String {
    val tag = LocalConfiguration.current.locales.takeIf { !it.isEmpty }?.get(0)?.language
    return tag?.takeIf { it in SHIPPED_LANGUAGES } ?: "ar"
}

private fun localeOf(language: String): Locale = Locale.forLanguageTag(language)

/** Weekday name in the app language ("الخميس", "jeudi", "Thursday"). */
fun weekdayName(date: LocalDate, language: String): String =
    date.dayOfWeek.getDisplayName(TextStyle.FULL, localeOf(language))

/** Month name in the app language; Arabic follows the school's month-name style. */
fun monthName(month: Int, language: String, monthNames: String?): String =
    if (language == "ar") arabicMonthName(month, monthStyleOf(monthNames))
    else Month.of(month).getDisplayName(TextStyle.FULL_STANDALONE, localeOf(language))

/** "الخميس 3 ديسمبر" with the school's Arabic month names; "jeudi 3 décembre" otherwise. */
fun formatDayDate(date: LocalDate, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String =
    "${weekdayName(date, language)} ${digits.format(date.dayOfMonth)} ${monthName(date.monthValue, language, monthNames)}"

/** "3 ديسمبر" / "3 décembre". */
fun formatShortDate(date: LocalDate, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String =
    "${digits.format(date.dayOfMonth)} ${monthName(date.monthValue, language, monthNames)}"

/** "الخميس 3 ديسمبر 2026": the date a person picked, never ISO syntax. */
fun formatFullDate(date: LocalDate, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String =
    "${formatDayDate(date, language, monthNames, digits)} ${digits.format(date.year)}"

/** "ديسمبر 2026" for a calendar header. */
fun formatMonthYear(month: YearMonth, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String =
    "${monthName(month.monthValue, language, monthNames)} ${digits.format(month.year)}"

/** "3 ديسمبر 2026": a record date (birth, since, period), always with its year (009 FR-036). */
fun formatRecordDate(date: LocalDate, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String =
    "${formatShortDate(date, language, monthNames, digits)} ${digits.format(date.year)}"

/** "الخميس 3 ديسمبر": the day of a session, with the year when it is not the one of [today] (009 FR-036). */
fun formatSessionDay(
    date: LocalDate, language: String, monthNames: String?, digits: MbDigits = MbDigits(), today: LocalDate = LocalDate.now(),
): String =
    if (date.year == today.year) formatDayDate(date, language, monthNames, digits) else formatFullDate(date, language, monthNames, digits)

/**
 * A server timestamp (RFC 3339) as the school's local date and time, for example
 * "الخميس 3 ديسمبر 14:30", never `2026-12-03T13:30:00Z`; another year is named. The original text is
 * returned only when it cannot be read, so nothing is hidden.
 */
fun formatMoment(
    timestamp: String, zone: String, language: String, monthNames: String?, digits: MbDigits = MbDigits(), today: LocalDate? = null,
): String {
    val moment = runCatching { OffsetDateTime.parse(timestamp).atZoneSameInstant(ZoneId.of(zone)) }.getOrNull()
        ?: return timestamp
    val time = LocalTime.of(moment.hour, moment.minute).toString()
    val day = formatSessionDay(moment.toLocalDate(), language, monthNames, digits, today ?: LocalDate.now(moment.zone))
    return "$day ${isolate(digits.format(time))}"
}

/**
 * "08:00–09:00", start first in either direction and either digit style: Arabic-Indic digits need the
 * left-to-right marks round the dash as well as the isolate (009 FR-037).
 */
fun timeRange(start: String, end: String, digits: MbDigits = MbDigits()): String =
    "\u2066${digits.format(start.take(5))}\u200E–\u200E${digits.format(end.take(5))}\u2069"

/** Bidi-isolates times, IDs and numbers inside text in either direction (contracts/ui-screens.md rule 4). */
fun isolate(text: String): String = "\u2068$text\u2069"

/** The school's `month_names` and time zone. Provided once, beside the digits, by `MbTheme`. */
@Immutable
data class MbDateSettings(val monthNames: String? = null, val zone: String? = null) {
    /** The school's zone; the phone's while no school is open. */
    val zoneId: ZoneId get() = zone?.let { runCatching { ZoneId.of(it) }.getOrNull() } ?: ZoneId.systemDefault()
}

val LocalMbDateSettings = staticCompositionLocalOf { MbDateSettings() }

/** The functions above with the school's settings filled in, for ISO text from the API. Unreadable text stays as it came. */
class SchoolDates(val language: String, val settings: MbDateSettings, val digits: MbDigits) {
    private fun read(iso: String, write: (LocalDate) -> String) = runCatching { write(LocalDate.parse(iso)) }.getOrDefault(iso)

    fun date(iso: String): String = read(iso) { formatRecordDate(it, language, settings.monthNames, digits) }

    fun day(iso: String): String =
        read(iso) { formatSessionDay(it, language, settings.monthNames, digits, LocalDate.now(settings.zoneId)) }

    fun moment(timestamp: String): String = formatMoment(timestamp, settings.zoneId.id, language, settings.monthNames, digits)
}

@Composable
fun schoolDates(): SchoolDates = SchoolDates(uiLanguage(), LocalMbDateSettings.current, LocalMbDigits.current)
