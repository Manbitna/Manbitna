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
    null -> noticeId?.let { SchoolRoute(SchoolPage.Inbox, it) }
    else -> null
}

@Composable
internal fun InboxLinkGate(
    api: InboxApi,
    locator: String,
    onOpen: (membershipId: String, route: SchoolRoute) -> Unit,
    onSignOut: () -> Unit,
    onDismiss: () -> Unit,
) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_title, Modifier.safeDrawingPadding()) {
        InboxText(stringResource(R.string.inbox_link_account))
        InboxLoad(actions, { api.resolveLink(locator) }) { target, _ ->
            val route = target.schoolRoute()
            if (route == null) {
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
