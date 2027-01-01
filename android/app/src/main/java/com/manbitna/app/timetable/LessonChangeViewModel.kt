package com.manbitna.app.timetable

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ChangePreview
import com.manbitna.app.api.ConfirmChange
import com.manbitna.app.api.LessonChange
import com.manbitna.app.api.LessonOptions
import com.manbitna.app.api.LessonPlace
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.TimetableChange
import com.manbitna.app.api.TimetableLesson
import com.manbitna.app.api.TimetableWeek
import com.manbitna.app.presence.PresenceState
import java.time.LocalDate
import java.util.UUID

/** What the bottom sheet shows. */
enum class LessonStep { Menu, Times, Typed, Teachers, Rooms, Confirm }

/**
 * 066 US6 (FR-045): the office changes one lesson from the day on a phone. The server decides what
 * fits; the confirmation always shows its preview, and nothing is saved before [confirm].
 */
class LessonChangeViewModel(
    private val api: SchedulingApi,
    regular: Boolean = false,
) : PresenceState() {
    var regular by mutableStateOf(regular)
        private set
    val isRegular: Boolean
        get() = regular || week?.scopeLocked == "weekly"
    var week by mutableStateOf<TimetableWeek?>(null)
        private set
    var day by mutableStateOf<String?>(null)
        private set
    var changes by mutableStateOf<List<TimetableChange>>(emptyList())
        private set
    var subject by mutableStateOf("school")
        private set
    var subjectId by mutableStateOf<String?>(null)
        private set
    var step by mutableStateOf<LessonStep?>(null)
        private set
    var lesson by mutableStateOf<TimetableLesson?>(null)
        private set
    var options by mutableStateOf<LessonOptions?>(null)
        private set
    var preview by mutableStateOf<ChangePreview?>(null)
        private set
    var scope by mutableStateOf("once")
    var notifyFamilies by mutableStateOf(true)
    var replaceSingle by mutableStateOf(false)
    /** The change just confirmed, offered with «تراجع». */
    var made by mutableStateOf<TimetableChange?>(null)
        private set
    var undone by mutableStateOf(false)
        private set

    /** The last thing done was adding a lesson, which says so instead of «تغيّرت». */
    var added by mutableStateOf(false)
        private set
    var adding by mutableStateOf(false)
    /** The date and time the first form of «+» starts from, when a search result named them (066 FR-043). */
    var asked: Map<String, String> = emptyMap()

    /** Starts on what a search result names: whose week, which day and, with `once`, the new lesson form. */
    fun startWith(query: Map<String, String>) {
        for (kind in listOf("group", "teacher", "room")) query[kind]?.let { subject = kind; subjectId = it }
        if (query["regular"] == "true" || query["regular"] == "1") regular = true
        day = query["date"]
        adding = "once" in query
        asked = query
    }

    private var request by mutableStateOf<LessonChange?>(null)
    /** One per confirmation, so a retry after a lost answer applies nothing twice. */
    private var clientId = ""
    private val undoIds = mutableMapOf<String, String>()

    val cancelling: Boolean get() = request?.action == "cancel"
    val pendingTeacherId: String? get() = request?.teacherId

    val lessons: List<TimetableLesson>
        get() = week?.lessons.orEmpty().filter { it.date == day }.sortedWith(compareBy({ it.start }, { it.group.name }))

    /** The lessons that left the day shown for another one (FR-011). */
    val movedAway: List<TimetableLesson>
        get() = week?.movedAway.orEmpty().filter { it.movedFrom == day }

    /** The times that fit by day, the lesson's own day first. */
    val timesByDay: List<Pair<String, List<LessonPlace>>>
        get() = options?.times.orEmpty().groupBy { it.date }.toList()
            .sortedWith(compareBy({ it.first != lesson?.date }, { it.first }))

    val canConfirm: Boolean
        get() {
            val p = preview ?: return false
            if (isRegular) return p.weekly.allowed
            // Once, a cancellation is the 038 flow, which decides for itself.
            return if (scope == "once") cancelling || p.once.allowed else p.weekly.allowed
        }

    suspend fun load(): Boolean = run { read(week?.from ?: day) }

    private suspend fun read(from: String?) {
        val next = api.getTimetableWeek(
            if (regular) null else from,
            subject,
            subjectId,
            regular = if (regular) true else null,
        )
        week = next
        if (next.days.none { it.date == day }) day = next.openDay ?: next.days.firstOrNull()?.date
        changes = api.listTimetableChanges()
    }

    fun selectDay(date: String) {
        day = date
    }

    suspend fun moveWeek(weeks: Long) {
        if (isRegular) return
        val from = week?.from ?: return
        val next = LocalDate.parse(from).plusWeeks(weeks).toString()
        run { read(next) }
    }

    suspend fun goToCurrentWeek() {
        if (isRegular) return
        run { read(null) }
    }

    suspend fun show(subject: String, subjectId: String?, from: String? = week?.from) {
        this.subject = subject
        this.subjectId = subjectId
        run { read(from) }
    }

    /** A lesson was added from the form: its day opens, and a weekly one can be undone. */
    suspend fun added(date: String, change: TimetableChange?) {
        adding = false
        made = change
        added = true
        undone = false
        day = date
        run { read(week?.from) }
    }

    fun open(lesson: TimetableLesson) {
        added = false
        this.lesson = lesson
        options = null
        problem = null
        made = null
        undone = false
        step = LessonStep.Menu
    }

    fun close() {
        step = null
        problem = null
    }

    fun back() {
        problem = null
        step = when {
            step == LessonStep.Menu -> null
            step == LessonStep.Typed -> LessonStep.Times
            step != LessonStep.Confirm -> LessonStep.Menu
            else -> when (request?.action) {
                "teacher" -> LessonStep.Teachers
                "room" -> LessonStep.Rooms
                "cancel" -> LessonStep.Menu
                else -> LessonStep.Times
            }
        }
    }

    suspend fun pick(next: LessonStep) {
        val current = lesson ?: return
        problem = null
        if (options == null) {
            val from = week?.from ?: return
            if (!run { options = api.getLessonOptions(current.sessionId, from) }) return
        }
        step = next
    }

    suspend fun moveTo(date: String, start: String, end: String) = propose(change("move")?.copy(date = date, start = start, end = end))
    suspend fun swapWith(sessionId: String) = propose(change("swap")?.copy(withSessionId = sessionId))
    suspend fun chooseTeacher(id: String) = propose(change("teacher")?.copy(teacherId = id))
    suspend fun chooseRoom(id: String) = propose(change("room")?.copy(roomId = id))
    suspend fun cancelLesson() = propose(change("cancel"))

    private fun change(action: String) = lesson?.let { LessonChange(action, it.sessionId, regular = if (isRegular) true else null) }

    private suspend fun propose(change: LessonChange?) {
        change ?: return
        val requested = if (isRegular) change.copy(regular = true) else change
        run {
            preview = api.previewTimetableChange(requested)
            request = requested
            clientId = UUID.randomUUID().toString()
            scope = if (isRegular) "weekly" else "once"
            notifyFamilies = true
            replaceSingle = false
            step = LessonStep.Confirm
        }
    }

    /** Returns the lesson to cancel once through the 038 flow; every other answer is applied here. */
    suspend fun confirm(): String? {
        val change = request ?: return null
        val p = preview ?: return null
        val effectiveScope = if (isRegular) "weekly" else scope
        if (change.action == "cancel" && effectiveScope == "once") {
            close()
            return change.sessionId
        }
        val input = ConfirmChange(
            change,
            clientId,
            effectiveScope,
            p.fingerprints,
            notifyFamilies,
            if (replaceSingle) "replace" else "keep",
            regular = if (isRegular) true else null,
        )
        var applied: TimetableChange? = null
        if (run { applied = api.applyTimetableChange(input) }) {
            made = applied
            added = false
            step = null
            // FR-004: the day of the changed lesson opens.
            p.after.firstOrNull()?.date?.let { day = it }
            run { read(week?.from) }
        } else problem?.takeIf { it.status == 409 }?.let { refused ->
            // Someone else changed it: show the week and the preview as they are now.
            run {
                read(week?.from)
                preview = api.previewTimetableChange(change)
                clientId = UUID.randomUUID().toString()
            }
            problem = refused
        }
        return null
    }

    suspend fun undo(changeId: String) {
        val id = undoIds.getOrPut(changeId) { UUID.randomUUID().toString() }
        undone = false
        if (!run { api.undoTimetableChange(changeId, id) }) return
        undoIds.remove(changeId)
        made = null
        added = false
        undone = true
        run { read(week?.from) }
    }
}
