package com.manbitna.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.theme.MbTokens

enum class MbAttendanceMark {
    Present,
    Absent,
    Late,
    Excused,
}

data class MbAttendanceWords(
    val present: String = "حاضر",
    val absent: String = "غائب",
    val late: String = "متأخر",
    val excused: String = "بعذر",
    val unmarked: String = "لم يُسجَّل",
) {
    fun labelOf(mark: MbAttendanceMark?): String = when (mark) {
        MbAttendanceMark.Present -> present
        MbAttendanceMark.Absent -> absent
        MbAttendanceMark.Late -> late
        MbAttendanceMark.Excused -> excused
        null -> unmarked
    }
}

/**
 * #14 Attendance control · تسجيل الحضور.
 * Four equal segments with shape icon (16 dp) and caller-supplied word.
 * Tapping the active segment clears the mark back to unmarked (null).
 */
@Composable
fun MbAttendanceControl(
    studentName: String,
    mark: MbAttendanceMark?,
    onMark: (MbAttendanceMark?) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    words: MbAttendanceWords = MbAttendanceWords(),
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val groupDesc = "$studentName، الحضور: ${words.labelOf(mark)}"

    val segments = listOf(
        Triple(MbAttendanceMark.Present, R.drawable.ic_check, colors.present),
        Triple(MbAttendanceMark.Absent, R.drawable.ic_x, colors.absent),
        Triple(MbAttendanceMark.Late, R.drawable.ic_clock, colors.late),
        Triple(MbAttendanceMark.Excused, R.drawable.ic_circle_minus, colors.excused),
    )

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(colors.bg)
            .semantics { contentDescription = groupDesc }
            .padding(horizontal = space.s4, vertical = space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 32.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            BasicText(
                text = studentName,
                style = type.bodyStrong.copy(color = if (enabled) colors.fg else colors.stone),
                modifier = Modifier.weight(1f),
            )
            if (mark == null) {
                Icon(
                    painter = painterResource(R.drawable.ic_circle_dashed),
                    contentDescription = null,
                    tint = colors.unmarked,
                    modifier = Modifier.size(MbTokens.Size.iconSm),
                )
            }
        }
        val shape = RoundedCornerShape(MbTokens.Radius.control)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(IntrinsicSize.Min)
                .clip(shape)
                .border(space.hair, colors.stone, shape),
        ) {
            segments.forEachIndexed { idx, (value, iconRes, statusColor) ->
                val isSelected = mark == value
                val word = words.labelOf(value)
                val segBg = when {
                    !enabled && isSelected -> colors.surface
                    isSelected -> statusColor
                    !enabled -> colors.surface
                    else -> colors.bg
                }
                val segFg = when {
                    !enabled -> colors.stone
                    isSelected -> colors.onStatus
                    else -> colors.fg
                }
                val iconTint = when {
                    !enabled -> colors.stone
                    isSelected -> colors.onStatus
                    else -> statusColor
                }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .defaultMinSize(minHeight = space.touchTarget)
                        .background(segBg)
                        .clickable(
                            enabled = enabled,
                            role = Role.RadioButton,
                        ) {
                            onMark(if (isSelected) null else value)
                        }
                        .semantics(mergeDescendants = true) {
                            selected = isSelected
                            contentDescription = word
                        }
                        .padding(horizontal = 4.dp, vertical = 6.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically),
                ) {
                    Icon(
                        painter = painterResource(iconRes),
                        contentDescription = null,
                        tint = iconTint,
                        modifier = Modifier.size(MbTokens.Size.iconSm),
                    )
                    BasicText(
                        text = word,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = type.caption.copy(color = segFg),
                    )
                }
                if (idx < segments.lastIndex) {
                    Box(
                        modifier = Modifier
                            .width(space.hair)
                            .fillMaxHeight()
                            .background(colors.stone),
                    )
                }
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(space.hair)
                .background(colors.line),
        )
    }
}
