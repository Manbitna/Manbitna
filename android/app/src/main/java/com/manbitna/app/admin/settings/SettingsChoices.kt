package com.manbitna.app.admin.settings

import com.manbitna.app.ui.MbDigits
import com.manbitna.app.ui.components.MbOption
import java.text.Collator
import java.time.Instant
import java.time.ZoneId
import java.time.format.TextStyle
import java.util.Currency
import java.util.Locale

/**
 * The time zones a school can choose, as IANA names. It is the school's own list, the one
 * `domain::settings::SUPPORTED_TIMEZONES` holds: the school refuses any other zone unless it is
 * the one already set, which [withCurrent] always keeps on offer.
 */
internal val OFFERED_TIME_ZONES = listOf(
    "Africa/Algiers", "Africa/Cairo", "Africa/Casablanca", "Africa/Khartoum", "Africa/Nouakchott",
    "Africa/Tripoli", "Africa/Tunis", "America/New_York", "America/Toronto", "Asia/Amman",
    "Asia/Baghdad", "Asia/Bahrain", "Asia/Beirut", "Asia/Damascus", "Asia/Dubai", "Asia/Gaza",
    "Asia/Kuwait", "Asia/Muscat", "Asia/Qatar", "Asia/Riyadh", "Europe/Berlin", "Europe/Brussels",
    "Europe/Istanbul", "Europe/London", "Europe/Madrid", "Europe/Paris", "Europe/Rome",
)

/** ISO 4217 currencies the platform knows. The school accepts any three capital letters, so none is held back. */
internal fun offeredCurrencies(): List<String> =
    Currency.getAvailableCurrencies().map { it.currencyCode }.filter { isCapitals(it, 3) }.distinct()

/** ISO 3166 regions the platform knows. The school accepts any two capital letters, so none is held back. */
internal fun offeredRegions(): List<String> =
    Locale.getISOCountries().filter { isCapitals(it, 2) }

private fun isCapitals(code: String, length: Int): Boolean = code.length == length && code.all { it in 'A'..'Z' }

/** The offered codes, and the school's current one when it is not among them: it is never taken away. */
internal fun withCurrent(offered: List<String>, current: String): List<String> =
    if (current.isBlank() || current in offered) offered else listOf(current) + offered

/** `UTC+01:00`, in the school's digits. */
internal fun utcOffsetLabel(zone: ZoneId, digits: MbDigits, at: Instant = Instant.now()): String {
    val offset = zone.rules.getOffset(at).id.let { if (it == "Z") "+00:00" else it }
    return digits.format("UTC$offset")
}

/**
 * A time zone as a person reads it: the IANA name with its offset (the name is what the school
 * stores and what the web page lists), and the zone's name in the app language underneath. Both
 * parts are isolated left to right so a mixed-direction line keeps its order.
 */
internal fun timeZoneOptions(
    current: String,
    language: String,
    digits: MbDigits,
    at: Instant = Instant.now(),
): List<MbOption> {
    val locale = Locale.forLanguageTag(language)
    return withCurrent(OFFERED_TIME_ZONES, current).mapNotNull { id ->
        val zone = runCatching { ZoneId.of(id) }.getOrNull() ?: return@mapNotNull null
        MbOption(
            id = id,
            label = "\u2066$id · ${utcOffsetLabel(zone, digits, at)}\u2069",
            detail = zone.getDisplayName(TextStyle.FULL, locale),
        )
    }
}

/** A currency as "Algerian Dinar (DZD)" in the app language, sorted by that name. */
internal fun currencyOptions(current: String, language: String): List<MbOption> {
    val locale = Locale.forLanguageTag(language)
    val options = withCurrent(offeredCurrencies(), current).map { code ->
        val name = runCatching { Currency.getInstance(code).getDisplayName(locale) }.getOrDefault(code)
        MbOption(id = code, label = "$name (\u2066$code\u2069)")
    }
    return sortedByName(options, locale)
}

/** A region as "Algeria (DZ)" in the app language, sorted by that name. */
internal fun regionOptions(current: String, language: String): List<MbOption> {
    val locale = Locale.forLanguageTag(language)
    val options = withCurrent(offeredRegions(), current).map { code ->
        val name = runCatching { Locale.Builder().setRegion(code).build().getDisplayCountry(locale) }.getOrDefault("").ifBlank { code }
        MbOption(id = code, label = "$name (\u2066$code\u2069)")
    }
    return sortedByName(options, locale)
}

private fun sortedByName(options: List<MbOption>, locale: Locale): List<MbOption> {
    val collator = Collator.getInstance(locale)
    return options.sortedWith(compareBy(collator) { it.label })
}
