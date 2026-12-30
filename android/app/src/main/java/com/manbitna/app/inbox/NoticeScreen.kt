package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Archive
import com.manbitna.api.inbox.generated.models.Correction
import com.manbitna.api.inbox.generated.models.NoticeDetail
import com.manbitna.api.inbox.generated.models.PersonOption
import com.manbitna.api.inbox.generated.models.ThreadInput
import com.manbitna.app.R
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbNotice
import com.manbitna.app.ui.components.MbNoticeData
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.theme.LocalMbSpacing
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
    // 040 behaviour notes: an item type's own rendering in place of the notice body; null keeps the body.
    body: (@Composable () -> Unit)? = null,
    // 040 behaviour notes: the item type's own title; with [body] its history is in the body, so no notice history.
    title: String? = null,
    onOpenCoverDesk: (date: String) -> Unit = {},
) {
    val actions = rememberInboxActions()
    val scope = rememberCoroutineScope()
    var reload by rememberKept("notice-reload/$id") { mutableStateOf(0) }
    // The version whose opening the school has confirmed (015 FR-026). It is saved, so a rotation,
    // a revisit or a reload of a confirmed opening never records it again.
    var openedSequence by rememberSaveable(id) { mutableStateOf<Int?>(null) }
    // The version whose opening is being sent right now. It is not saved: a request that was still
    // out when the screen was recreated is gone, so the new screen sends it again. The school
    // records an opening once, so a repeat of an unconfirmed one is harmless and a lost one is not.
    var sending by remember(id) { mutableStateOf<Int?>(null) }
    InboxPage(R.string.inbox_notice, modifier, back, framed = !sheet, titleText = title) {
        androidx.compose.runtime.key(reload) {
            val load = rememberInboxActions()
            InboxLoad("notice/$id/$reload", load, { membership.notice(id) }) { notice, _ ->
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
                val note = body
                if (note == null) {
                    MbNotice(
                        MbNoticeData(
                            id = item.id, sender = item.attribution.label, title = item.title.orEmpty(), time = inboxDate(item.publishedAt, timezone),
                            body = notice.body, chips = item.classLabels + noticeBadges(item),
                        ),
                        contentPadding = 0.dp,
                    )
                    item.author?.let { InboxCaption(stringResource(R.string.inbox_written_by, it)) }
                } else { // 040 behaviour notes; a note carries its own date
                    InboxText(item.attribution.label)
                    item.title?.let { InboxText(it) }
                    note()
                }
                notice.action?.let { act -> InboxButton(R.string.home_open_cover_desk, !actions.busy) { onOpenCoverDesk(act.date.toString()) } }
                InboxFeedback(actions)
                if (item.state.value == "acknowledged") InboxText(stringResource(R.string.inbox_acknowledged))
                // FR-042: whom a reply is about, and the conversation that already answers this notice for them.
                val about: List<String?> = notice.replyChildren.map { it.id }.ifEmpty { listOf(null).takeIf { notice.canReplyToOfficeWithoutChild }.orEmpty() }
                val threads = notice.replyThreads.orEmpty().associate { it.childId to it.threadId }
                val only = if (about.size == 1) threads[about.first()] else null
                var replying by rememberSaveable { mutableStateOf(false) }
                var correcting by rememberSaveable { mutableStateOf(false) }
                var archiving by rememberSaveable { mutableStateOf(false) }
                val more = listOfNotNull(
                    // 040: a note shows its own versions.
                    MbDataAction(stringResource(R.string.inbox_history), R.drawable.ic_clock, onClick = onHistory).takeIf { note == null },
                    MbDataAction(stringResource(R.string.inbox_correct_short), R.drawable.ic_pencil) { correcting = true }.takeIf { notice.canCorrect == true },
                    MbDataAction(stringResource(R.string.inbox_archive_short), R.drawable.ic_inbox, danger = true) { archiving = true }.takeIf { notice.canArchive == true },
                )
                val status = notice.canViewStatus == true
                if (about.isEmpty() && !status && !notice.canAcknowledge) {
                    MbButtonRow { button -> more.forEach { MbButton(it.label, it.onClick, button, MbButtonVariant.Secondary) } }
                } else MbButtonRow(more = more) { button ->
                    if (status) MbButton(stringResource(R.string.inbox_recipient_status), onStatus, button, MbButtonVariant.Secondary)
                    if (only != null) MbButton(stringResource(R.string.inbox_open_thread), { onThread(only) }, button, MbButtonVariant.Secondary)
                    else if (about.isNotEmpty()) MbButton(stringResource(R.string.inbox_private_reply), { replying = true }, button, MbButtonVariant.Secondary)
                    // One deliberate acknowledgement; the server records a missing opening in the same step.
                    if (notice.canAcknowledge) {
                        MbButton(
                            stringResource(R.string.inbox_acknowledge),
                            { actions.write { key -> membership.acknowledge(id, item.sequence, key); reload++ } },
                            button, enabled = !actions.busy,
                        )
                    }
                }
                if (replying) ReplySheet(membership, id, notice.replyChildren, threads, onDismiss = { replying = false }) { thread ->
                    replying = false
                    // The notice then offers the conversation instead of an empty form.
                    reload++
                    onThread(thread)
                }
                if (correcting) CorrectionSheet(membership, notice, onDismiss = { correcting = false }) { correcting = false; reload++ }
                if (archiving) ArchiveSheet(membership, notice, onDismiss = { archiving = false }) { archiving = false; reload++ }
            }
        }
    }
}

