package com.manbitna.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext

private val THREE_DECIMALS = setOf("BHD", "IQD", "JOD", "KWD", "LYD", "OMR", "TND")

/** Minor units of a currency, as the server counts them: three for the ISO three-decimal ones, else two. */
fun minorUnits(currency: String): Int = if (currency in THREE_DECIMALS) 3 else 2

/**
 * An amount of money as the web shows it (006 T009): the school's digits, thousands grouped by a narrow
 * no-break space, the decimal separator of the digits, then the symbol. The caller isolates it in a
 * right-to-left line with [isolate].
 */
fun formatMoney(minor: Long, currency: String, symbol: String, digits: MbDigits, units: Int = minorUnits(currency)): String {
    var scale = 1L
    repeat(units) { scale *= 10 }
    val abs = if (minor < 0) -minor else minor
    val whole = (abs / scale).toString().reversed().chunked(3).joinToString(" ").reversed()
    val sign = if (minor < 0) "-" else ""
    val fraction = (abs % scale).toString().padStart(units, '0')
    val number = "$sign$whole" + "${if (digits.arabicIndic) '٫' else '.'}$fraction"
    return digits.format("$number ") + symbol
}

/** The symbol the strings give a currency code (`currency_DZD`), else the code itself. */
@Composable
fun currencySymbol(currency: String): String {
    val context = LocalContext.current
    val id = context.resources.getIdentifier("currency_$currency", "string", context.packageName)
    return if (id != 0) context.getString(id) else currency
}

/** The school's decimals as its context says; null until provided, then the ISO default is used. */
val LocalMinorUnits = androidx.compose.runtime.compositionLocalOf<Int?> { null }

@Composable
fun schoolMinorUnits(currency: String): Int = LocalMinorUnits.current ?: minorUnits(currency)

@Composable
fun moneyText(minor: Long, currency: String): String =
    isolate(
        formatMoney(minor, currency, currencySymbol(currency), LocalMbDigits.current, schoolMinorUnits(currency))
            // Its own isolate keeps a minus at the left of its digits.
            .let { if (minor < 0) "\u2066" + it.replaceFirst("\u00A0", "\u2069\u00A0") else it },
    )
