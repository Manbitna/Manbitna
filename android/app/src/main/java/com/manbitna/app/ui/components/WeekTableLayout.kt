package com.manbitna.app.ui.components

import kotlin.math.max

/**
 * A lesson on a week table. Times are minutes after midnight; [dayIndex] is the position of the
 * day in the week the table shows, in the school's week order (015 FR-033; 013 FR-001..FR-007).
 */
data class MbLesson(
    val id: String,
    val dayIndex: Int,
    val startMinute: Int,
    val endMinute: Int,
    val group: String,
    /** The time range as displayed, in the school's digits, for example `08:00–09:00`. */
    val timeLabel: String,
    val room: String? = null,
    val teacher: String? = null,
    val cancelled: Boolean = false,
    /** A word, never colour alone: cancelled, changed or extra. Null for an ordinary lesson. */
    val statusWord: String? = null,
    /** What changed, for example the usual room; read in the details of the lesson. */
    val notes: List<String> = emptyList(),
    /** 039 FR-017: an extra session, drawn in the school's second colour with a plus beside [statusWord]. */
    val extra: Boolean = false,
    /** A line under the status word, for example an extra session's type. */
    val subLine: String? = null,
)

/** A lesson with the lane it occupies among the lessons that overlap it. */
data class PlacedLesson(
    val lesson: MbLesson,
    /** 0-based lane, counted from the start edge. */
    val lane: Int,
    /** How many lanes the overlapping group of lessons needs (>= 1). */
    val lanes: Int,
    /** Lessons of one overlapping group share a cluster; clusters never overlap in time. */
    val cluster: Int,
    /** The end the block is drawn to: the lesson's end, or longer when it would be too short to tap. */
    val visualEnd: Int,
)

/** `08:30` to 510, or null when the text is not a time. */
fun minutesOf(clock: String): Int? {
    val parts = clock.trim().split(':')
    if (parts.size < 2) return null
    val hour = parts[0].toIntOrNull() ?: return null
    val minute = parts[1].toIntOrNull() ?: return null
    if (hour !in 0..24 || minute !in 0..59) return null
    return hour * 60 + minute
}

/**
 * Places the lessons of one day side by side. Lessons that overlap, directly or through a chain
 * of others, form a cluster; each takes the first free lane, so two simultaneous classes sit
 * next to each other and both stay readable and tappable. A lesson shorter than [minMinutes] is
 * drawn that long (a 44 dp target) and pushes what it now overlaps into the next lane.
 */
fun placeLessons(lessons: List<MbLesson>, minMinutes: Int): List<PlacedLesson> {
    val ordered = lessons.sortedWith(compareBy<MbLesson> { it.startMinute }.thenBy { it.endMinute }.thenBy { it.id })
    val placed = ArrayList<PlacedLesson>(ordered.size)
    var laneEnds = ArrayList<Int>()
    var clusterEnd = Int.MIN_VALUE
    var cluster = -1
    var clusterStart = 0

    fun closeCluster() {
        if (laneEnds.isEmpty()) return
        val lanes = laneEnds.size
        for (i in clusterStart until placed.size) placed[i] = placed[i].copy(lanes = lanes)
    }

    for (lesson in ordered) {
        val visualEnd = max(lesson.endMinute, lesson.startMinute + minMinutes)
        if (lesson.startMinute >= clusterEnd) {
            closeCluster()
            laneEnds = ArrayList()
            clusterEnd = Int.MIN_VALUE
            cluster++
            clusterStart = placed.size
        }
        val free = laneEnds.indexOfFirst { it <= lesson.startMinute }
        val lane = if (free >= 0) free else laneEnds.size.also { laneEnds.add(0) }
        laneEnds[lane] = visualEnd
        clusterEnd = max(clusterEnd, visualEnd)
        placed += PlacedLesson(lesson, lane, lanes = 1, cluster = cluster, visualEnd = visualEnd)
    }
    closeCluster()
    return placed
}

/** The hours the axis covers, from the earliest start to the latest visual end, whole hours. */
fun axisHours(placed: List<PlacedLesson>): IntRange {
    if (placed.isEmpty()) return 8..9
    val first = placed.minOf { it.lesson.startMinute } / 60
    val last = (placed.maxOf { it.visualEnd } + 59) / 60
    return first..max(last, first + 1)
}

/** The lessons of one cluster, for the "N sessions" cell when the lanes do not fit. */
fun clusterOf(placed: List<PlacedLesson>, cluster: Int): List<MbLesson> =
    placed.filter { it.cluster == cluster }.map { it.lesson }
