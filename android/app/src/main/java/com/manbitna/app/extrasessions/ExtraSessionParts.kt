package com.manbitna.app.extrasessions

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.CheckFinding
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import java.time.LocalDate

/**
 * A choice chip (period, filter, type, free room): selected takes the school tint, never ink (039 web-routes,
 * founder rule), and says so to a screen reader.
 */
@Composable
internal fun ExtraChoiceChip(label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusControl)
    BasicText(
        label,
        modifier
            .clip(shape)
            .background(if (selected) colors.mainTint else colors.raised)
            .border(if (selected) 1.5.dp else space.hair, if (selected) colors.main else colors.line, shape)
            .clickable(role = Role.RadioButton, onClick = onClick)
            .semantics { this.selected = selected }
            .defaultMinSize(minHeight = 40.dp)
            .padding(horizontal = space.s3, vertical = 10.dp),
        style = type.small.copy(color = if (selected) colors.mainText else colors.fg, fontWeight = if (selected) FontWeight(600) else null),
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ExtraChipRow(content: @Composable () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }
}

/** One finding of the check: a block, a warning or a neutral line, each with its own icon (never colour alone). */
@Composable
internal fun FindingLine(finding: CheckFinding) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val (icon, tint) = when (finding.severity) {
        "block" -> R.drawable.ic_circle_x to colors.absent
        "warn" -> R.drawable.ic_triangle_alert to colors.late
        else -> R.drawable.ic_info to colors.fg2
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
        Icon(painterResource(icon), contentDescription = null, tint = tint, modifier = Modifier.size(18.dp))
        BasicText(finding.text, style = type.small.copy(color = if (finding.severity == "block") colors.absent else colors.fg))
    }
}

/**
 * «التحقق من التوفّر» inside the form, under the room (FR-011 to FR-013): the server's lines as given, «لا تعارض» when
 * there are none, and the neutral no-room line when no room is chosen.
 */
@Composable
internal fun ExtraCheckBlock(check: CheckResult?, roomChosen: Boolean, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val shape = RoundedCornerShape(space.radiusCard)
    Column(
        modifier
            .fillMaxWidth()
            .clip(shape)
            .background(colors.surface)
            .border(space.hair, colors.line, shape)
            .padding(space.s3),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        BasicText(stringResource(R.string.extra_check_title), Modifier.semantics { heading() }, style = type.bodyStrong.copy(color = colors.fg))
        when {
            check == null -> BasicText(stringResource(R.string.loading), style = type.small.copy(color = colors.fg2))
            check.findings.isEmpty() -> FindingLine(CheckFinding("ok", "info", stringResource(R.string.extra_check_ok)))
            else -> {
                if (check.blocked) BasicText(stringResource(R.string.extra_check_blocked), style = type.small.copy(color = colors.absent, fontWeight = FontWeight(600)))
                check.findings.forEach { FindingLine(it) }
            }
        }
        if (!roomChosen && check?.findings?.none { it.kind == "no_room" } != false) {
            FindingLine(CheckFinding("no_room", "info", stringResource(R.string.extra_check_no_room)))
        }
    }
}

/** «الأولى أ · الأربعاء 16 ديسمبر · 13:30 – 14:30 · غرفة 3»: the facts line of a session, no room line without a room. */
@Composable
internal fun extraWhenLine(group: String?, date: String, start: String, end: String, room: String?, monthNames: String?): String {
    val digits = LocalMbDigits.current
    val day = runCatching { LocalDate.parse(date) }.getOrNull()?.let { formatDayDate(it, uiLanguage(), monthNames, digits) } ?: date
    return listOfNotNull(group, day, isolate(digits.format("${start.take(5)} – ${end.take(5)}")), room).joinToString(" · ")
}

@StringRes
internal fun extraStateRes(s: ExtraSession): Int = when {
    s.status == "cancelled" -> R.string.extra_state_cancelled
    s.needsDecision == true -> R.string.extra_state_needs_decision
    s.status == "taught" -> R.string.extra_state_taught
    s.addedByRole == "teacher" && s.seen == false -> R.string.extra_state_new
    s.addedByRole == "office" -> R.string.extra_state_office
    else -> R.string.extra_state_scheduled
}

@StringRes
internal fun extraEventRes(kind: String): Int? = when (kind) {
    "added", "add" -> R.string.extra_event_added
    "edited", "edit" -> R.string.extra_event_edited
    "cancelled", "cancel" -> R.string.extra_event_cancelled
    "seen" -> R.string.extra_event_seen
    "notice_sent" -> R.string.extra_event_notice_sent
    "update_sent" -> R.string.extra_event_update_sent
    "cancel_notice_sent" -> R.string.extra_event_cancel_notice_sent
    "flagged" -> R.string.extra_event_flagged
    else -> null
}

@StringRes
internal fun extraChannelRes(channel: String): Int? = when (channel) {
    "web" -> R.string.extra_channel_web
    "android" -> R.string.extra_channel_android
    "iphone", "ios" -> R.string.extra_channel_iphone
    "mcp" -> R.string.extra_channel_mcp
    "system" -> R.string.extra_channel_system
    else -> null
}
