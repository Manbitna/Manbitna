package com.manbitna.app.admin.support

import android.content.Context
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.SchoolAccessRecord
import com.manbitna.app.R
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 053 US3: the school reads who was in and why; it has nothing to grant. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class SupportGrantsScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun theSchoolSeesAnAccessWithItsReason() {
        val api = object : StubManbitnaApi() {
            override suspend fun schoolAccesses(membershipId: String) =
                listOf(SchoolAccessRecord("a-1", "ops@example.test", "read", "Fictional reason", "2026-12-26T10:00:00"))
        }
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                SupportGrantsScreen(api, FakeAttendanceApi(), "m-1")
            }
        }
        rule.waitForIdle()
        rule.onNodeWithText("Fictional reason").assertExists()
        rule.onNodeWithText(context.getString(R.string.support_status_active)).assertExists()
    }
}
