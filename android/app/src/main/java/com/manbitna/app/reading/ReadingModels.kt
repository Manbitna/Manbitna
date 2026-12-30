package com.manbitna.app.reading

import com.manbitna.app.api.PaperEntry
import com.manbitna.app.api.PaperPupil
import com.manbitna.app.api.PaperSession
import com.manbitna.app.api.PaperSheet

/** Highest printed layout version this app build can read (060 FR-010). */
const val SUPPORTED_MAX_LAYOUT = 1

data class Point2D(val x: Double, val y: Double)

/** 8-bit grayscale luma frame kept strictly in memory (FR-021, FR-022). */
class LumaFrame(val width: Int, val height: Int, val y: ByteArray) {
    init { require(y.size >= width * height) { "luma buffer too small" } }
    fun sample(x: Int, yPos: Int): Int = y[yPos * width + x].toInt() and 0xFF
}

/** Small in-memory grayscale crop for circle previews, zoom strips, and handwriting boxes. */
class ImageCrop(val width: Int, val height: Int, val pixels: ByteArray)

enum class ReadingError { TooDark, Blurry, MissingCorners, TwoSheetsInView, UnsupportedLayout }

enum class AnswerStatus { Clear, Doubtful, Unread }

enum class DoubtReason { Faint, Multiple, MultipleUnderlined, Unread }

/**
 * One proposed answer for a printed pupil row and field (data-model.md `AnswerReading`).
 * Never persisted to disk or crash reports (FR-021, FR-022).
 */
data class AnswerReading(
    val row: Int,
    val day: Int,
    val studentId: String?,
    val field: String,
    val status: AnswerStatus,
    val proposedValue: String?,
    val settledValue: String?,
    val confirmed: Boolean,
    val doubtReason: DoubtReason?,
    val circleCrops: List<ImageCrop> = emptyList(),
    val rowContextCrop: ImageCrop? = null,
)

/** One scanned page of a sheet, memory-only (data-model.md `PageReading`). */
data class PageReading(
    val pageNumber: Int,
    val answers: List<AnswerReading>,
    val takenProposed: Map<Int, Boolean>,
    val handwritingCrops: Map<String, ImageCrop> = emptyMap(),
    val doubtfulRatio: Double,
    val exceedsDoubtCutoff: Boolean,
)

/** Collected pages of one sheet reading, memory-only (data-model.md `SheetReading`). */
data class SheetReading(
    val sheetId: String,
    val number: Int,
    val kind: String,
    val layout: Int,
    val totalPages: Int,
    val pages: Map<Int, PageReading>,
    val createdAtMs: Long,
)

enum class QueuedState { Ready, NeedsConfirm, NeedsTyping, Saved, Failed }

data class QueuedSheetReading(
    val sheet: PaperSheet,
    val reading: SheetReading?,
    val pendingCount: Int,
    val handwritingCount: Int,
    val state: QueuedState,
)

/** In-memory queue for check-in pile confirmation (data-model.md `PileQueue`, FR-019, FR-020). */
class PileQueue {
    private val entries = mutableListOf<QueuedSheetReading>()

    val items: List<QueuedSheetReading> get() = entries.toList()

    /** Full-page sheets read and waiting for confirmation (code-only and saved sheets excluded). */
    val readableItems: List<QueuedSheetReading> get() = entries.filter { it.reading != null && it.state != QueuedState.Saved }

    /** Sheets shown in the confirmation queue list (unconfirmed readings plus already-saved ones). */
    val queueDisplayItems: List<QueuedSheetReading> get() = entries.filter { it.reading != null || it.state == QueuedState.Saved }

    fun find(sheetId: String): QueuedSheetReading? = entries.firstOrNull { it.sheet.id == sheetId }

    fun remove(sheetId: String) {
        entries.removeAll { it.sheet.id == sheetId }
    }

    fun stateFor(pendingCount: Int, handwritingCount: Int): QueuedState = when {
        handwritingCount > 0 -> QueuedState.NeedsTyping
        pendingCount > 0 -> QueuedState.NeedsConfirm
        else -> QueuedState.Ready
    }

