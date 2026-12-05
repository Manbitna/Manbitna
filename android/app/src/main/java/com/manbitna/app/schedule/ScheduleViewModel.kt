package com.manbitna.app.schedule

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.transportFailureOf
import kotlinx.coroutines.CancellationException

/**
 * What a screen may say about data it asked the school for (015 FR-039). While the request is out
 * nothing is claimed. Once the school has answered, a list can honestly be empty. When the school
 * did not answer and nothing is known, the screen says the data is unavailable: it never states
 * that the week is empty.
 */
enum class Answer { Pending, Received, Unavailable }

/**
 * Thin state holder for US6 personal schedules:
 * - Teacher home (next session first + week list with changes marked)
 * - Student week and Guardian child week (server re-checks reach on every read)
 * - Office today (groups in time order, closure banner, needs-a-teacher list)
 */
class ScheduleViewModel(private val api: SchedulingApi) {
    var loading by mutableStateOf(false)
        private set
    var teacherSessions by mutableStateOf<List<SessionView>>(emptyList())
        private set
    var nextSession by mutableStateOf<SessionView?>(null)
        private set
    var childSessions by mutableStateOf<List<SessionView>>(emptyList())
        private set
    var officeToday by mutableStateOf<OfficeToday?>(null)
        private set
    /** The teacher's sessions for the whole school week shown on the home timetable (015 FR-033). */
    var teacherWeek by mutableStateOf<List<SessionView>>(emptyList())
        private set
    var problem by mutableStateOf<ApiProblem?>(null)
        private set

    /** Whether the school has answered for the teacher's upcoming sessions: the next session and, without a school week, the week. */
    var teacherScheduleAnswer by mutableStateOf(Answer.Pending)
        private set

    /** Whether the school has answered for the week shown as a table. */
    var teacherWeekAnswer by mutableStateOf(Answer.Pending)
        private set

    fun clearProblem() {
        problem = null
    }

    /**
     * Loads the teacher's sessions for `[from, to)` and selects the next upcoming non-cancelled
     * session relative to `(nowDate, nowTime)` so the teacher's home puts it first (SC-005).
     * A failed load leaves [teacherScheduleAnswer] unavailable (or the earlier answer in place),
     * so an unreachable school is never shown as a week without sessions.
     */
    suspend fun loadTeacherSchedule(
        from: String,
        to: String,
        nowDate: String = from,
        nowTime: String = "00:00",
    ): Boolean {
        val before = teacherScheduleAnswer
        if (before != Answer.Received) teacherScheduleAnswer = Answer.Pending
        val ok = runCatchingProblem {
            val loaded = api.getMySessions(from, to)
                .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
            teacherSessions = loaded
            nextSession = loaded.firstOrNull { s ->
                s.status != "cancelled" &&
                    (s.sessionDate > nowDate || (s.sessionDate == nowDate && s.endTime > nowTime))
            }
        }
        teacherScheduleAnswer = settled(before, ok)
        return ok
    }

    /** Whether the school has answered for the child's week last requested. */
    var childWeekAnswer by mutableStateOf(Answer.Pending)
        private set

    /** Loads a student's or guardian child's week; clears stale rows on 403 so nothing leaks. */
    suspend fun loadChildWeek(studentId: String, from: String, to: String): Boolean {
        loading = true
        problem = null
        childWeekAnswer = Answer.Pending
        return try {
            childSessions = api.getStudentSessions(studentId, from, to)
                .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
            childWeekAnswer = Answer.Received
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            childSessions = emptyList()
            problem = problemOf(e)
            childWeekAnswer = Answer.Unavailable
            false
        } finally {
            loading = false
        }
    }

    suspend fun loadOfficeToday(date: String? = null) = runCatchingProblem {
        officeToday = api.getOfficeToday(date)
    }

    /** Loads the teacher's sessions for the week `[from, to)` shown as a week table. */
    suspend fun loadTeacherWeek(from: String, to: String): Boolean {
        val before = teacherWeekAnswer
        if (before != Answer.Received) teacherWeekAnswer = Answer.Pending
        val ok = runCatchingProblem {
            teacherWeek = api.getMySessions(from, to)
                .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
        }
        teacherWeekAnswer = settled(before, ok)
        return ok
    }

    /** An answer already received stays (with the failure beside it); otherwise a failure is "unavailable". */
    private fun settled(before: Answer, ok: Boolean): Answer = when {
        ok || before == Answer.Received -> Answer.Received
        else -> Answer.Unavailable
    }

    private suspend fun runCatchingProblem(block: suspend () -> Unit): Boolean {
        loading = true
        problem = null
        return try {
            block()
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            problem = problemOf(e)
            false
        } finally {
            loading = false
        }
    }

    /**
     * The problem a failure stands for: the school's own answer, or, when the school did not
     * answer (no connection, no answer in time, an unreadable answer), a transport problem that
     * the screen reports in the person's language. It is never a crash and never an empty list.
     */
    private fun problemOf(error: Exception): ApiProblem =
        (error as? ProblemException)?.problem
            ?: transportFailureOf(error)?.problem()
            ?: ApiProblem(status = 0, code = "unexpected_response", title = "")
}
