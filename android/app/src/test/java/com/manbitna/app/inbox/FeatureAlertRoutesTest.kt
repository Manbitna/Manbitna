package com.manbitna.app.inbox

import com.manbitna.api.inbox.generated.models.LinkTarget
import com.manbitna.api.inbox.generated.models.LinkTarget.Destination
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class FeatureAlertRoutesTest {
    @Test
    fun featureAlertsOpenTheirAuthorizedDestinations() {
        val cases = listOf(
            LinkTarget("m", destination = Destination.CONVERSATION, destinationId = "room") to
                SchoolRoute(SchoolPage.ConversationDetail, "room"),
            LinkTarget("m", destination = Destination.THREAD, destinationId = "thread") to
                SchoolRoute(SchoolPage.Inbox, "thread", relatedId = "thread"),
            LinkTarget("m", destination = Destination.HANDOVER) to SchoolRoute(SchoolPage.Inbox, relatedId = "handover"),
            LinkTarget("m", destination = Destination.SUGGESTIONS) to SchoolRoute(SchoolPage.Suggestions),
            LinkTarget("m", destination = Destination.PROGRESS, destinationId = "pupil") to
                SchoolRoute(SchoolPage.StudentProgress, "pupil"),
            LinkTarget("m", destination = Destination.ACTIVITY, destinationId = "act-1") to
                SchoolRoute(SchoolPage.Supervision, "act-1"),
            LinkTarget("m", destination = Destination.ACTIVITY_OFFICE, destinationId = "act-2") to
                SchoolRoute(SchoolPage.Activities, "act-2"),
            LinkTarget("m", destination = Destination.STATEMENT) to SchoolRoute(SchoolPage.Statement),
            LinkTarget("m", destination = Destination.REGISTER, destinationId = "sess-1") to
                SchoolRoute(SchoolPage.Register, "sess-1"),
            LinkTarget("m", destination = Destination.OFFICE_ABSENCE, destinationId = "abs-1") to
                SchoolRoute(SchoolPage.OfficeAbsence, "abs-1"),
            LinkTarget("m", destination = Destination.MY_ABSENCE, destinationId = "abs-2") to
                SchoolRoute(SchoolPage.MyAbsence, "abs-2"),
            LinkTarget("m", destination = Destination.FAMILY_ATTENDANCE, destinationId = "pupil-2") to
                SchoolRoute(SchoolPage.FamilyAttendance, "pupil-2"),
        )
        cases.forEach { (target, route) -> assertEquals(route, target.schoolRoute()) }
        assertNull(LinkTarget("m", destination = Destination.THREAD).schoolRoute())
    }

    @Test
    fun subdomainSchoolHostValidationMatchesServer() {
        val locator = "D4-tW9zLRp-hZXCGdyiVDioqKioqKioqKioqKioqKio"
        assertEquals(locator, inboxLocatorFromUri("https://sidr.manbitna.com/inbox/open/$locator", "https://manbitna.com/api/v1"))
        assertNull(inboxLocatorFromUri("https://demo.manbitna.com/inbox/open/$locator", "https://manbitna.com/api/v1"))
        assertNull(inboxLocatorFromUri("https://a.b.manbitna.com/inbox/open/$locator", "https://manbitna.com/api/v1"))
        assertNull(inboxLocatorFromUri("https://xn--abc.manbitna.com/inbox/open/$locator", "https://manbitna.com/api/v1"))
        assertNull(inboxLocatorFromUri("https://evil.example/inbox/open/$locator", "https://manbitna.com/api/v1"))
    }

    @Test
    fun optionalDispatchQueryParamIsAcceptedOnlyWhenValidUuid() {
        val locator = "D4-tW9zLRp-hZXCGdyiVDioqKioqKioqKioqKioqKio"
        val dispatch = "01940000-0000-7000-8000-000000000042"
        val valid = "https://sidr.manbitna.com/inbox/open/$locator?d=$dispatch"
        assertEquals(locator, inboxLocatorFromUri(valid, "https://manbitna.com/api/v1"))
        assertEquals(dispatch, inboxDispatchIdFromUri(valid))
        assertNull(inboxLocatorFromUri("https://sidr.manbitna.com/inbox/open/$locator?d=not-a-uuid", "https://manbitna.com/api/v1"))
        assertNull(inboxLocatorFromUri("https://sidr.manbitna.com/inbox/open/$locator?x=1", "https://manbitna.com/api/v1"))
    }
}
