package com.manbitna.app.timetable

import com.manbitna.app.api.TimetableWarning
import com.manbitna.app.api.TimetableCheck
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.TimetableDetail
import com.manbitna.app.api.TimetableSlot
import com.manbitna.app.api.TimetableSummary
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** JVM Robolectric Compose UI test mirroring T073 TimetableEditorScreenTest. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class TimetableEditorScreenRobolectricTest {

    @get:Rule
    val rule = createComposeRule()

    @Test
    fun rendersDayTabsFromFirstTeachingDaySlotListWithGapsAndInlineProblem() {
        val api = FakeSchedulingApi()
        val id = "tt-1"
        val summary = TimetableSummary(id, "regular", "الأسبوع العادي", "draft", "2026-12-06", null, null, 2, null, null)
        val slots = listOf(
            TimetableSlot("sl-1", "sk-1", id, "g-1", "الأولى أ", 7, "08:00", "09:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
            TimetableSlot("sl-2", "sk-2", id, "g-3", "الثالثة أ", 7, "10:00", "11:00", "st-1", "أمينة", "rm-1", "غرفة ١", 1),
        )
        api.timetables.add(summary)
        api.timetableDetails[id] = TimetableDetail(summary, slots, weekOrder = listOf(7, 1, 2, 3, 4))
        api.problems["addSlot"] = ApiProblem(409, "slot_clash", "تعارض في القاعة")

        val vm = TimetableEditorViewModel(api)
        runBlocking { vm.openVersion(id) }

        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                TimetableEditorScreen(
                    vm = vm,
                    timetableId = id,
                    groups = listOf(GroupRef("g-1", "الأولى أ")),
                    staff = SlotChoices(listOf(NamedRef("st-1", "أمينة")), rooms = listOf(NamedRef("rm-1", "غرفة ١"))),
                )
            }
        }

        // First teaching day tab (الأحد) and both slots + gap between 09:00 and 10:00 are displayed.
        rule.onNodeWithText("الأحد").assertIsDisplayed()
        rule.onNodeWithText("الأولى أ").assertIsDisplayed()
        rule.onNodeWithText("\u206609:00\u200E–\u200E10:00\u2069").assertIsDisplayed()
        rule.onNodeWithText("الثالثة أ").assertIsDisplayed()

        // Open slot sheet and trigger clash; localized server title appears inline.
        runBlocking {
            vm.openNewSlotSheet()
            vm.saveSlot("g-1", 7, "08:00", "09:00", "st-1", "rm-1")
        }
        rule.waitForIdle()
        assertTrue(rule.onAllNodesWithText("تعارض في القاعة").fetchSemanticsNodes().isNotEmpty())
    }

    /** 003 FR-024 and FR-028: a lesson keeps its archived room and departed teacher; a warning names its lesson. */
    @Test
    fun keepsAnArchivedRoomAndNamesTheLessonOfAWarning() {
        val api = FakeSchedulingApi()
        val id = "tt-1"
        val summary = TimetableSummary(id, "regular", "الأسبوع العادي", "draft", "2026-12-06", null, null, 1, null, null)
        val slot = TimetableSlot("sl-1", "sk-1", id, "g-1", "الأولى أ", 7, "08:00", "09:00", "st-9", "رشيد", "rm-9", "غرفة 5", 1)
        api.timetables.add(summary)
        api.timetableDetails[id] = TimetableDetail(summary, listOf(slot), weekOrder = listOf(7, 1, 2, 3, 4))
        api.checkResult = TimetableCheck(emptyList(), listOf(TimetableWarning("outside_availability", "خارج أوقات التوفّر: 1", listOf("sl-1"))))
        val vm = TimetableEditorViewModel(api)

        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                TimetableEditorScreen(vm, id, listOf(GroupRef("g-1", "الأولى أ")), SlotChoices(listOf(NamedRef("st-1", "أمينة")), rooms = listOf(NamedRef("rm-1", "غرفة 1"))))
            }
        }
        rule.onNodeWithText("الأحد · \u206608:00\u200E–\u200E09:00\u2069 · رشيد").performScrollTo().performClick()
        rule.onNodeWithText("غرفة 5 (مؤرشفة)").assertExists()
        rule.onNodeWithText("رشيد (غادر)").assertExists()
    }
}
