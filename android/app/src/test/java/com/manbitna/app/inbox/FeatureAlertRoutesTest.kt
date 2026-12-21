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
        )
        cases.forEach { (target, route) -> assertEquals(route, target.schoolRoute()) }
        assertNull(LinkTarget("m", destination = Destination.THREAD).schoolRoute())
    }
}
