package com.manbitna.app.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.SpotlightPart
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType

/**
 * The values Spotlight read from the words (044 FR-009): each part is a chip that can be removed, a part the server
 * cannot use says why, and a part that needs a choice lists them. Every edit puts a query the server wrote in the
 * field, so the client never parses dates, amounts or audiences.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun SpotlightParts(parts: List<SpotlightPart>, onQuery: (String) -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier, verticalArrangement = Arrangement.spacedBy(space.s2)) {
        BasicText(
            stringResource(R.string.spotlight_parts),
            Modifier.semantics { heading() },
            style = type.caption.copy(color = colors.fg2),
        )
        parts.forEach { part ->
            PartChip(part, onRemove = { onQuery(part.without) })
            part.problem?.let { problem ->
                Row(
                    Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
                    horizontalArrangement = Arrangement.spacedBy(space.s1),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(painterResource(R.drawable.ic_triangle_alert), null, Modifier.size(16.dp), tint = colors.late)
                    BasicText(problem, style = type.small.copy(color = colors.fg))
                }
            }
            if (part.choices.isNotEmpty()) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    part.choices.forEach { choice ->
                        val shape = RoundedCornerShape(space.radiusControl)
                        BasicText(
                            isolate(choice.label),
                            Modifier
                                .clip(shape)
                                .background(colors.raised)
                                .border(space.hair, colors.line, shape)
                                .clickable(role = Role.Button) { onQuery(choice.q) }
                                .defaultMinSize(minHeight = space.touchTarget)
                                .padding(horizontal = space.s3, vertical = 12.dp),
                            style = type.small.copy(color = colors.fg),
                        )
                    }
                }
            }
        }
    }
}

/** The recognised value with its kind for screen readers and a remove button; a part with a problem is drawn as one. */
@Composable
private fun PartChip(part: SpotlightPart, onRemove: () -> Unit) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusPill)
    val kind = stringResource(
        when (part.kind) {
            "date" -> R.string.spotlight_part_kind_date
            "time" -> R.string.spotlight_part_kind_time
            "amount" -> R.string.spotlight_part_kind_amount
            else -> R.string.spotlight_part_kind_recipients
        },
    )
    val problem = part.problem != null
    val needsCorrection = stringResource(R.string.spotlight_chip_problem)
    Row(
        Modifier
            .clip(shape)
            .background(if (problem) colors.raised else colors.mainTint)
            .border(if (problem) 1.5.dp else space.hair, if (problem) colors.late else colors.main, shape)
            .padding(start = space.s3),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BasicText(
            isolate(part.label),
            Modifier.semantics { contentDescription = listOfNotNull("$kind: ${part.label}", needsCorrection.takeIf { problem }).joinToString(", ") },
            style = type.small.copy(color = if (problem) colors.fg else colors.mainText, fontWeight = FontWeight(600)),
        )
        Icon(
            painterResource(R.drawable.ic_x),
            contentDescription = stringResource(R.string.spotlight_chip_remove, part.label),
            modifier = Modifier
                .clickable(role = Role.Button, onClick = onRemove)
                .size(space.touchTarget)
                .padding(14.dp),
            tint = colors.fg2,
        )
    }
}
