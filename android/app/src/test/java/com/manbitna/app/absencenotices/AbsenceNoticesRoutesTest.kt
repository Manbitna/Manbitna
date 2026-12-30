package com.manbitna.app.absencenotices

import com.manbitna.api.notifications.generated.models.Target as CenterTarget
import com.manbitna.app.api.FakeAttendanceApi
import com.manbitna.app.api.parseHomeSummary
import com.manbitna.app.followup.AbsentPupilsSource
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.attentionRoutes
import com.manbitna.app.home.routeFor
import com.manbitna.app.home.staffAlertRoute
import com.manbitna.app.notifications.centerRoute
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 059: who opens the reports, and what the push, Home and the absent list lead to. Fictional data. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class AbsenceNoticesRoutesTest {
    private fun access(role: String) = SchoolAccess(role, listOf("contact_visibility"))

    @Test
    fun onlyTheOfficeAndGuardiansOpenTheReports() { // FR-012, FR-013
        assertTrue(listOf("director", "administrator", "guardian").all { access(it).allows(SchoolPage.PupilAbsences) })
        assertFalse(listOf("teacher", "finance_officer", "student", "operator").any { access(it).allows(SchoolPage.PupilAbsences) })
        assertFalse(SchoolRoute(SchoolPage.PupilAbsences).hasRequiredArguments())
    }

    @Test
    fun aPushOpensThePupilsReports() { // FR-011: the link holds the pupil's id only
        assertEquals(SchoolRoute(SchoolPage.PupilAbsences, "p-1"), staffAlertRoute("pupil_absence", "p-1", attentionRoutes, access("director")::allows))
        assertNull(staffAlertRoute("pupil_absence", "p-1", attentionRoutes, access("teacher")::allows))
        assertEquals(SchoolRoute(SchoolPage.PupilAbsences, "p-1"), centerRoute(CenterTarget(CenterTarget.Screen.PUPIL_ABSENCES, "p-1")))
    }

    @Test
    fun homeSaysHowManyAndOpensThatView() { // FR-010
        val start = """"role":"director","date":"2026-12-29","weekday":2,"now":"08:10","refreshSeconds":300,"quickActions":[],"info":[]"""
        val line = parseHomeSummary(JSONObject("""{$start,"announcedAbsences":{"count":3,"target":{"screen":"absent_today","query":{"view":"announced"},"webPath":"/x"}}}""")).announcedAbsences!!
        assertEquals(3, line.count)
        assertEquals(SchoolRoute(SchoolPage.AbsentPupils, prefill = mapOf("view" to "announced")), routeFor(line.target))
        assertNull(parseHomeSummary(JSONObject("{$start}")).announcedAbsences)
    }

    @Test
    fun theAnnouncedPupilsAreTheRowsOfTheirView() = runBlocking { // FR-009
        val school = object : QueueSource by FakeAttendanceApi() {
            override suspend fun page(path: String, query: List<Pair<String, String>>) =
                JSONObject(if ("view" to "announced" in query) """{"items":[],"announced":[{"id":"n1"}]}""" else """{"items":[{"mark_id":"m1"}]}""")
        }
        val source = AbsentPupilsSource(school)
        assertEquals("n1", source.page("", listOf("view" to "announced")).getJSONArray("items").getJSONObject(0).getString("id"))
        assertEquals("m1", source.page("", listOf("view" to "all")).getJSONArray("items").getJSONObject(0).getString("mark_id"))
    }
}
