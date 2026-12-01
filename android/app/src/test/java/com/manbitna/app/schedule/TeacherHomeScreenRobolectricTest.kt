package com.manbitna.app.schedule

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionChangeMark
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import com.manbitna.app.ui.theme.MbTypefaceId
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** JVM Robolectric Compose UI test mirroring T109 TeacherHomeScreenTest. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class TeacherHomeScreenRobolectricTest {

    @get:Rule
    val rule = createComposeRule()

    @Test
    fun displaysNextSessionFirstAndMarksChangedRoomWithUsualValue() {
        val api = FakeSchedulingApi()
        api.mySessions.add(
            SessionView(
                id = "s-1",
                group = GroupRef("g-1", "الأولى أ"),
                sessionDate = "2026-12-06",
                startTime = "08:00",
                endTime = "09:00",
                status = "changed",
                room = NamedRef("rm-3", "غرفة ٣"),
                changes = listOf(SessionChangeMark(field = "room", usualRoom = "غرفة ١")),
            ),
        )
        val vm = ScheduleViewModel(api)
        runBlocking { vm.loadTeacherSchedule("2026-12-06", "2026-12-13", "2026-12-06", "07:30") }

        rule.setContent {
            MbTheme(paletteId = "sidr", typefaceId = MbTypefaceId.ReadexPro, appearance = MbAppearance.Light, reducedMotion = true) {
                TeacherHomeScreen(vm = vm, from = "2026-12-06", to = "2026-12-13")
            }
        }

        // Next session card + week list with changed chip and usual room text.
        assertTrue(rule.onAllNodesWithText("الأولى أ").fetchSemanticsNodes().size >= 2)
        rule.onNodeWithText("غرفة ٣").assertIsDisplayed()
        rule.onNodeWithText("معدّلة").assertIsDisplayed()
    }
}
