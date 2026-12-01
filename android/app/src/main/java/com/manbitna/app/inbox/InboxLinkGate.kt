package com.manbitna.app.inbox

import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.app.R

@Composable
internal fun InboxLinkGate(
    api: InboxApi,
    locator: String,
    onOpen: (membershipId: String, noticeId: String) -> Unit,
    onSignOut: () -> Unit,
    onDismiss: () -> Unit,
) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_title, Modifier.safeDrawingPadding()) {
        InboxText(stringResource(R.string.inbox_link_account))
        InboxLoad(actions, { api.resolveLink(locator) }) { target, _ ->
            LaunchedEffect(target) { onOpen(target.membershipId, target.noticeId) }
            InboxButton(R.string.inbox_alert_open) { onOpen(target.membershipId, target.noticeId) }
        }
        InboxButton(R.string.action_sign_out, onClick = onSignOut)
        InboxButton(R.string.action_close, onClick = onDismiss)
    }
}
