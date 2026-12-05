package com.manbitna.app.home.family

import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionView
import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * 015 FR-004 and FR-040: the family home never reads a day without class as "not published" or as
 * absent, and the "call the school" action dials only a real number that the school published.
 */
class FamilyTodayLogicTest {
    private val mark = FamilyEntryDto("2026-12-06", "daily", "الأولى أ", mark = "present", corrected = false)
    private val lesson = SessionView("s-1", GroupRef("g-1", "الأولى أ"), "2026-12-06", "08:00", "09:00", "scheduled")
    private val cancelled = lesson.copy(id = "s-2", status = "cancelled")

    @Test
    fun aReleasedMarkWins() {
        assertEquals(TodayStatus.Marked, todayStatus(listOf(mark), listOf(lesson), unavailable = false))
        assertEquals("even when the sessions could not be read", TodayStatus.Marked, todayStatus(listOf(mark), null, unavailable = true))
    }

    @Test
    fun aClassWithoutAMarkIsNotPublishedAndNeverAbsentOrPresent() {
        assertEquals(TodayStatus.NotPublished, todayStatus(emptyList(), listOf(lesson), unavailable = false))
    }

    @Test
    fun aSchoolAnswerWithNoClassTodayIsNoClassNotMissingData() {
        assertEquals(TodayStatus.NoClass, todayStatus(emptyList(), emptyList(), unavailable = false))
        assertEquals("a cancelled class is no class", TodayStatus.NoClass, todayStatus(emptyList(), listOf(cancelled), unavailable = false))
    }

    @Test
    fun noAnswerIsLoadingOrUnavailableAndNeverNoClass() {
        assertEquals(TodayStatus.Loading, todayStatus(emptyList(), null, unavailable = false))
        assertEquals(TodayStatus.Unavailable, todayStatus(emptyList(), null, unavailable = true))
    }

    @Test
    fun theWeekStripKeepsAWeekendDayOnlyWhenSomethingHappensThatDay() {
        val weekend = listOf(5, 6) // Friday, Saturday
        val week = fullSchoolWeek(LocalDate.of(2026, 12, 6), weekend) // a Sunday: the week starts after the weekend
        val saturday = LocalDate.of(2026, 12, 12)

        assertEquals(7, week.size)
        assertEquals(LocalDate.of(2026, 12, 6), week.first())
        assertEquals(5, stripDays(week, weekend, active = emptySet()).size)
        assertEquals(6, stripDays(week, weekend, active = setOf(saturday)).size)
    }

    @Test
    fun theSchoolNumberIsDialledOnlyWhenItIsAPhoneNumber() {
        assertEquals("+213555123456", dialTarget(" +213 555 12 34 56 "))
        assertEquals("0555123456", dialTarget("٠٥٥٥ ١٢٣ ٤٥٦"))
        assertEquals("separators are dropped", "021123456", dialTarget("021-12.34.56"))
        assertNull(dialTarget(null))
        assertNull(dialTarget("  "))
        assertNull("too short to be a number", dialTarget("123"))
        assertNull("text is not a number", dialTarget("call us"))
    }
}
