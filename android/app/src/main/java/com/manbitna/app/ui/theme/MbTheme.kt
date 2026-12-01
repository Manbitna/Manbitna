package com.manbitna.app.ui.theme

import android.content.Context
import android.provider.Settings
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.ExperimentalTextApi
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.app.R

/** Person's appearance preference (accounts.appearance, 009 FR-019). */
enum class MbAppearance(val apiValue: String) {
    System("system"),
    Light("light"),
    Dark("dark"),
    ;

    companion object {
        fun fromApi(value: String?): MbAppearance =
            entries.firstOrNull { it.apiValue == value } ?: System
    }
}

@Immutable
data class MbColors(
    val palette: MbPaletteColors,
    val neutrals: MbNeutrals,
    val status: MbStatusColors,
    val isDark: Boolean,
) {
    val bg: Color get() = neutrals.bg
    val surface: Color get() = neutrals.surface
    val raised: Color get() = neutrals.raised
    val fg: Color get() = neutrals.fg
    val fg2: Color get() = neutrals.fg2
    val stone: Color get() = neutrals.stone
    val line: Color get() = neutrals.line
    val ink: Color get() = neutrals.ink
    val onMain: Color get() = palette.onMain
    val onStatus: Color get() = neutrals.onStatus
    val scrim: Color get() = neutrals.scrim
    val focus: Color get() = neutrals.focus

    val main: Color get() = palette.main
    val mainPressed: Color get() = palette.mainPressed
    val mainTint: Color get() = palette.mainTint
    val mainText: Color get() = palette.mainText
    val second: Color get() = palette.second
    val secondUi: Color get() = palette.secondUi

    val present: Color get() = status.present
    val absent: Color get() = status.absent
    val late: Color get() = status.late
    val excused: Color get() = status.excused
    val unmarked: Color get() = status.unmarked
}

@Immutable
data class MbTypography(
    val family: FontFamily,
    val hero: TextStyle,
    val display: TextStyle,
    val title: TextStyle,
    val heading: TextStyle,
    val body: TextStyle,
    val bodyStrong: TextStyle,
    val small: TextStyle,
    val caption: TextStyle,
    val mono: TextStyle,
)

@Immutable
data class MbSpacing(
    val s1: Dp = MbTokens.Space.s1,
    val s2: Dp = MbTokens.Space.s2,
    val s3: Dp = MbTokens.Space.s3,
    val s4: Dp = MbTokens.Space.s4,
    val s5: Dp = MbTokens.Space.s5,
    val s6: Dp = MbTokens.Space.s6,
    val s8: Dp = MbTokens.Space.s8,
    val s10: Dp = MbTokens.Space.s10,
    val s12: Dp = MbTokens.Space.s12,
    val s16: Dp = MbTokens.Space.s16,
    val control: Dp = MbTokens.Size.control,
    val controlLg: Dp = MbTokens.Size.controlLg,
    val touchTarget: Dp = MbTokens.Size.touchTarget,
    val radiusControl: Dp = MbTokens.Radius.control,
    val radiusPanel: Dp = MbTokens.Radius.panel,
    val radiusPill: Dp = MbTokens.Radius.pill,
    val hair: Dp = MbTokens.Size.hair,
)

fun resolveIsDark(appearance: MbAppearance, systemDark: Boolean): Boolean = when (appearance) {
    MbAppearance.System -> systemDark
    MbAppearance.Light -> false
    MbAppearance.Dark -> true
}

/** Null or unknown palette id resolves to ink (outside a school, FR-001). */
fun resolvePalette(paletteId: String?): MbPalette =
    MbTokens.palette(paletteId) ?: MbTokens.inkPalette

fun resolveColors(
    paletteId: String?,
    appearance: MbAppearance,
    systemDark: Boolean,
): MbColors {
    val dark = resolveIsDark(appearance, systemDark)
    val palette = resolvePalette(paletteId)
    return MbColors(
        palette = if (dark) palette.dark else palette.light,
        neutrals = if (dark) MbTokens.neutralsDark else MbTokens.neutralsLight,
        status = if (dark) MbTokens.statusDark else MbTokens.statusLight,
        isDark = dark,
    )
}

@OptIn(ExperimentalTextApi::class)
fun variableFontFamily(typefaceId: MbTypefaceId): FontFamily {
    val resId = when (typefaceId) {
        MbTypefaceId.ReadexPro -> R.font.readex_pro
        MbTypefaceId.Rubik -> R.font.rubik
    }
    val weights = listOf(400, 500, 600, 700)
    return FontFamily(
        weights.map { w ->
            Font(
                resId = resId,
                weight = FontWeight(w),
                variationSettings = FontVariation.Settings(FontVariation.weight(w)),
            )
        },
    )
}

