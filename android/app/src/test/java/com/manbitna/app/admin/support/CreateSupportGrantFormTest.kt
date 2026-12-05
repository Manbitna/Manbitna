package com.manbitna.app.admin.support

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import com.manbitna.api.Problem
import com.manbitna.api.ProblemException
import com.manbitna.app.R
import com.manbitna.app.absence.zoneLabel
import com.manbitna.app.ui.theme.MbAppearance
import com.manbitna.app.ui.theme.MbTheme
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.CopyOnWriteArrayList
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * 015 FR-039 and FR-041 on the support grant form: the window is chosen on the school's own clock,
 * nothing is typed as an ISO instant, a time the school's clocks skip or repeat is flagged on its
 * control (the form cannot be sent) instead of being moved, and a refusal leaves everything entered
 * where it was, with the school's explanation on the form. The seven-day limit is still stated.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class CreateSupportGrantFormTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val algiers = ZoneId.of("Africa/Algiers")
    private val paris = ZoneId.of("Europe/Paris")

    private data class Sent(val email: String, val purpose: String, val window: SupportWindow)

    private val sent = CopyOnWriteArrayList<Sent>()

    private val submitText get() = context.getString(R.string.support_submit)
    private val operatorLabel get() = context.getString(R.string.support_operator_label)
    private val purposeLabel get() = context.getString(R.string.support_purpose_label)
    private val startTimeLabel get() = context.getString(R.string.android_absence_start_time)
    private val endTimeLabel get() = context.getString(R.string.android_absence_end_time)
    private val unclearHint get() = context.getString(R.string.android_support_time_unclear)

    /** Shows the form; a send is recorded, and answered with [refuseWith] when there is one. */
    private fun show(zone: ZoneId, now: Instant, refuseWith: Throwable? = null) {
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                var failure by remember { mutableStateOf<Throwable?>(null) }
                CreateSupportGrantForm(
                    zone = zone,
                    submitting = false,
                    failure = failure,
                    onCancel = {},
                    onSubmit = { email, purpose, window ->
                        sent += Sent(email, purpose, window)
                        failure = refuseWith
                    },
                    now = now,
                )
            }
        }
    }

    private fun fillOperatorAndPurpose() {
        rule.onNodeWithText(operatorLabel).performTextInput("ops@example.test")
        rule.onNodeWithText(purposeLabel).performTextInput("Look at the timetable import")
    }

    private fun submit() = rule.onNode(hasText(submitText) and hasClickAction()).also { it.performScrollTo() }

    private fun time(label: String, value: String) = rule.onNodeWithContentDescription("$label: $value")

    private fun choose(label: String, from: String, to: String) {
        time(label, from).performScrollTo().performClick()
        // The list of times is a sheet in a window of its own: its row is activated by its click action.
        rule.onNode(hasText(to) and hasClickAction()).performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()
    }

    private val isoText = SemanticsMatcher("shows an ISO date or instant") { node ->
        val iso = Regex("""\d{4}-\d{2}-\d{2}|T\d{2}:\d{2}""")
        val shown = node.config.getOrNull(SemanticsProperties.Text).orEmpty().map { it.text } +
            listOfNotNull(node.config.getOrNull(SemanticsProperties.EditableText)?.text) +
            node.config.getOrNull(SemanticsProperties.ContentDescription).orEmpty()
        shown.any { iso.containsMatchIn(it) }
    }

    @Test
    fun theWindowIsChosenOnTheSchoolsClockAndNothingIsTypedAsIso() {
        // 10:07 UTC is 11:07 in Algiers: the form opens on 11:00 to 13:00 of the school's clock.
        show(algiers, Instant.parse("2026-12-05T10:07:30Z"))

        rule.onAllNodes(isoText).assertCountEquals(0)
        time(startTimeLabel, "11:00").assertExists()
        time(endTimeLabel, "13:00").assertExists()
        rule.onNodeWithText(context.getString(R.string.android_absence_zone_note, zoneLabel(algiers, "ar", false))).assertExists()
        rule.onNodeWithText(context.getString(R.string.support_max_hint)).assertExists()

        fillOperatorAndPurpose()
        submit().assertIsEnabled().performClick()

        val only = sent.single()
        assertEquals("ops@example.test", only.email)
        assertEquals("Look at the timetable import", only.purpose)
        assertEquals(Instant.parse("2026-12-05T10:00:00Z"), only.window.startsAt)
        assertEquals(Instant.parse("2026-12-05T12:00:00Z"), only.window.endsAt)
    }

    @Test
    fun aRefusalKeepsEverythingEnteredAndShowsTheSchoolsExplanationOnTheForm() {
        val refusal = ProblemException(
            Problem(
                title = "Check the highlighted fields, then try again.",
                status = 422,
                code = "validation_failed",
                errors = mapOf(
                    "ends_at" to "A support grant lasts at most seven days.",
                    "operator_email" to "Choose a platform operator from the list.",
                ),
            ),
        )
        show(algiers, Instant.parse("2026-12-05T10:07:30Z"), refuseWith = refusal)
        fillOperatorAndPurpose()

        submit().performClick()
        rule.waitForIdle()

        // The school's sentence, and its explanation of each field, are on the form.
        rule.onNodeWithText("Check the highlighted fields, then try again.").assertExists()
        rule.onNodeWithText("A support grant lasts at most seven days.").assertExists()
        rule.onNodeWithText("Choose a platform operator from the list.").assertExists()
        // Everything entered is still here, and the same request can be sent again.
        rule.onNodeWithText("ops@example.test").assertExists()
        rule.onNodeWithText("Look at the timetable import").assertExists()
        time(startTimeLabel, "11:00").assertExists()
        time(endTimeLabel, "13:00").assertExists()
        submit().assertIsEnabled().performClick()

        assertEquals(2, sent.size)
        assertEquals(sent[0], sent[1])
    }

    private fun showWithFailure(failure: Throwable) {
        rule.setContent {
            MbTheme(paletteId = "sidr", appearance = MbAppearance.Light, reducedMotion = true) {
                CreateSupportGrantForm(
                    zone = algiers, submitting = false, failure = failure, onCancel = {}, onSubmit = { _, _, _ -> },
                    now = Instant.parse("2026-12-05T10:07:30Z"),
                )
            }
        }
    }

    @Test
    fun aLostConnectionIsToldInTheAppsLanguageNeverAsExceptionText() {
        showWithFailure(java.net.UnknownHostException("Unable to resolve host \"10.0.2.2\": No address associated with hostname"))

        rule.onNodeWithText(context.getString(R.string.offline_issue_offline)).assertExists()
        rule.onAllNodesWithText("10.0.2.2", substring = true).assertCountEquals(0)
        rule.onAllNodesWithText("UnknownHostException", substring = true).assertCountEquals(0)
    }

    @Test
    fun aRefusalWithNoSentenceFromTheSchoolIsTranslatedNotShownAsACode() {
        showWithFailure(ProblemException(Problem(title = "", status = 503, code = "internal_error")))

        rule.onNodeWithText(context.getString(R.string.offline_issue_server)).assertExists()
        rule.onAllNodesWithText("internal_error", substring = true).assertCountEquals(0)
    }

    @Test
    fun aTimeTheClocksShowTwiceIsFlaggedOnItsControlAndTheFormCannotBeSent() {
        // 00:40 UTC on 25 October 2026 is 02:40 in Paris, inside the hour the clocks show twice: the first value, 02:30, is unclear.
        show(paris, Instant.parse("2026-10-25T00:40:00Z"))
        fillOperatorAndPurpose()

        rule.onAllNodesWithText(unclearHint).assertCountEquals(1)
        submit().assertIsNotEnabled()
        assertEquals(emptyList<Sent>(), sent.toList())
    }

    @Test
    fun anEndTwoHoursLaterThatLandsInTheRepeatedHourIsFlaggedOnTheEnd() {
        // 00:30 in Paris on 25 October 2026 is a clear start; two real hours later it is 02:30 again, the repeated time.
        show(paris, Instant.parse("2026-10-24T22:30:00Z"))
        fillOperatorAndPurpose()

        time(startTimeLabel, "00:30").assertExists()
        rule.onAllNodesWithText(unclearHint).assertCountEquals(1)
        submit().assertIsNotEnabled()

        // Choosing a time that is clear lets the form go: 03:00 is the first time after the repeated hour.
        choose(endTimeLabel, from = "02:30", to = "03:00")
        rule.onAllNodesWithText(unclearHint).assertCountEquals(0)
        submit().assertIsEnabled().performClick()
        assertEquals(Instant.parse("2026-10-24T22:30:00Z"), sent.single().window.startsAt)
        assertEquals(Instant.parse("2026-10-25T02:00:00Z"), sent.single().window.endsAt)
    }

    @Test
    fun aTimeTheClocksSkipIsFlaggedWhenChosenAndClearsWhenAClearTimeIsChosen() {
        // 00:30 in Paris on 29 March 2026: two real hours later it is 03:30, a clear end.
        show(paris, Instant.parse("2026-03-28T23:30:00Z"))
        fillOperatorAndPurpose()
        time(endTimeLabel, "03:30").assertExists()
        rule.onAllNodesWithText(unclearHint).assertCountEquals(0)
        submit().assertIsEnabled()

        // 02:30 does not exist that night: it is flagged, not moved to 03:30.
        choose(endTimeLabel, from = "03:30", to = "02:30")
        rule.onAllNodesWithText(unclearHint).assertCountEquals(1)
        submit().assertIsNotEnabled()
        assertEquals(emptyList<Sent>(), sent.toList())

        // 03:00 is the first time after the skipped hour.
        choose(endTimeLabel, from = "02:30", to = "03:00")
        rule.onAllNodesWithText(unclearHint).assertCountEquals(0)
        submit().assertIsEnabled().performClick()
        assertEquals(Instant.parse("2026-03-28T23:30:00Z"), sent.single().window.startsAt)
        assertEquals(Instant.parse("2026-03-29T01:00:00Z"), sent.single().window.endsAt)
    }
}
