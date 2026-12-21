package com.manbitna.app.account

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.AccountSession
import com.manbitna.api.Me
import com.manbitna.api.MembershipSummary
import com.manbitna.api.SchoolIdentity
import com.manbitna.app.R
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 028 FR-032 (M12): حسابي is a menu; language and appearance save on tap; details are read only. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class AccountScreensTest {
    @get:Rule val rule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private fun s(id: Int) = context.getString(id)

    private val school = SchoolIdentity("sch-1", "nour", "مدرسة النور", palette = com.manbitna.app.auth.samplePalette(), typeface = "readex_pro")
    private val me = Me(
        email = "amina@example.test", preferredLanguage = "ar", appearance = "light",
        memberships = listOf(MembershipSummary("m-1", "teacher", "أمينة بن علي", school)),
    )

    @Test
    fun theMenuListsEveryPageWithCurrentValuesAndNoForm() {
        val opened = mutableListOf<String>()
        rule.setContent { MbTheme(reducedMotion = true) { AccountScreen(me, { opened += it }, {}, sessionCount = 2) } }

        rule.onNodeWithText(me.email).assertIsDisplayed()
        rule.onNodeWithText(s(R.string.language_ar)).assertIsDisplayed()
        rule.onNodeWithText(s(R.string.appearance_light)).assertIsDisplayed()
        rule.onAllNodesWithText(s(R.string.action_save)).assertCountEquals(0)
        rule.onAllNodesWithText(s(R.string.account_title)).assertCountEquals(0)

        for (label in listOf(R.string.account_details, R.string.account_language, R.string.account_appearance, R.string.inbox_alert_preferences, R.string.account_devices)) {
            rule.onNodeWithText(s(label)).performClick()
        }
        assertEquals(listOf("details", "language", "appearance", "notifications", "devices"), opened)
    }

    @Test
    fun languageSavesOnTapAndKeepsTheAppearance() {
        val saved = mutableListOf<Pair<String?, String?>>()
        var account by mutableStateOf(me)
        rule.setContent {
            MbTheme(reducedMotion = true) {
                AccountLanguagePage(account, null, { l, a -> saved += l to a; account = account.copy(preferredLanguage = l) })
            }
        }
        rule.onNodeWithText(s(R.string.language_fr)).performClick()
        assertEquals(listOf<Pair<String?, String?>>("fr" to "light"), saved)
        rule.onNodeWithText(s(R.string.account_preferences_saved)).assertIsDisplayed()

        rule.onNodeWithText(s(R.string.language_default)).performClick()
        assertEquals(null to "light", saved.last())
    }

    @Test
    fun aRefusedAppearanceShowsTheErrorAndNoSavedMessage() {
        rule.setContent { MbTheme(reducedMotion = true) { AccountAppearancePage(me, "Refused", { _, _ -> }) } }
        rule.onNodeWithText(s(R.string.appearance_dark)).performClick()
        rule.onNodeWithText("Refused").assertIsDisplayed()
        rule.onAllNodesWithText(s(R.string.account_preferences_saved)).assertCountEquals(0)
    }

    @Test
    fun detailsShowEmailAndEachSchoolReadOnly() {
        rule.setContent { MbTheme(reducedMotion = true) { AccountDetailsPage(me) } }
        rule.onNodeWithText(me.email).assertIsDisplayed()
        rule.onNodeWithText("أمينة بن علي").assertIsDisplayed()
        rule.onNodeWithText(s(R.string.account_details_note)).assertIsDisplayed()
    }

    @Test
    fun devicesListThisDeviceAndConfirmSignOutEverywhere() {
        var signedOut = false
        val sessions = listOf(
            AccountSession("s-1", "android", "Pixel", "2026-12-01T10:00:00Z", "2026-12-21T10:00:00Z", isCurrent = true),
            AccountSession("s-2", "web", "Firefox · macOS", "2026-12-01T10:00:00Z", "2026-12-20T10:00:00Z", isCurrent = false),
        )
        rule.setContent {
            MbTheme(reducedMotion = true) {
                AccountDevicesPage({ sessions }, "ar", null, "Africa/Algiers", { signedOut = true })
            }
        }
        rule.onNodeWithText(s(R.string.account_session_client_android)).assertIsDisplayed()
        rule.onNodeWithText("Firefox · macOS").assertIsDisplayed()
        rule.onNodeWithText(s(R.string.account_session_current)).assertIsDisplayed()

        rule.onNodeWithText(s(R.string.action_sign_out_all)).performClick()
        assertEquals(false, signedOut)
        rule.onNodeWithText(s(R.string.action_confirm)).performClick()
        assertEquals(true, signedOut)
    }
}
