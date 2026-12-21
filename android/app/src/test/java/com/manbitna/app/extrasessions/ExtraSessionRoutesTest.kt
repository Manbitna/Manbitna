package com.manbitna.app.extrasessions

import com.manbitna.app.home.AttentionDestination
import com.manbitna.app.home.SchoolAccess
import com.manbitna.app.home.SchoolNavigation
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import com.manbitna.app.home.attentionRoutes
import com.manbitna.app.home.staffAlertRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 039 routes (research R13) and the list's query mapping. */
class ExtraSessionRoutesTest {
    @Test fun theAttentionCardsOpenTheListAndASessionsSheet() {
        val page = attentionRoutes["extra_sessions"] as AttentionDestination.Page
        assertEquals(SchoolRoute(SchoolPage.ExtraSessions), page.route(null))
        assertEquals(SchoolRoute(SchoolPage.ExtraSessions, "s1"), page.route("s1"))
    }

    @Test fun aStaffAlertOpensTheSheetForTheDirectionAndTheDatedPageForATeacher() {
        assertEquals(SchoolRoute(SchoolPage.ExtraSessions, "s1"), extraSessionAlertRoute(office = true, "s1"))
        assertEquals(SchoolRoute(SchoolPage.Register, "s1"), extraSessionAlertRoute(office = false, "s1"))
    }

    @Test fun theStaffAlertLinkResolvesThroughTheCarrierRegistry() {
        val director = SchoolAccess("director", emptyList())
        val teacher = SchoolAccess("teacher", emptyList())
        assertEquals(SchoolRoute(SchoolPage.ExtraSessions, "s1"), staffAlertRoute("extra_session", "s1", staffAlertRoutes(true), director::allows))
        assertEquals(SchoolRoute(SchoolPage.Register, "s1"), staffAlertRoute("extra_session", "s1", staffAlertRoutes(false), teacher::allows))
        assertEquals(null, staffAlertRoute("extra_session", "s1", staffAlertRoutes(false), SchoolAccess("guardian", emptyList())::allows))
        // The cards keep their own route.
        assertEquals(SchoolRoute(SchoolPage.ExtraSessions, "s1"), staffAlertRoute("extra_sessions", "s1", staffAlertRoutes(true), director::allows))
    }

    @Test fun theFormRoutesCarryGroupDateAndSession() {
        assertEquals(SchoolRoute(SchoolPage.ExtraSessionForm, relatedId = "g1"), extraSessionAddRoute("g1"))
        assertEquals(SchoolRoute(SchoolPage.ExtraSessionForm, date = "2026-12-17"), extraSessionAddRoute(date = "2026-12-17"))
        assertEquals(SchoolRoute(SchoolPage.ExtraSessionForm, "s1", "g1"), extraSessionEditRoute("s1", "g1"))
        extraSessionPages.forEach { assertTrue(SchoolRoute(it).hasRequiredArguments()) }
    }

    @Test fun teachersAddAndTheDirectionReviews() {
        val director = SchoolAccess("director", emptyList())
        val administrator = SchoolAccess("administrator", emptyList())
        val teacher = SchoolAccess("teacher", emptyList())
        val guardian = SchoolAccess("guardian", emptyList())
        for (office in listOf(director, administrator)) extraSessionPages.forEach { assertTrue(office.allows(it)) }
        assertTrue(teacher.allows(SchoolPage.ExtraSessionForm))
        assertFalse(teacher.allows(SchoolPage.ExtraSessions))
        assertFalse(teacher.allows(SchoolPage.ExtraSessionTypes))
        extraSessionPages.forEach { assertFalse(guardian.allows(it)) }
        assertFalse(SchoolAccess("finance_officer", listOf("tuition")).allows(SchoolPage.ExtraSessionForm))
    }

    @Test fun aRouteSurvivesSaveAndRestore() {
        val nav = SchoolNavigation("scope").push(extraSessionEditRoute("s1", "g1")).push(SchoolRoute(SchoolPage.ExtraSessions, "s1"))
        assertEquals(nav.entries, SchoolNavigation.restore("scope", nav.save()).entries)
    }

    @Test fun theChipsSendTheContractsValues() {
        assertEquals(listOf("week", "month", "all"), ExtraPeriod.entries.map { it.wire })
        assertEquals(listOf(null, "unseen", "teachers", "office", "cancelled"), ExtraFilter.entries.map { it.wire })
    }

    @Test fun theSummaryTotalIsHoursAndMinutes() {
        assertEquals("0:45", extraTotal(45))
        assertEquals("5:30", extraTotal(330))
    }

    @Test fun typeNamesAreOneToFortyCharacters() {
        assertFalse(typeLabelValid("  "))
        assertTrue(typeLabelValid("مراجعة"))
        assertTrue(typeLabelValid("x".repeat(40)))
        assertFalse(typeLabelValid("x".repeat(41)))
    }
}
