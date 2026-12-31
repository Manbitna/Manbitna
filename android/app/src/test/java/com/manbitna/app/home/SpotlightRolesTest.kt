package com.manbitna.app.home

import android.content.Context
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SpotlightAnswer
import com.manbitna.app.api.SpotlightRow
import com.manbitna.app.api.Target
import com.manbitna.app.ui.theme.MbTheme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.CopyOnWriteArrayList

/** 044 FR-002, FR-011, FR-023: actions of the best hit, the other role's rows, and closing. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class SpotlightRolesTest {
    @get:Rule
    val rule = createComposeRule()

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val asked = CopyOnWriteArrayList<List<String?>>()
    private val handoffs = CopyOnWriteArrayList<SpotlightHandoff>()
    private var closed = 0

    private fun row(id: String, task: String? = null, membershipId: String? = null) =
        SpotlightRow(id, "task", id, null, "user", false, null, null, task, null, "student:1", membershipId)

    private fun show(vararg rows: SpotlightRow) {
        val office = object : OfficeApi {
            override suspend fun homeSummary(): HomeSummary = error("not used")
            override suspend fun remind(sessionId: String) = Unit
            override suspend fun spotlight(q: String, task: String?, record: String?, all: Boolean, acting: String?): SpotlightAnswer {
                asked += listOf(q, task, acting)
                return SpotlightAnswer(rows.toList(), rows.size, null)
            }
        }
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                Column {
                    // Outside touch mode a cleared focus returns to the first focusable; on a phone it stays cleared.
                    Box(Modifier.size(1.dp).focusable())
                    SearchScreen(office, "teacher", allows = { true }, onOpen = {}, onClose = { closed++ }, onOpenAs = { handoffs += it })
                }
            }
        }
        rule.waitUntil(5_000) { asked.isNotEmpty() }
        rule.waitForIdle()
    }

    private fun close() = rule.onNodeWithContentDescription(context.getString(R.string.spotlight_close)).performClick()

    @Test fun bestHitCarriesItsOwnRolesActionsOnly() {
        val best = row("student:1")
        val own = (1..4).map { row("t$it", "attendance") }
        val other = row("o", "child-progress", "m2")
        assertEquals(listOf("t1", "t2", "t3"), quickActions(best, listOf(best, other) + own).map { it.id })
        assertEquals(emptyList<SpotlightRow>(), quickActions(null, own))
    }

    @Test fun aPageRowOpensAPageOrIsNotShown() {
        // 044 FR-053: the web's own pages have no row here; every other one opens.
        fun page(id: String) = row(id).copy(target = Target("page", null, mapOf("page" to id), ""))
        fun shown(role: String, ids: List<String>): List<String> {
            val access = SchoolAccess(role, listOf("manage_roles", "tuition", "contact_visibility"))
            return SpotlightAnswer(ids.map(::page), ids.size + 3, null).openable(role, access::allows).also { assertEquals(it.rows.size + 3, it.total) }.rows.map { it.id }
        }
        val webOnly = listOf("presence", "tuition-reconciliation", "tuition-schedules", "progress-settings", "tuition-settings")
        assertEquals(listOf("tuition", "inbox-settings"), shown("director", webOnly + "tuition" + "inbox-settings"))
        assertEquals(listOf("tuition", "students"), shown("finance_officer", webOnly + "tuition" + "students" + "settings"))
        for (role in listOf("guardian", "student")) assertEquals(listOf("attendance"), shown(role, listOf("attendance")))
        fun open(role: String, id: String) = spotlightOpen(page(id).target!!, role, SchoolAccess(role, emptyList())::allows)
        assertEquals(SchoolRoute(SchoolPage.Inbox, relatedId = "settings"), open("director", "inbox-settings"))
        assertEquals(SchoolRoute(SchoolPage.FamilyAttendance), open("guardian", "attendance"))
        // Rows that are not pages, and another role's page, are kept.
        assertEquals(2, SpotlightAnswer(listOf(row("t"), page("attendance").copy(membershipId = "m2")), 2, null).openable("director") { false }.rows.size)
    }

    /** 044 FR-005: a guardian's statement and writing to the school about a child. */
    @Test fun theFamilyTasksOpenTheStatementAndTheEnquiry() {
        val guardian = SchoolAccess("guardian", emptyList())
        assertEquals(SchoolRoute(SchoolPage.Statement), spotlightOpen(Target("statement", null, emptyMap(), ""), "guardian", guardian::allows))
        assertEquals(SchoolRoute(SchoolPage.Enquiry, "c1"), spotlightOpen(Target("enquiry", "c1", emptyMap(), ""), "guardian", guardian::allows))
    }

    /** 066 FR-043: both timetable actions open the office's day, carrying what was typed. */
    @Test fun theTimetableActionsOpenTheOfficeDayWithTheirValues() {
        val office = SchoolAccess("director", emptyList())
        val query = mapOf("group" to "g1", "date" to "2027-01-06", "start" to "09:15", "once" to "1")
        assertEquals(SchoolRoute(SchoolPage.Week, date = "2027-01-06", prefill = query), spotlightOpen(Target("new_lesson", null, query, ""), "director", office::allows))
        assertEquals(SchoolRoute(SchoolPage.Week, prefill = mapOf("teacher" to "t1")), spotlightOpen(Target("office_week", null, mapOf("teacher" to "t1"), ""), "director", office::allows))
    }

    /** 041 FR-006: a cover alert opens the desk on the day of the absence. */
    @Test fun aCoverAlertOpensTheDeskOnItsDay() {
        val target = com.manbitna.api.notifications.generated.models.Target(com.manbitna.api.notifications.generated.models.Target.Screen.COVER_DESK, date = "2026-12-24")
        assertEquals(SchoolRoute(SchoolPage.CoverDesk, date = "2026-12-24"), com.manbitna.app.notifications.centerRoute(target))
    }

    @Test fun theCloseButtonClosesWithWordsStillTyped() {
        show()
        rule.onNode(hasSetTextAction()).performTextInput("مريم")
        rule.waitUntil(5_000) { asked.any { it[0] == "مريم" } }
        close()
        rule.waitForIdle()
        assertEquals(1, closed)
    }

    @Test fun aFirstPullPutsTheKeyboardAwayAndASecondClosesAnEmptyScreen() {
        show()
        rule.onRoot().performTouchInput { swipeDown() }
        rule.waitForIdle()
        assertEquals(0, closed)
        rule.onRoot().performTouchInput { swipeDown() }
        rule.waitForIdle()
        assertEquals(1, closed)
    }

    @Test fun aChosenTaskStaysUnderItsRole() {
        show(row("absence", "report-absence", "m2").copy(needs = "pupil"))
        rule.onNodeWithText("absence").performClick()
        rule.waitUntil(5_000) { listOf("", "report-absence", "m2") in asked }
    }

    @Test fun anotherRolesRowIsHandedOverInsteadOfOpened() {
        val target = Target("family_attendance", "s1", emptyMap(), "")
        show(row("kid", membershipId = "m2").copy(target = target))
        rule.onNodeWithText("kid").performClick()
        rule.waitForIdle()
        assertTrue(handoffs == listOf(SpotlightHandoff("m2", target)))
    }
}
