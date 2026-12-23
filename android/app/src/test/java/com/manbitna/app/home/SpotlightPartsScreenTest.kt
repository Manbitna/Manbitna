package com.manbitna.app.home

import android.content.Context
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.LayoutDirection
import androidx.test.core.app.ApplicationProvider
import com.manbitna.app.R
import com.manbitna.app.api.HomeSummary
import com.manbitna.app.api.OfficeApi
import com.manbitna.app.api.SpotlightAnswer
import com.manbitna.app.api.parseSpotlight
import com.manbitna.app.ui.theme.MbTheme
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

/** 044 T032: the Spotlight screen shows the server's parts, edits them through the field, and asks again past midnight. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], qualifiers = "ar-rDZ-w411dp-h891dp-xxhdpi")
class SpotlightPartsScreenTest {
    @get:Rule
    val rule = createComposeRule()

    /** The fixtures' `validUntil`; each test moves it so it does not depend on today's date. */
    private val midnight = "2026-12-22T23:00:00+00:00"

    private val context: Context = ApplicationProvider.getApplicationContext()
    private val asked = CopyOnWriteArrayList<String>()
    private val opened = CopyOnWriteArrayList<SchoolRoute>()

    private fun fixture(name: String): String {
        val dir = listOf(File("../../specs/044-spotlight/contracts/fixtures"), File("../specs/044-spotlight/contracts/fixtures")).first { it.isDirectory }
        return File(dir, name).readText()
    }

    /** Answers each query from its fixture; [answers] maps the words typed to a fixture's JSON. */
    private fun office(answers: Map<String, String>) = object : OfficeApi {
        override suspend fun homeSummary(): HomeSummary = error("not used")
        override suspend fun remind(sessionId: String) = Unit
        override suspend fun spotlight(q: String, task: String?, record: String?, all: Boolean, acting: String?): SpotlightAnswer {
            asked += q
            return parseSpotlight(JSONObject(answers[q] ?: """{"rows":[],"total":0,"minChars":2,"suggestion":null}"""))
        }
    }

    private fun show(answers: Map<String, String>, role: String = "director") {
        rule.setContent {
            MbTheme(layoutDirection = LayoutDirection.Rtl) {
                SearchScreen(office(answers), role, allows = { true }, onOpen = { opened += it })
            }
        }
    }

    private fun type(q: String) {
        rule.onAllNodes(hasSetTextAction())[0].performTextInput(q)
        rule.waitUntil(5_000) { q in asked }
        rule.waitForIdle()
    }

    @Test fun aDatedAttendanceShowsTheDateAndOpensTheRegisterWithThePupilAndNoMark() {
        show(mapOf("غياب مريم أمس" to fixture("spotlight-dated-attendance.json").replace(midnight, "2999-01-01T00:00:00+00:00")))
        type("غياب مريم أمس")
        rule.onNodeWithText(context.getString(R.string.spotlight_parts)).assertExists()
        rule.onNodeWithContentDescription(
            "${context.getString(R.string.spotlight_part_kind_date)}: الاثنين 21 ديسمبر 2026",
        ).assertExists()
        rule.onAllNodesWithText("مريم بن علي · الثالثة أ · رياضيات · 08:00 · السجل مفتوح", substring = true)[0].performClick()
        rule.waitForIdle()
        val route = opened.single()
        assertEquals(SchoolPage.Register, route.page)
        assertEquals("5a1c0000-0000-4000-8000-000000000001", route.prefill["student"])
        assertEquals("absent", route.prefill["mark"])
    }

    @Test fun aProblemReplacesNoResultsAndAChoicePutsItsQueryInTheField() {
        show(mapOf("جدول أحمد 2/1" to fixture("spotlight-date-year.json")))
        type("جدول أحمد 2/1")
        rule.onNodeWithText("أيّ سنة تقصد؟").assertExists()
        rule.onAllNodesWithText(context.getString(R.string.spotlight_none)).fetchSemanticsNodes().let { assertTrue(it.isEmpty()) }
        rule.onNodeWithText("السبت 2 جانفي 2027", substring = true).performClick()
        rule.waitUntil(5_000) { "جدول أحمد 2027-01-02" in asked }
    }

    @Test fun removingAPartAsksForTheQueryWithoutIt() {
        show(mapOf("جدول أحمد 31/2" to fixture("spotlight-date-invalid.json")))
        type("جدول أحمد 31/2")
        rule.onNodeWithContentDescription(context.getString(R.string.spotlight_chip_remove, "31/2")).performClick()
        rule.waitUntil(5_000) { "جدول أحمد" in asked }
    }

    @Test fun anAnswerPastItsMidnightIsAskedAgainInsteadOfOpening() {
        show(mapOf("جدول أحمد غدا" to fixture("spotlight-dated-timetable.json").replace(midnight, "2000-01-01T00:00:00+00:00")))
        type("جدول أحمد غدا")
        val before = asked.size
        rule.onAllNodesWithText("أحمد قاسمي · تلميذ · الثالثة ب", substring = true)[0].performClick()
        rule.waitUntil(5_000) { asked.size > before }
        assertTrue(opened.isEmpty())
    }
}
