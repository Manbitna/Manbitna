package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Call
import com.manbitna.api.inbox.generated.models.RecipientStatus
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbListRow

@Composable
internal fun NoticeStatusScreen(membership: InboxApi.Membership, id: String, modifier: Modifier, back: () -> Unit) {
    val actions = rememberInboxActions()
    var next by rememberKept("status-next/$id") { mutableStateOf<String?>(null) }
    var extra by rememberKept("status-extra/$id") { mutableStateOf<List<RecipientStatus>>(emptyList()) }
    var reminded by remember { mutableStateOf(false) }
    InboxPage(R.string.inbox_recipient_status, modifier, back) {
        InboxLoad("status/$id", actions, {
            val notice = membership.notice(id)
            notice to membership.recipients(id).also { next = it.nextCursor }
        }) { (notice, page), _ ->
            val rows = (page.items + extra).distinctBy { it.id }
            if (rows.isEmpty()) InboxText(stringResource(R.string.inbox_no_recipients))
            rows.forEach { row ->
                val label = when (row.state) {
                    RecipientStatus.State.NOT_OPENED -> R.string.inbox_not_opened
                    RecipientStatus.State.OPENED -> R.string.inbox_opened
                    RecipientStatus.State.ACKNOWLEDGED -> R.string.inbox_acknowledged
                }
                MbListRow(row.label, secondary = stringResource(label))
                if (row.canCall) key(row.id) { UrgentContact(membership, id, row) }
            }
            next?.let { cursor ->
                InboxButton(R.string.inbox_more, !actions.busy) {
                    actions.run {
                        val more = membership.recipients(id, cursor)
                        extra = extra + more.items
                        next = more.nextCursor
                    }
                }
            }
            if (!notice.item.archived && notice.item.flags.requestAcknowledgement) {
                if (reminded) InboxText(stringResource(R.string.inbox_reminded))
                InboxButton(R.string.inbox_remind, !actions.busy && !reminded) {
                    actions.write { command -> membership.remind(id, notice.item.sequence, command); reminded = true }
                }
            }
        }
    }
}

@Composable
private fun UrgentContact(membership: InboxApi.Membership, notice: String, recipient: RecipientStatus) {
    val context = LocalContext.current
    val actions = rememberInboxActions()
    var child by remember(recipient.callChildren) { mutableStateOf(recipient.callChildren.singleOrNull()?.id) }
    var unavailable by remember { mutableStateOf(false) }
    if (recipient.callChildren.size > 1) {
        InboxHeading(R.string.inbox_filter_child)
        recipient.callChildren.forEach { option ->
            InboxChoice(option.label, child == option.id) { if (!actions.busy) child = option.id }
        }
    }
    InboxFeedback(actions)
    if (unavailable) InboxText(stringResource(R.string.inbox_dialer_unavailable))
    InboxButton(R.string.inbox_log_call, child != null && !actions.busy) {
        val selected = requireNotNull(child)
        unavailable = false
        actions.write { command ->
            val response = membership.call(notice, recipient.id, Call(selected), command)
            if (!dialerUri.matches(response.telUri)) unavailable = true
            else try {
                context.startActivity(Intent(Intent.ACTION_DIAL, Uri.parse(response.telUri)))
            } catch (_: ActivityNotFoundException) { unavailable = true }
        }
    }
}

private val dialerUri = Regex("tel:\\+[1-9][0-9]{1,14}")
