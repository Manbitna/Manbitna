package com.manbitna.app.inbox

import com.manbitna.api.inbox.generated.models.AgeBand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** 028 FR-034: student question ages are added one group at a time, in order and without overlap (005 FR-017). */
class AgeBandTest {
    private val existing = listOf(AgeBand(6, 10))

    @Test
    fun addsAGroupInOrderAndReadsArabicDigits() {
        assertEquals(listOf(AgeBand(3, 5), AgeBand(6, 10)), addAgeBand(existing, "٣", "5"))
        assertEquals(listOf(AgeBand(6, 10), AgeBand(11, 14)), addAgeBand(existing, "11", "14"))
    }

    @Test
    fun refusesAReversedEmptyOrOverlappingGroup() {
        assertNull(addAgeBand(existing, "12", "11"))
        assertNull(addAgeBand(existing, "", "11"))
        assertNull(addAgeBand(existing, "9", "12"))
    }
}
