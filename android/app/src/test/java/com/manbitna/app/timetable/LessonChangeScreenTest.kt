package com.manbitna.app.timetable

import android.content.Context
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.ChangePreview
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.LessonChange
import com.manbitna.app.api.LessonOptions
import com.manbitna.app.api.LessonPlace
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.ScopePreview
import com.manbitna.app.api.TimetableChange
import com.manbitna.app.api.TimetableLesson
import com.manbitna.app.api.TimetableWeek
import com.manbitna.app.api.WeekDay
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 066 T052: from the day to the confirmation, through the sheet. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class LessonChangeScreenTest {

    @get:Rule
    val rule = createComposeRule()

    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private fun text(id: Int) = rule.onNodeWithText(context.getString(id))

    @Test
    fun aLessonMovesFromItsSheet() {
        val lesson = TimetableLesson(
            "s-1", "2027-01-12", "08:00", "09:00", NamedRef("g-1", "الأولى أ"), status = "scheduled", canChange = true, fingerprint = "f",
        )
        val api = object : FakeSchedulingApi() {
            override suspend fun getTimetableWeek(week: String?, subject: String, subjectId: String?, regular: Boolean?) = TimetableWeek(
                "2027-01-10", "2027-01-12", listOf(WeekDay("2027-01-12", "الثلاثاء", lessonCount = 1)), listOf(lesson), emptyList(), false,
            )
            override suspend fun listTimetableChanges() = emptyList<TimetableChange>()
            override suspend fun getLessonOptions(sessionId: String, week: String) = LessonOptions(
                lesson, listOf(LessonPlace("2027-01-12", "14:00", "15:00")), emptyList(), emptyList(), emptyList(),
            )
            override suspend fun previewTimetableChange(change: LessonChange) = ChangePreview(
                listOf(lesson), listOf(LessonPlace("2027-01-12", "14:00", "15:00")),
                ScopePreview(true, "2027-01-12"), ScopePreview(true, "2027-01-12"),
            )
        }
        val vm = LessonChangeViewModel(api)
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                OfficeDayScreen(vm, emptyList(), SlotChoices(), {}, {})
            }
        }
        rule.onNodeWithText("الأولى أ", substring = true).performClick()
        text(R.string.change_time).performSemanticsAction(SemanticsActions.OnClick)
        rule.onNodeWithText("14:00", substring = true).performSemanticsAction(SemanticsActions.OnClick)
        text(R.string.change_confirm_once).performScrollTo()
        rule.waitForIdle()
        assertEquals(LessonStep.Confirm, vm.step)
    }

    @Test
    fun regularModeOmitsWeekBarAndHidesOnceOption() {
        val lesson = TimetableLesson(
            "s-1", "2027-01-12", "08:00", "09:00", NamedRef("g-1", "الأولى أ"), status = "scheduled", canChange = true, fingerprint = "f",
        )
        val api = object : FakeSchedulingApi() {
            override suspend fun getTimetableWeek(week: String?, subject: String, subjectId: String?, regular: Boolean?) = TimetableWeek(
                "2027-01-10", "2027-01-12", listOf(WeekDay("2027-01-12", "الثلاثاء", lessonCount = 3)), listOf(lesson), emptyList(), false,
                scopeLocked = "weekly",
            )
            override suspend fun listTimetableChanges() = emptyList<TimetableChange>()
            override suspend fun getLessonOptions(sessionId: String, week: String) = LessonOptions(
                lesson, listOf(LessonPlace("2027-01-12", "14:00", "15:00")), emptyList(), emptyList(), emptyList(),
            )
            override suspend fun previewTimetableChange(change: LessonChange) = ChangePreview(
                listOf(lesson), listOf(LessonPlace("2027-01-12", "14:00", "15:00")),
                ScopePreview(true, "2027-01-12"), ScopePreview(true, "2027-01-12"),
            )
        }
        val vm = LessonChangeViewModel(api, regular = true)
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                OfficeDayScreen(vm, emptyList(), SlotChoices(), {}, {})
            }
        }
        text(R.string.schedule_week_prev_short).assertDoesNotExist()
        text(R.string.schedule_week_next_short).assertDoesNotExist()
        rule.onNodeWithText("3", substring = true).assertIsDisplayed()
        rule.onNodeWithText("الأولى أ", substring = true).performClick()
        text(R.string.change_time).performSemanticsAction(SemanticsActions.OnClick)
        rule.onNodeWithText("14:00", substring = true).performSemanticsAction(SemanticsActions.OnClick)
        text(R.string.change_once).assertDoesNotExist()
        text(R.string.change_confirm_weekly).performScrollTo()
        rule.waitForIdle()
        assertEquals("weekly", vm.scope)
    }
}
