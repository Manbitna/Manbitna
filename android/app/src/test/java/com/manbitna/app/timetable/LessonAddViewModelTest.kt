package com.manbitna.app.timetable

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.ChangePreview
import com.manbitna.app.api.CheckResult
import com.manbitna.app.api.ConfirmChange
import com.manbitna.app.api.ExtraSession
import com.manbitna.app.api.ExtraSessionAdded
import com.manbitna.app.api.ExtraSessionInput
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.FreeTeacher
import com.manbitna.app.api.LessonChange
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.ScopePreview
import com.manbitna.app.api.SessionType
import com.manbitna.app.api.TimetableChange
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.api.lessonChangeJson
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 066 T071 (US3, FR-026, FR-027): once is an extra session (039), every week joins the timetable. */
@RunWith(RobolectricTestRunner::class) // org.json
@Config(sdk = [34])
class LessonAddViewModelTest {

    private class Api : FakeSchedulingApi() {
        val extras = mutableListOf<ExtraSessionInput>()
        val confirmed = mutableListOf<ConfirmChange>()
        var block: ApiProblem? = null

        override suspend fun listExtraSessionTypes(all: Boolean) = listOf(SessionType("ty-1", "تدارك", null, true))
        override suspend fun checkExtraSession(input: ExtraSessionInput) =
            CheckResult(emptyList(), emptyList(), listOf(FreeTeacher("t-1", "أمينة", true, null, groupTeacher = true)))

        override suspend fun addExtraSession(input: ExtraSessionInput): ExtraSessionAdded {
            extras.add(input)
            return ExtraSessionAdded.Draft("x")
        }

        override suspend fun previewTimetableChange(change: LessonChange) = ChangePreview(
            emptyList(), emptyList(), ScopePreview(false, "2027-01-12"), ScopePreview(true, "2027-01-12"),
        )

        override suspend fun applyTimetableChange(change: ConfirmChange): TimetableChange {
            confirmed.add(change)
            block?.let { block = null; throw ProblemException(it) }
            return TimetableChange("c-1", "add", "weekly", "", "", "", canUndo = true)
        }
    }

    private suspend fun filled(api: Api) = LessonAddViewModel(api, "2027-01-12").apply {
        load()
        groupId = "g-1"
        pickStart("14:00")
        refresh()
    }

    @Test
    fun onceIsAnExtraSessionWithItsTypeNoteAndTheGroupsTeacher() = runBlocking {
        val api = Api()
        val vm = filled(api)
        assertEquals("15:00", vm.end)
        assertEquals("ty-1", vm.typeId)
        assertEquals("t-1", vm.shownTeacher)
        vm.note = " أحضروا الكراس "
        assertTrue(vm.canConfirm)

        assertNotNull(vm.confirm())
        val sent = api.extras.single()
        assertEquals("t-1", sent.teacherId)
        assertEquals("أحضروا الكراس", sent.note)
        assertFalse(sent.draft)
        assertTrue(api.confirmed.isEmpty())
    }

    @Test
    fun everyWeekIsAPreviewedChangeAndARetryKeepsItsClientId() = runBlocking {
        val api = Api()
        val vm = filled(api)
        vm.weekly = true
        assertFalse("nothing until the school has previewed it", vm.canConfirm)
        vm.roomId = "r-1"
        vm.refresh()
        assertTrue(vm.canConfirm)

        api.block = TransportFailure.Offline.problem()
        assertNull(vm.confirm())
        assertEquals(0, vm.problem?.status)
        assertEquals("c-1", vm.confirm()?.change?.id)
        assertEquals(api.confirmed[0].clientId, api.confirmed[1].clientId)
        assertEquals("weekly", api.confirmed[0].scope)
        assertEquals(LessonChange("add", groupId = "g-1", date = "2027-01-12", start = "14:00", end = "15:00", roomId = "r-1"), api.confirmed[0].change)
        assertTrue(api.extras.isEmpty())
        assertFalse(lessonChangeJson(api.confirmed[0].change).has("sessionId"))
    }

    @Test
    fun anUnfinishedFormAsksNothing() = runBlocking {
        val vm = LessonAddViewModel(Api(), "2027-01-12")
        vm.load()
        vm.refresh()
        assertNull(vm.check)
        assertFalse(vm.canConfirm)
    }
}
