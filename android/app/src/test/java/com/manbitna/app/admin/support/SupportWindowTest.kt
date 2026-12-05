package com.manbitna.app.admin.support

import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * 015 FR-041: a support window is chosen as dates and times of day on the school's clock, and
 * only then becomes the instants the school's API takes. The school keeps its own checks (the
 * seven-day limit, a window that has not already ended), so none of them is repeated here.
 */
class SupportWindowTest {
    private val algiers = ZoneId.of("Africa/Algiers") // UTC+1 all year
    private val day = LocalDate.of(2026, 12, 5)

    @Test
    fun theFormOpensOnTheCurrentQuarterHourOfTheSchoolsClockForTwoHours() {
        // 10:07:30 UTC is 11:07:30 in Algiers.
        val defaults = defaultSupportWindow(Instant.parse("2026-12-05T10:07:30Z"), algiers)

        assertEquals(LocalDateTime.of(2026, 12, 5, 11, 0), defaults.start)
        assertEquals(LocalDateTime.of(2026, 12, 5, 13, 0), defaults.end)
    }

    @Test
    fun everyQuarterHourBoundaryRoundsDownAndAfterMidnightTheEndIsTheNextDay() {
        val cases = mapOf(
            "2026-12-05T10:14:59Z" to LocalDateTime.of(2026, 12, 5, 11, 0),
            "2026-12-05T10:15:00Z" to LocalDateTime.of(2026, 12, 5, 11, 15),
            "2026-12-05T10:59:59Z" to LocalDateTime.of(2026, 12, 5, 11, 45),
            "2026-12-05T22:50:00Z" to LocalDateTime.of(2026, 12, 5, 23, 45),
        )
        for ((now, expected) in cases) {
            assertEquals(now, expected, defaultSupportWindow(Instant.parse(now), algiers).start)
        }

        val late = defaultSupportWindow(Instant.parse("2026-12-05T22:50:00Z"), algiers)
        assertEquals(LocalDateTime.of(2026, 12, 6, 1, 45), late.end)
    }

    @Test
    fun theFirstValuesAreAlwaysAmongTheQuarterHourChoices() {
        // Zones with half-hour and quarter-hour offsets too: the choices are quarters of the local hour.
        for (zone in listOf(algiers, ZoneId.of("Asia/Kathmandu"), ZoneId.of("America/New_York"))) {
            val defaults = defaultSupportWindow(Instant.parse("2026-07-01T12:34:56Z"), zone)

            assertEquals(0, defaults.start.minute % 15)
            assertEquals(0, defaults.start.second)
            assertEquals(0, defaults.end.minute % 15)
        }
    }

    @Test
    fun aWindowIsReadOnTheSchoolsClockAndSentAsInstants() {
        val window = supportWindow(day, LocalTime.of(11, 0), day, LocalTime.of(13, 15), algiers)!!

        // Algiers is one hour ahead of UTC.
        assertEquals(Instant.parse("2026-12-05T10:00:00Z"), window.startsAt)
        assertEquals(Instant.parse("2026-12-05T12:15:00Z"), window.endsAt)
        assertEquals("2026-12-05T10:00:00Z", window.startsAt.toString())
    }

    @Test
    fun theSameWallClockMeansADifferentInstantInAnotherZone() {
        val paris = ZoneId.of("Europe/Paris") // UTC+1 in winter, UTC+2 in summer
        val winter = supportWindow(LocalDate.of(2026, 12, 5), LocalTime.of(9, 0), LocalDate.of(2026, 12, 5), LocalTime.of(10, 0), paris)!!
        val summer = supportWindow(LocalDate.of(2026, 7, 5), LocalTime.of(9, 0), LocalDate.of(2026, 7, 5), LocalTime.of(10, 0), paris)!!

        assertEquals(Instant.parse("2026-12-05T08:00:00Z"), winter.startsAt)
        assertEquals(Instant.parse("2026-07-05T07:00:00Z"), summer.startsAt)
    }

    @Test
    fun aWindowCanRunOverSeveralDays() {
        val window = supportWindow(day, LocalTime.of(8, 0), day.plusDays(3), LocalTime.of(8, 0), algiers)!!

        assertEquals(3 * 24 * 3600L, window.endsAt.epochSecond - window.startsAt.epochSecond)
    }

    @Test
    fun anEndThatDoesNotComeAfterTheStartGivesNoWindow() {
        assertNull(supportWindow(day, LocalTime.of(11, 0), day, LocalTime.of(11, 0), algiers))
        assertNull(supportWindow(day, LocalTime.of(11, 0), day, LocalTime.of(9, 0), algiers))
        assertNull(supportWindow(day, LocalTime.of(11, 0), day.minusDays(1), LocalTime.of(13, 0), algiers))
    }

