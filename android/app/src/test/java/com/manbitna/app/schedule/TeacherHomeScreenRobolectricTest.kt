package com.manbitna.app.schedule

import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasNoClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.manbitna.app.api.FakeSchedulingApi
import com.manbitna.app.api.GroupRef
import com.manbitna.app.api.NamedRef
import com.manbitna.app.api.SessionChangeMark
import com.manbitna.app.api.SessionView
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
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
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                TeacherHomeScreen(vm = vm, from = "2026-12-06", to = "2026-12-13")
            }
        }

        val nextRoom = rule.onNode(hasText("غرفة ٣") and hasNoClickAction())
        val weekLesson = rule.onNode(hasText("الأولى أ") and hasClickAction())
        rule.onNode(hasText("الأولى أ") and hasNoClickAction()).assertIsDisplayed()
        nextRoom.assertIsDisplayed()
        assertTrue(
            "The upcoming room appears above the weekly lesson",
            nextRoom.getUnclippedBoundsInRoot().bottom < weekLesson.getUnclippedBoundsInRoot().top,
        )

        weekLesson.performScrollTo().assertIsDisplayed()
            .assert(hasText("غرفة ٣") and hasText("معدّلة"))
            .performClick()
        rule.onNodeWithText("غرفة ٣ بدل غرفة ١").performScrollTo().assertIsDisplayed()
    }
}
