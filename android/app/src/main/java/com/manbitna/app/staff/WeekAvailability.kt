package com.manbitna.app.staff

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.manbitna.app.R
import com.manbitna.app.api.AvailabilityWindow
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.BidiTimeText
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbSelect
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.weekdayStringRes
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import java.time.DayOfWeek
import java.time.format.TextStyle

private val HOUR = 34.dp
private val GUTTER = 44.dp
private val TIME = Regex("([01]\\d|2[0-3]):[0-5]\\d")

/**
 * A teacher's free times as a week (048 FR-009–FR-013). Press and hold on empty hours, then drag, to draw
 * one; drag a selected time's handles to resize it. The same changes without dragging: add, the selected
 * time's fields, copy and delete. [onChange] gets the whole week; nothing is sent from here.
 */
@Composable
fun MbWeekAvailability(
    windows: List<AvailabilityWindow>,
    editable: Boolean,
    onChange: (List<AvailabilityWindow>) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val locale = LocalConfiguration.current.locales[0]
    val pxPerMinute = with(LocalDensity.current) { HOUR.toPx() } / 60f

    val blocks = weekBlocks(windows)
    var selection by remember { mutableStateOf<WeekBlock?>(null) }
    // The time under the finger, and the saved one it replaces (null when it is new).
    var preview by remember { mutableStateOf<WeekBlock?>(null) }
    var original by remember { mutableStateOf<WeekBlock?>(null) }
    var editing by remember { mutableStateOf<WeekBlock?>(null) }
    var adding by remember { mutableStateOf(false) }
    var copying by remember { mutableStateOf(false) }
    val selected = selection?.takeIf { it in blocks }
    val current by rememberUpdatedState(blocks)

    // While dragging, the range stays as it was: the grid must not move under the finger.
    val range = weekRange(blocks)
    val shown = preview?.let { drawn -> if (original == null) blocks + drawn else blocks.map { if (it == original) drawn else it } } ?: blocks

    fun save(next: List<WeekBlock>, keep: WeekBlock?) {
        val merged = mergeBlocks(next)
        selection = keep?.let { kept -> merged.firstOrNull { it.day == kept.day && it.start <= kept.start && it.end >= kept.end } }
        onChange(weekWindows(merged))
    }

    fun commit() {
        preview?.let { drawn -> save(current.filter { it != original } + drawn, drawn) }
        preview = null
        original = null
    }

    fun time(block: WeekBlock) = digits.format("${clock(block.start)}–${clock(block.end)}")

    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        if (editable) BasicText(stringResource(R.string.staff_availability_hold), style = type.small.copy(color = colors.fg2))
        Column(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(space.radiusCard)).background(colors.raised)
                .border(space.hair, colors.line, RoundedCornerShape(space.radiusCard)),
        ) {
            Row(Modifier.fillMaxWidth().padding(vertical = space.s2)) {
                Box(Modifier.width(GUTTER))
                WEEK_DAYS.forEach { day ->
                    BasicText(
                        DayOfWeek.of(day).getDisplayName(TextStyle.NARROW, locale),
                        Modifier.weight(1f),
                        style = type.small.copy(color = colors.fg2, textAlign = TextAlign.Center),
                        maxLines = 1,
                    )
                }
            }
            Row(Modifier.fillMaxWidth().padding(bottom = space.s2)) {
                Column(Modifier.width(GUTTER)) {
                    for (minute in range.first until range.last step 60) {
                        Box(Modifier.height(HOUR).fillMaxWidth(), contentAlignment = Alignment.TopCenter) {
                            BasicText(digits.format(clock(minute)), style = type.caption.copy(color = colors.fg2))
                        }
                    }
                }
                WEEK_DAYS.forEach { day ->
                    val line = colors.line
                    Box(
                        Modifier.weight(1f).height(HOUR * ((range.last - range.first) / 60))
                            .testTag("week-day-$day")
                            .drawBehind {
                                var y = 0f
                                while (y <= size.height) {
                                    drawLine(line, Offset(0f, y), Offset(size.width, y))
                                    y += HOUR.toPx()
                                }
                                drawLine(line, Offset(0f, 0f), Offset(0f, size.height))
                            }
                            .then(
                                if (!editable) Modifier else Modifier
                                    .pointerInput(day, range) {
                                        detectTapGestures { at ->
                                            val minute = range.first + at.y / pxPerMinute
                                            selection = current.firstOrNull { it.day == day && minute >= it.start && minute <= it.end }
                                        }
                                    }
                                    .pointerInput(day, range) {
                                        var anchor: Float? = null
                                        detectDragGesturesAfterLongPress(
                                            onDragStart = { at ->
                                                val minute = range.first + at.y / pxPerMinute
                                                // A held finger on a time belongs to that time, not to a new one.
                                                anchor = minute.takeIf { m -> current.none { it.day == day && m >= it.start && m <= it.end } }
                                                anchor?.let {
                                                    original = null
                                                    preview = drawnBlock(day, it, it, range)
                                                    selection = null
                                                }
                                            },
                                            onDrag = { change, _ ->
                                                change.consume()
                                                anchor?.let { preview = drawnBlock(day, it, range.first + change.position.y / pxPerMinute, range) }
                                            },
                                            onDragEnd = { commit() },
                                            onDragCancel = { preview = null },
                                        )
                                    },
                            ),
                    ) {
                        shown.filter { it.day == day }.forEach { block ->
                            val marked = block == selected || block == preview
                            val name = "${stringResource(weekdayStringRes(day))} ${time(block)}"
                            val top = HOUR * ((block.start - range.first) / 60f)
                            val height = HOUR * ((block.end - block.start) / 60f)
                            val shape = RoundedCornerShape(6.dp)
                            Box(
                                Modifier.offset(y = top).fillMaxWidth().height(height).padding(horizontal = 1.5.dp)
                                    .clip(shape)
                                    .background(if (marked) colors.main else colors.mainTint)
                                    .border(space.hair, colors.main, shape)
                                    .semantics {
                                        contentDescription = name
                                        if (editable) {
                                            role = Role.Button
                                            this.selected = marked
                                            onClick { selection = block; true }
                                        }
                                    },
                            )
                        }
                        // The one being resized, else the selected one.
                        val handled = (if (original != null) preview else selected)?.takeIf { it.day == day }
                        if (editable && handled != null) {
                            listOf(true, false).forEach { startEdge ->
                                val edge by rememberUpdatedState(handled)
                                val y = HOUR * (((if (startEdge) handled.start else handled.end) - range.first) / 60f) - 12.dp
                                Box(
                                    Modifier.offset(y = y).fillMaxWidth().height(24.dp)
                                        .testTag(if (startEdge) "week-handle-start" else "week-handle-end")
                                        .pointerInput(startEdge, range) {
                                            var at = 0f
                                            detectVerticalDragGestures(
                                                onDragStart = {
                                                    original = edge
                                                    preview = edge
                                                    at = (if (startEdge) edge.start else edge.end).toFloat()
                                                },
                                                onVerticalDrag = { change, dy ->
                                                    change.consume()
                                                    at += dy / pxPerMinute
                                                    original?.let { preview = resizedBlock(it, startEdge, at, range) }
                                                },
                                                onDragEnd = { commit() },
                                                onDragCancel = { preview = null; original = null },
                                            )
                                        },
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Box(
                                        Modifier.size(width = 22.dp, height = 10.dp).clip(RoundedCornerShape(5.dp))
                                            .background(colors.raised).border(2.dp, colors.main, RoundedCornerShape(5.dp)),
                                    )
                                }
                            }
                        }
                    }
                }
            }
            if (editable && selected != null) {
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = space.s3, vertical = space.s1),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(space.s2),
                ) {
                    val edit = stringResource(R.string.staff_availability_edit)
                    Row(
                        Modifier.weight(1f).clickable(role = Role.Button, onClickLabel = edit) { editing = selected }.padding(vertical = space.s2),
                        horizontalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        BasicText(stringResource(weekdayStringRes(selected.day)), style = type.bodyStrong.copy(color = colors.fg))
                        BidiTimeText(time(selected))
                    }
                    MbIconButton(R.drawable.ic_pencil, edit, { editing = selected })
                    MbIconButton(R.drawable.ic_copy, stringResource(R.string.staff_availability_copy), { copying = true })
                    MbIconButton(R.drawable.ic_trash_2, stringResource(R.string.staff_availability_delete), { save(blocks - selected, null) })
                }
            }
        }
        if (!editable && blocks.isEmpty()) BasicText(stringResource(R.string.staff_availability_none), style = type.body.copy(color = colors.fg2))
        if (editable) {
            MbButton(stringResource(R.string.staff_availability_add), { adding = true }, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, icon = R.drawable.ic_plus)
        }
    }

    if (adding || editing != null) {
        val block = editing
        WindowSheet(
            title = stringResource(if (block == null) R.string.staff_availability_add else R.string.staff_availability_edit),
            block = block,
            onDismiss = { adding = false; editing = null },
            onSave = { next ->
                save(blocks.filter { it != block } + next, next)
                adding = false
                editing = null
            },
        )
    }
    if (copying && selected != null) {
        MbBottomSheet(title = stringResource(R.string.staff_availability_copy), onDismiss = { copying = false }) {
            Column(Modifier.padding(bottom = space.s4)) {
                WEEK_DAYS.filter { it != selected.day }.forEach { day ->
                    MbListRow(
                        primary = stringResource(weekdayStringRes(day)),
                        onClick = {
                            save(blocks + selected.copy(day = day), selected)
                            copying = false
                        },
                    )
                }
            }
        }
    }
}

