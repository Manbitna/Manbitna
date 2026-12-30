package com.manbitna.app.extrasessions

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.manbitna.app.api.SchedulingApi
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute
import java.time.LocalDate

/** Draws the 039 pages of [extraSessionPages]; the shell has already checked `SchoolAccess.allows`. */
@Composable
internal fun ExtraSessionsDestination(
    api: SchedulingApi,
    source: com.manbitna.app.followup.QueueSource,
    route: SchoolRoute,
    office: Boolean,
    today: LocalDate,
    timezone: String,
    monthNames: String?,
    open: (SchoolRoute) -> Unit,
    back: () -> Unit,
    modifier: Modifier = Modifier,
) {
    when (route.page) {
        SchoolPage.ExtraSessionForm -> ExtraSessionFormScreen(
            api, office, sessionId = route.id, groupId = route.relatedId, date = route.date,
            today = today, monthNames = monthNames, onBack = back, modifier = modifier,
            onOpenSession = { open(SchoolRoute(SchoolPage.Register, it.sessionId, it.group.id, it.date)) },
            onAddGroup = { open(SchoolRoute(SchoolPage.Groups)) },
        )
        SchoolPage.ExtraSessions -> ExtraSessionsScreen(
            api, route.id, timezone, monthNames,
            onAdd = { open(extraSessionAddRoute()) },
            onEdit = { open(extraSessionEditRoute(it.sessionId, it.group.id)) },
            onOpenSession = { open(SchoolRoute(SchoolPage.Register, it.sessionId, it.group.id, it.date)) },
            onCancel = { open(SchoolRoute(SchoolPage.SessionCancellation, it.sessionId)) },
            onOpenTypes = { open(SchoolRoute(SchoolPage.ExtraSessionTypes)) },
            onBack = back,
            modifier = modifier,
            initialView = route.relatedId,
        )
        SchoolPage.ExtraSessionTypes -> ExtraSessionTypesScreen(api, source, back, modifier)
        else -> error("Not an extra-session destination: ${route.page}")
    }
}
