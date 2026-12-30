package com.manbitna.app.admin.attendance

import android.app.Application
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import com.manbitna.app.api.FakeAttendanceApi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 015 FR-042: a refused number stays in its field with its range, and "saved" shows by the button. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34], qualifiers = "en-w411dp-h891dp")
class AttendanceSettingsScreenTest {
    @get:Rule val compose = createComposeRule()

    @Test fun aNumberOutOfRangeStaysAndSaysItsRangeThenSaves() {
        val api = FakeAttendanceApi()
        compose.setContent { AttendanceSettingsScreen(AttendanceSettingsViewModel(api)) }
        compose.waitForIdle()
        val grace = compose.onNodeWithContentDescription("Per-session grace", substring = true)
        grace.performScrollTo().performTextReplacement("99999")
        compose.onNodeWithText("Save settings").performScrollTo().performClick()
        compose.waitForIdle()
        compose.onNodeWithText("99999").assertExists()
        compose.onNodeWithText("240", substring = true).assertExists()
        assertEquals("nothing was sent", 15, api.settings.sessionGraceMinutes)

        grace.performScrollTo().performTextReplacement("30")
        compose.onNodeWithText("Save settings").performScrollTo().performClick()
        compose.waitForIdle()
        assertEquals(30, api.settings.sessionGraceMinutes)
        fun y(text: String) = compose.onNodeWithText(text).fetchSemanticsNode().positionInRoot.y
        assertTrue("between the last field and the button", y("Attendance settings saved.") in y("Notify guardians on arrival").rangeTo(y("Save settings")))
    }
}
