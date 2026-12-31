package com.manbitna.app.timetable

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ChangePreview
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ConfirmChange
import com.manbitna.app.api.ExtraSessionInput
import com.manbitna.app.api.LessonChange
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionType
import com.manbitna.app.api.TimetableChange
import com.manbitna.app.presence.PresenceState
import java.time.LocalTime
import java.util.UUID

/** What was added: the day to open, and the weekly change that can be undone. */
data class Added(val date: String, val change: TimetableChange?)

/**
 * 064 US3 (FR-026, FR-027): the form behind «+». Once it is an extra session under 039, every week it is a
 * timetable change; the school checks either one while the form is filled.
 */
class LessonAddViewModel(
    private val api: SchedulingApi,
    date: String,
    groupId: String = "",
    teacherId: String? = null,
    roomId: String? = null,
) : PresenceState() {
    var groupId by mutableStateOf(groupId)
    var teacherId by mutableStateOf(teacherId)
    var roomId by mutableStateOf(roomId)
    var date by mutableStateOf(date)
    var start by mutableStateOf("")
    var end by mutableStateOf("")
    var weekly by mutableStateOf(false)
    var typeId by mutableStateOf<String?>(null)
    var note by mutableStateOf("")
    var notifyFamilies by mutableStateOf(true)
    var types by mutableStateOf<List<SessionType>>(emptyList())
        private set
    var check by mutableStateOf<CheckResult?>(null)
        private set
    var preview by mutableStateOf<ChangePreview?>(null)
        private set
    private var endPicked = false
    private var clientId = ""

    /** Once, the group's own teacher is proposed until one is picked (039 FR-014). */
    val shownTeacher: String?
        get() = teacherId ?: if (weekly) null else check?.freeTeachers?.firstOrNull { it.groupTeacher }?.id

    private val complete: Boolean get() = groupId.isNotBlank() && start.isNotBlank() && start < end

    val canConfirm: Boolean
        get() = complete && !busy && if (weekly) preview?.weekly?.allowed == true
        else typeId != null && shownTeacher != null && check?.blocked != true && note.length <= 300

    fun pickStart(clock: String) {
        start = clock
        val from = LocalTime.parse(clock)
        if (!endPicked) end = from.plusHours(1).takeIf { it > from }?.toString().orEmpty()
    }

    fun pickEnd(clock: String) {
        end = clock
        endPicked = true
    }

    suspend fun load(): Boolean = run {
        types = api.listExtraSessionTypes()
        if (typeId == null) typeId = types.firstOrNull()?.id
    }

    private fun change() = LessonChange(
        "add", groupId = groupId, date = date, start = start, end = end, teacherId = teacherId, roomId = roomId,
    )

    private fun extra() = ExtraSessionInput(
        groupId, date, start, end, typeId.orEmpty(), shownTeacher, roomId, note = note.trim().ifEmpty { null },
    )

    /** Asks the school about what the form holds now. A new answer is a new confirmation. */
    suspend fun refresh() {
        check = null
        preview = null
        problem = null
        if (!complete || (!weekly && typeId == null)) return
        clientId = UUID.randomUUID().toString()
        // Not `run`: a newer value cancels this read, and must not find the form busy.
        try {
            if (weekly) preview = api.previewTimetableChange(change()) else check = api.checkExtraSession(extra())
        } catch (refused: com.manbitna.app.api.ProblemException) {
            problem = refused.problem
        }
    }

    suspend fun confirm(): Added? {
        if (!canConfirm) return null
        var applied: TimetableChange? = null
        val ok = run {
            if (weekly) {
                applied = api.applyTimetableChange(
                    ConfirmChange(change(), clientId, "weekly", preview?.fingerprints.orEmpty(), notifyFamilies),
                )
            } else api.addExtraSession(extra())
        }
        return Added(date, applied).takeIf { ok }
    }
}