/** Day and times typed: how a time is added or changed without dragging (FR-011). */
@Composable
private fun WindowSheet(title: String, block: WeekBlock?, onDismiss: () -> Unit, onSave: (WeekBlock) -> Unit) {
    val space = LocalMbSpacing.current
    var day by remember { mutableStateOf((block?.day ?: WEEK_DAYS.first()).toString()) }
    var from by remember { mutableStateOf(block?.let { clock(it.start) } ?: "08:00") }
    var to by remember { mutableStateOf(block?.let { clock(it.end) } ?: "12:00") }
    val typed = if (TIME.matches(from) && TIME.matches(to) && from < to) {
        weekBlocks(listOf(AvailabilityWindow(day.toInt(), from, to))).single()
    } else {
        null
    }
    MbBottomSheet(title = title, onDismiss = onDismiss) {
        Column(
            Modifier.padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            MbSelect(
                options = WEEK_DAYS.map { MbOption(it.toString(), stringResource(weekdayStringRes(it))) },
                selectedId = day,
                onSelect = { day = it },
                label = stringResource(R.string.staff_availability_day),
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                MbTextField(from, { from = it }, stringResource(R.string.staff_availability_from), Modifier.weight(1f), kind = MbFieldKind.Time)
                MbTextField(to, { to = it }, stringResource(R.string.staff_availability_to), Modifier.weight(1f), kind = MbFieldKind.Time)
            }
            MbButton(stringResource(R.string.action_save), { typed?.let(onSave) }, enabled = typed != null)
        }
    }
}
