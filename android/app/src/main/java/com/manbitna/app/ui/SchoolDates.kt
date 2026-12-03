package com.manbitna.app.ui

import com.manbitna.app.ui.components.arabicMonthName
import com.manbitna.app.ui.components.monthStyleOf
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

/** Weekday name in the app language ("الخميس", "jeudi", "Thursday"). */
fun weekdayName(date: LocalDate, language: String): String =
    date.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.forLanguageTag(language))

/** "الخميس 3 ديسمبر" with the school's Arabic month names; "jeudi 3 décembre" otherwise. Western digits. */
fun formatDayDate(date: LocalDate, language: String, monthNames: String?): String =
    if (language == "ar") "${weekdayName(date, language)} ${date.dayOfMonth} ${arabicMonthName(date.monthValue, monthStyleOf(monthNames))}"
    else date.format(DateTimeFormatter.ofPattern("EEEE d MMMM", Locale.forLanguageTag(language)))

/** "3 ديسمبر" / "3 décembre". */
fun formatShortDate(date: LocalDate, language: String, monthNames: String?): String =
    if (language == "ar") "${date.dayOfMonth} ${arabicMonthName(date.monthValue, monthStyleOf(monthNames))}"
    else date.format(DateTimeFormatter.ofPattern("d MMMM", Locale.forLanguageTag(language)))

/** Bidi-isolates times, IDs and numbers inside text in either direction (contracts/ui-screens.md rule 4). */
fun isolate(text: String): String = "⁨$text⁩"
