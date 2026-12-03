package com.manbitna.app.ui.theme

import com.manbitna.app.ui.components.MbMonthStyle
import com.manbitna.app.ui.components.formatMonthTitleAr
import com.manbitna.app.ui.components.normalizeArabicDigits
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.YearMonth

/** Unit tests for MbTheme appearance resolution and RTL input helpers (009 T071, D11, D12). */
class AppearanceTest {

    @Test
    fun systemAppearanceFollowsDevice() {
        assertTrue(resolveIsDark(MbAppearance.System, systemDark = true))
        assertFalse(resolveIsDark(MbAppearance.System, systemDark = false))
    }

    @Test
    fun lightOverrideStaysLightWhenDeviceIsDark() {
        assertFalse(resolveIsDark(MbAppearance.Light, systemDark = true))
        val colors = resolveColors("layl", MbAppearance.Light, systemDark = true)
        assertFalse(colors.isDark)
        // Neutrals come from the style (012), the main colour from the palette.
        assertEquals(MbStyle.Waha.neutralsLight.bg, colors.bg)
        assertEquals(MbTokens.palette("layl")!!.light.main, colors.main)
    }

    @Test
    fun darkOverrideAndLaylDarkTokensApply() {
        assertTrue(resolveIsDark(MbAppearance.Dark, systemDark = false))
        val colors = resolveColors("layl", MbAppearance.System, systemDark = true)
        assertTrue(colors.isDark)
        assertEquals(MbStyle.Waha.neutralsDark.bg, colors.bg)
        assertEquals(MbTokens.palette("layl")!!.dark.main, colors.main)
        assertEquals(MbTokens.palette("layl")!!.dark.onMain, colors.onMain)
    }

    @Test
    fun outsideSchoolResolvesToInkInBothModes() {
        val light = resolveColors(null, MbAppearance.Light, systemDark = false)
        assertEquals(MbTokens.inkPalette.light.main, light.main)
        assertEquals(MbTokens.inkPalette.light.onMain, light.onMain)

        val dark = resolveColors(null, MbAppearance.Dark, systemDark = true)
        assertEquals(MbTokens.inkPalette.dark.main, dark.main)
        assertEquals(MbTokens.inkPalette.dark.onMain, dark.onMain)
    }

    @Test
    fun appearanceApiRoundTripsAndDefaultsToSystem() {
        assertEquals(MbAppearance.System, MbAppearance.fromApi("system"))
        assertEquals(MbAppearance.Light, MbAppearance.fromApi("light"))
        assertEquals(MbAppearance.Dark, MbAppearance.fromApi("dark"))
        assertEquals(MbAppearance.System, MbAppearance.fromApi(null))
        assertEquals(MbAppearance.System, MbAppearance.fromApi("unknown"))
    }

    @Test
    fun arabicIndicDigitsConvertToAscii() {
        assertEquals("123456", normalizeArabicDigits("١٢٣٤٥٦"))
        assertEquals("09:30", normalizeArabicDigits("٠٩:٣٠"))
        assertEquals("7890", normalizeArabicDigits("۷۸۹۰"))
    }

    @Test
    fun monthTitleHonoursSchoolStyle() {
        val jan = YearMonth.of(2026, 1)
        assertEquals("جانفي 2026", formatMonthTitleAr(jan, MbMonthStyle.Maghreb))
        assertEquals("كانون الثاني 2026", formatMonthTitleAr(jan, MbMonthStyle.Mashreq))
        assertEquals("يناير 2026", formatMonthTitleAr(jan, MbMonthStyle.EgyptianGulf))
    }
}
