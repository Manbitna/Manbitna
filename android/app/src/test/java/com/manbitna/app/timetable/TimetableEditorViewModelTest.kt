package com.manbitna.app.timetable

import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.PublishPreview
import com.manbitna.app.api.Publication
import com.manbitna.app.api.SessionCounts
import com.manbitna.app.api.TimetableClash
import com.manbitna.app.api.TimetableDetail
import com.manbitna.app.api.TimetableSlot
import com.manbitna.app.api.TimetableSummary
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** T073 (US4): day tabs from first teaching day, slot sheet & gaps, inline server problems, clone as special, preview & publish with progress. */
class TimetableEditorViewModelTest {

    private fun seedDraft(api: FakeSchedulingApi): String {
        val id = "tt-1"
        val summary = TimetableSummary(id, "regular", "الأسبوع العادي", "draft", "2026-12-06", null, null, 2, null, null)
        val slots = listOf(
            TimetableSlot("sl-1", "sk-1", id, "g-1", "الأولى أ", 7, "08:00", "09:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
            TimetableSlot("sl-2", "sk-2", id, "g-3", "الثالثة أ", 7, "10:00", "11:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
        )
        api.timetables.add(summary)
        api.timetableDetails[id] = TimetableDetail(summary, slots, weekOrder = listOf(7, 1, 2, 3, 4))
        return id
    }

    @Test
    fun startsAtSchoolsFirstTeachingDayAndComputesDayGaps() = runBlocking {
        val api = FakeSchedulingApi()
        val id = seedDraft(api)
        val vm = TimetableEditorViewModel(api)

        vm.openVersion(id)
        assertEquals(listOf(7, 1, 2, 3, 4), vm.weekOrder)
        assertEquals(7, vm.selectedWeekday)
        assertEquals(2, vm.slotsForSelectedDay.size)
        assertEquals(listOf(DayGap("09:00", "10:00")), vm.gapsForSelectedDay)
        assertEquals("08:05", TimetableEditorViewModel.stepFiveMinutes("08:00", 5))
    }

    @Test
    fun inlineServerProblemPreservesLocalizedTitleErrorsAndClashes() = runBlocking {
        val api = FakeSchedulingApi()
        val id = seedDraft(api)
        api.problems["addSlot"] = ApiProblem(
            status = 409,
            code = "slot_clash",
            title = "المعلّمة مشغولة في هذا الوقت.",
            errors = mapOf("start_time" to "تعارض في التوقيت"),
            clashes = listOf(TimetableClash(resource = "teacher", resourceName = "أمينة", groupLabel = "الأولى أ", weekday = 7, startTime = "08:00", endTime = "09:00")),
        )
        val vm = TimetableEditorViewModel(api)
        vm.openVersion(id)
        vm.openNewSlotSheet()

        val saved = vm.saveSlot("g-2", 7, "08:30", "09:30", "st-1", "rm-2")
        assertFalse(saved)
        assertTrue("sheet stays open on clash", vm.slotSheetOpen)
        assertEquals("المعلّمة مشغولة في هذا الوقت.", vm.slotProblem?.title)
        assertEquals("تعارض في التوقيت", vm.slotProblem?.errors?.get("start_time"))
        assertEquals(1, vm.slotProblem?.clashes?.size)
    }

    @Test
    fun cloneAsSpecialPreviewPublishAndPollProgress() = runBlocking {
        val api = FakeSchedulingApi()
        val baseId = seedDraft(api)
        val vm = TimetableEditorViewModel(api)

        val special = vm.cloneAsSpecial(baseId, "رمضان", "2027-02-20", "2027-03-13")
        assertNotNull(special)
        assertEquals("special", special!!.kind)
        assertEquals(baseId, special.basedOnId)

        api.publishPreview = PublishPreview(
            timetableId = special.id,
            replacesId = null,
            effectiveFrom = "2027-02-20",
            effectiveTo = "2027-03-13",
            slotChanges = emptyList(),
            teachers = listOf(NamedRef("st-1", "أمينة")),
            groups = listOf(GroupRef("g-1", "الأولى أ")),
            studentCount = 25,
            guardianCount = 20,
            sessions = SessionCounts(toCreate = 40),
        )
        val inProgress = Publication("pub-1", "timetable", special.id, "رمضان", "المدير", "2026-12-01T08:00:00Z", "2027-02-20", "2027-03-13", "2027-03-06", null)
        val done = inProgress.copy(materialisedUntil = "2027-03-13", materialisedAt = "2026-12-01T08:00:05Z")
        api.publications["pub-1"] = mutableListOf(inProgress, done)

        vm.openVersion(special.id)
        assertTrue(vm.loadPreview())
        assertEquals(25, vm.preview?.studentCount)

        assertTrue(vm.publish())
        assertFalse(vm.publication!!.done)
        assertTrue(vm.pollPublication())
        assertTrue(vm.publication!!.done)
    }
}