    fun addOrUpdate(entry: QueuedSheetReading) {
        val idx = entries.indexOfFirst { it.sheet.id == entry.sheet.id }
        if (idx >= 0) entries[idx] = entry else entries.add(entry)
    }

    fun updateReading(sheetId: String, reading: SheetReading, pendingCount: Int, handwritingCount: Int) {
        val idx = entries.indexOfFirst { it.sheet.id == sheetId }
        if (idx >= 0) {
            entries[idx] = entries[idx].copy(
                reading = reading,
                pendingCount = pendingCount,
                handwritingCount = handwritingCount,
                state = stateFor(pendingCount, handwritingCount),
            )
        }
    }

    /** Returns the next unconfirmed sheet, skipping failed items first so one problem never holds the rest (FR-020). */
    fun nextUnconfirmed(afterSheetId: String? = null): QueuedSheetReading? {
        val candidates = entries.filter { it.reading != null && it.state != QueuedState.Saved }
        if (candidates.isEmpty()) return null
        if (afterSheetId == null) {
            return candidates.firstOrNull { it.state != QueuedState.Failed } ?: candidates.first()
        }
        val others = candidates.filter { it.sheet.id != afterSheetId }
        if (others.isEmpty()) return null
        val startIdx = entries.indexOfFirst { it.sheet.id == afterSheetId }
        val ordered = if (startIdx >= 0) {
            entries.drop(startIdx + 1) + entries.take(startIdx)
        } else {
            entries
        }.filter { it.sheet.id != afterSheetId && it.reading != null && it.state != QueuedState.Saved }
        return ordered.firstOrNull { it.state != QueuedState.Failed } ?: ordered.firstOrNull()
    }

    fun markSaved(sheetId: String) {
        val idx = entries.indexOfFirst { it.sheet.id == sheetId }
        if (idx >= 0) entries[idx] = entries[idx].copy(state = QueuedState.Saved, reading = null)
    }

    fun markFailed(sheetId: String) {
        val idx = entries.indexOfFirst { it.sheet.id == sheetId }
        if (idx >= 0) entries[idx] = entries[idx].copy(state = QueuedState.Failed)
    }

    fun clear() {
        entries.clear()
    }
}

sealed interface ReadOutcome {
    data class Success(val page: PageReading, val cornersNormalized: List<Point2D>) : ReadOutcome
    data class Failure(val error: ReadingError) : ReadOutcome
}

/** One row in a day review paired with its page number so multi-page sheets settle unambiguously. */
data class DayReviewRow(val pageNumber: Int, val answer: AnswerReading)

/** Partitioned attendance review state for one session day (060 US2, FR-012..FR-017). */
data class DayReviewModel(
    val dayIndex: Int,
    val session: PaperSession,
    val takenProposed: Boolean,
    val unread: List<DayReviewRow>,
    val doubtful: List<DayReviewRow>,
    val joined: List<PaperPupil>,
    val clear: List<DayReviewRow>,
    val remaining: Int,
)

/** Rules from data-model.md (`Reading.canSend`, `Reading.rescanMerge`, `Reading.lifecycle`). */
object ReadingRules {
    private fun markSortOrder(value: String?): Int = when (value) {
        "absent" -> 0
        "late" -> 1
        "excused" -> 2
        else -> 3
    }

    /** False while any answer for [dayIndex] is unsettled/unconfirmed or the taken row is not confirmed. */
    fun canSend(reading: SheetReading, dayIndex: Int, takenConfirmed: Boolean): Boolean {
        if (!takenConfirmed) return false
        val relevance = reading.pages.values.flatMap { it.answers }.filter { it.day == dayIndex }
        return relevance.all { it.settledValue != null && it.confirmed }
    }

    /** True iff at least one scanned page has the teacher's taken row crossed for [dayIndex] (US2.8). */
    fun isTakenProposed(reading: SheetReading, dayIndex: Int): Boolean =
        reading.pages.values.any { it.takenProposed[dayIndex] == true }

