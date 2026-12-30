package com.manbitna.app.changes

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.SessionChange
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.CalendarException
import com.manbitna.app.api.ChangesPreview
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionCounts
import com.manbitna.app.api.SessionView
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** T094 (US5): change sheet kinds, reason required, drafts to publish, preview and publish. */
class ChangesViewModelTest {

    @Test
    fun supportsAllSixKindsAndEnforcesRequiredReason() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = ChangesViewModel(api)

        assertEquals(listOf("room", "time", "teacher", "cancel", "restore", "add"), ChangesViewModel.ALL_KINDS)
        assertFalse(vm.isReasonValid(""))
        assertFalse(vm.isReasonValid("ab"))
        assertTrue(vm.isReasonValid("صيانة"))

        val rejected = vm.draftChange(kind = "room", sessionId = "s-1", reason = "  ", roomId = "rm-3")
        assertFalse(rejected)
        assertEquals("validation_failed", vm.problem?.code)
        assertTrue(api.sessionChanges.isEmpty())
    }

    @Test
    fun draftsPreviewAndPublishTogetherWithHolidayException() = runBlocking {
        val api = FakeSchedulingApi()
        api.sessions.add(SessionView("s-1", GroupRef("g-1", "العربية"), "2026-12-09", "10:00", "11:00", "scheduled"))
        api.exceptions.add(CalendarException("ex-1", "holiday", "عطلة الخريف", "2026-12-14", "2026-12-19", null, "draft"))
        api.changesPreview = ChangesPreview(
            publication = null,
            sessionChanges = emptyList(),
            calendarExceptions = api.exceptions.toList(),
            teachers = emptyList(),
            groups = listOf(GroupRef("g-1", "العربية")),
            studentCount = 12,
            guardianCount = 10,
            sessions = SessionCounts(toUpdate = 1, toCancel = 5),
            affectedFrom = "2026-12-09",
            affectedTo = "2026-12-19",
        )

        val vm = ChangesViewModel(api)
        vm.load("2026-12-06", "2026-12-13")
        assertTrue(vm.draftChange(kind = "room", sessionId = "s-1", reason = "صيانة الغرفة", roomId = "rm-3"))
        assertEquals(1, vm.draftChanges.size)
        assertEquals(1, vm.draftExceptions.size)

        assertTrue(vm.previewPublish())
        assertEquals(12, vm.preview?.studentCount)
        assertEquals(5, vm.preview?.sessions?.toCancel)

        assertTrue(vm.publishSelected())
        assertNotNull(vm.lastPublished)
        assertTrue("published drafts leave draft queue", vm.draftChanges.isEmpty())
        assertTrue("published exception leaves draft queue", vm.draftExceptions.isEmpty())
    }

    private val lesson = SessionView(
        "s-1", GroupRef("g-1", "العربية"), "2026-12-09", "10:00", "11:00", "scheduled",
        room = NamedRef("rm-1", "غرفة 1"), teacher = NamedRef("st-1", "أمينة"),
    )

    /** 003 FR-024: every value that differs is drafted, and nothing else. */
    @Test
    fun draftsEveryValueThatDiffers() = runBlocking {
        val api = FakeSchedulingApi()
        val vm = ChangesViewModel(api)
        assertTrue(ChangesViewModel.changedKinds(lesson, "rm-1", "st-1", "10:00", "11:00").isEmpty())

        assertTrue(vm.changeSession(lesson, "تبديل", "rm-1", "st-2", "10:30", "11:30"))
        assertEquals(listOf("time", "teacher"), vm.draftChanges.map { it.kind })
        assertEquals(vm.draftChanges.map { it.id }.toSet(), vm.selectedChangeIds)
    }

    /** A refusal half way leaves no draft behind, so trying again never drafts twice. */
    @Test
    fun aRefusedValueTakesBackTheOthers() = runBlocking {
        val api = object : FakeSchedulingApi() {
            override suspend fun draftSessionChange(
                kind: String, sessionId: String?, reason: String, roomId: String?, startTime: String?, endTime: String?,
                teacherId: String?, groupId: String?, sessionDate: String?,
            ): SessionChange {
                if (kind == "teacher") throw ProblemException(ApiProblem(409, "teacher_inactive", "غادر"))
                return super.draftSessionChange(kind, sessionId, reason, roomId, startTime, endTime, teacherId, groupId, sessionDate)
            }
        }
        val vm = ChangesViewModel(api)
        assertFalse(vm.changeSession(lesson, "تبديل", "", "st-2", "10:00", "11:00"))
        assertEquals("teacher_inactive", vm.problem?.code)
        assertEquals(listOf("discarded"), api.sessionChanges.map { it.status })
    }

    /** 003 FR-025: the guardians are told unless it is unticked, for this publication only. */
    @Test
    fun publishingTellsTheFamiliesUnlessUnticked() = runBlocking {
        val told = mutableListOf<Boolean>()
        val api = object : FakeSchedulingApi() {
            override suspend fun publishChanges(sessionChangeIds: List<String>, calendarExceptionIds: List<String>, notifyFamilies: Boolean): ChangesPreview {
                told += notifyFamilies
                return ChangesPreview(null, emptyList(), emptyList(), emptyList(), emptyList(), 0, 0, SessionCounts(), "", "")
            }
        }
        val vm = ChangesViewModel(api)
        vm.notifyFamilies = false
        assertTrue(vm.publishSelected())
        assertTrue(vm.publishSelected())
        assertEquals(listOf(false, true), told)
    }
}
