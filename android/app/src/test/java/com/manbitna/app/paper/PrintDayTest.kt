package com.manbitna.app.paper

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class PrintDayTest {
    @Test
    fun steps_whole_weeks_both_ways() {
        val today = LocalDate.parse("2027-01-01")
        assertEquals("2027-01-01", printDay(today, 0))
        assertEquals("2026-12-25", printDay(today, -1))
        assertEquals("2027-01-15", printDay(today, 2))
    }
}
