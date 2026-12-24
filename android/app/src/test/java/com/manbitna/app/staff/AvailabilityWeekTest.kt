package com.manbitna.app.staff

import com.manbitna.app.api.AvailabilityWindow
import org.junit.Assert.assertEquals
import org.junit.Test

/** 048 FR-009–FR-012: the week's arithmetic. */
class AvailabilityWeekTest {
    @Test
    fun touchingAndOverlappingTimesOfADayMergeInWeekOrder() {
        val blocks = listOf(WeekBlock(1, 600, 660), WeekBlock(7, 480, 600), WeekBlock(7, 600, 720), WeekBlock(1, 630, 700))
        assertEquals(listOf(WeekBlock(7, 480, 720), WeekBlock(1, 600, 700)), mergeBlocks(blocks))
    }

    @Test
    fun timesKeepTheirMinutesAndStretchTheRange() {
        val blocks = weekBlocks(listOf(AvailabilityWindow(2, "06:15", "21:10")))
        assertEquals(listOf(AvailabilityWindow(2, "06:15", "21:10")), weekWindows(blocks))
        assertEquals(6 * 60..22 * 60, weekRange(blocks))
        assertEquals(7 * 60..20 * 60, weekRange(emptyList()))
    }

    @Test
    fun drawingSnapsAndAHeldPressIsAnHour() {
        val range = weekRange(emptyList())
        assertEquals(WeekBlock(3, 480, 540), drawnBlock(3, 495f, 500f, range))
        assertEquals(WeekBlock(3, 480, 720), drawnBlock(3, 495f, 724f, range))
        assertEquals(WeekBlock(3, 420, 480), drawnBlock(3, 495f, 100f, range))
        assertEquals(WeekBlock(3, 1170, 1200), drawnBlock(3, 1195f, 1195f, range))
    }

    @Test
    fun aResizedTimeIsAtLeastOneStep() {
        val block = WeekBlock(7, 480, 720)
        val range = weekRange(emptyList())
        assertEquals(WeekBlock(7, 690, 720), resizedBlock(block, true, 900f, range))
        assertEquals(WeekBlock(7, 480, 510), resizedBlock(block, false, 100f, range))
    }
}
