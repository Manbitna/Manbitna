package com.manbitna.app.behaviour

import android.content.Context
import androidx.annotation.StringRes
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourEvent
import com.manbitna.app.api.BehaviourFamilyCopy
import com.manbitna.app.api.BehaviourNote
import com.manbitna.app.api.BehaviourNoteDetail
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.BehaviourStaffMessage
import com.manbitna.app.api.BehaviourVersion
import com.manbitna.app.api.parseFamilyCopy
import com.manbitna.app.api.parseNoteDetail
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.lang.reflect.Proxy

/** 040 FR-045 to FR-047: a finished follow-up, the signature by role, and the note's actions. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h2000dp-xxhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class NoteDetailActionsTest {
    @get:Rule val rule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private fun word(@StringRes id: Int, vararg args: Any) = context.getString(id, *args)
    private fun count(text: String) = rule.onAllNodesWithText(text).fetchSemanticsNodes().size

    private val unused = Proxy.newProxyInstance(BehaviourNotesApi::class.java.classLoader, arrayOf(BehaviourNotesApi::class.java)) { self, m, args ->
        when (m.name) {
            "equals" -> self === args[0]
            "hashCode" -> System.identityHashCode(self)
            else -> error("unused: ${m.name}")
        }
    } as BehaviourNotesApi

    private fun detail(followUp: String?, vararg events: BehaviourEvent) = BehaviourNoteDetail(
        BehaviourNote("n", "s", "آدم منصور", "أمينة بوزيد", "concern", listOf("الكلام أثناء الدرس"), "direction", "2026-12-15T09:40:00Z", false, followUp, "read_by_direction"),
        listOf(BehaviourVersion(1, "concern", listOf("الكلام أثناء الدرس"), null, null, "2026-12-15T09:40:00Z")),
        listOf(BehaviourEvent("sent", "أمينة بوزيد", "2026-12-15T09:40:00Z", null)) + events,
        canCorrect = false, canWithdraw = true, familyThreadId = null,
    )

    private inner class School(var now: BehaviourNoteDetail) : BehaviourNotesApi by unused {
        val followUps = mutableListOf<Pair<String?, Boolean>>()
        override suspend fun detail(noteId: String) = now
        override suspend fun staffMessages(noteId: String) = emptyList<BehaviourStaffMessage>()
        override suspend fun acknowledge(noteId: String): BehaviourNoteDetail {
            now = now.copy(events = now.events + BehaviourEvent("direction_acknowledged", "نبيلة حداد", "2026-12-16T09:00:00Z", null, "female"))
            return now
        }
        override suspend fun setFollowUp(noteId: String, on: String?, done: Boolean): BehaviourNoteDetail {
            followUps += on to done
            now = now.copy(
                note = now.note.copy(followUpOn = on),
                events = now.events + BehaviourEvent("follow_up_cleared", "نبيلة حداد", "2026-12-16T09:00:00Z", null, "female", followUpDone = done),
            )
            return now
        }
    }

    private fun open(school: School) {
        rule.setContent { MbTheme(reducedMotion = true) { NoteDetailScreen(school, "n", director = true, timezone = "Africa/Algiers", onBack = {}, callGuardians = CallGuardians { null }) } }
        rule.waitForIdle()
    }

    @Test fun aFollowUpIsClosedAsDoneInOneTapAndSaysSo() {
        val school = School(detail("2026-12-22"))
        open(school)
        rule.onNodeWithText(word(R.string.behaviour_action_follow_up_done)).performClick()
        rule.waitForIdle()
        assertEquals(listOf<Pair<String?, Boolean>>(null to true), school.followUps)
        assertTrue("banner and history", count(word(R.string.behaviour_event_follow_up_done)) >= 2)
        assertEquals(0, count(word(R.string.behaviour_action_follow_up_change)))
    }

    @Test fun cancellingAFollowUpAsksFirst() {
        val school = School(detail("2026-12-22"))
        open(school)
        // The note's own «⋮» comes first, then the follow-up's.
        rule.onAllNodesWithContentDescription(word(R.string.nav_more)).onLast().performClick()
        rule.onNodeWithText(word(R.string.behaviour_action_follow_up_clear)).performClick()
        rule.waitForIdle()
        assertEquals("nothing is sent before the answer", emptyList<Pair<String?, Boolean>>(), school.followUps)
        rule.onNodeWithText(word(R.string.behaviour_follow_up_clear_warning)).assertExists()
        rule.onAllNodesWithText(word(R.string.behaviour_action_follow_up_clear)).onLast().performClick()
        rule.waitForIdle()
        assertEquals(listOf<Pair<String?, Boolean>>(null to false), school.followUps)
        assertTrue(count(word(R.string.behaviour_event_follow_up_cleared)) >= 1)
    }

    @Test fun theTwoActionsKeepTheirPlacesAndTheRestIsBehindTheMenu() {
        val school = School(detail(null))
        open(school)
        assertEquals("withdraw is not a button of the page", 0, count(word(R.string.behaviour_action_withdraw)))
        rule.onNodeWithText(word(R.string.behaviour_action_acknowledge)).performClick()
        rule.waitForIdle()
        assertEquals("the confirmation", 1, count(word(R.string.behaviour_event_direction_acknowledged)))
        // The first place now forwards; the call has not moved.
        rule.onNodeWithText(word(R.string.behaviour_action_forward)).assertExists()
        rule.onNodeWithText(word(R.string.presence_app_call)).assertExists()
        rule.onAllNodesWithContentDescription(word(R.string.nav_more)).onFirst().performClick()
        rule.waitForIdle()
        assertEquals(1, count(word(R.string.behaviour_action_follow_up)))
        assertEquals(1, count(word(R.string.behaviour_action_withdraw)))
    }

    @Test fun nothingLeftToDoKeepsTheAcknowledgementInItsPlace() {
        val done = BehaviourEvent("direction_acknowledged", "نبيلة حداد", "2026-12-16T09:00:00Z", null, "female")
        open(School(detail(null, done, BehaviourEvent("forwarded", "نبيلة حداد", "2026-12-16T09:01:00Z", null))))
        rule.onNodeWithText(word(R.string.behaviour_action_acknowledge)).assertIsNotEnabled()
    }

    private fun copy(role: String?, gender: String?) = BehaviourFamilyCopy(
        "سلمى", "concern", "تنبيه", emptyList(), null, "نبيلة حداد", null, "", false, emptyList(), null, authorGender = gender, authorRole = role,
    )

    @Test fun aDirectorSignsAsDirectorAndTheWithdrawalNamesWhoWithdrew() {
        rule.setContent {
            MbTheme(reducedMotion = true) {
                androidx.compose.foundation.layout.Column {
                    FamilyCopyCard(copy("director", "female"), null)
                    FamilyCopyCard(copy("teacher", "female"), null)
                    FamilyNoteContent(copy("teacher", "female").copy(withdrawnReason = "خطأ", withdrawnByRole = "director", withdrawnByGender = "male"), null)
                }
            }
        }
        assertEquals(1, count("من المديرة نبيلة حداد"))
        assertEquals(1, count("من المعلّمة نبيلة حداد"))
        assertEquals(1, count("سحب المدير هذه الملاحظة"))
    }

    @Test fun theSchoolsFieldsAreRead() {
        val copy = parseFamilyCopy(JSONObject("""{"authorRole":"director","withdrawnByRole":"teacher","withdrawnByGender":"female","versions":[]}"""))
        assertEquals(listOf("director", "teacher", "female"), listOf(copy.authorRole, copy.withdrawnByRole, copy.withdrawnByGender))
        val detail = parseNoteDetail(JSONObject("""{"id":"n","authorRole":"director","events":[{"kind":"follow_up_cleared","followUpDone":true}]}"""))
        assertTrue(detail.note.authorRole == "director" && detail.events.single().followUpDone)
    }

    @Test fun aMissingKindIsSaidByItsName() {
        val state = BehaviourComposeState(listOf(ComposePupil("s1", "سلمى")))
        assertEquals(R.string.behaviour_error_kind, state.stepOneError)
        state.pickKind("praise")
        assertEquals(R.string.behaviour_error_motives, state.stepOneError)
    }
}
