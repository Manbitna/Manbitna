package com.manbitna.app.schedule

import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.OfficeToday
import com.manbitna.app.api.SessionChangeMark
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.TodayCounts
import com.manbitna.app.api.TodayGroup
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** T109 (US6): next session first, week list with changes marked, guardian child week, office today. */
class ScheduleViewModelTest {

    @Test
    fun teacherHomeSelectsNextNonCancelledSessionFirstAndKeepsChangeMarks() = runBlocking {
        val api = FakeSchedulingApi()
        val earlier = SessionView("s-0", GroupRef("g-1", "الأولى أ"), "2026-12-06", "08:00", "09:00", "scheduled")
        val cancelled = SessionView("s-1", GroupRef("g-2", "الثانية ب"), "2026-12-06", "09:30", "10:30", "cancelled", cancelReason = "office", cancelNote = "عطلة طارئة")
        val next = SessionView(
            id = "s-2",
            group = GroupRef("g-3", "الثالثة أ"),
            sessionDate = "2026-12-06",
            startTime = "10:00",
            endTime = "11:00",
            status = "changed",
            room = NamedRef("rm-3", "غرفة ٣"),
            changes = listOf(SessionChangeMark(field = "room", usualRoom = "غرفة ١")),
        )
        api.mySessions.addAll(listOf(next, earlier, cancelled))

        val vm = ScheduleViewModel(api)
        vm.loadTeacherSchedule(from = "2026-12-06", to = "2026-12-13", nowDate = "2026-12-06", nowTime = "09:15")
        assertEquals("s-2", vm.nextSession?.id)
        assertEquals(listOf("s-0", "s-1", "s-2"), vm.teacherSessions.map { it.id })
        assertEquals("غرفة ١", vm.nextSession?.changes?.single()?.usualRoom)
    }

    @Test
    fun guardianChildWeekReturnsOwnChildAndRefusesUnrelatedChildWithoutLeak() = runBlocking {
        val api = FakeSchedulingApi()
        val salmaSession = SessionView("s-10", GroupRef("g-2", "الثانية ب"), "2026-12-06", "08:00", "09:00", "scheduled")
        api.studentSessions["stu-salma"] = listOf(salmaSession)

        val vm = ScheduleViewModel(api)
        assertTrue(vm.loadChildWeek("stu-salma", "2026-12-06", "2026-12-13"))
        assertEquals(1, vm.childSessions.size)

        assertFalse(vm.loadChildWeek("stu-other", "2026-12-06", "2026-12-13"))
        assertTrue("forbidden child clears previous rows", vm.childSessions.isEmpty())
        assertEquals(403, vm.problem?.status)
    }

    @Test
    fun officeTodayListsGroupsAndNeedsTeacher() = runBlocking {
        val api = FakeSchedulingApi()
        val uncovered = SessionView("s-9", GroupRef("g-4", "العربية"), "2026-12-06", "14:00", "15:00", "scheduled", needsTeacher = "teacher_ended")
        api.officeToday = OfficeToday(
            date = "2026-12-06",
            isTeachingDay = true,
            closure = null,
            groups = listOf(TodayGroup(GroupRef("g-4", "العربية"), listOf(uncovered))),
            needsTeacher = listOf(uncovered),
            counts = TodayCounts(scheduled = 1),
        )

        val vm = ScheduleViewModel(api)
        vm.loadOfficeToday("2026-12-06")
        assertEquals(1, vm.officeToday?.groups?.size)
        assertEquals("teacher_ended", vm.officeToday?.needsTeacher?.single()?.needsTeacher)
    }
}
