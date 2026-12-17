package com.manbitna.app.inbox

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.ThreadInput
import com.manbitna.app.R
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbTextArea
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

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
    /** Shown in a bottom sheet: no header of its own (028 M06). */
    sheet: Boolean = false,
) {
    val actions = rememberInboxActions()
    val scope = rememberCoroutineScope()
    var reload by remember { mutableStateOf(0) }
    // The version whose opening the school has confirmed (015 FR-026). It is saved, so a rotation,
    // a revisit or a reload of a confirmed opening never records it again.
    var openedSequence by rememberSaveable(id) { mutableStateOf<Int?>(null) }
    // The version whose opening is being sent right now. It is not saved: a request that was still
    // out when the screen was recreated is gone, so the new screen sends it again. The school
    // records an opening once, so a repeat of an unconfirmed one is harmless and a lost one is not.
    var sending by remember(id) { mutableStateOf<Int?>(null) }
    InboxPage(R.string.inbox_notice, modifier, back, framed = !sheet) {
        androidx.compose.runtime.key(reload) {
            val load = rememberInboxActions()
            InboxLoad(load, { membership.notice(id) }) { notice, _ ->
                val item = notice.item
                // Opening is what the person actually saw: it is recorded when this notice is on screen,
                // independently of acknowledging. A list, a prefetch or a preview never reaches here.
                LifecycleResumeEffect(id, item.sequence, notice.canOpen) {
                    if (notice.canOpen == true && openedSequence != item.sequence && sending != item.sequence) {
                        sending = item.sequence
                        scope.launch {
                            try {
                                membership.opened(id, item.sequence, inboxCommandKey())
                                openedSequence = item.sequence
                                reload++
                            } catch (cancelled: CancellationException) {
                                throw cancelled
                            } catch (_: Exception) {
                                // Unconfirmed: it is sent again the next time this notice is on screen.
                            } finally {
                                sending = null
                            }
                        }
                    }
                    onPauseOrDispose { }
                }
                InboxText(item.attribution.label)
                InboxText(inboxDate(item.publishedAt, timezone))
                if (item.classLabels.isNotEmpty()) InboxText(item.classLabels.joinToString(" · "))
                noticeBadges(item).forEach { InboxText(it) }
                InboxText(notice.body)
                InboxFeedback(actions)
                // One deliberate acknowledgement; the server records a missing opening in the same step.
                if (notice.canAcknowledge) {
                    InboxButton(R.string.inbox_acknowledge, !actions.busy) {
                        actions.write { key -> membership.acknowledge(id, item.sequence, key); reload++ }
                    }
                }
                if (item.state.value == "acknowledged") InboxText(stringResource(R.string.inbox_acknowledged))
                if (notice.replyChildren.isNotEmpty() || notice.canReplyToOfficeWithoutChild) {
                    var child by rememberSaveable(notice.replyChildren) { mutableStateOf(notice.replyChildren.singleOrNull()?.id) }
                    var body by rememberScreenDraft("notice-reply-$id") { mutableStateOf("") }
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
