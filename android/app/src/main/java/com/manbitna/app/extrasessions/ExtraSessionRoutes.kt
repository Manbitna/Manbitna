package com.manbitna.app.extrasessions

import com.manbitna.app.home.AttentionDestination
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute

/** The 039 pages, drawn by [ExtraSessionsDestination]. */
internal val extraSessionPages = setOf(SchoolPage.ExtraSessionForm, SchoolPage.ExtraSessions, SchoolPage.ExtraSessionTypes)

/**
 * Attention route `extra_sessions` (R13): «new extra sessions» opens the list, «needs a decision» names its session,
 * whose sheet opens over the list.
 */
internal val extraSessionAttentionRoutes: Map<String, AttentionDestination> = mapOf(
    "extra_sessions" to AttentionDestination.Page { id -> SchoolRoute(SchoolPage.ExtraSessions, id, UNSEEN_VIEW.takeIf { id == null }) },
)

/**
 * Staff alert route `extra_session` (R13, id = session id): the direction opens the session's sheet in the list,
 * a teacher the dated session page (its register, or the upcoming lesson before it opens).
 */
internal fun extraSessionAlertRoute(office: Boolean, sessionId: String?): SchoolRoute = when {
    office -> SchoolRoute(SchoolPage.ExtraSessions, sessionId)
    sessionId != null -> SchoolRoute(SchoolPage.Register, sessionId)
    else -> SchoolRoute(SchoolPage.Home)
}

/**
 * The registry a staff alert link resolves through (`staffAlertRoute`): the attention routes plus `extra_session`, whose
 * page depends on the reader's role, which the shared registry cannot know.
 */
internal fun staffAlertRoutes(office: Boolean): Map<String, AttentionDestination> =
    com.manbitna.app.home.attentionRoutes + ("extra_session" to AttentionDestination.Page { id -> extraSessionAlertRoute(office, id) })

/** The list's `relatedId`: it opens on the sessions nobody reviewed, which the card counts (FR-045). */
internal const val UNSEEN_VIEW = "unseen"

/** The add form, from a group page (group prefilled and locked) or a week (nothing prefilled). */
internal fun extraSessionAddRoute(groupId: String? = null, date: String? = null) =
    SchoolRoute(SchoolPage.ExtraSessionForm, relatedId = groupId, date = date)

/** The same form for an existing session; the group stays locked. */
internal fun extraSessionEditRoute(sessionId: String, groupId: String) =
    SchoolRoute(SchoolPage.ExtraSessionForm, id = sessionId, relatedId = groupId)
