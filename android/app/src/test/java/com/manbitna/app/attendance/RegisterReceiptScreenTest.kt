package com.manbitna.app.attendance

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.MyRegisterItemDto
import com.manbitna.app.api.TransportFailure
import com.manbitna.app.ui.formatDayDate
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.time.LocalDate

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
// Real graphics: a click inside the card is tested against its rounded corners.
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class RegisterReceiptScreenTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun anUnavailableListOffersRetryAndTheSameClassOnTwoDaysHasDistinctLabels() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val api = FakeAttendanceApi().apply { nextProblem = TransportFailure.Offline.problem() }
        val vm = RegisterViewModel(api)
        val monday = LocalDate.of(2026, 11, 2)
        val tuesday = monday.plusDays(1)
        for (day in listOf(monday, tuesday)) {
            val session = registerView(day.toString(), pupils("p-1")).session.copy(sessionDate = day.toString())
            api.myRegisters += MyRegisterItemDto(session, "day", "in_progress", "2026-11-03T09:00:00Z", false, 1, true)
        }
        rule.setContent {
            MbTheme(digitSystem = "latn", reducedMotion = true) {
                MyRegistersScreen(vm, api, monday.toString(), tuesday.plusDays(1).toString(), {}, monthNames = "maghreb")
            }
        }
        rule.onAllNodesWithText(context.getString(R.string.register_empty)).assertCountEquals(0)
        rule.onNodeWithText(context.getString(R.string.sync_retry)).performClick()
        for (day in listOf(monday, tuesday)) {
            rule.onNodeWithText(formatDayDate(day, "ar", "maghreb")).assertIsDisplayed()
        }
    }

    @Test
    fun receivingTheFinalRegisterReplacesTheUnmarkedHeadingEvenWhenPupilOrderStaysTheSame() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val initial = registerView("s-1", pupils("p-1", "p-2"))
        val api = FakeAttendanceApi().apply { registers["s-1"] = initial }
        val vm = RegisterViewModel(api)
        runBlocking { vm.open("s-1") }
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1") } }
        val unmarked = context.getString(R.string.register_section_unmarked)
        rule.onNodeWithText(unmarked).assertIsDisplayed()

        rule.runOnIdle {
            api.registers["s-1"] = initial.copy(
                status = "submitted", revision = initial.revision + 1,
                can = initial.can.copy(write = false, submit = false),
                roster = initial.roster.map { it.copy(mark = "present") },
            )
            runBlocking { vm.open("s-1") }
        }
        rule.onAllNodesWithText(unmarked).assertCountEquals(0)
        rule.onNodeWithText(context.getString(R.string.register_section_marked)).assertIsDisplayed()
        rule.onAllNodesWithText(context.getString(R.string.register_submit)).assertCountEquals(0)
    }
}