/** «ردّ خاص»: the child when there are several, then the message. What was typed stays until it is sent. */
@Composable
private fun ReplySheet(
    membership: InboxApi.Membership,
    notice: String,
    children: List<PersonOption>,
    threads: Map<String?, String>,
    onDismiss: () -> Unit,
    onThread: (String) -> Unit,
) {
    val actions = rememberInboxActions()
    val space = LocalMbSpacing.current
    var child by rememberScreenDraft("notice-reply-child-$notice") { mutableStateOf(children.singleOrNull()?.id) }
    var subject by rememberScreenDraft("notice-reply-title-$notice") { mutableStateOf("") }
    var body by rememberScreenDraft("notice-reply-$notice") { mutableStateOf("") }
    val existing = child?.let { threads[it] }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.inbox_private_reply),
        footer = {
            MbButtonRow { button ->
                MbButton(stringResource(R.string.action_cancel), onDismiss, button, MbButtonVariant.Secondary)
                if (existing != null) MbButton(stringResource(R.string.inbox_open_thread), { onThread(existing) }, button)
                else MbButton(
                    stringResource(R.string.inbox_send),
                    {
                        val input = ThreadInput(ThreadInput.Kind.NOTICE_REPLY, body, noticeId = notice, childId = child, title = subject.ifBlank { null })
                        actions.write { key ->
                            val thread = membership.startThread(input, key).id
                            body = ""
                            subject = ""
                            onThread(thread)
                        }
                    },
                    button, enabled = !actions.busy && body.isNotBlank() && (child != null || children.isEmpty()),
                )
            }
        },
    ) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            if (children.size > 1) InboxHeading(R.string.inbox_col_pupil)
            if (children.size > 1) children.forEach { option -> InboxChoice(option.label, child == option.id) { child = option.id } }
            if (existing == null) {
                InboxTitleField(subject, !actions.busy) { subject = it }
                MbTextArea(body, { body = it }, stringResource(R.string.inbox_post), maxChars = 4000, enabled = !actions.busy)
                InboxFeedback(actions)
            }
        }
    }
}

/** FR-044: the correction starts from the text that was sent. */
@Composable
private fun CorrectionSheet(membership: InboxApi.Membership, notice: NoticeDetail, onDismiss: () -> Unit, onDone: () -> Unit) {
    val actions = rememberInboxActions()
    val space = LocalMbSpacing.current
    var body by rememberSaveable { mutableStateOf(notice.body) }
    var subject by rememberSaveable { mutableStateOf(notice.item.title.orEmpty()) }
    var reason by rememberSaveable { mutableStateOf("") }
    var significant by rememberSaveable { mutableStateOf(false) }
    var freshAck by rememberSaveable { mutableStateOf(false) }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.inbox_correct),
        footer = {
            MbButtonRow { button ->
                MbButton(stringResource(R.string.action_cancel), onDismiss, button, MbButtonVariant.Secondary)
                MbButton(
                    stringResource(R.string.inbox_correct_short),
                    {
                        val kind = if (significant) Correction.Kind.SIGNIFICANT_CORRECTION else Correction.Kind.MINOR_CORRECTION
                        val input = Correction(notice.item.sequence, kind, body, reason, significant && freshAck, title = subject)
                        actions.write { command -> membership.correct(notice.item.id, input, command); onDone() }
                    },
                    button, enabled = body.isNotBlank() && reason.isNotBlank() && !actions.busy,
                )
            }
        },
    ) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            InboxTitleField(subject, !actions.busy) { subject = it }
            MbTextArea(body, { body = it }, stringResource(R.string.inbox_body), maxChars = 4000, enabled = !actions.busy)
            MbCheckbox(significant, { significant = it }, stringResource(R.string.inbox_significant_correction), enabled = !actions.busy)
            if (significant && notice.item.flags.requestAcknowledgement) {
                MbCheckbox(freshAck, { freshAck = it }, stringResource(R.string.inbox_fresh_ack), enabled = !actions.busy)
            }
            MbTextArea(reason, { reason = it }, stringResource(R.string.inbox_change_reason), maxChars = 500, enabled = !actions.busy)
            InboxFeedback(actions)
        }
    }
}

@Composable
private fun ArchiveSheet(membership: InboxApi.Membership, notice: NoticeDetail, onDismiss: () -> Unit, onDone: () -> Unit) {
    val actions = rememberInboxActions()
    val space = LocalMbSpacing.current
    var reason by rememberSaveable { mutableStateOf("") }
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.inbox_archive_notice),
        footer = {
            MbButtonRow { button ->
                MbButton(stringResource(R.string.action_cancel), onDismiss, button, MbButtonVariant.Secondary)
                MbButton(
                    stringResource(R.string.inbox_archive_short),
                    { actions.write { command -> membership.archive(notice.item.id, Archive(notice.item.sequence, reason), command); onDone() } },
                    button, MbButtonVariant.Danger, enabled = reason.isNotBlank() && !actions.busy,
                )
            }
        },
    ) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            InboxCaption(notice.item.title ?: notice.item.summary)
            MbTextArea(reason, { reason = it }, stringResource(R.string.inbox_change_reason), maxChars = 500, enabled = !actions.busy)
            InboxFeedback(actions)
        }
    }
}
