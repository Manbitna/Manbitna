package com.manbitna.app.presence

import com.manbitna.app.R
import com.manbitna.app.home.AttentionDestination
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute

/**
 * 038's office cards in «يحتاج انتباهك» (FR-046, contract routes). The escalated card's «اتصال» opens the tracking page,
 * whose call list needs the contact permission; without it the same page shows the replies only (FR-024).
 */
internal val presenceAttentionRoutes: Map<String, AttentionDestination> = mapOf(
    "presence_tracking" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.PresenceRequest, id) },
    "presence_call" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.PresenceRequest, id) },
    "presence_group" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.PresenceGroup, id) },
    // FR-058: a lesson its teacher cancelled (review/cancel screen), and a dated session alert (register).
    "session_cancellation" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.SessionCancellation, id) },
    "session" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.Register, id) },
    // 059: fallback for teachers when no upcoming session exists.
    "student" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.StudentRecord, id) },
    // The staff-alert carrier's escalation/answer push (`staffAlert.route`, id = requestId) opens office tracking.
    "presence_request" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.PresenceRequest, id) },
)

/** Urgent and escalated cards say so with the warning triangle (and in words, from the server). */
internal val presenceAttentionIcons: Map<String, Int> = mapOf(
    "presence_urgent" to R.drawable.ic_triangle_alert,
    "presence_escalated" to R.drawable.ic_triangle_alert,
    "session_cancelled_by_teacher" to R.drawable.ic_triangle_alert,
    "presence_follow_up" to R.drawable.ic_bell,
)
