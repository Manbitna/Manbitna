package com.manbitna.app.ui.theme

import android.content.Context
import android.provider.Settings
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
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
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import com.manbitna.app.ui.LocalMbDateSettings
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.MbDateSettings
import com.manbitna.app.ui.MbDigits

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
    val radiusControl: Dp = MbStyle.default.radius.control,
    val radiusCard: Dp = MbStyle.default.radius.card,
    val radiusPanel: Dp = MbStyle.default.radius.panel,
    val radiusSheet: Dp = MbStyle.default.radius.sheet,
    val radiusPill: Dp = MbTokens.Radius.pill,
    val elevationCard: Dp = MbStyle.default.elevation.card,
    val elevationRaised: Dp = MbStyle.default.elevation.raised,
    val hair: Dp = MbTokens.Size.hair,
) {
    companion object {
        /** Shape and elevation follow the school style (012 R1). */
        fun forStyle(style: MbStyle): MbSpacing = MbSpacing(
            radiusControl = style.radius.control,
            radiusCard = style.radius.card,
            radiusPanel = style.radius.panel,
            radiusSheet = style.radius.sheet,
            elevationCard = style.elevation.card,
            elevationRaised = style.elevation.raised,
        )
    }
}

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
    style: MbStyle = MbStyle.default,
): MbColors {
    val dark = resolveIsDark(appearance, systemDark)
    val palette = resolvePalette(paletteId)
    return MbColors(
        palette = if (dark) palette.dark else palette.light,
        neutrals = if (dark) style.neutralsDark else style.neutralsLight,
        status = if (dark) MbTokens.statusDark else MbTokens.statusLight,
        isDark = dark,
    )
}

/** Headings (hero to heading) use the style's heading family, the rest its UI family (012 R2). */
fun buildMbTypography(family: FontFamily, headingFamily: FontFamily = family): MbTypography {
    fun MbTextToken.toStyle(f: FontFamily = family): TextStyle = TextStyle(
        fontFamily = f,
        fontSize = size,
        lineHeight = lineHeight,
        fontWeight = weight,
    )
    return MbTypography(
        family = family,
        hero = MbTokens.Type.hero.toStyle(headingFamily),
        display = MbTokens.Type.display.toStyle(headingFamily),
        title = MbTokens.Type.title.toStyle(headingFamily),
        heading = MbTokens.Type.heading.toStyle(headingFamily),
        body = MbTokens.Type.body.toStyle(),
        bodyStrong = MbTokens.Type.bodyStrong.toStyle(),
        small = MbTokens.Type.small.toStyle(),
        caption = MbTokens.Type.caption.toStyle(),
        mono = MbTokens.Type.mono.toStyle(FontFamily.Monospace),
    )
}

/** Legacy Material screens (cards, text) pick up the style's families without a rewrite. */
private fun materialTypography(style: MbStyle): Typography {
    val base = Typography()
    fun TextStyle.heading() = copy(fontFamily = style.headingFamily)
    fun TextStyle.ui() = copy(fontFamily = style.uiFamily)
    return base.copy(
        displayLarge = base.displayLarge.heading(),
        displayMedium = base.displayMedium.heading(),
        displaySmall = base.displaySmall.heading(),
        headlineLarge = base.headlineLarge.heading(),
        headlineMedium = base.headlineMedium.heading(),
        headlineSmall = base.headlineSmall.heading(),
        titleLarge = base.titleLarge.heading(),
        titleMedium = base.titleMedium.heading(),
        titleSmall = base.titleSmall.ui(),
        bodyLarge = base.bodyLarge.ui(),
        bodyMedium = base.bodyMedium.ui(),
        bodySmall = base.bodySmall.ui(),
        labelLarge = base.labelLarge.ui(),
        labelMedium = base.labelMedium.ui(),
        labelSmall = base.labelSmall.ui(),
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

val LocalMbStyle = staticCompositionLocalOf { MbStyle.default }

@Composable
fun MbTheme(
    paletteId: String? = null,
    style: MbStyle = MbStyle.default,
    appearance: MbAppearance = MbAppearance.System,
    isSystemDark: Boolean = isSystemInDarkTheme(),
    reducedMotion: Boolean? = null,
    layoutDirection: LayoutDirection = LayoutDirection.Rtl,
    digitSystem: String? = null,
    dates: MbDateSettings = MbDateSettings(),
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val colors = remember(paletteId, appearance, isSystemDark, style) {
        resolveColors(paletteId, appearance, isSystemDark, style)
    }
    val typography = remember(style) {
        buildMbTypography(style.uiFamily, style.headingFamily)
    }
    val spacing = remember(style) { MbSpacing.forStyle(style) }
    val reduceMotion = reducedMotion ?: remember(context) { isSystemReducedMotion(context) }

    val materialScheme = if (colors.isDark) {
        darkColorScheme(
            primary = colors.main,
            onPrimary = colors.onMain,
            primaryContainer = colors.mainTint,
            onPrimaryContainer = colors.mainText,
            secondary = colors.secondUi,
            // Selected chips of the platform wear the school tint, not Material lavender.
            secondaryContainer = colors.mainTint,
            onSecondaryContainer = colors.mainText,
            surfaceContainerLowest = colors.raised,
            surfaceContainerLow = colors.raised,
            surfaceContainer = colors.raised,
            surfaceContainerHigh = colors.raised,
            surfaceContainerHighest = colors.raised,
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
            primaryContainer = colors.mainTint,
            onPrimaryContainer = colors.mainText,
            secondary = colors.secondUi,
            // Selected chips of the platform wear the school tint, not Material lavender.
            secondaryContainer = colors.mainTint,
            onSecondaryContainer = colors.mainText,
            surfaceContainerLowest = colors.raised,
            surfaceContainerLow = colors.raised,
            surfaceContainer = colors.raised,
            surfaceContainerHigh = colors.raised,
            surfaceContainerHighest = colors.raised,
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

    val materialType = remember(style) { materialTypography(style) }
    val materialShapes = remember(style) {
        Shapes(
            extraSmall = RoundedCornerShape(style.radius.control),
            small = RoundedCornerShape(style.radius.control),
            medium = RoundedCornerShape(style.radius.card),
            large = RoundedCornerShape(style.radius.panel),
            extraLarge = RoundedCornerShape(style.radius.sheet),
        )
    }

    MaterialTheme(colorScheme = materialScheme, typography = materialType, shapes = materialShapes) {
        CompositionLocalProvider(
            LocalMbColors provides colors,
            LocalMbType provides typography,
            LocalMbSpacing provides spacing,
            LocalMbReducedMotion provides reduceMotion,
            LocalMbPaletteId provides paletteId,
            LocalMbStyle provides style,
            LocalMbDigits provides MbDigits.of(digitSystem),
            LocalMbDateSettings provides dates,
            LocalLayoutDirection provides layoutDirection,
            LocalIndication provides NoRippleIndication,
            content = content,
        )
    }
}
