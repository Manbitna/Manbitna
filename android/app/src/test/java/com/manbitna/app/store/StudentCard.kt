package com.manbitna.app.store

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbMark
import com.manbitna.app.ui.components.MbMarkKind
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType

/** 034: a fictional student card in the scanner's camera area, so the screenshot shows what is scanned. */
@Composable
internal fun StudentCard(name: String, group: String) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Row(
            Modifier.rotate(-4f).clip(RoundedCornerShape(14.dp)).background(Color.White).padding(14.dp),
            horizontalArrangement = Arrangement.spacedBy(14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                MbMark(MbMarkKind.Logo, size = 30.dp)
                Text(name, style = type.bodyStrong, color = colors.fg)
                Text(group, style = type.small, color = colors.fg2)
            }
            QrPattern(Modifier.size(92.dp), colors.fg)
        }
    }
}

/** A fixed, decorative QR-like grid (not a readable code), the same in every render. */
@Composable
private fun QrPattern(modifier: Modifier, ink: Color) = Canvas(modifier) {
    val n = 21
    val cell = size.width / n
    fun finder(x: Int, y: Int) {
        drawRect(ink, Offset(x * cell, y * cell), Size(7 * cell, 7 * cell))
        drawRect(Color.White, Offset((x + 1) * cell, (y + 1) * cell), Size(5 * cell, 5 * cell))
        drawRect(ink, Offset((x + 2) * cell, (y + 2) * cell), Size(3 * cell, 3 * cell))
    }
    var seed = 0x2545F491
    for (y in 0 until n) for (x in 0 until n) {
        seed = seed * 1103515245 + 12345
        val inFinder = (x < 8 && y < 8) || (x > n - 9 && y < 8) || (x < 8 && y > n - 9)
        if (!inFinder && (seed ushr 16) and 1 == 1) drawRect(ink, Offset(x * cell, y * cell), Size(cell, cell))
    }
    finder(0, 0); finder(n - 7, 0); finder(0, n - 7)
}
