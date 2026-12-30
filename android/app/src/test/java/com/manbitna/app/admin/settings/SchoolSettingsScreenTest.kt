package com.manbitna.app.admin.settings

import android.app.Application
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import com.manbitna.api.BrandingCatalog
import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.SchoolIdentity
import com.manbitna.api.SchoolSettings
import com.manbitna.api.SettingsUpdate
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.auth.samplePalette
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 015 FR-042: a logo change and a refused save keep everything typed in the rest of the settings. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34], qualifiers = "en-w411dp-h891dp")
class SchoolSettingsScreenTest {
    @get:Rule val compose = createComposeRule()

    private val school = SchoolSettings(
        schoolId = "s1", slug = "sidr", nameAr = "السدر", logoUrl = "https://logo/0.png", palette = samplePalette("sidr"), typeface = "rubik",
        timezone = "Africa/Algiers", currency = "DZD", digitSystem = "latn", monthNames = "maghreb", calendarDisplay = "gregorian",
        weekendDays = emptyList(), defaultLanguage = "ar", attendanceMode = "daily", enabledLanguages = listOf("ar"),
    )

    private fun show(sent: MutableList<SettingsUpdate> = mutableListOf()): SettingsViewModel {
        val api = object : StubManbitnaApi() {
            override suspend fun brandingCatalog() = BrandingCatalog(listOf(school.palette), listOf("rubik"))
            override suspend fun settings(membershipId: String) = school
            override suspend fun deleteLogo(membershipId: String) = SchoolIdentity("s1", "sidr", "السدر", palette = school.palette, typeface = "rubik")
            override suspend fun updateSettings(membershipId: String, update: SettingsUpdate): SchoolSettings {
                sent += update
                throw ProblemException(Problem(title = "Not saved", status = 422, code = "validation_failed", errors = mapOf("contact_email" to "Not an address")))
            }
        }
        val vm = SettingsViewModel(api, "m", CoroutineScope(Dispatchers.Main.immediate))
        compose.setContent { SchoolSettingsScreen(vm) }
        compose.waitForIdle()
        return vm
    }

    private fun scrollTo(text: String) = compose.onNode(hasScrollToNodeAction()).performScrollToNode(hasText(text))

    private fun type() {
        scrollTo("Friday")
        compose.onNodeWithText("Friday").performClick()
        scrollTo("School phone")
        compose.onNodeWithText("School phone").performTextInput("0550123456")
    }

    @Test fun removingTheLogoKeepsWhatWasTyped() {
        show()
        type()
        scrollTo("Remove the logo")
        compose.onNodeWithText("Remove the logo").performClick()
        compose.waitForIdle()
        scrollTo("Friday")
        compose.onNodeWithText("Friday").assertIsSelected()
        scrollTo("School phone")
        compose.onNodeWithText("0550123456").assertExists()
    }

    @Test fun aRefusedSaveKeepsWhatWasTypedAndSendsEveryPart() {
        val sent = mutableListOf<SettingsUpdate>()
        show(sent)
        type()
        scrollTo("Save")
        compose.onNodeWithText("Save").performClick()
        compose.waitForIdle()
        assertEquals("0550123456", sent.single().contactPhone)
        assertEquals(listOf(5), sent.single().weekendDays)
        scrollTo("School phone")
        compose.onNodeWithText("0550123456").assertExists()
        compose.onNodeWithText("Not an address").assertExists()
    }
}
