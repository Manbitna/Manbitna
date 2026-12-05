package com.manbitna.app.schedule

import android.content.Context
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.SessionView
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 015 FR-039 on the teacher's home. After a cold start without a connection the next session and
 * the week say the timetable is unavailable, with a retry; they never state "no session this week".
 * A school that answered with nothing still shows the real empty week, and what the shell shows
 * from the phone (the registers still to send) stays on screen throughout.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class TeacherHomeUnavailableTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val emptyWeek get() = context.getString(R.string.schedule_teacher_empty)
    private val unavailable get() = context.getString(R.string.android_schedule_unavailable)
    private val retry get() = context.getString(R.string.sync_retry)
    private val lesson = SessionView("s-1", GroupRef("g-1", "الأولى أ"), "2026-12-06", "08:00", "09:00", "scheduled")

    private fun show(vm: ScheduleViewModel) {
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                TeacherHomeScreen(
                    vm = vm,
                    from = "2026-12-06",
                    to = "2026-12-13",
                    nowDate = "2026-12-06",
                    nowTime = "07:30",
                    weekendDays = listOf(5, 6),
                    registersDue = { BasicText("REGISTER-FROM-THE-PHONE") },
                )
            }
        }
    }

    @Test
    fun coldStartWithoutTheSchoolSaysUnavailableAndNeverAnEmptyWeek() {
        val api = FakeSchedulingApi().apply { problems["getMySessions"] = TransportFailure.Offline.problem() }

        show(ScheduleViewModel(api))
        rule.waitForIdle()

        rule.onAllNodesWithText(emptyWeek).assertCountEquals(0)
        // The next session and the week each say so; the banner carries the reason and the retry.
        rule.onAllNodesWithText(unavailable).assertCountEquals(2)
        rule.onNodeWithText(context.getString(R.string.offline_issue_offline)).assertIsDisplayed()
        rule.onNodeWithText(retry).assertIsDisplayed()
        // What the phone already holds stays visible.
        rule.onNodeWithText("REGISTER-FROM-THE-PHONE").assertIsDisplayed()
    }

    @Test
    fun retryOnceTheSchoolAnswersShowsTheLesson() {
        val api = FakeSchedulingApi().apply {
            mySessions.add(lesson)
            problems["getMySessions"] = TransportFailure.Offline.problem()
        }
        show(ScheduleViewModel(api))
        rule.waitForIdle()
        rule.onAllNodesWithText(unavailable).assertCountEquals(2)

        api.problems.clear()
        rule.onNodeWithText(retry).performClick()
        rule.waitForIdle()

        rule.onAllNodesWithText(unavailable).assertCountEquals(0)
        rule.onAllNodesWithText(emptyWeek).assertCountEquals(0)
        assertTrue(
            "the next session card and the week table show the lesson",
            rule.onAllNodesWithText("الأولى أ").fetchSemanticsNodes().isNotEmpty(),
        )
        rule.onNodeWithText(context.getString(R.string.section_next_session)).assertIsDisplayed()
    }

    @Test
    fun aSchoolAnswerWithNoSessionsStillShowsTheRealEmptyWeek() {
        show(ScheduleViewModel(FakeSchedulingApi()))
        rule.waitForIdle()

        // Next session and week: the school answered and there is nothing.
        rule.onAllNodesWithText(emptyWeek).assertCountEquals(2)
        rule.onAllNodesWithText(unavailable).assertCountEquals(0)
    }

    @Test
    fun whileTheSchoolHasNotAnsweredNothingIsClaimed() {
        val api = object : FakeSchedulingApi() {
            override suspend fun getMySessions(from: String, to: String): List<SessionView> = awaitCancellation()
        }

        show(ScheduleViewModel(api))
        rule.waitForIdle()

        rule.onAllNodesWithText(emptyWeek).assertCountEquals(0)
        rule.onAllNodesWithText(unavailable).assertCountEquals(0)
        rule.onNodeWithText("REGISTER-FROM-THE-PHONE").assertIsDisplayed()
    }
}
