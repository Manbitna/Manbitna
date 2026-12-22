package com.manbitna.app.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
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
import com.manbitna.app.ui.theme.MbColors

enum class MbAttendanceMark(val code: String) {
    Present("present"),
    Absent("absent"),
    Late("late"),
    Excused("excused"),
    ;

    companion object {
        fun fromCode(code: String?): MbAttendanceMark? = entries.firstOrNull { it.code == code }
    }
}

data class MbAttendanceWords(
    val present: String,
    val absent: String,
    val late: String,
    val excused: String,
    val unmarked: String,
) {
    fun labelOf(mark: MbAttendanceMark?): String = when (mark) {
        MbAttendanceMark.Present -> present
        MbAttendanceMark.Absent -> absent
        MbAttendanceMark.Late -> late
        MbAttendanceMark.Excused -> excused
        null -> unmarked
    }
}

/** The four mark words in the app language (FR-036: every mark shows its word). */
@Composable
fun attendanceWords(): MbAttendanceWords = MbAttendanceWords(
    present = stringResource(R.string.mark_present),
    absent = stringResource(R.string.mark_absent),
    late = stringResource(R.string.mark_late),
    excused = stringResource(R.string.mark_excused_short),
    unmarked = stringResource(R.string.mark_unmarked),
)

@DrawableRes
fun markIcon(mark: MbAttendanceMark?): Int = when (mark) {
    MbAttendanceMark.Present -> R.drawable.ic_check
    MbAttendanceMark.Absent -> R.drawable.ic_x
    MbAttendanceMark.Late -> R.drawable.ic_clock
    MbAttendanceMark.Excused -> R.drawable.ic_circle_minus
    null -> R.drawable.ic_circle_dashed
}

fun MbColors.markColor(mark: MbAttendanceMark?): Color = when (mark) {
    MbAttendanceMark.Present -> present
    MbAttendanceMark.Absent -> absent
    MbAttendanceMark.Late -> late
    MbAttendanceMark.Excused -> excused
    null -> unmarked
}

fun MbAttendanceMark?.statusKind(): MbStatusKind = when (this) {
    MbAttendanceMark.Present -> MbStatusKind.Present
    MbAttendanceMark.Absent -> MbStatusKind.Absent
    MbAttendanceMark.Late -> MbStatusKind.Late
    MbAttendanceMark.Excused -> MbStatusKind.Excused
    null -> MbStatusKind.Unmarked
}

/**
 * #14 Attendance control · تسجيل الحضور (009), kept for its callers; it draws the 012
 * [MbRegisterRow]. Tapping the active segment clears the mark back to unmarked (null).
 */
@Composable
fun MbAttendanceControl(
    studentName: String,
    mark: MbAttendanceMark?,
    onMark: (MbAttendanceMark?) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    words: MbAttendanceWords = attendanceWords(),
) = MbRegisterRow(studentName, mark, onMark, modifier, enabled, words)

