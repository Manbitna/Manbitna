package com.manbitna.app.students.progress

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.LessonInput
import com.manbitna.app.api.LessonValues
import com.manbitna.app.api.PassageChoice
import com.manbitna.app.api.PassageOptions
import com.manbitna.app.api.PassageRef
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.ProgressApi
import com.manbitna.app.api.RecitationPupil
import com.manbitna.app.api.RecitationSheet
import com.manbitna.app.api.RecordedLesson
import com.manbitna.app.ui.FailureKind
import com.manbitna.app.ui.classifyFailure
import java.util.UUID
import kotlinx.coroutines.CancellationException

/** Why a save did not go through, when no single field is to blame. */
internal sealed interface SaveProblem {
    /** No answer from the school: it may have been recorded, and sending again with the same id is safe (029 FR-035). */
    data object NotSaved : SaveProblem
    /** The id already stands for a lesson with other values. */
    data object Reused : SaveProblem
    data class Refused(val error: Throwable) : SaveProblem
}

/**
 * What the teacher typed for one lesson, correction, void or practice, with the id that names it. Everything stays
 * until the school has answered yes; nothing is queued in the background (029 FR-035, FR-036).
 */
internal class LessonDraft(
    date: String = "",
    choice: PassageChoice? = null,
    private val newId: () -> String = { UUID.randomUUID().toString() },
) {
    var id by mutableStateOf(newId())
        private set
    var date by mutableStateOf(date)
    var kind by mutableStateOf("new")
    var choice by mutableStateOf(choice)
    /** The page and verse fields are open. */
    var choosing by mutableStateOf(choice == null)
    var page by mutableStateOf("")
    var surah by mutableStateOf("")
    var from by mutableStateOf("")
    var to by mutableStateOf("")
    var mark by mutableStateOf("")
    var errors by mutableStateOf("")
    var prompts by mutableStateOf("")
    var target by mutableStateOf("")
    var count by mutableStateOf("")
    var reason by mutableStateOf("")
    var saving by mutableStateOf(false)
        private set
    /** The server's words for each refused field. */
    var refused by mutableStateOf<Map<String, String>>(emptyMap())
        private set
    var problem by mutableStateOf<SaveProblem?>(null)
        private set

    /** A page or verses typed in the open chooser replace the proposed passage. */
    val typedPassage: Boolean get() = choosing && listOf(page, surah, from, to).any { it.isNotBlank() }

    fun fill(values: LessonValues) {
        date = values.date
        kind = values.kind
        mark = values.mark?.toString().orEmpty()
        errors = values.errors.toString()
        prompts = values.prompts.toString()
        target = values.target.toString()
    }

    fun input(on: String = date): LessonInput {
        val typed = typedPassage
        return LessonInput(
            date = on, kind = kind,
            passage = choice?.passage?.takeIf { !typed },
            page = number(page).takeIf { typed }, surah = number(surah).takeIf { typed },
            from = number(from).takeIf { typed }, to = number(to).takeIf { typed },
            mark = number(mark), errors = number(errors), prompts = number(prompts), target = number(target),
        )
    }

    /** Moves to a neighbour at once, then asks the school for what lies around it. */
    suspend fun step(api: ProgressApi, studentId: String, to: PassageRef) {
        val before = choice
        val back = before?.let { PassageRef(it.passage, it.label) }
        val moved = PassageChoice(
            to.passage, to.label,
            previous = back.takeIf { before?.next == to }, next = back.takeIf { before?.previous == to },
        )
        choice = moved
        val around = try {
            api.passages(studentId, to.passage).selected
        } catch (c: CancellationException) {
            throw c
        } catch (_: Exception) {
            null // The way back is known; the school names the other neighbour on the next step.
        }
        if (around != null && choice === moved) choice = around
    }

    /** Sends under this draft's id; true once the school has it. */
    suspend fun send(write: suspend (id: String) -> Unit): Boolean {
        if (saving) return false
        saving = true
        refused = emptyMap()
        problem = null
        try {
            write(id)
            return true
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            val answer = (e as? ProblemException)?.problem
            when {
                answer?.status == 422 && answer.errors.isNotEmpty() -> refused = answer.errors
                answer?.status == 409 -> {
                    id = newId()
                    problem = SaveProblem.Reused
                }
                classifyFailure(e) in setOf(FailureKind.Offline, FailureKind.Timeout, FailureKind.Unrecognized) -> problem = SaveProblem.NotSaved
                else -> problem = SaveProblem.Refused(e)
            }
            return false
        } finally {
            saving = false
        }
    }
}

