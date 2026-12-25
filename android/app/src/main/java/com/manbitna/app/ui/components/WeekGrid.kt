package com.manbitna.app.ui.components

import androidx.compose.ui.graphics.Color
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

/** Maps ISO weekday 1 (Monday)..7 (Sunday) to its localized Fluent string resource. */
@StringRes
fun weekdayStringRes(weekday: Int): Int = when (weekday) {
    1 -> R.string.weekday_1
    2 -> R.string.weekday_2
    3 -> R.string.weekday_3
    4 -> R.string.weekday_4
    5 -> R.string.weekday_5
    6 -> R.string.weekday_6
    else -> R.string.weekday_7
}

/** Converts ASCII digits to Arabic-Indic when the school preference is `arab`. */
fun formatDigits(text: String, arabicIndic: Boolean): String {
    if (!arabicIndic) return text
    return buildString(text.length) {
        for (ch in text) {
            if (ch in '0'..'9') append(('\u0660'.code + (ch - '0')).toChar()) else append(ch)
        }
    }
}

/** Bidi-isolated time/range span (LTR inside RTL prose, tabular digits). */
@Composable
fun BidiTimeText(
    text: String,
    modifier: Modifier = Modifier,
    arabicIndic: Boolean = LocalMbDigits.current.arabicIndic,
    color: Color = LocalMbColors.current.fg2,
) {
    val type = LocalMbType.current
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
        BasicText(
            text = formatDigits(text, arabicIndic),
            style = type.small.copy(color = color, fontFeatureSettings = "tnum"),
            modifier = modifier,
        )
    }
}

data class MbWeekGridBlock(
    val id: String,
    val title: String,
    val subtitle: String = "",
    val timeRange: String,
    val flagged: Boolean = false,
)

data class MbWeekGridDay(
    val weekday: Int,
    val label: String,
    val blocks: List<MbWeekGridBlock>,
)

/**
 * Read-only week grid for tablets (≥ 600 dp; 003 plan "Android screens", research R11).
 * Columns follow the school's week order (first teaching day at the RTL reading start).
 */
@Composable
fun MbWeekGrid(
    days: List<MbWeekGridDay>,
    modifier: Modifier = Modifier,
    arabicIndic: Boolean = false,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val gridLabel = stringResource(R.string.timetable_grid_label)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState())
            .semantics { contentDescription = gridLabel },
        horizontalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        days.forEach { day ->
            val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
            Column(
                modifier = Modifier
                    .width(148.dp)
                    .clip(shape)
                    .background(colors.surface)
                    .border(space.hair, colors.line, shape)
                    .padding(space.s2),
                verticalArrangement = Arrangement.spacedBy(space.s2),
            ) {
                BasicText(
                    text = day.label,
                    style = type.bodyStrong.copy(color = colors.fg),
                )
                day.blocks.forEach { block ->
                    val blockBorder = if (block.flagged) colors.late else colors.line
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(shape)
                            .background(colors.bg)
                            .border(space.hair, blockBorder, shape)
                            .padding(space.s2),
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        BasicText(text = block.title, style = type.small.copy(color = colors.fg))
                        if (block.subtitle.isNotEmpty()) {
                            BasicText(text = block.subtitle, style = type.caption.copy(color = colors.fg2))
                        }
                        BidiTimeText(text = block.timeRange, arabicIndic = arabicIndic)
                    }
                }
            }
        }
    }
}
