package com.manbitna.app.behaviour

import android.content.Context
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.BehaviourCompose
import com.manbitna.app.api.BehaviourKindChoice
import com.manbitna.app.api.BehaviourMotive
import com.manbitna.app.api.BehaviourNewNotes
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.attendance.RegisterScreen
import com.manbitna.app.attendance.RegisterViewModel
import com.manbitna.app.attendance.pupils
import com.manbitna.app.attendance.registerView
import com.manbitna.app.ui.theme.MbTheme
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A school with worded choices for every pupil and one note already written in this lesson. Fictional data. */
private class SchoolNotes : BehaviourNotesApi {
    override suspend fun compose(studentId: String) = BehaviourCompose(
        "تلميذ $studentId", 1,
        listOf(BehaviourKindChoice("praise", "إشادة", listOf(BehaviourMotive("praise.tidy", "رتّب مكانه", false)))),
    )
    override suspend fun lessonCounts(sessionId: String) = mapOf("p-1" to 1)
    override suspend fun preview(notes: BehaviourNewNotes) = emptyList<com.manbitna.app.api.BehaviourFamilyCopy>()
    override suspend fun send(notes: BehaviourNewNotes) = error("unused")
    override suspend fun list(filter: com.manbitna.app.api.BehaviourFilter, cursor: String?) = error("unused")
    override suspend fun detail(noteId: String) = error("unused")
    override suspend fun correct(noteId: String, kind: String, motives: List<String>, text: String?, reason: String, expectedVersion: Int) = error("unused")
    override suspend fun withdraw(noteId: String, reason: String) = error("unused")
    override suspend fun acknowledge(noteId: String) = error("unused")
    override suspend fun forwardPreview(noteId: String) = error("unused")
    override suspend fun forward(noteId: String, guardianIds: List<String>, directionWord: String?, ackRequested: Boolean) = error("unused")
    override suspend fun setFollowUp(noteId: String, on: String?, done: Boolean) = error("unused")
    override suspend fun recordContactOutcome(noteId: String, guardianId: String, outcome: String, note: String?, id: String?) = error("unused")
    override suspend fun staffMessages(noteId: String) = error("unused")
    override suspend fun sendStaffMessage(noteId: String, id: String, text: String) = error("unused")
    override suspend fun studentNotes(studentId: String) = error("unused")
    override suspend fun export(filter: com.manbitna.app.api.BehaviourFilter, purpose: String) = error("unused")
    override suspend fun familyNote(noticeId: String) = error("unused")
}

/**
 * 040 FR-002: the «ملاحظة» button of a register row opens the compose sheet over the real register screen (its
 * own scroll container) without a nested-scroll measure crash, and the row shows the school's count.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class RegisterNoteSheetTest {
    @get:Rule val rule = createComposeRule()

    @Test
    fun theRowOpensTheSheetInsideTheRegisterAndShowsTheSchoolsCount() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val api = FakeAttendanceApi().apply { registers["s-1"] = registerView("s-1", pupils("p-1", "p-2")) }
        val vm = RegisterViewModel(api)
        runBlocking { vm.open("s-1") }
        rule.setContent { MbTheme(reducedMotion = true) { RegisterScreen(vm, "s-1", behaviour = SchoolNotes()) } }
        rule.waitForIdle()
        val counted = context.getString(R.string.behaviour_note_button_count, 1)
        rule.waitUntil(5_000) { rule.onAllNodesWithContentDescription(counted).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithContentDescription(counted).performClick()
        rule.waitForIdle()
        rule.onNodeWithText(context.getString(R.string.behaviour_compose_title)).assertIsDisplayed()
        assertTrue(rule.onAllNodesWithText("إشادة").fetchSemanticsNodes().isNotEmpty())
    }
}
