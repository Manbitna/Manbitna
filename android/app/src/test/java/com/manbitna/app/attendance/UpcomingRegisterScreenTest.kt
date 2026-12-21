package com.manbitna.app.attendance

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.CompletableDeferred
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A lesson from the timetable that has not started: no error flashes while its pupils load (028 R3 upcoming state). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class UpcomingRegisterScreenTest {
    @get:Rule val rule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val retry get() = context.getString(R.string.sync_retry)

    private fun earlyVm(): RegisterViewModel {
        val api = FakeAttendanceApi().apply { nextProblem = ApiProblem(422, "session_in_future", "Not yet") }
        return RegisterViewModel(api) // the screen opens it and gets the refusal
    }

    @Test
    fun noErrorWhileTheUpcomingLessonLoads() {
        val vm = earlyVm()
        val lesson = CompletableDeferred<UpcomingLesson?>()
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1", loadUpcoming = { lesson.await() }) } }

        rule.onAllNodesWithText(retry).assertCountEquals(0)

        lesson.complete(UpcomingLesson(SessionView("s-1", GroupRef("g-1", "زاد التقوى"), "2026-12-22", "14:00", "16:00", "scheduled"), emptyList()))
        rule.onNodeWithText(context.getString(R.string.register_not_open_yet)).assertIsDisplayed()
        rule.onAllNodesWithText(retry).assertCountEquals(0)
    }

    @Test
    fun theRefusalShowsWhenTheUpcomingLessonCannotLoad() {
        val vm = earlyVm()
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1", loadUpcoming = { error("offline") }) } }
        rule.onNodeWithText(retry).assertIsDisplayed()
    }
}