    @Test
    fun aMissingDateOrTimeGivesNoWindowInsteadOfAGuess() {
        assertNull(supportWindow(null, LocalTime.of(11, 0), day, LocalTime.of(13, 0), algiers))
        assertNull(supportWindow(day, null, day, LocalTime.of(13, 0), algiers))
        assertNull(supportWindow(day, LocalTime.of(11, 0), null, LocalTime.of(13, 0), algiers))
        assertNull(supportWindow(day, LocalTime.of(11, 0), day, null, algiers))
    }

    @Test
    fun theSevenDayLimitIsNotRepeatedHereTheSchoolChecksIt() {
        // Eight days is a window as far as this form goes; the school refuses it in the person's language.
        val window = supportWindow(day, LocalTime.of(8, 0), day.plusDays(8), LocalTime.of(8, 0), algiers)

        assertEquals(8 * 24 * 3600L, window!!.endsAt.epochSecond - window.startsAt.epochSecond)
    }

    // Paris: the clocks go forward on 2026-03-29 (02:00 becomes 03:00) and back on 2026-10-25 (03:00 becomes 02:00).
    private val paris = ZoneId.of("Europe/Paris")
    private val springForward = LocalDate.of(2026, 3, 29)
    private val fallBack = LocalDate.of(2026, 10, 25)

    @Test
    fun aTimeTheClocksSkipIsRefusedNotMovedForward() {
        // 02:30 does not exist in Paris that day; Java's atZone would quietly make it 03:30.
        assertEquals(ClockChoice.Unclear(ClockProblem.Skipped), clockChoice(springForward, LocalTime.of(2, 30), paris))
        assertEquals(ClockChoice.Unclear(ClockProblem.Skipped), clockChoice(springForward, LocalTime.of(2, 0), paris))
        assertEquals(ClockChoice.Unclear(ClockProblem.Skipped), clockChoice(springForward, LocalTime.of(2, 45), paris))

        assertNull(supportWindow(springForward, LocalTime.of(2, 30), springForward, LocalTime.of(5, 0), paris))
        assertNull(supportWindow(springForward, LocalTime.of(0, 0), springForward, LocalTime.of(2, 15), paris))
    }

    @Test
    fun aTimeTheClocksShowTwiceIsRefusedNotGuessed() {
        // 02:30 happens at 00:30Z (summer time) and again at 01:30Z (winter time); Java's atZone would quietly take the first.
        assertEquals(ClockChoice.Unclear(ClockProblem.Repeated), clockChoice(fallBack, LocalTime.of(2, 30), paris))
        assertEquals(ClockChoice.Unclear(ClockProblem.Repeated), clockChoice(fallBack, LocalTime.of(2, 0), paris))
        assertEquals(ClockChoice.Unclear(ClockProblem.Repeated), clockChoice(fallBack, LocalTime.of(2, 45), paris))

        assertNull(supportWindow(fallBack, LocalTime.of(2, 30), fallBack, LocalTime.of(5, 0), paris))
        assertNull(supportWindow(fallBack, LocalTime.of(0, 0), fallBack, LocalTime.of(2, 15), paris))
    }

    @Test
    fun theTimesAroundAClockChangeAreEachExactlyOneMoment() {
        // Spring: 01:45 is winter time (UTC+1); 03:00 is the first summer-time moment (UTC+2).
        assertEquals(ClockChoice.At(Instant.parse("2026-03-29T00:45:00Z")), clockChoice(springForward, LocalTime.of(1, 45), paris))
        assertEquals(ClockChoice.At(Instant.parse("2026-03-29T01:00:00Z")), clockChoice(springForward, LocalTime.of(3, 0), paris))
        // Autumn: 01:45 is summer time (UTC+2); 03:00 is winter time (UTC+1), after the repeated hour.
        assertEquals(ClockChoice.At(Instant.parse("2026-10-24T23:45:00Z")), clockChoice(fallBack, LocalTime.of(1, 45), paris))
        assertEquals(ClockChoice.At(Instant.parse("2026-10-25T02:00:00Z")), clockChoice(fallBack, LocalTime.of(3, 0), paris))
        // The same wall-clock times on the days either side are ordinary.
        assertEquals(ClockChoice.At(Instant.parse("2026-03-28T01:30:00Z")), clockChoice(springForward.minusDays(1), LocalTime.of(2, 30), paris))
        assertEquals(ClockChoice.At(Instant.parse("2026-10-26T01:30:00Z")), clockChoice(fallBack.plusDays(1), LocalTime.of(2, 30), paris))
    }