    /** Picks the initial open day, ignoring sent/cancelled/upcoming days (US2.9). */
    fun pickInitialDayIndex(sessions: List<PaperSession>, reading: SheetReading): Int {
        val openIndices = sessions.indices.filter { sessions[it].state == "open" }
        if (openIndices.isEmpty()) return 0
        return openIndices.firstOrNull { sessions[it].landing && isTakenProposed(reading, it) }
            ?: openIndices.firstOrNull { isTakenProposed(reading, it) }
            ?: openIndices.firstOrNull { sessions[it].landing }
            ?: openIndices.first()
    }

    /**
     * Derives the review screen sections for [dayIndex]:
     * - Drops departed pupils absent from `session.students`.
     * - Surfaces joined pupils present in `session.students` but absent from the scanned pages.
     * - Keeps unread/doubtful rows in their card after settling so nothing jumps mid-scroll.
     * - Sorts clear rows absent -> late -> excused -> present (US2.3, FR-014).
     */
    fun buildDayReview(
        entry: PaperEntry,
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: Map<String, String>,
    ): DayReviewModel? {
        val session = entry.sessions.getOrNull(dayIndex) ?: return null
        val rosterIds = session.students.toSet()
        val activeRows = reading.pages.values
            .sortedBy { it.pageNumber }
            .flatMap { page ->
                page.answers
                    .filter { it.day == dayIndex && (it.studentId == null || it.studentId in rosterIds) }
                    .map { DayReviewRow(page.pageNumber, it) }
            }
        val coveredIds = activeRows.mapNotNull { it.answer.studentId }.toSet()
        val joined = entry.students.filter { it.id in rosterIds && it.id !in coveredIds }

        val unread = activeRows.filter { it.answer.status == AnswerStatus.Unread }
        val doubtful = activeRows.filter { it.answer.status == AnswerStatus.Doubtful }
        val clear = activeRows
            .filter { it.answer.status == AnswerStatus.Clear }
            .sortedWith(
                compareBy<DayReviewRow> { markSortOrder(it.answer.settledValue ?: it.answer.proposedValue) }
                    .thenBy { it.pageNumber }
                    .thenBy { it.answer.row },
            )
        val remainingAnswers = activeRows.count { !it.answer.confirmed || it.answer.settledValue == null }
        val remainingJoined = joined.count { it.id !in joinedMarks }

        return DayReviewModel(
            dayIndex = dayIndex,
            session = session,
            takenProposed = isTakenProposed(reading, dayIndex),
            unread = unread,
            doubtful = doubtful,
            joined = joined,
            clear = clear,
            remaining = remainingAnswers + remainingJoined,
        )
    }

    /** Settles one answer unambiguously by page, row, and day, keeping its status card stable. */
    fun settleAnswer(reading: SheetReading, pageNumber: Int, row: Int, day: Int, value: String): SheetReading {
        val page = reading.pages[pageNumber] ?: return reading
        val updatedAnswers = page.answers.map { answer ->
            if (answer.row == row && answer.day == day) {
                answer.copy(settledValue = value, confirmed = true)
            } else {
                answer
            }
        }
        val unresolved = updatedAnswers.count { it.status != AnswerStatus.Clear && !it.confirmed }
        val total = updatedAnswers.size.coerceAtLeast(1)
        val updatedPage = page.copy(
            answers = updatedAnswers,
            doubtfulRatio = unresolved.toDouble() / total,
            exceedsDoubtCutoff = unresolved * 4 > updatedAnswers.size,
        )
        return reading.copy(pages = reading.pages + (pageNumber to updatedPage))
    }

    /** Settles one recitation/start circle group unambiguously by page, row, and field. */
    fun settleMemoAnswer(reading: SheetReading, pageNumber: Int, row: Int, field: String, value: String): SheetReading {
        val page = reading.pages[pageNumber] ?: return reading
        val updatedAnswers = page.answers.map { answer ->
            if (answer.row == row && answer.field == field) {
                answer.copy(settledValue = value, confirmed = true)
            } else {
                answer
            }
        }
        val unresolved = updatedAnswers.count { it.status != AnswerStatus.Clear && !it.confirmed }
        val total = updatedAnswers.size.coerceAtLeast(1)
        val updatedPage = page.copy(
            answers = updatedAnswers,
            doubtfulRatio = unresolved.toDouble() / total,
            exceedsDoubtCutoff = unresolved * 4 > updatedAnswers.size,
        )
        return reading.copy(pages = reading.pages + (pageNumber to updatedPage))
    }

