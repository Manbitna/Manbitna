package com.manbitna.app.inbox

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.ThreadInput
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbTextArea

@Composable
internal fun NoticeScreen(
    membership: InboxApi.Membership,
    id: String,
    timezone: String,
    modifier: Modifier,
    back: () -> Unit,
    onHistory: () -> Unit,
    onStatus: () -> Unit,
    onThread: (String) -> Unit,
) {
    val actions = rememberInboxActions()
    var reload by remember { mutableStateOf(0) }
    InboxPage(R.string.inbox_notice, modifier, back) {
        androidx.compose.runtime.key(reload) {
            val load = rememberInboxActions()
            InboxLoad(load, { membership.notice(id) }) { notice, _ ->
                val item = notice.item
                InboxText(item.attribution.label)
                InboxText(inboxDate(item.publishedAt, timezone))
                if (item.classLabels.isNotEmpty()) InboxText(item.classLabels.joinToString(" · "))
                noticeBadges(item).forEach { InboxText(it) }
                InboxText(notice.body)
                InboxFeedback(actions)
                if (notice.canOpen == true) {
                    InboxButton(R.string.inbox_mark_opened, !actions.busy) {
                        actions.write { key -> membership.opened(id, item.sequence, key); reload++ }
                    }
                }
                if (notice.canAcknowledge) {
                    InboxButton(R.string.inbox_acknowledge, !actions.busy) {
                        actions.write { key -> membership.acknowledge(id, item.sequence, key); reload++ }
                    }
                }
                if (item.state.value == "acknowledged") InboxText(stringResource(R.string.inbox_acknowledged))
                if (notice.replyChildren.isNotEmpty() || notice.canReplyToOfficeWithoutChild) {
                    var child by remember(notice.replyChildren) { mutableStateOf(notice.replyChildren.singleOrNull()?.id) }
                    var body by remember { mutableStateOf("") }
                    InboxHeading(R.string.inbox_private_reply)
                    notice.replyChildren.forEach { option ->
                        InboxChoice(option.label, child == option.id) { child = option.id }
                    }
                    MbTextArea(body, { body = it }, stringResource(R.string.inbox_post), maxChars = 4000, enabled = !actions.busy)
                    InboxButton(R.string.inbox_send, !actions.busy && body.isNotBlank() &&
                        (child != null || notice.canReplyToOfficeWithoutChild)) {
                        val input = ThreadInput(ThreadInput.Kind.NOTICE_REPLY, body, noticeId = id, childId = child)
                        actions.write { key -> onThread(membership.startThread(input, key).id) }
                    }
                }
                InboxButton(R.string.inbox_history, !actions.busy, onHistory)
                if (notice.canViewStatus == true) InboxButton(R.string.inbox_recipient_status, !actions.busy, onStatus)
            }
        }
    }
}