/**
 * Register row · سطر في السجل (012 FR-029): the pupil's name over four labelled segments, each
 * one tap, each with its fixed colour, icon and word. The selected segment fills with its colour.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbRegisterRow(
    studentName: String,
    mark: MbAttendanceMark?,
    onMark: (MbAttendanceMark?) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    words: MbAttendanceWords = attendanceWords(),
    showDivider: Boolean = true,
    // 040 behaviour notes: the row's «ملاحظة» button (FR-002), absent unless the caller passes it.
    onNote: (() -> Unit)? = null,
    noteCount: Int = 0,
    /** 044: the mark Spotlight suggests, outlined in its colour until the person taps one; it records nothing. */
    suggested: MbAttendanceMark? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val groupDesc = "$studentName، ${words.labelOf(mark)}"

    Column(
        modifier = modifier
            .fillMaxWidth()
            .semantics { contentDescription = groupDesc }
            .padding(top = space.s3),
        verticalArrangement = Arrangement.spacedBy(space.s2),
    ) {
        if (onNote == null) {
            BasicText(
                text = studentName,
                style = type.bodyStrong.copy(color = if (enabled) colors.fg else colors.stone),
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        } else {
            // 040 behaviour notes: the button wraps under a long name instead of cutting it (spec edge case, 200 % text).
            FlowRow(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalArrangement = Arrangement.spacedBy(space.s1),
            ) {
                BasicText(
                    text = studentName,
                    modifier = Modifier.align(Alignment.CenterVertically),
                    style = type.bodyStrong.copy(color = if (enabled) colors.fg else colors.stone),
                    maxLines = 3, // the button takes its own line, so a long name keeps a third one at 200 % text
                    overflow = TextOverflow.Ellipsis,
                )
                MbButton(
                    text = if (noteCount > 0) com.manbitna.app.ui.LocalMbDigits.current.format(stringResource(R.string.behaviour_note_button_count, noteCount))
                    else stringResource(R.string.behaviour_note_button),
                    onClick = onNote,
                    variant = MbButtonVariant.Tinted,
                    icon = R.drawable.ic_pencil,
                )
            }
        }
        // At large text the four marks sit two by two, so no word is cut to a few letters (015 FR-034).
        val largeText = LocalDensity.current.fontScale >= 1.3f
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
            maxItemsInEachRow = if (largeText) 2 else 4,
        ) {
            MbAttendanceMark.entries.forEach { value ->
                val isSelected = mark == value
                val word = words.labelOf(value)
                val statusColor = colors.markColor(value)
                val shape = RoundedCornerShape(space.radiusControl)
                val bg = when {
                    isSelected && enabled -> statusColor
                    isSelected -> colors.neutrals.sunken
                    else -> colors.raised
                }
                val fg = when {
                    !enabled -> colors.stone
                    isSelected -> colors.onStatus
                    else -> colors.fg
                }
                Row(
                    modifier = Modifier
                        .weight(1f)
                        .defaultMinSize(minHeight = space.touchTarget)
                        .clip(shape)
                        .background(bg)
                        .border(
                            if (value == suggested && mark == null) 2.dp else space.hair,
                            if (isSelected || value == suggested && mark == null) statusColor else colors.neutrals.lineStrong,
                            shape,
                        )
                        .clickable(enabled = enabled, role = Role.RadioButton) { onMark(if (isSelected) null else value) }
                        .semantics(mergeDescendants = true) {
                            selected = isSelected
                            contentDescription = word
                        }
                        .padding(horizontal = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally),
                ) {
                    Icon(
                        painter = painterResource(markIcon(value)),
                        contentDescription = null,
                        tint = if (isSelected || !enabled) fg else statusColor,
                        modifier = Modifier.size(17.dp),
                    )
                    BasicText(
                        text = word,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        style = type.small.copy(color = fg),
                    )
                }
            }
        }
        Box(
            Modifier
                .fillMaxWidth()
                .padding(top = space.s1)
                .height(space.hair)
                .background(if (showDivider) colors.line else Color.Transparent),
        )
    }
}

/** Counts per mark for a register or a week (012 FR-028). */
data class MbMarkCounts(
    val present: Int = 0,
    val absent: Int = 0,
    val late: Int = 0,
    val excused: Int = 0,
    val unmarked: Int = 0,
) {
    val marked: Int get() = present + absent + late + excused
    val total: Int get() = marked + unmarked

    fun of(mark: MbAttendanceMark?): Int = when (mark) {
        MbAttendanceMark.Present -> present
        MbAttendanceMark.Absent -> absent
        MbAttendanceMark.Late -> late
        MbAttendanceMark.Excused -> excused
        null -> unmarked
    }

    companion object {
        fun of(marks: Iterable<MbAttendanceMark?>): MbMarkCounts = marks.fold(MbMarkCounts()) { c, m ->
            when (m) {
                MbAttendanceMark.Present -> c.copy(present = c.present + 1)
                MbAttendanceMark.Absent -> c.copy(absent = c.absent + 1)
                MbAttendanceMark.Late -> c.copy(late = c.late + 1)
                MbAttendanceMark.Excused -> c.copy(excused = c.excused + 1)
                null -> c.copy(unmarked = c.unmarked + 1)
            }
        }
    }
}

/**
 * Register progress · تقدّم التسجيل (012 FR-028): marked of total, a bar with one cell per pupil
 * in each mark's colour, and a chip per state in use.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MbRegisterProgress(
    counts: MbMarkCounts,
    markedOfTotal: String,
    remaining: String?,
    modifier: Modifier = Modifier,
    words: MbAttendanceWords = attendanceWords(),
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(
        modifier = modifier.fillMaxWidth().mbCard().padding(horizontal = space.s4, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            BasicText(markedOfTotal, modifier = Modifier.weight(1f), style = type.heading.copy(color = colors.fg))
            remaining?.let { BasicText(it, style = type.small.copy(color = colors.fg2)) }
        }
        val cells = buildList {
            listOf(MbAttendanceMark.Present, MbAttendanceMark.Absent, MbAttendanceMark.Late, MbAttendanceMark.Excused, null)
                .forEach { m -> repeat(counts.of(m)) { add(m) } }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (cells.size > 30) 2.dp else 4.dp)) {
            cells.forEach { m ->
                Box(
                    Modifier
                        .weight(1f)
                        .height(8.dp)
                        .clip(RoundedCornerShape(4.dp))
                        .background(if (m == null) colors.line else colors.markColor(m)),
                )
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            MbAttendanceMark.entries.filter { counts.of(it) > 0 }.forEach { m ->
                MbStatusChip(kind = m.statusKind(), label = "${words.labelOf(m)} ${counts.of(m)}")
            }
        }
    }
}