    /** Unresolved doubtful/unread circle groups across all pages of a recitation/start reading. */
    fun unresolvedMemoAnswers(reading: SheetReading): List<Pair<Int, AnswerReading>> =
        reading.pages.values
            .sortedBy { it.pageNumber }
            .flatMap { page ->
                page.answers
                    .filter { it.status != AnswerStatus.Clear && !it.confirmed }
                    .map { page.pageNumber to it }
            }

    /**
     * Converts confirmed circle answers on a recitation/start reading into prefilled row values.
     * Handwritten fields (`size`, `surah`, `verse`, other passage) are ALWAYS left empty (FR-008).
     */
    fun buildMemoPrefill(
        reading: SheetReading,
        owedByStudentId: Map<String, Int>,
        isStart: Boolean,
    ): Map<String, Map<String, String>> {
        val out = LinkedHashMap<String, MutableMap<String, String>>()
        reading.pages.values
            .sortedBy { it.pageNumber }
            .forEach { page ->
                page.answers.forEach { answer ->
                    val studentId = answer.studentId ?: return@forEach
                    if (!answer.confirmed) return@forEach
                    val value = answer.settledValue?.takeIf { it.isNotEmpty() } ?: return@forEach
                    val fields = out.getOrPut(studentId) { LinkedHashMap() }
                    if (isStart) {
                        if (answer.field == "unit") fields["unit"] = value
                    } else {
                        when (answer.field) {
                            "owed" -> {
                                val asked = owedByStudentId[studentId]
                                if (asked != null) {
                                    fields["done"] = (if (value == "all") asked else asked / 2).toString()
                                }
                            }
                            "new_grade" -> fields["new"] = value
                            "review_grade" -> fields["review"] = value
                            "next_repeat" -> fields["repeat"] = value
                        }
                    }
                }
            }
        return out
    }

    private val AVAIL_DAYS = intArrayOf(7, 1, 2, 3, 4, 5, 6)

    /** Confirmed exercise hand-in circles mapped to `studentId -> set of exerciseId` (FR-008). */
    fun buildExercisesPrefill(reading: SheetReading, exerciseIds: List<String>): Map<String, Set<String>> {
        val out = LinkedHashMap<String, MutableSet<String>>()
        reading.pages.values.sortedBy { it.pageNumber }.forEach { page ->
            page.answers.forEach { answer ->
                val studentId = answer.studentId ?: return@forEach
                if (!answer.confirmed || answer.settledValue != "1") return@forEach
                if (!answer.field.startsWith("ex_")) return@forEach
                val idx = answer.field.removePrefix("ex_").toIntOrNull() ?: return@forEach
                val exId = exerciseIds.getOrNull(idx) ?: return@forEach
                out.getOrPut(studentId) { LinkedHashSet() }.add(exId)
            }
        }
        return out
    }

    /**
     * Confirmed end-of-term circles mapped to `(choicesByStudentId, studentsWithBackNote)`.
     * Handwritten feedback, home activity, and goal fields are always left empty (FR-008).
     */
    fun buildTermPrefill(reading: SheetReading): Pair<Map<String, Set<Int>>, Set<String>> {
        val choices = LinkedHashMap<String, MutableSet<Int>>()
        val backNotes = LinkedHashSet<String>()
        reading.pages.values.sortedBy { it.pageNumber }.forEach { page ->
            page.answers.forEach { answer ->
                val studentId = answer.studentId ?: return@forEach
                if (!answer.confirmed || answer.settledValue != "1") return@forEach
                when {
                    answer.field.startsWith("ch_") -> {
                        val idx = answer.field.removePrefix("ch_").toIntOrNull() ?: return@forEach
                        if (idx in 0..8) choices.getOrPut(studentId) { LinkedHashSet() }.add(idx)
                    }
                    answer.field == "back_note" -> backNotes.add(studentId)
                }
            }
        }
        return choices to backNotes
    }

