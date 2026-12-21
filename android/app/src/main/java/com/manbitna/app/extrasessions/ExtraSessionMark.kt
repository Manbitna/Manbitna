package com.manbitna.app.extrasessions

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbColors

/** 039 FR-017: the extra fill, the school's second colour tinted over the surface (never the late colour, which means flagged). */
internal fun MbColors.extraFill(): Color = second.copy(alpha = 0.16f).compositeOver(raised)

/** The extra border, in the school's second colour as the interface draws it. */
internal fun MbColors.extraLine(): Color = secondUi

/**
 * The extra mark (FR-017): a plus icon and the word «حصة إضافية» on the second-colour tint, so colour is never the
 * only signal. A cancelled extra session keeps the cancelled style instead, so callers draw this one only when live.
 */
@Composable
internal fun ExtraSessionChip(modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val shape = RoundedCornerShape(LocalMbSpacing.current.radiusControl)
    Row(
        modifier
            .clip(shape)
            .background(colors.extraFill())
            .border(1.dp, colors.extraLine(), shape)
            .defaultMinSize(minHeight = 28.dp)
            .padding(start = 8.dp, end = 11.dp, top = 3.dp, bottom = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(painterResource(R.drawable.ic_plus), contentDescription = null, tint = colors.fg, modifier = Modifier.size(15.dp))
        BasicText(stringResource(R.string.extra_mark), style = type.small.copy(color = colors.fg, fontWeight = FontWeight(600)), maxLines = 1)
    }
}
