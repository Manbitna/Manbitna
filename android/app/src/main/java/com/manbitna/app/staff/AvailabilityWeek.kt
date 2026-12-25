package com.manbitna.app.staff

import com.manbitna.app.api.AvailabilityWindow

/** The week of a teacher's free times (048 FR-009–FR-012), in minutes of the day. */
data class WeekBlock(val day: Int, val start: Int, val end: Int)

/** Sunday first, as the school week is listed elsewhere. */
val WEEK_DAYS = listOf(7, 1, 2, 3, 4, 5, 6)

const val WEEK_STEP = 30
private const val DAY_END = 24 * 60 - WEEK_STEP

private fun minutes(time: String): Int = time.substring(0, 2).toInt() * 60 + time.substring(3, 5).toInt()

fun clock(minutes: Int): String = "%02d:%02d".format(java.util.Locale.ROOT, minutes / 60, minutes % 60)

fun weekBlocks(windows: List<AvailabilityWindow>): List<WeekBlock> =
    windows.map { WeekBlock(it.weekday, minutes(it.startTime), minutes(it.endTime)) }

fun weekWindows(blocks: List<WeekBlock>): List<AvailabilityWindow> =
    blocks.map { AvailabilityWindow(it.day, clock(it.start), clock(it.end)) }

/** Overlapping or touching times of one day are one, listed in week order. */
fun mergeBlocks(blocks: List<WeekBlock>): List<WeekBlock> {
    val out = mutableListOf<WeekBlock>()
    for (block in blocks.sortedWith(compareBy({ WEEK_DAYS.indexOf(it.day) }, { it.start }))) {
        val last = out.lastOrNull()
        if (last != null && last.day == block.day && block.start <= last.end) {
            out[out.lastIndex] = last.copy(end = maxOf(last.end, block.end))
        } else {
            out += block
        }
    }
    return out
}

/** 07:00 to 20:00, stretched to whole hours when a time falls outside. */
fun weekRange(blocks: List<WeekBlock>): IntRange {
    val from = minOf(7 * 60, blocks.minOfOrNull { it.start / 60 * 60 } ?: (7 * 60))
    val to = maxOf(20 * 60, blocks.maxOfOrNull { (it.end + 59) / 60 * 60 } ?: (20 * 60))
    return from..to
}

fun snap(minutes: Float): Int = Math.round(minutes / WEEK_STEP) * WEEK_STEP

/** The time drawn by pressing at [anchor] and dragging to [at]: an hour until it moves. */
fun drawnBlock(day: Int, anchor: Float, at: Float, range: IntRange): WeekBlock {
    val from = (anchor / WEEK_STEP).toInt() * WEEK_STEP
    val to = snap(at)
    val moved = to < from || to > from + WEEK_STEP
    val start = if (moved) minOf(from, to) else from
    val end = if (moved) maxOf(from, to) else from + 60
    val first = start.coerceIn(range.first, range.last - WEEK_STEP)
    return WeekBlock(day, first, end.coerceIn(first + WEEK_STEP, range.last).coerceAtMost(DAY_END))
}

/** One end of [block] moved to [at]; a time stays at least one step long. */
fun resizedBlock(block: WeekBlock, startEdge: Boolean, at: Float, range: IntRange): WeekBlock =
    if (startEdge) {
        block.copy(start = snap(at).coerceIn(range.first, block.end - WEEK_STEP))
    } else {
        block.copy(end = snap(at).coerceIn(block.start + WEEK_STEP, range.last).coerceAtMost(DAY_END))
    }
