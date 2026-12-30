package com.manbitna.app.ui

import java.time.LocalDate
import java.time.YearMonth
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 015 FR-037: dates and figures follow the school's digits and the app language, never ISO syntax. */
class SchoolDatesTest {
    private val thursday = LocalDate.of(2026, 12, 3)

    @Test
    fun onlyArabIsArabicIndicAndAnythingElseKeepsWesternDigits() {
        assertTrue(MbDigits.of("arab").arabicIndic)
        assertFalse(MbDigits.of("latn").arabicIndic)
        assertFalse(MbDigits.of(null).arabicIndic)
        assertEquals("٠١٢٣٤٥٦٧٨٩", MbDigits(arabicIndic = true).format("0123456789"))
        assertEquals("١٤:٣٠", MbDigits(arabicIndic = true).format("14:30"))
        assertEquals("14:30", MbDigits().format("14:30"))
        assertEquals("03:59", MbDigits.of("latn").format("٠٣:٥٩"))
        assertEquals("٠٣:٥٩", MbDigits.of("arab").format("۰۳:۵۹"))
    }

    @Test
    fun aPickedDateIsReadInTheAppLanguageWithTheSchoolsDigits() {
        val arabic = formatFullDate(thursday, "ar", "maghreb", MbDigits(arabicIndic = true))
        val french = formatFullDate(thursday, "fr", null, MbDigits())
        val english = formatFullDate(thursday, "en", null, MbDigits())

        assertTrue(arabic.contains("٣") && arabic.contains("٢٠٢٦"))
        assertEquals("jeudi 3 décembre 2026", french)
        assertEquals("Thursday 3 December 2026", english)
        assertFalse("never ISO syntax", listOf(arabic, french, english).any { it.contains("2026-12-03") })
    }

    @Test
    fun theMonthStyleOfTheSchoolDecidesTheArabicMonthName() {
        val january = LocalDate.of(2027, 1, 4)

        assertEquals("4 جانفي", formatShortDate(january, "ar", "maghreb"))
        assertEquals("4 كانون الثاني", formatShortDate(january, "ar", "mashreq"))
        assertEquals("4 يناير", formatShortDate(january, "ar", "egyptian"))
        assertEquals("an unknown style is the Maghreb one", "4 جانفي", formatShortDate(january, "ar", null))
        assertEquals("the style only applies to Arabic", "4 janvier", formatShortDate(january, "fr", "mashreq"))
    }

    @Test
    fun aServerTimestampBecomesTheSchoolsLocalDayAndTimeNeverRawText() {
        val moment = formatMoment("2026-12-03T13:30:00Z", "Africa/Algiers", "fr", null, MbDigits(), today = thursday)

        assertTrue(moment.startsWith("jeudi 3 décembre"))
        assertTrue("14:30 in Algiers", moment.contains("14:30"))
        assertFalse(moment.contains("T13:30"))
        assertEquals("unreadable text is returned as it came, nothing is hidden", "not a time", formatMoment("not a time", "Africa/Algiers", "fr", null))
    }

    @Test
    fun aCalendarHeaderUsesTheSameMonthNameAndDigits() {
        assertEquals("décembre 2026", formatMonthYear(YearMonth.of(2026, 12), "fr", null))
    }

    /** 009 FR-036: three written forms, by use. */
    @Test
    fun aRecordDateHasItsYearAndASessionDayNamesOnlyAnotherYear() {
        assertEquals("3 ديسمبر 2026", formatRecordDate(thursday, "ar", "maghreb"))
        assertEquals("3 كانون الأول 2026", formatRecordDate(thursday, "ar", "mashreq"))
        assertEquals("الخميس 3 ديسمبر", formatSessionDay(thursday, "ar", "maghreb", today = LocalDate.of(2026, 1, 1)))
        assertEquals("الخميس 3 ديسمبر 2026", formatSessionDay(thursday, "ar", "maghreb", today = LocalDate.of(2027, 1, 1)))
        assertEquals(
            "الخميس 3 ديسمبر 2026 \u206814:30\u2069",
            formatMoment("2026-12-03T13:30:00Z", "Africa/Algiers", "ar", "maghreb", today = LocalDate.of(2027, 1, 1)),
        )
        val dates = SchoolDates("ar", MbDateSettings("maghreb", "Africa/Algiers"), MbDigits())
        assertEquals("3 ديسمبر 2026", dates.date("2026-12-03"))
        assertEquals("not a date", dates.date("not a date"))
    }

    /** 009 FR-037: isolated left to right, with marks that hold for Arabic-Indic digits too. */
    @Test
    fun aTimeRangeReadsStartFirstInBothDigitStyles() {
        assertEquals("\u206608:00\u200E–\u200E09:00\u2069", timeRange("08:00:00", "09:00:00"))
        assertEquals("\u2066٠٨:٠٠\u200E–\u200E٠٩:٠٠\u2069", timeRange("08:00", "09:00", MbDigits(arabicIndic = true)))
    }
}
