package com.manbitna.app.ui.components

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 015 FR-033: the week table places overlapping lessons side by side, never hides or stacks them. */
class WeekTableLayoutTest {
    private fun lesson(id: String, start: String, end: String, day: Int = 0) =
        MbLesson(id, day, minutesOf(start)!!, minutesOf(end)!!, group = id, timeLabel = "$start–$end")

    @Test
    fun clockTextBecomesMinutesAndNonTimesAreRefused() {
        assertEquals(510, minutesOf("08:30"))
        assertEquals(0, minutesOf("00:00"))
        assertEquals(24 * 60, minutesOf("24:00"))
        assertNull(minutesOf("8"))
        assertNull(minutesOf("08:75"))
        assertNull(minutesOf("noon"))
    }

    @Test
    fun lessonsThatDoNotOverlapShareOneLane() {
        val placed = placeLessons(listOf(lesson("a", "08:00", "09:00"), lesson("b", "09:00", "10:00")), minMinutes = 30)

        assertEquals(listOf(0, 0), placed.map { it.lane })
        assertEquals(listOf(1, 1), placed.map { it.lanes })
        assertEquals("two clusters, since nothing overlaps", listOf(0, 1), placed.map { it.cluster })
    }

    @Test
    fun simultaneousLessonsSitNextToEachOtherAndEachKeepsItsOwnCell() {
        val placed = placeLessons(listOf(lesson("a", "08:00", "09:00"), lesson("b", "08:00", "09:00")), minMinutes = 30)

        assertEquals(setOf(0, 1), placed.map { it.lane }.toSet())
        assertEquals(listOf(2, 2), placed.map { it.lanes })
        assertEquals("one cluster", 1, placed.map { it.cluster }.toSet().size)
    }

    @Test
    fun aChainOfOverlapsIsOneClusterThatNeedsAsManyLanesAsItsBusiestMoment() {
        // a overlaps b, b overlaps c, a and c do not overlap: c reuses a's lane.
        val placed = placeLessons(
            listOf(lesson("a", "08:00", "09:00"), lesson("b", "08:30", "09:30"), lesson("c", "09:00", "10:00")),
            minMinutes = 30,
        )
        val byId = placed.associateBy { it.lesson.id }

        assertEquals(1, placed.map { it.cluster }.toSet().size)
        assertEquals(2, byId.getValue("a").lanes)
        assertEquals(byId.getValue("a").lane, byId.getValue("c").lane)
        assertTrue(byId.getValue("b").lane != byId.getValue("a").lane)
    }

    @Test
    fun aShortLessonIsDrawnLongEnoughToTapAndPushesWhatItNowOverlaps() {
        // 08:00–08:10 is drawn to 08:45 (a 45-minute target), so the 08:30 lesson goes to the next lane.
        val placed = placeLessons(listOf(lesson("short", "08:00", "08:10"), lesson("next", "08:30", "09:30")), minMinutes = 45)
        val short = placed.first { it.lesson.id == "short" }

        assertEquals(minutesOf("08:45"), short.visualEnd)
        assertEquals(2, short.lanes)
        assertTrue(placed.first { it.lesson.id == "next" }.lane != short.lane)
    }

    @Test
    fun theAxisCoversWholeHoursFromTheEarliestStartToTheLatestVisualEnd() {
        val placed = placeLessons(listOf(lesson("a", "08:30", "09:15"), lesson("b", "13:00", "14:10")), minMinutes = 30)

        assertEquals(8..15, axisHours(placed))
        assertEquals("an empty day still has an axis", 8..9, axisHours(emptyList()))
    }

    @Test
    fun aClusterListsItsLessonsForTheOverflowCell() {
        val placed = placeLessons(listOf(lesson("a", "08:00", "09:00"), lesson("b", "08:00", "09:00"), lesson("c", "11:00", "12:00")), minMinutes = 30)
        val cluster = placed.first { it.lesson.id == "a" }.cluster

        assertEquals(setOf("a", "b"), clusterOf(placed, cluster).map { it.id }.toSet())
    }
}
