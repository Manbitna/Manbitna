package com.manbitna.app.attendance

import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.ui.components.MbAttendanceMark
import com.manbitna.app.ui.components.MbMarkCounts

/** Display rank of a mark in the register: unmarked, absent, late, excused, present (012 FR-028). */
internal fun markRank(mark: String?): Int = when (mark) {
    null -> 0
    "absent" -> 1
    "late" -> 2
    "excused" -> 3
    "present" -> 4
    else -> 5
}

/** Roster in register order; the sort is stable, so the school's roster order holds within a state. */
fun registerOrder(roster: List<RosterEntryDto>, marks: Map<String, String?>): List<RosterEntryDto> =
    roster.sortedBy { markRank(marks[it.studentId]) }

/** Counts per state for the progress card. */
fun registerCounts(roster: List<RosterEntryDto>, marks: Map<String, String?>): MbMarkCounts =
    MbMarkCounts.of(roster.map { MbAttendanceMark.fromCode(marks[it.studentId]) })
