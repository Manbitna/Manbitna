package com.manbitna.app.redesign

import com.manbitna.app.R
import com.manbitna.app.api.FamilyEntryDto
import com.manbitna.app.api.RosterEntryDto
import com.manbitna.app.attendance.registerCounts
import com.manbitna.app.attendance.registerOrder
import com.manbitna.app.context.roleTitleRes
import com.manbitna.app.home.family.dayMark
import com.manbitna.app.home.family.schoolWeek
import com.manbitna.app.home.family.weekStart
import com.manbitna.app.ui.components.MbAttendanceMark
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.DayOfWeek
import java.time.LocalDate

/** Register order and counts (012 FR-028), role titles (FR-019) and the family week (FR-023). Fictional data. */
class RedesignLogicTest {

    private fun pupil(id: String) = RosterEntryDto(studentId = id, name = id)

    @Test
    fun registerListsUnmarkedThenAbsentLateExcusedPresentKeepingRosterOrder() {
        val roster = listOf("a", "b", "c", "d", "e", "f", "g").map(::pupil)
        val marks = mapOf("a" to "present", "b" to null, "c" to "late", "d" to "absent", "e" to null, "f" to "excused", "g" to "absent")
        assertEquals(listOf("b", "e", "d", "g", "c", "f", "a"), registerOrder(roster, marks).map { it.studentId })
    }

    @Test
    fun registerCountsEveryState() {
        val roster = listOf("a", "b", "c", "d").map(::pupil)
        val counts = registerCounts(roster, mapOf("a" to "present", "b" to "absent", "c" to "present"))
        assertEquals(2, counts.present)
        assertEquals(1, counts.absent)
        assertEquals(1, counts.unmarked)
        assertEquals(3, counts.marked)
        assertEquals(4, counts.total)
    }

    @Test
    fun roleTitlesAgreeWithTheFormOfAddressAndDefaultToMasculine() {
        assertEquals(R.string.role_director_gendered_female, roleTitleRes("director", "f"))
        assertEquals(R.string.role_guardian_gendered_male, roleTitleRes("guardian", null))
        assertEquals(R.string.role_finance_officer_gendered_male, roleTitleRes("finance_officer", "m"))
        assertEquals(R.string.role_operator, roleTitleRes("operator", "f"))
    }

    @Test
    fun weekStartsAfterTheLongestWeekend() {
        assertEquals(7, weekStart(listOf(5, 6))) // Friday-Saturday weekend: Sunday
        assertEquals(1, weekStart(listOf(6, 7))) // Saturday-Sunday weekend: Monday
        assertEquals(1, weekStart(emptyList())) // no weekend: Monday
    }

    @Test
    fun schoolWeekHoldsTheTeachingDaysAroundToday() {
        val thursday = LocalDate.parse("2026-12-03")
        val week = schoolWeek(thursday, listOf(5, 6))
        assertEquals(LocalDate.parse("2026-11-29"), week.first())
        assertEquals(listOf(DayOfWeek.SUNDAY, DayOfWeek.MONDAY, DayOfWeek.TUESDAY, DayOfWeek.WEDNESDAY, DayOfWeek.THURSDAY), week.map { it.dayOfWeek })
        assertEquals(5, schoolWeek(thursday, listOf(6, 7)).size)
        assertEquals(7, schoolWeek(thursday, emptyList()).size)
    }

    @Test
    fun dayMarkShowsTheWorstReleasedMarkAndNothingWhenUnreleased() {
        fun entry(mark: String) = FamilyEntryDto("2026-12-03", "session", "الأولى أ", "08:00", "09:00", mark, corrected = false)
        assertEquals(MbAttendanceMark.Absent, dayMark(listOf(entry("present"), entry("absent"), entry("late"))))
        assertEquals(MbAttendanceMark.Late, dayMark(listOf(entry("present"), entry("late"))))
        assertEquals(MbAttendanceMark.Present, dayMark(listOf(entry("present"))))
        assertNull(dayMark(emptyList()))
    }
}
