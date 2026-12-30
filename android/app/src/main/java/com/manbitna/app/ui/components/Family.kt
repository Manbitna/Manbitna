package com.manbitna.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/** A child in the guardian's switcher. */
data class MbChild(val id: String, val name: String, val detail: String? = null)

/**
 * Child switcher · اختيار الابن (012 FR-017, US3): the guardian's children in the header band,
 * one tap to switch; children are never navigation entries.
 */
@Composable
fun MbChildSwitcher(
    children: List<MbChild>,
    selectedId: String?,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    // Whole names wrap onto a second line. With more than two children, or at large text, the
    // children stack one under another so every name stays readable and tappable (015 FR-035).
    val stacked = children.size > 2 || LocalDensity.current.fontScale >= 1.3f
    val track = modifier
        .fillMaxWidth()
        .clip(RoundedCornerShape(17.dp))
        .background(Color.Black.copy(alpha = 0.16f))
        .padding(4.dp)
    val chips: @Composable (Modifier) -> Unit = { chipModifier ->
        children.forEach { child ->
            val on = child.id == selectedId
            val shape = RoundedCornerShape(13.dp)
            Row(
                modifier = chipModifier
                    .defaultMinSize(minHeight = 54.dp)
                    .then(if (on) Modifier.shadow(2.dp, shape) else Modifier)
                    .clip(shape)
                    .background(if (on) colors.raised else Color.Transparent)
                    .clickable(role = Role.Tab) { onSelect(child.id) }
                    .semantics(mergeDescendants = true) {
                        selected = on
                        contentDescription = child.name
                    }
                    .padding(horizontal = 8.dp, vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(if (on) colors.mainTint else colors.onMain.copy(alpha = 0.16f)),
                    contentAlignment = Alignment.Center,
                ) {
                    BasicText(
                        child.name.trim().take(1),
                        style = type.bodyStrong.copy(color = if (on) colors.mainText else colors.onMain),
                    )
                }
                Column(Modifier.weight(1f)) {
                    BasicText(
                        child.name,
                        style = type.bodyStrong.copy(color = if (on) colors.fg else colors.onMain),
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                    child.detail?.let {
                        BasicText(
                            it,
                            style = type.caption.copy(color = if (on) colors.fg2 else colors.onMain.copy(alpha = 0.82f)),
                            maxLines = 1,
                        )
                    }
                }
            }
        }
    }
    if (stacked) {
        Column(modifier = track, verticalArrangement = Arrangement.spacedBy(4.dp)) { chips(Modifier.fillMaxWidth()) }
    } else {
        // Each child takes an equal share of the row; the row is as tall as its tallest chip.
        Row(modifier = track, horizontalArrangement = Arrangement.spacedBy(4.dp)) { chips(Modifier.weight(1f)) }
    }
}

/** One school day in the week strip; [mark] null with [word] set means "not published". */
data class MbWeekDay(
    val label: String,
    val mark: MbAttendanceMark?,
    val word: String,
    val isToday: Boolean = false,
)

/**
 * Week strip · الأسبوع (012 FR-023, US3 scenario 3): one cell per school day with the day's
 * mark as colour, icon and word.
 */
@Composable
fun MbWeekStrip(days: List<MbWeekDay>, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val minCell = maxOf(
        widestText(days.map { it.label }, type.caption.copy(fontWeight = FontWeight(600))),
        widestText(days.map { it.word }, type.small.copy(fontWeight = FontWeight(600))) + space.s1 * 2,
    )
    MbDayStrip(days.size, days.indexOfFirst { it.isToday }.coerceAtLeast(0), 6.dp, minCell, modifier) { index, cell ->
            val day = days[index]
            val shape = RoundedCornerShape(12.dp)
            val tint = colors.markColor(day.mark)
            Column(
                modifier = cell
                    .clip(shape)
                    .background(if (day.isToday) colors.raised else colors.neutrals.sunken)
                    .then(if (day.isToday) Modifier.border(1.5.dp, colors.main, shape) else Modifier)
                    .semantics(mergeDescendants = true) { contentDescription = "${day.label}، ${day.word}" }
                    .padding(vertical = 7.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                BasicText(
                    day.label,
                    style = type.caption.copy(
                        color = if (day.isToday) colors.mainText else colors.fg2,
                        fontWeight = if (day.isToday) FontWeight(600) else FontWeight(500),
                    ),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Box(
                    Modifier
                        .size(30.dp)
                        .clip(CircleShape)
                        .background(tint.copy(alpha = 0.14f).compositeOver(colors.raised)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(painterResource(markIcon(day.mark)), contentDescription = null, tint = tint, modifier = Modifier.size(16.dp))
                }
                BasicText(
                    day.word,
                    style = type.small.copy(color = if (day.mark == null) colors.fg2 else tint, fontWeight = FontWeight(600)),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.padding(horizontal = space.s1),
                )
            }
    }
}
