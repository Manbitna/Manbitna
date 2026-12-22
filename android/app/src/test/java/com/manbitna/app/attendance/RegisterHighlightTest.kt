package com.manbitna.app.attendance

import android.content.Context
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CopyOnWriteArrayList

/** 044 T033 (FR-014): a register opened from Spotlight shows the pupil and suggests "absent", and records nothing. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class RegisterHighlightTest {
    @get:Rule val rule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val ids = (1..40).map { "p-$it" }.toTypedArray()

    @Test
    fun theLastPupilIsScrolledToAndSuggestedWithNoMarkSent() {
        val api = FakeAttendanceApi().apply { registers["s-1"] = registerView("s-1", pupils(*ids)) }
        val sent = CopyOnWriteArrayList<String>()
        api.syncHandler = { session, _ -> sent += session; error("nothing is sent on open") }
        val vm = RegisterViewModel(api)
        runBlocking { vm.open("s-1") }
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1", highlight = "p-40") } }
        rule.waitForIdle()
        rule.onNodeWithText("تلميذ p-40").assertIsDisplayed()
        rule.onNodeWithText(context.getString(R.string.spotlight_register_suggest, isolate("تلميذ p-40")), substring = true).assertIsDisplayed()
        assertTrue(sent.isEmpty())
        assertTrue(vm.marks.values.all { it == null })
    }

    @Test
    fun theSuggestionFollowsTheRegistersState() {
        val name = isolate("تلميذ p-1")
        val open = registerView("s-1", pupils("p-1", "p-2"))
        val submitted = open.copy(status = "submitted", can = open.can.copy(write = false), roster = open.roster.map { it.copy(mark = "present") })
        val texts = mutableListOf<String?>()
        rule.setContent {
            MbTheme {
                texts += spotlightSuggestion(open, emptyMap(), "p-1")
                texts += spotlightSuggestion(open, mapOf("p-1" to "absent"), "p-1")
                texts += spotlightSuggestion(open, mapOf("p-1" to "present"), "p-1")
                texts += spotlightSuggestion(submitted, emptyMap(), "p-1")
                texts += spotlightSuggestion(open, emptyMap(), "someone-else")
            }
        }
        rule.waitForIdle()
        assertEquals(
            context.getString(R.string.spotlight_register_suggest, name) + " " + context.getString(R.string.spotlight_register_suggest_hint),
            texts[0],
        )
        assertEquals(context.getString(R.string.spotlight_register_already, name), texts[1])
        assertNull("another mark ends the suggestion", texts[2])
        assertEquals(context.getString(R.string.spotlight_register_submitted), texts[3])
        assertNull(texts[4])
    }
}
