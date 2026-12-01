package com.manbitna.app.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.api.PaletteColours
import com.manbitna.api.PaletteDto
import com.manbitna.app.R

val LocalMbPalette = staticCompositionLocalOf { MbTokens.inkPalette.light }
val LocalMbNeutrals = staticCompositionLocalOf { MbTokens.neutralsLight }
val LocalMbStatus = staticCompositionLocalOf { MbTokens.statusLight }

private fun parseHex(hex: String, fallback: Color): Color =
    runCatching { Color(android.graphics.Color.parseColor(hex)) }.getOrDefault(fallback)

private fun PaletteColours.toMbColors(onMain: Color): MbPaletteColors = MbPaletteColors(
    main = parseHex(main, MbTokens.inkPalette.light.main),
    mainPressed = parseHex(mainPressed, MbTokens.inkPalette.light.mainPressed),
    mainTint = parseHex(mainTint, MbTokens.inkPalette.light.mainTint),
    mainText = parseHex(mainText, MbTokens.inkPalette.light.mainText),
    second = parseHex(second, MbTokens.inkPalette.light.second),
    secondUi = parseHex(secondUi, MbTokens.inkPalette.light.secondUi),
    onMain = onMain,
)

private fun fontFamilyFor(typefaceId: String?): FontFamily {
    val res = if (typefaceId == MbTypefaceId.Rubik.id) R.font.rubik else R.font.readex_pro
    return FontFamily(
        Font(res, FontWeight.Normal),
        Font(res, FontWeight.Medium),
        Font(res, FontWeight.SemiBold),
        Font(res, FontWeight.Bold),
    )
}

/**
 * School-aware Manbitna theme (constitution I & VI; feature 001 T058).
 *
 * Outside a school (`paletteDto == null` and `paletteId == null`), resolves to ink (`MbTokens.inkPalette`).
 * Supports resolved palettes sent by the API so palettes added later render on older app versions.
 * Defaults to RTL for Arabic.
 */
@Composable
fun MbTheme(
    paletteId: String? = null,
    paletteDto: PaletteDto? = null,
    typefaceId: String? = null,
    appearance: String = "system",
    language: String = "ar",
    content: @Composable () -> Unit,
) {
    val dark = when (appearance) {
        "dark" -> true
        "light" -> false
        else -> isSystemInDarkTheme()
    }
    val neutrals = if (dark) MbTokens.neutralsDark else MbTokens.neutralsLight
    val status = if (dark) MbTokens.statusDark else MbTokens.statusLight
    val paletteColors = when {
        paletteDto != null -> (if (dark) paletteDto.dark else paletteDto.light).toMbColors(neutrals.onMain)
        else -> {
            val found = MbTokens.palette(paletteId) ?: MbTokens.inkPalette
            if (dark) found.dark else found.light
        }
    }
    val family = fontFamilyFor(typefaceId)
    val style: (MbTextToken) -> TextStyle = { token ->
        TextStyle(
            fontFamily = family,
            fontSize = token.size,
            lineHeight = token.lineHeight,
            fontWeight = token.weight,
        )
    }
    val typography = Typography(
        displayLarge = style(MbTokens.Type.hero),
        displayMedium = style(MbTokens.Type.display),
        headlineMedium = style(MbTokens.Type.title),
        titleMedium = style(MbTokens.Type.heading),
        bodyLarge = style(MbTokens.Type.body),
        bodyMedium = style(MbTokens.Type.small),
        labelLarge = style(MbTokens.Type.bodyStrong),
        labelSmall = style(MbTokens.Type.caption),
    )
    val scheme = if (dark) {
        darkColorScheme(
            primary = paletteColors.main,
            onPrimary = paletteColors.onMain,
            primaryContainer = paletteColors.mainTint,
            onPrimaryContainer = paletteColors.mainText,
            secondary = paletteColors.secondUi,
            background = neutrals.bg,
            onBackground = neutrals.fg,
            surface = neutrals.surface,
            onSurface = neutrals.fg,
            surfaceVariant = neutrals.raised,
            onSurfaceVariant = neutrals.fg2,
            outline = neutrals.line,
            error = status.absent,
            onError = neutrals.onStatus,
        )
    } else {
        lightColorScheme(
            primary = paletteColors.main,
            onPrimary = paletteColors.onMain,
            primaryContainer = paletteColors.mainTint,
            onPrimaryContainer = paletteColors.mainText,
            secondary = paletteColors.secondUi,
            background = neutrals.bg,
            onBackground = neutrals.fg,
            surface = neutrals.surface,
            onSurface = neutrals.fg,
            surfaceVariant = neutrals.raised,
            onSurfaceVariant = neutrals.fg2,
            outline = neutrals.line,
            error = status.absent,
            onError = neutrals.onStatus,
        )
    }
    val direction = if (language == "ar") LayoutDirection.Rtl else LayoutDirection.Ltr

    CompositionLocalProvider(
        LocalLayoutDirection provides direction,
        LocalMbPalette provides paletteColors,
        LocalMbNeutrals provides neutrals,
        LocalMbStatus provides status,
    ) {
        MaterialTheme(
            colorScheme = scheme,
            typography = typography,
            content = content,
        )
    }
}
