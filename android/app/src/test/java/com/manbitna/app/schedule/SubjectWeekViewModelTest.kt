package com.manbitna.app.schedule

import com.manbitna.app.api.CalendarDay
import com.manbitna.app.api.CalendarDayException
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.GroupSummary
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ProjectedSlot
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.SubjectKind
import com.manbitna.app.api.TimetableSummary
import com.manbitna.app.api.WeekSubject
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 019 T040: a subject's week, a refusal read as unavailable, the office's draft switch, overlaps and links. */
class SubjectWeekViewModelTest {
    private val firstA = GroupRef("g-1", "الأولى أ")
    private val arabic = GroupRef("g-2", "العربية للمبتدئين")
    private val pupil = WeekSubject(SubjectKind.Student, "st-1")

    @Test
    fun aPupilInTwoGroupsSeesBothAndTheirOverlap() = runBlocking {
        val api = FakeSchedulingApi()
        val a = SessionView("s-1", firstA, "2026-12-13", "08:00", "09:00", "scheduled", teacher = NamedRef("t-1", "أمينة"))
        val b = SessionView("s-2", arabic, "2026-12-13", "08:30", "09:30", "scheduled", room = NamedRef("r-1", "غرفة ١"))
        val later = SessionView("s-3", firstA, "2026-12-14", "08:00", "09:00", "scheduled")
        api.subjectSessions[pupil] = listOf(later, b, a)
        api.calendarWeek.add(CalendarDay("2026-12-16", rest = false, teaching = true, exceptions = listOf(CalendarDayException("holiday", "عيد", null))))

        val vm = SubjectWeekViewModel(api)
        assertTrue(vm.load(pupil, "2026-12-13", "2026-12-20"))
        assertEquals(Answer.Received, vm.answer)
        assertEquals(listOf("s-1", "s-2", "s-3"), vm.sessions.map { it.id })
        assertEquals(setOf("s-1", "s-2"), overlappingIds(vm.sessions))
        assertEquals(1, vm.days.size)
        // The office links to every group, teacher and room met; a teacher only to the groups they teach.
        assertEquals(listOf("g-1", "g-2", "t-1", "r-1"), subjectLinks(vm.sessions, null, office = true).map { it.first.id })
        assertEquals(listOf("g-2"), subjectLinks(vm.sessions, setOf("g-2"), office = false).map { it.first.id })
    }

    @Test
    fun aRefusedSubjectIsUnavailableNeverAnEmptyWeek() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = SubjectWeekViewModel(api)
        assertFalse(vm.load(WeekSubject(SubjectKind.Group, "g-9"), "2026-12-13", "2026-12-20"))
        assertEquals(Answer.Unavailable, vm.answer)
        assertEquals(403, vm.problem?.status)
        assertTrue(vm.sessions.isEmpty())
    }

    @Test
    fun theOfficeReadsAnOpenDraftAsTheWeekAndATeacherReadsTheirGroups() = runBlocking {
        val api = FakeSchedulingApi()
        val group = WeekSubject(SubjectKind.Group, "g-1")
        api.timetables.add(TimetableSummary("tt-1", "regular", "المعتمد", "published", "2026-09-01", null, null, 3, null, null))
        api.timetables.add(TimetableSummary("tt-2", "special", "أسبوع الامتحانات", "draft", "2026-12-13", "2026-12-20", null, 1, null, null))
        api.projections["tt-2"] = listOf(ProjectedSlot("2026-12-16", "12:00", "13:00", firstA, NamedRef("t-1", "أمينة"), null))
        api.groups.add(GroupSummary("g-1", "p-1", "البرنامج", "term-1", "الفصل الأول", "الأولى أ", null, 10, false))

        val office = SubjectWeekViewModel(api)
        office.loadContext(office = true)
        assertEquals(listOf("tt-2"), office.drafts.map { it.id })
        assertTrue(office.load(group, "2026-12-13", "2026-12-20", draftId = "tt-2"))
        assertEquals(listOf("2026-12-16" to "12:00"), office.sessions.map { it.sessionDate to it.startTime })

        val teacher = SubjectWeekViewModel(api)
        teacher.loadContext(office = false)
        assertTrue(teacher.drafts.isEmpty())
        assertEquals(setOf("g-1"), teacher.linkableGroups)
    }
}