/** A typed number; -1 for text that is none, which the school refuses at its field. */
internal fun number(text: String): Int? = text.trim().ifEmpty { null }?.let { it.toIntOrNull() ?: -1 }

/** The class sheet (029 FR-032 to FR-036): each pupil has a draft of their own, so one refusal touches no other. */
internal class RecitationViewModel(
    private val api: ProgressApi,
    private val groupId: String,
    private val newId: () -> String = { UUID.randomUUID().toString() },
) {
    var sheet by mutableStateOf<RecitationSheet?>(null)
        private set
    var failure by mutableStateOf<Throwable?>(null)
        private set
    /** The pupil whose fields are on show. */
    var open by mutableStateOf<String?>(null)
        private set
    /** The pupil a save led to: their mark takes the keyboard. */
    var advancedTo by mutableStateOf<String?>(null)
        private set
    val drafts = mutableStateMapOf<String, LessonDraft>()
    /** Null is today. */
    private var date: String? = null
    private var asked = 0

    suspend fun load() {
        val mine = ++asked
        failure = null
        try {
            val answer = api.recitation(groupId, date)
            if (mine != asked) return
            val first = sheet?.date != answer.date
            sheet = answer
            if (first) show(answer.pupils.firstOrNull(::waiting)?.studentId)
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            if (mine == asked) failure = e
        }
    }

    /** What was typed stays with its pupil and goes to the new date. */
    suspend fun setDate(day: String) {
        date = day
        load()
    }

    fun toggle(studentId: String) {
        advancedTo = null
        show(studentId.takeIf { open != it })
    }

    /** No fields for an absent pupil, unless the refusal has to stand beside what was typed. */
    fun writable(pupil: RecitationPupil): Boolean = !pupil.absent || drafts[pupil.studentId]?.refused?.isNotEmpty() == true

    /** The unit about to be given to the pupils who have none, and how many verses when it counts them. */
    var groupUnit by mutableStateOf("")
    var groupSize by mutableStateOf("")
    var groupSaving by mutableStateOf(false)
        private set

    suspend fun applyGroupUnit() {
        if (groupUnit.isEmpty() || groupSaving) return
        groupSaving = true
        try {
            api.setGroupUnit(groupId, groupUnit, groupSize.toIntOrNull().takeIf { groupUnit == "verses" })
            load()
        } catch (c: CancellationException) {
            throw c
        } catch (e: Exception) {
            failure = e
        } finally {
            groupSaving = false
        }
    }

    suspend fun save(studentId: String) {
        val draft = drafts[studentId] ?: return
        val day = sheet?.date ?: return
        val label = draft.choice?.label?.takeIf { !draft.typedPassage }.orEmpty()
        val id = draft.id
        if (!draft.send { api.record(studentId, it, draft.input(day)) }) {
            // The pupil was marked absent meanwhile, or the lesson is there with other values: show it.
            if ("date" in draft.refused || draft.problem == SaveProblem.Reused) load()
            return
        }
        drafts.remove(studentId)
        sheet?.takeIf { it.date == day }?.let { shown ->
            sheet = shown.copy(
                pupils = shown.pupils.map {
                    if (it.studentId == studentId) it.copy(recorded = listOf(RecordedLesson(id, label, null)) + it.recorded) else it
                },
            )
        }
        if (open == studentId) {
            val next = sheet?.pupils.orEmpty().dropWhile { it.studentId != studentId }.drop(1).firstOrNull(::waiting)?.studentId
            show(next)
            advancedTo = next
        }
        // The school's own line for what was recorded, and the pupil's next passage.
        load()
    }

    private fun waiting(pupil: RecitationPupil): Boolean = writable(pupil) && (pupil.recorded.isEmpty() || pupil.studentId in drafts)

    private fun show(studentId: String?) {
        open = studentId
        val pupil = sheet?.pupils?.firstOrNull { it.studentId == studentId } ?: return
        if (writable(pupil)) drafts.getOrPut(pupil.studentId) { LessonDraft(choice = pupil.suggested, newId = newId) }
    }
}

/** One sheet over a pupil's progress: a new lesson, or the correction, void or practice of [lesson]. */
internal class RecordTask(val kind: Kind, val draft: LessonDraft, val lesson: String? = null, val about: String = "", val assigned: Boolean = false) {
    enum class Kind { Record, Correct, Void, Practise }

    /** The kinds and surahs of the lesson fields; null until the school has answered. */
    var options by mutableStateOf<PassageOptions?>(null)
    var failure by mutableStateOf<Throwable?>(null)
}
