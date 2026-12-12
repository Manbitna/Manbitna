package com.manbitna.app.home.family

import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.components.MbAttendanceMark
import java.time.LocalDate

/**
 * First teaching day of the week as an ISO weekday: the day after the school's longest weekend
 * block, Monday without a weekend (port of `domain::calendar::week_start`).
 */
fun weekStart(weekendDays: List<Int>): Int {
    val next = { d: Int -> if (d == 7) 1 else d + 1 }
    var best: Pair<Int, Int>? = null // (block length, day after the block)
    for (first in (1..7).filter { it in weekendDays }) {
        val previous = if (first == 1) 7 else first - 1
        if (previous in weekendDays) continue
        var len = 0
        var day = first
        while (day in weekendDays && len < 7) {
            len++
            day = next(day)
        }
        if (len == 7) break
        if (best == null || len > best.first) best = len to day
    }
    return best?.second ?: 1
}

/** [day], or the next school day when [day] is a weekly rest day: a week view opens on what is coming (022 FR-012). */
fun nextSchoolDay(day: LocalDate, weekendDays: List<Int>): LocalDate {
    var d = day
    repeat(7) { if (d.dayOfWeek.value in weekendDays) d = d.plusDays(1) }
    return d
}

/** The school days of the week that contains [today], in order (weekend days left out). */
fun schoolWeek(today: LocalDate, weekendDays: List<Int>): List<LocalDate> {
    val offset = (today.dayOfWeek.value - weekStart(weekendDays) + 7) % 7
    val first = today.minusDays(offset.toLong())
    return (0L until 7L).map { first.plusDays(it) }.filter { it.dayOfWeek.value !in weekendDays }
}

/**
 * One mark for a school day from its released entries: absent, then late, then excused, then
 * present. Null when nothing is released for that day, which means "not published", never absent.
 */
fun dayMark(entries: List<FamilyEntryDto>): MbAttendanceMark? {
    val marks = entries.mapNotNull { MbAttendanceMark.fromCode(it.mark) }
    return listOf(MbAttendanceMark.Absent, MbAttendanceMark.Late, MbAttendanceMark.Excused, MbAttendanceMark.Present)
        .firstOrNull { it in marks }
}

/** Released entries grouped by register date. */
fun entriesByDay(entries: List<FamilyEntryDto>): Map<LocalDate, List<FamilyEntryDto>> =
    entries.mapNotNull { e -> runCatching { LocalDate.parse(e.registerDate) }.getOrNull()?.let { it to e } }
        .groupBy({ it.first }, { it.second })

/** The released entry for the day's first session, where the child arrived (FR-023 "arrival session and time"). */
fun arrivalEntry(entries: List<FamilyEntryDto>): FamilyEntryDto? = entries.minByOrNull { it.startTime ?: "99:99" }

/** The seven days of the school week that contains [today], weekend days included, in the school's order. */
fun fullSchoolWeek(today: LocalDate, weekendDays: List<Int>): List<LocalDate> {
    val offset = (today.dayOfWeek.value - weekStart(weekendDays) + 7) % 7
    val first = today.minusDays(offset.toLong())
    return (0L until 7L).map { first.plusDays(it) }
}

/**
 * The days the home's week strip shows: every school day, plus a weekend day only when the child
 * has a class or a released mark that day (a weekend programme), so it is never silently left out.
 */
fun stripDays(week: List<LocalDate>, weekendDays: List<Int>, active: Set<LocalDate>): List<LocalDate> =
    week.filter { it.dayOfWeek.value !in weekendDays || it in active }

/** What "today" means for a child's attendance card (015 FR-004). */
enum class TodayStatus {
    /** Today's classes have not been read yet; nothing may be said about marks. */
    Loading,

    /** A released mark exists. */
    Marked,

    /** A class is scheduled today but no mark is released yet. Never read as absent or present. */
    NotPublished,

    /** No class is scheduled today: a closure, a rest day, a cancelled class. Nothing is missing. */
    NoClass,

    /** The day could not be read, and it cannot be said whether anything was scheduled. */
    Unavailable,
}

/**
 * Distinguishes a day without class from a class without a published mark. A released mark always
 * wins; a day known to have no non-cancelled class is [TodayStatus.NoClass] even when attendance
 * could not be read; otherwise a failed read is [TodayStatus.Unavailable], an unread day is
 * [TodayStatus.Loading], and a scheduled class with nothing released is [TodayStatus.NotPublished].
 */
fun todayStatus(todayEntries: List<FamilyEntryDto>, todaySessions: List<SessionView>?, unavailable: Boolean): TodayStatus = when {
    todayEntries.isNotEmpty() -> TodayStatus.Marked
    todaySessions != null && todaySessions.none { it.status != "cancelled" } -> TodayStatus.NoClass
    unavailable -> TodayStatus.Unavailable
    todaySessions == null -> TodayStatus.Loading
    else -> TodayStatus.NotPublished
}