fun buildMbTypography(family: FontFamily): MbTypography {
    fun MbTextToken.toStyle(f: FontFamily = family): TextStyle = TextStyle(
        fontFamily = f,
        fontSize = size,
        lineHeight = lineHeight,
        fontWeight = weight,
    )
    return MbTypography(
        family = family,
        hero = MbTokens.Type.hero.toStyle(),
        display = MbTokens.Type.display.toStyle(),
        title = MbTokens.Type.title.toStyle(),
        heading = MbTokens.Type.heading.toStyle(),
        body = MbTokens.Type.body.toStyle(),
        bodyStrong = MbTokens.Type.bodyStrong.toStyle(),
        small = MbTokens.Type.small.toStyle(),
        caption = MbTokens.Type.caption.toStyle(),
        mono = MbTokens.Type.mono.toStyle(FontFamily.Monospace),
    )
}

fun isSystemReducedMotion(context: Context): Boolean = try {
    Settings.Global.getFloat(
        context.contentResolver,
        Settings.Global.ANIMATOR_DURATION_SCALE,
        1f,
    ) == 0f
} catch (_: Throwable) {
    false
}

private object NoRippleIndication : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode =
        object : Modifier.Node(), DrawModifierNode {
            override fun ContentDrawScope.draw() = drawContent()
        }

    override fun equals(other: Any?): Boolean = other === this
    override fun hashCode(): Int = System.identityHashCode(this)
}

val LocalMbColors = staticCompositionLocalOf {
    resolveColors(paletteId = null, appearance = MbAppearance.Light, systemDark = false)
}

val LocalMbType = staticCompositionLocalOf {
    buildMbTypography(FontFamily.SansSerif)
}

val LocalMbSpacing = staticCompositionLocalOf { MbSpacing() }

val LocalMbReducedMotion = staticCompositionLocalOf { false }

val LocalMbPaletteId = staticCompositionLocalOf<String?> { null }

val LocalMbTypefaceId = staticCompositionLocalOf { MbTokens.defaultTypeface }

@Composable
fun MbTheme(
    paletteId: String? = null,
    typefaceId: MbTypefaceId = MbTokens.defaultTypeface,
    appearance: MbAppearance = MbAppearance.System,
    isSystemDark: Boolean = isSystemInDarkTheme(),
    reducedMotion: Boolean? = null,
    layoutDirection: LayoutDirection = LayoutDirection.Rtl,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val colors = remember(paletteId, appearance, isSystemDark) {
        resolveColors(paletteId, appearance, isSystemDark)
    }
    val typography = remember(typefaceId) {
        buildMbTypography(variableFontFamily(typefaceId))
    }
    val spacing = remember { MbSpacing() }
    val reduceMotion = reducedMotion ?: remember(context) { isSystemReducedMotion(context) }

    val materialScheme = if (colors.isDark) {
        darkColorScheme(
            primary = colors.main,
            onPrimary = colors.onMain,
            background = colors.bg,
            onBackground = colors.fg,
            surface = colors.raised,
            onSurface = colors.fg,
            surfaceVariant = colors.surface,
            onSurfaceVariant = colors.fg2,
            outline = colors.stone,
            outlineVariant = colors.line,
            error = colors.absent,
            onError = colors.onStatus,
            scrim = colors.scrim,
        )
    } else {
        lightColorScheme(
            primary = colors.main,
            onPrimary = colors.onMain,
            background = colors.bg,
            onBackground = colors.fg,
            surface = colors.raised,
            onSurface = colors.fg,
            surfaceVariant = colors.surface,
            onSurfaceVariant = colors.fg2,
            outline = colors.stone,
            outlineVariant = colors.line,
            error = colors.absent,
            onError = colors.onStatus,
            scrim = colors.scrim,
        )
    }

    MaterialTheme(colorScheme = materialScheme) {
        CompositionLocalProvider(
            LocalMbColors provides colors,
            LocalMbType provides typography,
            LocalMbSpacing provides spacing,
            LocalMbReducedMotion provides reduceMotion,
            LocalMbPaletteId provides paletteId,
            LocalMbTypefaceId provides typefaceId,
            LocalLayoutDirection provides layoutDirection,
            LocalIndication provides NoRippleIndication,
            content = content,
        )
    }
}
