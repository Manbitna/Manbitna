package com.manbitna.app.ui

import androidx.compose.runtime.Composable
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

/**
 * A server timestamp (RFC 3339) as the school's local date and time, for example
 * "الخميس 3 ديسمبر 14:30", never `2026-12-03T13:30:00Z`. The original text is returned only
 * when it cannot be read, so nothing is hidden.
 */
fun formatMoment(timestamp: String, zone: String, language: String, monthNames: String?, digits: MbDigits = MbDigits()): String {
    val moment = runCatching { OffsetDateTime.parse(timestamp).atZoneSameInstant(ZoneId.of(zone)) }.getOrNull()
        ?: return timestamp
    val time = LocalTime.of(moment.hour, moment.minute).toString()
    return "${formatDayDate(moment.toLocalDate(), language, monthNames, digits)} ${isolate(digits.format(time))}"
}

/** Bidi-isolates times, IDs and numbers inside text in either direction (contracts/ui-screens.md rule 4). */
fun isolate(text: String): String = "⁨$text⁩"
