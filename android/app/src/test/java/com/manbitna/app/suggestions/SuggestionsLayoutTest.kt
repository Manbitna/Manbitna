package com.manbitna.app.suggestions

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.Suggestion
import com.manbitna.app.api.SuggestionAccess
import com.manbitna.app.api.SuggestionPage
import com.manbitna.app.api.SuggestionsApi
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private class DirectorBox : SuggestionsApi {
    override suspend fun access() = SuggestionAccess(visible = true, canSend = false, canReview = true, staffEnabled = true, guardiansEnabled = false)
    override suspend fun list(answered: Boolean, cursor: String?) = SuggestionPage(emptyList(), null)
    override suspend fun send(id: String, text: String): Suggestion = throw NotImplementedError()
    override suspend fun detail(id: String): Suggestion = throw NotImplementedError()
    override suspend fun act(id: String, version: Int, state: String, explanation: String?, correctionReason: String?): Suggestion =
        throw NotImplementedError()
    override suspend fun participation(staff: Boolean, guardians: Boolean, reason: String) = access()
}

/** 028 FR-033: the box opens on its filter row; who may send is a page of its own behind the settings button. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class SuggestionsLayoutTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun whoMaySendIsBehindTheSettingsButton() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val identity = SuggestionIdentity("مدرسة", "director", "نادية", null, "Africa/Algiers", null)
        rule.setContent { MbTheme(reducedMotion = true) { SuggestionsScreen(DirectorBox(), identity) } }

        rule.onNodeWithText(context.getString(R.string.suggestions_open)).assertIsDisplayed()
        rule.onAllNodesWithText(context.getString(R.string.suggestions_who_staff)).assertCountEquals(0)

        rule.onNodeWithContentDescription(context.getString(R.string.suggestions_who)).performClick()
        rule.onNodeWithText(context.getString(R.string.suggestions_who_staff)).assertIsDisplayed()
        rule.onAllNodesWithText(context.getString(R.string.suggestions_open)).assertCountEquals(0)
    }
}
