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
    /** [itemType] is set for a child-specific item: it opens outside الرسائل (037 FR-021, 005 FR-034), a 038 request on its own page. */
    onOpen: (membershipId: String, noticeId: String, itemType: String?) -> Unit,
    onSignOut: () -> Unit,
    onDismiss: () -> Unit,
    /** A staff alert (037 T054): its route key and id, which the app resolves through its registry. */
    onOpenStaffAlert: (membershipId: String, route: String, id: String?) -> Unit = { _, _, _ -> },
) {
    val actions = rememberInboxActions()
    InboxPage(R.string.inbox_title, Modifier.safeDrawingPadding()) {
        InboxText(stringResource(R.string.inbox_link_account))
        InboxLoad(actions, { api.resolveLink(locator) }) { target, _ ->
            val childItem = target.childItem?.itemType
            val open: () -> Unit = {
                val alert = target.staffAlert
                val notice = target.noticeId
                if (alert != null) onOpenStaffAlert(target.membershipId, alert.route, alert.id)
                else if (notice != null) onOpen(target.membershipId, notice, childItem)
            }
            LaunchedEffect(target) { open() }
            InboxButton(R.string.inbox_alert_open) { open() }
        }
        InboxButton(R.string.action_sign_out, onClick = onSignOut)
        InboxButton(R.string.action_close, onClick = onDismiss)
    }
}
