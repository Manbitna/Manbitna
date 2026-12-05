package com.manbitna.app.schedule

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.api.SessionView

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

    fun clearProblem() {
        problem = null
    }

    /**
     * Loads the teacher's sessions for `[from, to)` and selects the next upcoming non-cancelled
     * session relative to `(nowDate, nowTime)` so the teacher's home puts it first (SC-005).
     */
    suspend fun loadTeacherSchedule(
        from: String,
        to: String,
        nowDate: String = from,
        nowTime: String = "00:00",
    ) = runCatchingProblem {
        val loaded = api.getMySessions(from, to)
            .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
        teacherSessions = loaded
        nextSession = loaded.firstOrNull { s ->
            s.status != "cancelled" &&
                (s.sessionDate > nowDate || (s.sessionDate == nowDate && s.endTime > nowTime))
        }
    }

    /** Loads a student's or guardian child's week; clears stale rows on 403 so nothing leaks. */
    suspend fun loadChildWeek(studentId: String, from: String, to: String): Boolean {
        loading = true
        problem = null
        return try {
            childSessions = api.getStudentSessions(studentId, from, to)
                .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
            true
        } catch (e: ProblemException) {
            childSessions = emptyList()
            problem = e.problem
            false
        } finally {
            loading = false
        }
    }

    suspend fun loadOfficeToday(date: String? = null) = runCatchingProblem {
        officeToday = api.getOfficeToday(date)
    }

    /** Loads the teacher's sessions for the week `[from, to)` shown as a week table. */
    suspend fun loadTeacherWeek(from: String, to: String) = runCatchingProblem {
        teacherWeek = api.getMySessions(from, to)
            .sortedWith(compareBy<SessionView> { it.sessionDate }.thenBy { it.startTime })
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
}
