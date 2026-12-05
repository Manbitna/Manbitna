package com.manbitna.app.ui

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf

/**
 * The school's digit preference (`DisplaySettings.digit_system`: `arab` or `latn`), applied to
 * every figure the app composes itself (counts, times, dates). Figures that arrive inside a
 * server string keep what the server sent. Provided once, by `MbTheme(digitSystem = …)` (FR-037).
 */
@Immutable
data class MbDigits(val arabicIndic: Boolean = false) {
    /** A device-localized clock can already contain Arabic or Persian digits. */
    fun format(text: String): String {
        val zero = if (arabicIndic) '\u0660' else '0'
        return buildString(text.length) {
            for (ch in text) {
                val digit = ch.digitToIntOrNull()
                append(if (digit == null) ch else zero + digit)
            }
        }
    }

    fun format(number: Int): String = format(number.toString())

    companion object {
        /** `arab` is the only value that switches the digits; anything else keeps Western digits. */
        fun of(digitSystem: String?): MbDigits = MbDigits(arabicIndic = digitSystem == "arab")
    }
}

val LocalMbDigits = staticCompositionLocalOf { MbDigits() }
