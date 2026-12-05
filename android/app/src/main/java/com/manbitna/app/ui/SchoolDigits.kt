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
    /** Replaces ASCII digits with Arabic-Indic digits when the school prefers them. */
    fun format(text: String): String {
        if (!arabicIndic) return text
        return buildString(text.length) {
            for (ch in text) {
                if (ch in '0'..'9') append('\u0660' + (ch - '0')) else append(ch)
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
