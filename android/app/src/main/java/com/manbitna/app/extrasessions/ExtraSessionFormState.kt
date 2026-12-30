package com.manbitna.app.extrasessions

import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.CheckFinding
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionInput
import java.time.LocalDate
import java.time.LocalTime

/** The form's steps: when and where, then (direction only) the teacher, then the type and the why. */
internal enum class ExtraStep { When, Teacher, Why }

internal const val NOTE_MAX = 300
internal const val REASON_MAX = 500
private val CLOCK = Regex("([01]\\d|2[0-3]):[0-5]\\d")

/**
 * What the add and edit form holds (FR-001, FR-002, FR-025). It only decides what the person may move on with;
 * every rule of the check (FR-011 to FR-013) stays on the server, which answers with findings already redacted.
 */
internal class ExtraSessionFormState(
    val office: Boolean,
    /** The session being edited; null when adding. */
    val editingId: String? = null,
    /** A group given by the route (a group page, or the session edited) is prefilled and locked. */
    lockedGroupId: String? = null,
    date: String? = null,
) {
    val groupLocked: Boolean = lockedGroupId != null
    var groupId by mutableStateOf(lockedGroupId.orEmpty())
    var date by mutableStateOf(date.orEmpty())
    var start by mutableStateOf("")
    var end by mutableStateOf("")
    /** Null is «بلا غرفة»: the room is optional for everyone. */
    var roomId by mutableStateOf<String?>(null)
    var teacherId by mutableStateOf<String?>(null)
    /** The person chose the teacher: another group or date no longer replaces her (FR-014). */
    private var teacherPicked = false
    /** The person chose the end: another start no longer moves it. */
    private var endPicked = false
    var typeId by mutableStateOf<String?>(null)
    var note by mutableStateOf("")
    var reason by mutableStateOf("")
    var step by mutableStateOf(ExtraStep.When)
    var check by mutableStateOf<CheckResult?>(null)
    /** A check is on its way for the values shown; the last answer stays visible meanwhile. */
    var checking by mutableStateOf(false)
    var problem by mutableStateOf<ApiProblem?>(null)
    var saving by mutableStateOf(false)
    var editable by mutableStateOf(true)
    var prefilled by mutableStateOf(editingId == null)
    /** The banner after a save; the form then shows it with the way back. */
    @get:StringRes
    var done by mutableStateOf<Int?>(null)
    /** The session just added or changed, for the way to it. */
    var saved by mutableStateOf<ExtraSession?>(null)

    val editing: Boolean get() = editingId != null

    fun prefill(s: ExtraSession) {
        groupId = s.group.id
        date = s.date
        start = s.start.take(5)
        end = s.end.take(5)
        roomId = s.room?.id
        teacherId = s.teacher.id.takeIf { office }
        teacherPicked = true
        endPicked = true
        typeId = s.type.id
        note = s.note.orEmpty()
        editable = s.editable && s.status != "cancelled"
        prefilled = true
    }

    /** A start proposes an end one hour later, until the person picks the end. */
    fun pickStart(clock: String) {
        start = clock
        if (endPicked) return
        val from = LocalTime.parse(clock)
        end = from.plusHours(1).takeIf { it > from }?.toString().orEmpty()
    }

    fun pickEnd(clock: String) {
        end = clock
        endPicked = true
    }

    fun pickTeacher(id: String) {
        teacherId = id
        teacherPicked = true
    }

    /** The school's answer; it proposes the group's teacher of that date until the person picks one. */
    fun answered(result: CheckResult?) {
        check = result
        if (office && result != null && !teacherPicked) teacherId = result.freeTeachers.firstOrNull { it.groupTeacher }?.id
    }

    /** Both times are there and the end does not come after the start. */
    val timeReversed: Boolean get() = CLOCK.matches(start) && CLOCK.matches(end) && start >= end
    val timeValid: Boolean get() = CLOCK.matches(start) && CLOCK.matches(end) && start < end
    private val dateValid: Boolean get() = runCatching { LocalDate.parse(date) }.isSuccess
    val whenComplete: Boolean get() = groupId.isNotBlank() && dateValid && timeValid
    val noteTooLong: Boolean get() = note.length > NOTE_MAX
    val reasonTooLong: Boolean get() = reason.length > REASON_MAX

    /** What the live check reads; null until the when-and-where is complete and a type is known. */
    fun checkInput(): ExtraSessionInput? {
        val type = typeId ?: return null
        if (!whenComplete) return null
        return ExtraSessionInput(groupId, date, start, end, type, teacherId.takeIf { office }, roomId, sessionId = editingId)
    }

    fun input(draft: Boolean = false): ExtraSessionInput? = checkInput()?.copy(
        sessionId = null,
        note = note.trim().ifEmpty { null },
        reason = reason.trim().ifEmpty { null },
        draft = draft && office && !editing,
    )

    fun findings(field: String): List<CheckFinding> = check?.findings.orEmpty().filter { it.field == field }

    /** A block stops the first step; a warning never does (FR-012). An unanswered check is re-run by the server on save. */
    private val blocks: Boolean get() = check?.blocked == true
    val canLeaveWhen: Boolean get() = whenComplete && !checking && !blocks

    val canSubmit: Boolean
        get() = editable && !saving && whenComplete && typeId != null && !noteTooLong && !reasonTooLong &&
            (!office || teacherId != null) && !blocks

    fun next() {
        step = when (step) {
            ExtraStep.When -> if (!canLeaveWhen) ExtraStep.When else if (office) ExtraStep.Teacher else ExtraStep.Why
            ExtraStep.Teacher -> if (teacherId != null) ExtraStep.Why else ExtraStep.Teacher
            ExtraStep.Why -> ExtraStep.Why
        }
    }

    /** One step back; false on the first step, where Back leaves the form. */
    fun previous(): Boolean {
        step = when (step) {
            ExtraStep.When -> return false
            ExtraStep.Teacher -> ExtraStep.When
            ExtraStep.Why -> if (office) ExtraStep.Teacher else ExtraStep.When
        }
        return true
    }

    /** A refusal keeps every value; a 409 with findings puts them back on the first step, where they belong. */
    fun refused(p: ApiProblem) {
        problem = p
        p.check?.let {
            check = it
            if (it.blocked) step = ExtraStep.When
        }
    }
}
