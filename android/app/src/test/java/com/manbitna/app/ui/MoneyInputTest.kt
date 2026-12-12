package com.manbitna.app.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MoneyInputTest {
    @Test fun parsesWholeAndDecimalAmounts() {
        assertEquals(500_000L, parseMoney("5000", 2))
        assertEquals(123_450L, parseMoney("1 234,5", 2))
        assertEquals(123_450L, parseMoney("1234.50", 2))
    }

    @Test fun parsesArabicIndicDigitsAndSeparator() {
        assertEquals(123_450L, parseMoney("١٢٣٤٫٥", 2))
    }

    @Test fun refusesWhatIsNotAnAmount() {
        assertNull(parseMoney("", 2))
        assertNull(parseMoney("12.345", 2))
        assertNull(parseMoney("1.2.3", 2))
        assertNull(parseMoney("abc", 2))
        assertNull(parseMoney("-5", 2))
    }
}