    /** Confirmed availability circles mapped to `(weekday, hour)` pairs. */
    fun buildAvailabilityPrefill(reading: SheetReading): Set<Pair<Int, Int>> {
        val out = LinkedHashSet<Pair<Int, Int>>()
        reading.pages.values.sortedBy { it.pageNumber }.forEach { page ->
            page.answers.forEach { answer ->
                if (!answer.confirmed || answer.settledValue != "1") return@forEach
                if (!answer.field.startsWith("h_")) return@forEach
                val hour = answer.field.removePrefix("h_").toIntOrNull() ?: return@forEach
                val day = AVAIL_DAYS.getOrNull(answer.row) ?: return@forEach
                out.add(day to hour)
            }
        }
        return out
    }

    /** True only when [dayIndex] is open, every active/joined pupil is settled, and taken is confirmed. */
    fun canSendDay(
        entry: PaperEntry,
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: Map<String, String>,
        takenConfirmed: Boolean,
    ): Boolean {
        if (!takenConfirmed) return false
        val model = buildDayReview(entry, reading, dayIndex, joinedMarks) ?: return false
        return model.session.state == "open" && model.remaining == 0
    }

    /** Non-present marks for active `session.students` only (omits present and departed pupils). */
    fun exceptionMarksForDay(
        entry: PaperEntry,
        reading: SheetReading,
        dayIndex: Int,
        joinedMarks: Map<String, String>,
    ): Map<String, String> {
        val session = entry.sessions.getOrNull(dayIndex) ?: return emptyMap()
        val rosterIds = session.students.toSet()
        val result = LinkedHashMap<String, String>()
        reading.pages.values
            .sortedBy { it.pageNumber }
            .forEach { page ->
                page.answers
                    .filter { it.day == dayIndex }
                    .forEach { answer ->
                        val studentId = answer.studentId ?: return@forEach
                        if (studentId !in rosterIds) return@forEach
                        val mark = answer.settledValue ?: return@forEach
                        if (mark != "present") result[studentId] = mark
                    }
            }
        joinedMarks.forEach { (studentId, mark) ->
            if (studentId in rosterIds && mark != "present") result[studentId] = mark
        }
        return result
    }

    /** Re-reading fills only `Unread` rows and keeps every settled or confirmed answer intact (FR-017). */
    fun mergeRescan(existing: PageReading, fresh: PageReading): PageReading {
        val byKey = fresh.answers.associateBy { it.row to it.day }
        val merged = existing.answers.map { old ->
            if (old.status == AnswerStatus.Unread && !old.confirmed) byKey[old.row to old.day] ?: old else old
        }
        val unresolved = merged.count { it.status != AnswerStatus.Clear && !it.confirmed }
        val total = merged.size.coerceAtLeast(1)
        return existing.copy(
            answers = merged,
            doubtfulRatio = unresolved.toDouble() / total,
            exceedsDoubtCutoff = unresolved * 4 > merged.size,
        )
    }
}

/** In-memory holder cleared on save, drop, sheet switch, or backgrounding (FR-022). */
class SheetReadingSession {
    var current: SheetReading? = null
        private set

    fun start(sheetId: String, number: Int, kind: String, layout: Int, totalPages: Int, nowMs: Long) {
        if (current?.sheetId != sheetId) {
            current = SheetReading(sheetId, number, kind, layout, totalPages, emptyMap(), nowMs)
        }
    }

    fun putPage(page: PageReading, mergeUnreadOnly: Boolean = false) {
        val existing = current ?: return
        val prior = existing.pages[page.pageNumber]
        val next = if (mergeUnreadOnly && prior != null) ReadingRules.mergeRescan(prior, page) else page
        current = existing.copy(pages = existing.pages + (page.pageNumber to next))
    }

    fun replace(updated: SheetReading) {
        current = updated
    }

    fun clear() {
        current = null
    }
}
