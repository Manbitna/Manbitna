package com.manbitna.app.admin.support

import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId
import java.time.temporal.ChronoUnit

/** When a support grant starts and ends, as the instants the school's API takes. */
internal data class SupportWindow(val startsAt: Instant, val endsAt: Instant)

/** The first values of the creation form, as the school's wall clock reads them. */
internal data class SupportFormDefaults(val start: LocalDateTime, val end: LocalDateTime)

/**
 * The form opens on the current quarter hour of the school's clock and runs for two hours. The
 * times are chosen from quarter hours, so the first values are always among the choices. The
 * two hours are real time: across a change of the clocks the wall clock moves by more or less.
 */
internal fun defaultSupportWindow(now: Instant, zone: ZoneId): SupportFormDefaults {
    val local = LocalDateTime.ofInstant(now, zone)
    val start = local.truncatedTo(ChronoUnit.HOURS).plusMinutes((local.minute / 15 * 15).toLong())
    return SupportFormDefaults(start, start.atZone(zone).plusHours(2).toLocalDateTime())
}

/** Why a time of day on a date names no single moment on the school's clock. */
internal enum class ClockProblem {
    /** The clocks skip this time that day (they go forward): no moment has it. */
    Skipped,

    /** The clocks show this time twice that day (they go back): two moments have it. */
    Repeated,
}

/** What a date and a time of day mean on the school's clock. */
internal sealed interface ClockChoice {
    /** Exactly one moment. */
    data class At(val instant: Instant) : ClockChoice

    /** No moment, or two: the person has to choose another time. */
    data class Unclear(val problem: ClockProblem) : ClockChoice

    /** The date or the time has not been chosen. */
    data object Incomplete : ClockChoice
}

/**
 * Reads a date and a time of day on the school's clock without guessing. Java's `atZone` would
 * quietly move a skipped time forward and quietly take the first of two repeated times, which
 * would grant access for a window the person did not choose; here such a choice is reported so
 * the person can choose another time.
 */
internal fun clockChoice(date: LocalDate?, time: LocalTime?, zone: ZoneId): ClockChoice {
    if (date == null || time == null) return ClockChoice.Incomplete
    val local = LocalDateTime.of(date, time)
    val offsets = zone.rules.getValidOffsets(local)
    return when (offsets.size) {
        1 -> ClockChoice.At(local.toInstant(offsets.first()))
        0 -> ClockChoice.Unclear(ClockProblem.Skipped)
        else -> ClockChoice.Unclear(ClockProblem.Repeated)
    }
}

/**
 * The window the person chose: a date and a time of day for each end, read on the school's clock
 * and turned into instants. Null when something is missing, when a time is skipped or repeated
 * on its day ([clockChoice]), or when the end does not come after the start. The school's own
 * limit (seven days) and its other checks are not repeated here: it rechecks every grant and
 * explains a refusal in the person's language.
 */
internal fun supportWindow(
    startDate: LocalDate?,
    startTime: LocalTime?,
    endDate: LocalDate?,
    endTime: LocalTime?,
    zone: ZoneId,
): SupportWindow? {
    val start = clockChoice(startDate, startTime, zone) as? ClockChoice.At ?: return null
    val end = clockChoice(endDate, endTime, zone) as? ClockChoice.At ?: return null
    return SupportWindow(start.instant, end.instant).takeIf { end.instant.isAfter(start.instant) }
}
