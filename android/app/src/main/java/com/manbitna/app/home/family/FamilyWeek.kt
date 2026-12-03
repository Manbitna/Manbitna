package com.manbitna.app.home.family

import com.manbitna.app.api.FamilyEntryDto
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

/** The day's first session, where the child arrived (FR-023 "arrival session and time"). */
fun arrivalEntry(entries: List<FamilyEntryDto>): FamilyEntryDto? = entries.minByOrNull { it.startTime ?: "99:99" }
