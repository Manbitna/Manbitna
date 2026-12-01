package com.manbitna.app.timetable

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.PublishPreview
import com.manbitna.app.api.Publication
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.TimetableCheck
import com.manbitna.app.api.TimetableDetail
import com.manbitna.app.api.TimetableSlot
import com.manbitna.app.api.TimetableSummary
import com.manbitna.app.api.TimetableWarning

/** A free gap between two consecutive slots on the same day in the phone editor. */
data class DayGap(val startTime: String, val endTime: String)

/**
 * Thin state holder for US4 timetable versions, phone editor (day tabs from school's first teaching day,
 * time-ordered list with gaps, 5-minute slot sheet, no drag/resize on phones), clone as special,
 * check/warnings, publish preview, and generation progress polling.
 */
class TimetableEditorViewModel(private val api: SchedulingApi) {
    var loading by mutableStateOf(false)
        private set
    var versions by mutableStateOf<List<TimetableSummary>>(emptyList())
        private set
    var detail by mutableStateOf<TimetableDetail?>(null)
        private set
    var selectedWeekday by mutableStateOf(7)
        private set
    var check by mutableStateOf<TimetableCheck?>(null)
        private set
    var slotSheetOpen by mutableStateOf(false)
        private set
    var editingSlot by mutableStateOf<TimetableSlot?>(null)
        private set
    var slotProblem by mutableStateOf<ApiProblem?>(null)
        private set
    var lastSlotWarnings by mutableStateOf<List<TimetableWarning>>(emptyList())
        private set
    var preview by mutableStateOf<PublishPreview?>(null)
        private set
    var publication by mutableStateOf<Publication?>(null)
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    val weekOrder: List<Int> get() = detail?.weekOrder.orEmpty()

    /** Slots of [selectedWeekday], ordered by start time. */
    val slotsForSelectedDay: List<TimetableSlot>
        get() = detail?.slots
            .orEmpty()
            .filter { it.weekday == selectedWeekday }
            .sortedWith(compareBy<TimetableSlot> { it.startTime }.thenBy { it.endTime }.thenBy { it.id })

    /** Gaps between consecutive slots of [selectedWeekday] where `prev.endTime < next.startTime`. */
    val gapsForSelectedDay: List<DayGap>
        get() {
            val ordered = slotsForSelectedDay
            return buildList {
                for (i in 0 until ordered.lastIndex) {
                    if (ordered[i].endTime < ordered[i + 1].startTime) {
                        add(DayGap(ordered[i].endTime, ordered[i + 1].startTime))
                    }
                }
            }
        }

    fun selectWeekday(weekday: Int) {
        selectedWeekday = weekday
    }

    fun openNewSlotSheet() {
        editingSlot = null
        slotProblem = null
        slotSheetOpen = true
    }

    fun openEditSlotSheet(slot: TimetableSlot) {
        editingSlot = slot
        slotProblem = null
        slotSheetOpen = true
    }

    fun closeSlotSheet() {
        slotSheetOpen = false
        editingSlot = null
        slotProblem = null
    }

    fun clearProblem() {
        problem = null
    }

    suspend fun loadVersions() = runCatchingProblem {
        versions = api.listTimetables()
    }

    suspend fun openVersion(id: String) = runCatchingProblem {
        val loaded = api.getTimetable(id)
        detail = loaded
        if (loaded.weekOrder.isNotEmpty() && selectedWeekday !in loaded.weekOrder) {
            selectedWeekday = loaded.weekOrder.first()
        } else if (loaded.weekOrder.isNotEmpty() && detail != null) {
            selectedWeekday = loaded.weekOrder.first()
        }
        check = api.checkTimetable(id)
        preview = null
    }

    suspend fun cloneAsSpecial(
        sourceId: String,
        label: String,
        effectiveFrom: String,
        effectiveTo: String,
    ): TimetableSummary? {
        var created: TimetableSummary? = null
        runCatchingProblem {
            created = api.createTimetable(
                kind = "special",
                label = label,
                effectiveFrom = effectiveFrom,
                effectiveTo = effectiveTo,
                cloneFromId = sourceId,
            )
            versions = api.listTimetables()
        }
        return created
    }

    suspend fun createDraft(
        kind: String,
        label: String,
        effectiveFrom: String,
        effectiveTo: String? = null,
        cloneFromId: String? = null,
    ): TimetableSummary? {
        var created: TimetableSummary? = null
        runCatchingProblem {
            created = api.createTimetable(kind, label, effectiveFrom, effectiveTo, cloneFromId)
            versions = api.listTimetables()
        }
        return created
    }

    suspend fun saveSlot(
        groupId: String,
        weekday: Int,
        startTime: String,
        endTime: String,
        teacherId: String?,
        roomId: String?,
    ): Boolean {
        val ttId = detail?.summary?.id ?: return false
        loading = true
        slotProblem = null
        return try {
            val saved = editingSlot?.let { existing ->
                api.updateSlot(existing.id, existing.revision, weekday, startTime, endTime, teacherId, roomId)
            } ?: api.addSlot(ttId, groupId, weekday, startTime, endTime, teacherId, roomId)
            lastSlotWarnings = saved.warnings
            detail = api.getTimetable(ttId)
            check = api.checkTimetable(ttId)
            closeSlotSheet()
            true
        } catch (e: ProblemException) {
            slotProblem = e.problem
            false
        } finally {
            loading = false
        }
    }

    suspend fun removeEditingSlot(): Boolean {
        val ttId = detail?.summary?.id ?: return false
        val existing = editingSlot ?: return false
        loading = true
        slotProblem = null
        return try {
            api.removeSlot(existing.id, existing.revision)
            detail = api.getTimetable(ttId)
            check = api.checkTimetable(ttId)
            closeSlotSheet()
            true
        } catch (e: ProblemException) {
            slotProblem = e.problem
            false
        } finally {
            loading = false
        }
    }

    suspend fun loadPreview(): Boolean {
        val ttId = detail?.summary?.id ?: return false
        return runCatchingProblem {
            preview = api.previewTimetablePublish(ttId)
        }
    }

    suspend fun publish(confirmWithdrawnOneOffs: Boolean = false): Boolean {
        val ttId = detail?.summary?.id ?: return false
        return runCatchingProblem {
            publication = api.publishTimetable(ttId, preview?.replacesId, confirmWithdrawnOneOffs)
            detail = api.getTimetable(ttId)
            versions = api.listTimetables()
            preview = null
        }
    }

    suspend fun pollPublication(): Boolean {
        val pubId = publication?.id ?: return false
        return runCatchingProblem {
            publication = api.getPublication(pubId)
        }
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        loading = true
        problem = null
        return try {
            block()
            true
        } catch (e: ProblemException) {
            problem = e.problem
            false
        } finally {
            loading = false
        }
    }

    companion object {
        /** Steps `HH:MM` forward or backward by 5 minutes (clamped to 06:00..22:00). */
        fun stepFiveMinutes(time: String, deltaMinutes: Int): String {
            val parts = time.split(":")
            val h = parts.getOrNull(0)?.toIntOrNull() ?: 8
            val m = parts.getOrNull(1)?.toIntOrNull() ?: 0
            val total = (h * 60 + m + deltaMinutes).coerceIn(6 * 60, 22 * 60)
            val snapped = (total / 5) * 5
            return "%02d:%02d".format(snapped / 60, snapped % 60)
        }
    }
}
