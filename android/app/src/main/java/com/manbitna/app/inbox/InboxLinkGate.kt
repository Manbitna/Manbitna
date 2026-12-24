package com.manbitna.app.inbox

import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.R
import com.manbitna.api.inbox.generated.models.LinkTarget
import com.manbitna.app.home.SchoolPage
import com.manbitna.app.home.SchoolRoute

internal fun LinkTarget.schoolRoute(): SchoolRoute? = when (destination?.value) {
    "conversation" -> destinationId?.let { SchoolRoute(SchoolPage.ConversationDetail, it) }
    "thread" -> destinationId?.let { SchoolRoute(SchoolPage.Inbox, it, relatedId = "thread") }
    "handover" -> SchoolRoute(SchoolPage.Inbox, relatedId = "handover")
    "suggestions" -> SchoolRoute(SchoolPage.Suggestions)
    "progress" -> destinationId?.let { SchoolRoute(SchoolPage.StudentProgress, it) }
    "activity" -> destinationId?.let { SchoolRoute(SchoolPage.Supervision, it) }
    null -> noticeId?.let { id ->
        childItem?.let { com.manbitna.app.presence.childItemRoute(it.itemType, id) }
            ?: SchoolRoute(SchoolPage.Inbox, id)
    }
    else -> null
}

@Composable
internal fun InboxLinkGate(
    api: InboxApi,
    locator: String,
    onOpen: (membershipId: String, route: SchoolRoute) -> Unit,
    onSignOut: () -> Unit,
    onDismiss: () -> Unit,
    /** A staff alert (037 T054): its route key and id, which the app resolves through its registry. */
    onOpenStaffAlert: (membershipId: String, route: String, id: String?) -> Unit = { _, _, _ -> },
) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_title, Modifier.safeDrawingPadding()) {
        InboxText(stringResource(R.string.inbox_link_account))
        InboxLoad("link/$locator", actions, { api.resolveLink(locator) }) { target, _ ->
            val alert = target.staffAlert
            val route = target.schoolRoute()
            if (alert != null) {
                val open = { onOpenStaffAlert(target.membershipId, alert.route, alert.id) }
                LaunchedEffect(target) { open() }
                InboxButton(R.string.inbox_alert_open) { open() }
            } else if (route == null) {
                InboxText(stringResource(R.string.inbox_no_longer_available))
            } else {
                LaunchedEffect(target) { onOpen(target.membershipId, route) }
                InboxButton(R.string.inbox_alert_open) { onOpen(target.membershipId, route) }
            }
        }
        InboxButton(R.string.action_sign_out, onClick = onSignOut)
        InboxButton(R.string.action_close, onClick = onDismiss)
    }
}
