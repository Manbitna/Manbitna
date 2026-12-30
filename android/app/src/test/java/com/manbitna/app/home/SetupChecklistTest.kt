package com.manbitna.app.home

import android.app.Application
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.manbitna.app.api.InventoryBulk
import com.manbitna.app.api.Target
import com.manbitna.app.api.bulkBody
import com.manbitna.app.api.parseHomeSummary
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 008 FR-011 on the phone: the checklist of a new school. */
@RunWith(RobolectricTestRunner::class)
@Config(application = Application::class, sdk = [34], qualifiers = "en-w411dp-h891dp")
class SetupChecklistTest {
    @get:Rule val compose = createComposeRule()

    private fun step(id: String, done: Boolean, screen: String?, optional: Boolean = false, webOnly: Boolean = false) = """
        {"id":"$id","label":"$id","done":$done,"optional":$optional,"webOnly":$webOnly,
         "target":${screen?.let { """{"screen":"$it","id":null,"query":{},"webPath":"/s/x/director/$it"}""" }}}"""

    private val summary = parseHomeSummary(
        JSONObject(
            """{"role":"director","date":"2026-12-15","quickActions":[],"setup":[
                ${step("details", true, "school_settings")},${step("year", false, "academic_years")},
                ${step("teacher", false, null)},${step("fees", false, null, optional = true, webOnly = true)}]}""",
        ),
    )

    @Test fun stepsToDoOpenTheirScreenAndTheOthersDoNot() {
        var opened: Target? = null
        compose.setContent { SetupChecklist(summary.setup, { opened = it }) }
        // The optional step is not counted.
        compose.onNodeWithText("School setup", substring = true).assertExists()
        compose.onNodeWithText("1 of 3", substring = true).assertExists()
        compose.onNodeWithText("details").assertHasNoClickAction()
        compose.onNodeWithText("teacher").assertHasNoClickAction()
        compose.onNodeWithText("On the web only").assertExists()
        compose.onNodeWithText("year").assertHasClickAction().performClick()
        assertEquals("academic_years", opened?.screen)
    }

    @Test fun everyTargetHasItsScreen() {
        val expected = mapOf(
            "school_settings" to SchoolRoute(SchoolPage.Settings),
            "academic_years" to SchoolRoute(SchoolPage.Calendar, relatedId = "years"),
            "programmes" to SchoolRoute(SchoolPage.Calendar, relatedId = "programmes"),
            "rooms" to SchoolRoute(SchoolPage.Calendar, relatedId = "rooms"),
            "new_staff" to SchoolRoute(SchoolPage.Staff, relatedId = NEW_STAFF),
            "groups" to SchoolRoute(SchoolPage.Groups),
            "enrol_student" to SchoolRoute(SchoolPage.Enrol),
            "timetables" to SchoolRoute(SchoolPage.Timetables),
        )
        assertEquals(expected, expected.mapValues { routeFor(Target(it.key, null, emptyMap(), "")) })
    }

    @Test fun aSchoolThatIsSetUpHasNoSteps() {
        assertTrue(parseHomeSummary(JSONObject("""{"role":"director","date":"2026-12-15","quickActions":[]}""")).setup.isEmpty())
    }

    /** 021 FR-013: the selection goes as the list holds it. */
    @Test fun aBulkChangeSendsTheSelectionAndOneChange() {
        val all = com.manbitna.app.ui.components.MbDataViewState(view = "good", q = "3", filters = mapOf("room" to "none")).selectAll()
        val move = bulkBody(InventoryBulk.Move(null), all.printBody())
        assertTrue(move.getBoolean("all") && move.isNull("roomId") && move.has("roomId"))
        assertEquals("move good 3 none", listOf(move["change"], move["view"], move["q"], move.getJSONObject("filters")["room"]).joinToString(" "))
        val retire = bulkBody(InventoryBulk.Retire("broken"), com.manbitna.app.ui.components.MbDataViewState(ids = setOf("a")).printBody())
        assertEquals("""["a"] retire broken""", "${retire["ids"]} ${retire["change"]} ${retire["reason"]}")
    }
}
