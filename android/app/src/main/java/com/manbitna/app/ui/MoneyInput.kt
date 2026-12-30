package com.manbitna.app.ui

/**
 * An amount typed by a person, in minor units, or null when it is not an amount (006: the same rule as
 * `domain::money::parse`). Accepts Arabic-Indic digits, spaces and group separators, and `.`, `,` or `٫` as
 * the decimal point with at most the currency's decimals.
 */
fun parseMoney(input: String, units: Int): Long? {
    val folded = buildString {
        for (c in input.trim()) {
            when {
                c in '٠'..'٩' -> append('0' + (c - '٠'))
                c in '۰'..'۹' -> append('0' + (c - '۰'))
                c == '٫' || c == ',' -> append('.')
                c == ' ' || c == ' ' || c == ' ' || c == '٬' -> Unit
                else -> append(c)
            }
        }
    }
    if (folded.isEmpty() || folded.count { it == '.' } > 1) return null
    val whole = folded.substringBefore('.')
    val frac = folded.substringAfter('.', "")
    if (whole.isEmpty() && frac.isEmpty() || !whole.all(Char::isDigit) || !frac.all(Char::isDigit) || frac.length > units) return null
    val digits = (whole + frac.padEnd(units, '0')).trimStart('0').ifEmpty { "0" }
    return digits.toLongOrNull()
}

/** A minor amount as a field's text ("1250.50"), which [parseMoney] reads back. */
fun moneyFieldText(minor: Long, units: Int): String = java.math.BigDecimal.valueOf(minor, units).toPlainString()
