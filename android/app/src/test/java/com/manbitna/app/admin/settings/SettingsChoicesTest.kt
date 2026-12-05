package com.manbitna.app.admin.settings

import com.manbitna.app.ui.MbDigits
import java.time.Instant
import java.util.Currency
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 015 FR-041: a school's time zone, currency and phone region are chosen, not typed. Time zones are
 * the list the school supports; currencies and regions are every ISO code, since the school refuses
 * none of them, and the value a school already has is always on offer.
 */
class SettingsChoicesTest {
    @Test
    fun theTimeZonesAreTheSchoolsSupportedListAndTheCurrentOneIsNeverTakenAway() {
        val digits = MbDigits()
        val offered = timeZoneOptions("Africa/Algiers", "en", digits).map { it.id }
        val withOld = timeZoneOptions("Pacific/Auckland", "en", digits).map { it.id }

        assertEquals(OFFERED_TIME_ZONES, offered)
        assertTrue("Africa/Algiers" in offered && "Europe/Paris" in offered)
        assertEquals("a zone set before stays on offer", "Pacific/Auckland", withOld.first())
        assertEquals(OFFERED_TIME_ZONES.size + 1, withOld.size)
    }

    @Test
    fun aZoneReadsAsItsNameWithItsOffsetInTheSchoolsDigitsAndTheZonesNameBelow() {
        val winter = Instant.parse("2026-01-15T12:00:00Z")
        val latin = timeZoneOptions("", "en", MbDigits(), winter).first { it.id == "Africa/Algiers" }
        val arabic = timeZoneOptions("", "ar", MbDigits(arabicIndic = true), winter).first { it.id == "Africa/Algiers" }

        assertTrue(latin.label.contains("Africa/Algiers") && latin.label.contains("UTC+01:00"))
        assertTrue("the offset uses the school's digits", arabic.label.contains("UTC+٠١:٠٠"))
        assertTrue("the zone's own name is the detail", !latin.detail.isNullOrBlank())
    }

    @Test
    fun everyIsoCurrencyTheSchoolAcceptsIsSelectable() {
        val codes = currencyOptions("DZD", "en").map { it.id }.toSet()

        assertEquals(Currency.getAvailableCurrencies().map { it.currencyCode }.filter { it.length == 3 && it.all { c -> c in 'A'..'Z' } }.toSet(), codes)
        assertTrue("DZD" in codes && "EUR" in codes && "JPY" in codes)
    }

    @Test
    fun everyIsoRegionTheSchoolAcceptsIsSelectable() {
        val codes = regionOptions("DZ", "en").map { it.id }.toSet()

        assertEquals(Locale.getISOCountries().filter { it.length == 2 }.toSet(), codes)
        assertTrue("DZ" in codes && "FR" in codes && "JP" in codes)
    }

    @Test
    fun aCurrencyOrRegionAlreadySetStaysEvenWhenThePlatformDoesNotKnowIt() {
        assertTrue("XYZ" in currencyOptions("XYZ", "en").map { it.id })
        assertTrue("ZZ" in regionOptions("ZZ", "en").map { it.id })
        assertFalse("a blank value adds no empty choice", "" in currencyOptions("", "en").map { it.id })
    }

    @Test
    fun namesAreInTheAppLanguageWithTheCodeIsolatedLeftToRight() {
        val dinar = currencyOptions("DZD", "ar").first { it.id == "DZD" }
        val algeria = regionOptions("DZ", "fr").first { it.id == "DZ" }

        assertTrue(dinar.label.contains("(\u2066DZD\u2069)"))
        assertTrue("the French name of the country", algeria.label.startsWith("Algérie"))
    }
}
