package com.manbitna.app.schedule

import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.R
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.TransportFailure
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.UnknownHostException

/**
 * 015 FR-039. A schedule the school did not answer for is "unavailable", never an empty week:
 * only an answer from the school may say there is nothing. A cold start without a connection
 * must therefore not read as "no session this week".
 */
class ScheduleAnswerTest {
    private val firstLesson = SessionView("s-1", GroupRef("g-1", "الأولى أ"), "2026-12-06", "08:00", "09:00", "scheduled")
    private val offline = TransportFailure.Offline.problem()

    private suspend fun ScheduleViewModel.loadBoth() {
        loadTeacherSchedule("2026-12-06", "2026-12-13", "2026-12-06", "07:30")
        loadTeacherWeek("2026-12-06", "2026-12-13")
    }

    @Test
    fun coldStartWithoutTheSchoolIsUnavailableNotAnEmptyWeek() = runBlocking {
        val api = FakeSchedulingApi().apply { problems["getMySessions"] = offline }
        val vm = ScheduleViewModel(api)
        assertEquals("nothing is claimed before the first request ends", Answer.Pending, vm.teacherScheduleAnswer)

        assertFalse(vm.loadTeacherSchedule("2026-12-06", "2026-12-13", "2026-12-06", "07:30"))
        assertFalse(vm.loadTeacherWeek("2026-12-06", "2026-12-13"))

        assertEquals(Answer.Unavailable, vm.teacherScheduleAnswer)
        assertEquals(Answer.Unavailable, vm.teacherWeekAnswer)
        assertNull(vm.nextSession)
        assertEquals(TransportFailure.Offline.code, vm.problem?.code)
    }

    @Test
    fun anAnswerWithNoSessionsIsAValidEmptyWeek() = runBlocking {
        val vm = ScheduleViewModel(FakeSchedulingApi())

        vm.loadBoth()

        assertEquals(Answer.Received, vm.teacherScheduleAnswer)
        assertEquals(Answer.Received, vm.teacherWeekAnswer)
        assertNull(vm.nextSession)
        assertTrue(vm.teacherWeek.isEmpty())
        assertNull(vm.problem)
    }

    @Test
    fun aFailedRefreshKeepsWhatTheSchoolAlreadyAnswered() = runBlocking {
        val api = FakeSchedulingApi().apply { mySessions.add(firstLesson) }
        val vm = ScheduleViewModel(api)
        vm.loadBoth()
        api.problems["getMySessions"] = TransportFailure.Timeout.problem()

        assertFalse(vm.loadTeacherSchedule("2026-12-06", "2026-12-13", "2026-12-06", "07:30"))

        assertEquals("what was answered stays, with the failure beside it", Answer.Received, vm.teacherScheduleAnswer)
        assertEquals("s-1", vm.nextSession?.id)
        assertEquals(TransportFailure.Timeout.code, vm.problem?.code)
    }

    @Test
    fun retryAfterAnUnavailableStartReceivesTheWeek() = runBlocking {
        val api = FakeSchedulingApi().apply {
            mySessions.add(firstLesson)
            problems["getMySessions"] = offline
        }
        val vm = ScheduleViewModel(api)
        vm.loadBoth()
        assertEquals(Answer.Unavailable, vm.teacherScheduleAnswer)

        api.problems.clear()
        vm.loadBoth()

        assertEquals(Answer.Received, vm.teacherScheduleAnswer)
        assertEquals(Answer.Received, vm.teacherWeekAnswer)
        assertEquals("s-1", vm.nextSession?.id)
        assertEquals(listOf("s-1"), vm.teacherWeek.map { it.id })
        assertNull(vm.problem)
    }

    @Test
    fun aRawNetworkExceptionIsReportedAsAProblemAndNeverThrown() = runBlocking {
        val api = object : FakeSchedulingApi() {
            override suspend fun getMySessions(from: String, to: String): List<SessionView> =
                throw UnknownHostException("manbitna.com")
        }
        val vm = ScheduleViewModel(api)

        assertFalse(vm.loadTeacherSchedule("2026-12-06", "2026-12-13"))

        assertEquals(Answer.Unavailable, vm.teacherScheduleAnswer)
        assertEquals(TransportFailure.Offline.code, vm.problem?.code)
    }

    @Test
    fun anUnexpectedExceptionIsReportedAsAnUnrecognizedProblemWithNoText() = runBlocking {
        val api = object : FakeSchedulingApi() {
            override suspend fun getMySessions(from: String, to: String): List<SessionView> =
                throw IllegalStateException("boom: raw diagnostic")
        }
        val vm = ScheduleViewModel(api)

        assertFalse(vm.loadTeacherWeek("2026-12-06", "2026-12-13"))

        assertEquals(Answer.Unavailable, vm.teacherWeekAnswer)
        assertEquals("the exception text is never carried to the screen", "", vm.problem?.title)
    }

    @Test
    fun aChildWeekIsEmptyOnlyWhenTheSchoolSaidSo() = runBlocking {
        val api = FakeSchedulingApi().apply { studentSessions["stu-1"] = emptyList() }
        val vm = ScheduleViewModel(api)
        assertEquals(Answer.Pending, vm.childWeekAnswer)

        assertTrue(vm.loadChildWeek("stu-1", "2026-12-06", "2026-12-13"))
        assertEquals(Answer.Received, vm.childWeekAnswer)

        api.problems["getStudentSessions"] = offline
        assertFalse(vm.loadChildWeek("stu-1", "2026-12-06", "2026-12-13"))
        assertEquals(Answer.Unavailable, vm.childWeekAnswer)
        assertTrue("stale rows never stand in for the child's week", vm.childSessions.isEmpty())
    }

    /** 167 item 8: the week says «أُرسل» and the red «متأخر», as «اليوم» does. */
    @Test
    fun theWeekUsesTheWordsAndColoursOfToday() {
        assertEquals(MbStatusKind.Absent to R.string.outstanding_overdue, sessionTagLook(SessionTag.Late))
        assertEquals(MbStatusKind.Present to R.string.register_status_submitted, sessionTagLook(SessionTag.Done))
    }
}
