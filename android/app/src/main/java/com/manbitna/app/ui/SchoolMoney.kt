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
fun formatMoney(minor: Long, currency: String, symbol: String, digits: MbDigits): String {
    val units = minorUnits(currency)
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

@Composable
fun moneyText(minor: Long, currency: String): String =
    isolate(formatMoney(minor, currency, currencySymbol(currency), LocalMbDigits.current))
