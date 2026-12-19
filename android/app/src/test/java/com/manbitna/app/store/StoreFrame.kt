package com.manbitna.app.store

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType

/** The phone viewport the app screen is laid out in, before it is drawn smaller in the frame. */
internal const val SCREEN_WIDTH_DP = 411
internal const val SCREEN_HEIGHT_DP = 732

/** Width the screen takes in the 411 dp wide frame; the rest is the green margin. */
private const val FRAME_SCREEN_WIDTH_DP = 331f

/**
 * 034 FR-011: one store screenshot. Brand green ground, the caption on top, and the app screen
 * below it, flush with the bottom edge. The screen is laid out at phone size under a smaller
 * [Density], so text and icons are drawn at their final pixel size, not scaled as a bitmap.
 * [onOverflow] reports a caption that needs more than two lines (FR-016).
 */
@Composable
internal fun StoreFrame(caption: Int, onOverflow: (Boolean) -> Unit, screen: @Composable () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val base = LocalDensity.current
    val scale = FRAME_SCREEN_WIDTH_DP / SCREEN_WIDTH_DP
    Column(
        Modifier.fillMaxSize().background(colors.main),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Bottom,
    ) {
        Box(Modifier.fillMaxWidth().weight(1f).padding(horizontal = 30.dp), contentAlignment = Alignment.Center) {
            Text(
                text = stringResource(caption),
                style = type.title.copy(fontSize = 25.sp, lineHeight = 35.sp, fontWeight = FontWeight.SemiBold),
                color = colors.onMain,
                textAlign = TextAlign.Center,
                maxLines = 2,
                onTextLayout = { onOverflow(it.hasVisualOverflow) },
            )
        }
        val shape = RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp)
        Box(
            Modifier
                .requiredSize(FRAME_SCREEN_WIDTH_DP.dp, (SCREEN_HEIGHT_DP * scale).dp)
                .border(5.dp, Color.White.copy(alpha = 0.16f), shape)
                .padding(start = 5.dp, top = 5.dp, end = 5.dp)
                .clip(shape)
                .background(colors.bg),
        ) {
            CompositionLocalProvider(LocalDensity provides Density(base.density * scale * (FRAME_SCREEN_WIDTH_DP - 10f) / FRAME_SCREEN_WIDTH_DP, base.fontScale)) {
                Box(Modifier.requiredSize(SCREEN_WIDTH_DP.dp, SCREEN_HEIGHT_DP.dp)) { screen() }
            }
        }
        Box(Modifier.height(0.dp))
    }
}
