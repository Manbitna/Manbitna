package com.manbitna.app.absence

import com.manbitna.app.ui.timeRange
import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.MbDateSettings
import com.manbitna.app.ui.SchoolDates
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** 015 FR-041: an absence keeps both its start and its end; an hours absence is never widened to a day. */
class AbsenceWindowTest {
    private val algiers = ZoneId.of("Africa/Algiers") // UTC+1 all year
    private val day = LocalDate.of(2026, 12, 6)

    @Test
    fun aWholeDayRunsFromTheStartOfItsFirstDayToTheStartOfTheDayAfterItsLast() {
        val window = absenceWindow(AbsenceSpan.AllDay, day, day.plusDays(1), null, null, algiers)!!

        assertEquals(Instant.parse("2026-12-05T23:00:00Z"), window.startsAt)
        assertEquals(Instant.parse("2026-12-07T23:00:00Z"), window.endsAt)
    }

    @Test
    fun anHoursAbsenceKeepsTheChosenStartAndEndInTheSchoolsZone() {
        val window = absenceWindow(AbsenceSpan.Hours, day, day, LocalTime.of(10, 0), LocalTime.of(12, 15), algiers)!!

        assertEquals(Instant.parse("2026-12-06T09:00:00Z"), window.startsAt)
        assertEquals(Instant.parse("2026-12-06T11:15:00Z"), window.endsAt)
    }

    @Test
    fun anEndThatDoesNotComeAfterTheStartIsRefused() {
        assertNull(absenceWindow(AbsenceSpan.Hours, day, day, LocalTime.of(12, 0), LocalTime.of(12, 0), algiers))
        assertNull(absenceWindow(AbsenceSpan.Hours, day, day, LocalTime.of(12, 0), LocalTime.of(9, 0), algiers))
        assertNull("the end day before the start day", absenceWindow(AbsenceSpan.AllDay, day, day.minusDays(1), null, null, algiers))
    }

    @Test
    fun aMissingDateOrTimeGivesNoWindowInsteadOfAGuess() {
        assertNull(absenceWindow(AbsenceSpan.AllDay, null, day, null, null, algiers))
        assertNull(absenceWindow(AbsenceSpan.Hours, day, day, null, LocalTime.of(12, 0), algiers))
        assertNull(absenceWindow(AbsenceSpan.Hours, day, day, LocalTime.of(9, 0), null, algiers))
    }

    /** 004 FR-043: a whole day by its day, several by the first and the last, anything else with its times. */
    @Test
    fun anAbsenceIsWrittenByItsDaysOrItsTimes() {
        val dates = SchoolDates("ar", MbDateSettings("maghreb", "Africa/Algiers"), MbDigits())
        val range = AbsenceRange(dates, "%1\$s · اليوم كله", "من %1\$s إلى %2\$s")
        val first = dates.day("2026-12-06")

        assertEquals("$first · اليوم كله", range.write("2026-12-05T23:00:00Z", "2026-12-06T23:00:00Z"))
        assertEquals("من $first إلى ${dates.day("2026-12-08")}", range.write("2026-12-05T23:00:00Z", "2026-12-08T23:00:00Z"))
        assertEquals("$first ${timeRange("10:00", "12:15", dates.digits)}", range.write("2026-12-06T09:00:00Z", "2026-12-06T11:15:00Z"))
        assertEquals("x · y", range.write("x", "y"))
    }
}
