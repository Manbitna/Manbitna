package com.manbitna.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbPalette

/** #27 Mark variants (contracts/components.md). */
enum class MbMarkKind {
    Manbitna,
    School,
    Logo,
    LockupAr,
    LockupLat,
}

/**
 * #27 Mark · الشعار.
 * Exact geometry of `brand/source/mark.svg` (viewBox 7 13 50 45).
 * Drawn in one colour (`main`) below 24 dp so page lines stay crisp (FR-003).
 */
@Composable
fun MbMark(
    kind: MbMarkKind,
    size: Dp = 32.dp,
    modifier: Modifier = Modifier,
    palette: MbPalette? = null,
    contentDescription: String? = null,
    logoContent: (@Composable () -> Unit)? = null,
    wordmarkText: String? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val semanticsMod = if (!contentDescription.isNullOrEmpty()) {
        modifier.semantics {
            this.contentDescription = contentDescription
            this.role = Role.Image
        }
    } else {
        modifier
    }

    when (kind) {
        MbMarkKind.Logo -> {
            Box(
                modifier = semanticsMod.size(size),
                contentAlignment = Alignment.Center,
            ) {
                if (logoContent != null) {
                    logoContent()
                } else {
                    MarkGlyph(size = size, bookColor = colors.main, pagesColor = colors.second)
                }
            }
        }

        MbMarkKind.LockupAr, MbMarkKind.LockupLat -> {
            val dir = if (kind == MbMarkKind.LockupLat) LayoutDirection.Ltr else LayoutDirection.Rtl
            val label = wordmarkText ?: if (kind == MbMarkKind.LockupLat) "Manbitna" else "مَنبِتنا"
            CompositionLocalProvider(LocalLayoutDirection provides dir) {
                Row(
                    modifier = semanticsMod,
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    MarkGlyph(size = size, bookColor = colors.ink, pagesColor = colors.ink)
                    BasicText(
                        text = label,
                        style = type.heading.copy(color = colors.ink),
                    )
                }
            }
        }

        MbMarkKind.Manbitna -> {
            MarkGlyph(
                size = size,
                bookColor = colors.ink,
                pagesColor = colors.ink,
                modifier = semanticsMod,
            )
        }

        MbMarkKind.School -> {
            val resolved = palette?.let { if (colors.isDark) it.dark else it.light } ?: colors.palette
            val mono = size < 24.dp
            MarkGlyph(
                size = size,
                bookColor = resolved.main,
                pagesColor = if (mono) resolved.main else resolved.second,
                modifier = semanticsMod,
            )
        }
    }
}

@Composable
internal fun MarkGlyph(
    size: Dp,
    bookColor: Color,
    pagesColor: Color,
    modifier: Modifier = Modifier,
) {
    val height = size * 0.9f
    Canvas(modifier = modifier.size(width = size, height = height)) {
        val sx = this.size.width / 50f
        val sy = this.size.height / 45f
        withTransform({
            scale(scaleX = sx, scaleY = sy, pivot = androidx.compose.ui.geometry.Offset.Zero)
            translate(left = -7f, top = -13f)
        }) {
            drawPath(path = BookPath, color = bookColor)
            drawPath(path = PagesPath, color = pagesColor)
        }
    }
}

// Master geometry from brand/source/mark.svg (viewBox 7 13 50 45).
private val BookPath: Path = Path().apply {
    // Left half: M7 13 c9 0 17.2 4 23.5 10.1 v5.1 C25.1 31.7 21 36.3 21 42 v8.1 C16.9 47.4 12.2 46 7 46 V13 Z
    moveTo(7f, 13f)
    relativeCubicTo(9f, 0f, 17.2f, 4f, 23.5f, 10.1f)
    relativeLineTo(0f, 5.1f)
    cubicTo(25.1f, 31.7f, 21f, 36.3f, 21f, 42f)
    relativeLineTo(0f, 8.1f)
    cubicTo(16.9f, 47.4f, 12.2f, 46f, 7f, 46f)
    lineTo(7f, 13f)
    close()
    // Right half: M57 13 c-9 0 -17.2 4 -23.5 10.1 v5.1 C38.9 31.7 43 36.3 43 42 v8.1 C47.1 47.4 51.8 46 57 46 V13 Z
    moveTo(57f, 13f)
    relativeCubicTo(-9f, 0f, -17.2f, 4f, -23.5f, 10.1f)
    relativeLineTo(0f, 5.1f)
    cubicTo(38.9f, 31.7f, 43f, 36.3f, 43f, 42f)
    relativeLineTo(0f, 8.1f)
    cubicTo(47.1f, 47.4f, 51.8f, 46f, 57f, 46f)
    lineTo(57f, 13f)
    close()
}

private val PagesPath: Path = Path().apply {
    // Left page line: M7 50 c5.2 0 9.9 1.5 14 4.4 V58 c-4.1 -2.9 -8.8 -4.4 -14 -4.4 V50 Z
    moveTo(7f, 50f)
    relativeCubicTo(5.2f, 0f, 9.9f, 1.5f, 14f, 4.4f)
    lineTo(21f, 58f)
    relativeCubicTo(-4.1f, -2.9f, -8.8f, -4.4f, -14f, -4.4f)
    lineTo(7f, 50f)
    close()
    // Right page line: M57 50 c-5.2 0 -9.9 1.5 -14 4.4 V58 c4.1 -2.9 8.8 -4.4 14 -4.4 V50 Z
    moveTo(57f, 50f)
    relativeCubicTo(-5.2f, 0f, -9.9f, 1.5f, -14f, 4.4f)
    lineTo(43f, 58f)
    relativeCubicTo(4.1f, -2.9f, 8.8f, -4.4f, 14f, -4.4f)
    lineTo(57f, 50f)
    close()
}