    @Test
    fun aWindowAcrossAClockChangeLastsTheRealTimeBetweenItsEnds() {
        // 01:00 to 04:00 on the night the clocks go forward is two hours, not three.
        val spring = supportWindow(springForward, LocalTime.of(1, 0), springForward, LocalTime.of(4, 0), paris)!!
        assertEquals(2 * 3600L, spring.endsAt.epochSecond - spring.startsAt.epochSecond)
        // 01:00 to 04:00 on the night the clocks go back is four hours, not three.
        val autumn = supportWindow(fallBack, LocalTime.of(1, 0), fallBack, LocalTime.of(4, 0), paris)!!
        assertEquals(4 * 3600L, autumn.endsAt.epochSecond - autumn.startsAt.epochSecond)
    }

    @Test
    fun aWholeDayThatContainsAClockChangeIsShorterOrLongerThanTwentyFourHours() {
        // 08:00 the day before the clocks go forward (winter time) to 08:00 the day they do (summer time).
        val window = supportWindow(springForward.minusDays(1), LocalTime.of(8, 0), springForward, LocalTime.of(8, 0), paris)!!

        assertEquals(Instant.parse("2026-03-28T07:00:00Z"), window.startsAt)
        assertEquals(Instant.parse("2026-03-29T06:00:00Z"), window.endsAt)
        assertEquals(23 * 3600L, window.endsAt.epochSecond - window.startsAt.epochSecond)
    }

    @Test
    fun aZoneWithoutClockChangesNeverHasSkippedOrRepeatedTimes() {
        for (date in listOf(springForward, fallBack)) {
            for (hour in 0..23) {
                assertEquals(
                    ClockChoice.At(date.atTime(hour, 30).atZone(algiers).toInstant()),
                    clockChoice(date, LocalTime.of(hour, 30), algiers),
                )
            }
        }
    }

    @Test
    fun aMissingDateOrTimeIsIncompleteNotAGuess() {
        assertEquals(ClockChoice.Incomplete, clockChoice(null, LocalTime.of(9, 0), paris))
        assertEquals(ClockChoice.Incomplete, clockChoice(springForward, null, paris))
    }

    @Test
    fun theFirstEndIsTwoRealHoursAfterTheStartEvenAcrossAClockChange() {
        // 00:30 on the night the clocks go forward: two hours later the wall clock reads 03:30, not the non-existent 02:30.
        val spring = defaultSupportWindow(Instant.parse("2026-03-28T23:30:00Z"), paris)
        assertEquals(LocalDateTime.of(2026, 3, 29, 0, 30), spring.start)
        assertEquals(LocalDateTime.of(2026, 3, 29, 3, 30), spring.end)
        val window = supportWindow(spring.start.toLocalDate(), spring.start.toLocalTime(), spring.end.toLocalDate(), spring.end.toLocalTime(), paris)!!
        assertEquals(2 * 3600L, window.endsAt.epochSecond - window.startsAt.epochSecond)
    }

    @Test
    fun aFirstValueThatTheClocksShowTwiceIsFlaggedNotChosenForThePerson() {
        // The form opens in the repeated hour: the first value is 02:30 on the night the clocks go back,
        // and it is reported as unclear (the person must choose another time) rather than read as one of the two.
        for (now in listOf("2026-10-25T00:40:00Z", "2026-10-25T01:40:00Z")) {
            val defaults = defaultSupportWindow(Instant.parse(now), paris)

            assertEquals(LocalDateTime.of(2026, 10, 25, 2, 30), defaults.start)
            assertEquals(
                ClockChoice.Unclear(ClockProblem.Repeated),
                clockChoice(defaults.start.toLocalDate(), defaults.start.toLocalTime(), paris),
            )
        }
        // Two hours after 00:30 on that night is the repeated 02:30 too: the end is flagged, not the start.
        val early = defaultSupportWindow(Instant.parse("2026-10-24T22:30:00Z"), paris)
        assertEquals(ClockChoice.At(Instant.parse("2026-10-24T22:30:00Z")), clockChoice(early.start.toLocalDate(), early.start.toLocalTime(), paris))
        assertEquals(ClockChoice.Unclear(ClockProblem.Repeated), clockChoice(early.end.toLocalDate(), early.end.toLocalTime(), paris))
    }
}
