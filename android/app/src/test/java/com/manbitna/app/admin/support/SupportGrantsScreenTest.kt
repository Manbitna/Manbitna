package com.manbitna.app.admin.support

import android.content.Context
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.api.SupportGrant
import com.manbitna.api.SupportGrantCreate
import com.manbitna.app.R
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.auth.StubManbitnaApi
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import java.time.Duration
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 015 FR-041 on the support access page: granting access is a form on the page, a refusal from the
 * school leaves the form open with everything entered and the school's words on it, the same
 * request can be sent again, and only an accepted grant closes the form.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class SupportGrantsScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val submitText get() = context.getString(R.string.support_submit)
    private val operatorLabel get() = context.getString(R.string.support_operator_label)
    private val purposeLabel get() = context.getString(R.string.support_purpose_label)

    /** The school's side: records what it is sent, and refuses it while [refusal] is set. */
    private class SupportApi : StubManbitnaApi() {
        val created = CopyOnWriteArrayList<SupportGrantCreate>()
        val grants = CopyOnWriteArrayList<SupportGrant>()

        @Volatile
        var refusal: Throwable? = null

        override suspend fun supportGrants(membershipId: String): List<SupportGrant> = grants.toList()

        override suspend fun createSupportGrant(membershipId: String, body: SupportGrantCreate): SupportGrant {
            created += body
            refusal?.let { throw it }
            return SupportGrant("g-1", body.operatorEmail, body.purpose, body.startsAt, body.endsAt, "active").also { grants += it }
        }
    }

    private fun show(api: SupportApi) {
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                SupportGrantsScreen(api, FakeAttendanceApi(), "m-1", timeZone = "Africa/Algiers", monthNames = "maghreb")
            }
        }
        rule.waitForIdle()
    }

    private fun pressGrant() = rule.onNode(hasText(submitText) and hasClickAction()).also { it.performScrollTo(); it.performClick() }

    @Test
    fun aRefusedGrantLeavesTheFormAsItWasAndTheSameRequestCanBeSentAgain() {
        val api = SupportApi().apply {
            refusal = ProblemException(
                Problem(
                    title = "Check the highlighted fields, then try again.",
                    status = 422,
                    code = "validation_failed",
                    errors = mapOf("ends_at" to "A support grant lasts at most seven days."),
                ),
            )
        }
        show(api)

        // The header button opens the form; nothing was typed as an instant.
        pressGrant()
        rule.onNodeWithText(operatorLabel).performTextInput("ops@example.test")
        rule.onNodeWithText(purposeLabel).performTextInput("Look at the timetable import")
        pressGrant()
        rule.waitUntil(5_000) { api.created.size == 1 }
        rule.waitForIdle()

        // Refused: the form is still here, with what was entered and the school's own words.
        rule.onNodeWithText("Check the highlighted fields, then try again.").assertExists()
        rule.onNodeWithText("A support grant lasts at most seven days.").assertExists()
        rule.onNodeWithText("ops@example.test").assertExists()
        rule.onNodeWithText("Look at the timetable import").assertExists()

        // The school accepts the same request: only now does the form close and the list say so.
        api.refusal = null
        pressGrant()
        rule.waitUntil(5_000) { api.created.size == 2 }
        rule.waitForIdle()
        assertEquals("the second send is the same request", api.created[0], api.created[1])
        rule.onNodeWithText(context.getString(R.string.support_created)).assertExists()
        rule.onAllNodesWithText(operatorLabel).assertCountEquals(0)
    }

    @Test
    fun theWindowSentIsTwoHoursOnTheSchoolsClockInQuarterHoursAsInstants() {
        val api = SupportApi()
        show(api)

        pressGrant()
        rule.onNodeWithText(operatorLabel).performTextInput("ops@example.test")
        rule.onNodeWithText(purposeLabel).performTextInput("Look at the timetable import")
        pressGrant()
        rule.waitUntil(5_000) { api.created.size == 1 }

        val sent = api.created.single()
        val starts = Instant.parse(sent.startsAt)
        val ends = Instant.parse(sent.endsAt)
        // Africa/Algiers is UTC+1 all year: a quarter hour of the school's clock is a quarter hour of UTC.
        assertEquals(0, starts.atZone(ZoneId.of("Africa/Algiers")).minute % 15)
        assertEquals(Duration.ofHours(2), Duration.between(starts, ends))
        assertTrue("the window starts within the last quarter hour", Duration.between(starts, Instant.now()).abs() < Duration.ofMinutes(16))
    }
}
