package com.manbitna.app.ui

import org.junit.Assert.assertEquals
import org.junit.Test

class SchoolMoneyTest {
    @Test fun groupsThousandsAndKeepsTwoDecimals() {
        assertEquals("1 234.50 DZD", formatMoney(123_450, "DZD", "DZD", MbDigits()))
    }

    @Test fun usesArabicIndicDigitsAndSeparator() {
        assertEquals("٥ ٠٠٠٫٠٠ د.ج", formatMoney(500_000, "DZD", "د.ج", MbDigits(arabicIndic = true)))
    }

    @Test fun threeDecimalCurrenciesAndNegatives() {
        assertEquals("-0.005 TND", formatMoney(-5, "TND", "TND", MbDigits()))
    }
}
