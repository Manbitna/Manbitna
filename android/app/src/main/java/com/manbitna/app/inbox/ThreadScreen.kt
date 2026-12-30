package com.manbitna.app.inbox

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Assignment
import com.manbitna.api.inbox.generated.models.Message
import com.manbitna.api.inbox.generated.models.Review
import com.manbitna.api.inbox.generated.models.ThreadAssignee
import com.manbitna.api.inbox.generated.models.ThreadDetail
import com.manbitna.api.inbox.generated.models.ThreadEntry
import com.manbitna.api.inbox.generated.models.ThreadSummary
import com.manbitna.app.R
import com.manbitna.app.home.rememberKept
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalInviter
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbComposer
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataRow
import com.manbitna.app.ui.components.MbIconButton
import com.manbitna.app.ui.components.MbLink
import com.manbitna.app.ui.components.MbRowMenu
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbThread
import com.manbitna.app.ui.components.MbThreadMessage
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing

@Composable
internal fun ThreadScreen(
    membership: InboxApi.Membership,
    id: String,
    review: Boolean,
    initialCanAssign: Boolean,
    office: Boolean,
    timezone: String,
    modifier: Modifier,
    /** The notice this thread answers. */
    onNotice: (String) -> Unit = {},
    back: () -> Unit,
) {
    if (!review) {
        ThreadConversation(membership, id, office, timezone, modifier, onNotice, back)
        return
    }
    InboxPage(R.string.inbox_thread, modifier, back) {
        ThreadReview(membership, id, timezone)
        if (initialCanAssign) {
            var assigning by remember { mutableStateOf(false) }
            InboxButton(R.string.inbox_assign) { assigning = true }
            if (assigning) AssignSheet(membership, id, null, onDismiss = { assigning = false }, onAssigned = back)
        }
    }
}

@Composable
private fun ThreadReview(membership: InboxApi.Membership, id: String, timezone: String) {
    val actions = rememberInboxActions()
    var page by remember { mutableStateOf<ThreadDetail?>(null) }
    var reason by remember { mutableStateOf("") }
    InboxFeedback(actions)
    page?.let { detail -> ThreadEntries(detail.items, timezone) }
    val cursor = page?.nextCursor
    if (page == null || cursor != null) {
        MbTextArea(reason, { reason = it }, stringResource(R.string.inbox_review_reason), maxChars = 500, enabled = !actions.busy)
        InboxButton(R.string.inbox_review, reason.isNotBlank() && !actions.busy) {
            val input = Review(reason, cursor)
            actions.write { key ->
                page = membership.review(id, input, key)
                reason = ""
            }
        }
    }
}

/** A thread as a conversation (005 FR-043): who it is with, the oldest message at the top, the message field at the foot. */
@Composable
private fun ThreadConversation(
    membership: InboxApi.Membership,
    id: String,
    office: Boolean,
    timezone: String,
    modifier: Modifier,
    onNotice: (String) -> Unit,
    back: () -> Unit,
) {
    val actions = rememberInboxActions()
    // Said beside the message field: the page is scrolled to its end when a message is sent.
    val writing = rememberInboxActions()
    val space = LocalMbSpacing.current
    var cursor by rememberKept("thread-cursor/$id") { mutableStateOf<String?>(null) }
    var extras by rememberKept("thread-extras/$id") { mutableStateOf<List<ThreadEntry>>(emptyList()) }
    var detail by rememberKept("thread-shown/$id") { mutableStateOf<ThreadDetail?>(null) }
    var body by rememberScreenDraft("thread-reply-$id") { mutableStateOf("") }
    var menu by remember { mutableStateOf(false) }
    var assigning by remember { mutableStateOf(false) }
    fun show(first: ThreadDetail) {
        detail = first
        extras = emptyList()
        cursor = first.nextCursor
    }
    val thread = detail?.thread
    val assign = stringResource(R.string.inbox_assign)
    val resolve = stringResource(R.string.inbox_resolve)
    val more = listOfNotNull(
        MbDataAction(assign, R.drawable.ic_users) { assigning = true }.takeIf { thread?.canAssign == true && office },
        MbDataAction(resolve, R.drawable.ic_check) {
            writing.write { key ->
                membership.resolve(id, key)
                show(membership.thread(id))
            }
        }.takeIf { thread?.canResolve == true },
    )
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg).navigationBarsPadding()) {
        MbTopBar(
            title = thread?.label ?: stringResource(R.string.inbox_thread), subtitle = thread?.detail, onBack = back,
            actions = if (more.isEmpty()) null else ({ MbIconButton(R.drawable.ic_ellipsis_vertical, stringResource(R.string.nav_more), { menu = true }) }),
        )
        val scroll = rememberScrollState()
        // The newest message is what the person came for; loading older ones keeps the place.
        LaunchedEffect(detail?.items?.firstOrNull(), scroll.maxValue) { if (extras.isEmpty()) scroll.scrollTo(scroll.maxValue) }
        Column(
            Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll).padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            InboxLoad("thread/$id", actions, { membership.thread(id).also(::show) }) { _, _ ->
                val shown = detail ?: return@InboxLoad
                val about = shown.thread
                about.noticeId?.let { notice ->
                    MbLink(stringResource(R.string.inbox_thread_from_notice, about.subject.orEmpty()), { onNotice(notice) })
                }
                if (about.state != ThreadSummary.State.OPEN) InboxCaption(threadState(about.state))
                val next = cursor
                if (next != null) {
                    InboxButton(R.string.inbox_thread_older, !actions.busy) {
                        actions.run {
                            val page = membership.thread(id, next)
                            extras = extras + page.items
                            cursor = page.nextCursor
                        }
                    }
                } else if (about.sentByViewer == true) {
                    InboxCaption(about.counterpart?.let { stringResource(R.string.inbox_thread_sent_person, it) } ?: stringResource(R.string.inbox_thread_sent_office))
                }
                ThreadEntries(shown.items + extras, timezone)
            }
        }
        Column(Modifier.padding(horizontal = space.s4)) { InboxFeedback(writing) }
        if (thread?.canReply == true) {
            MbComposer(
                body, { body = it.take(4000) },
                onSend = {
                    val input = Message(body)
                    writing.write { key ->
                        membership.message(id, input, key)
                        body = ""
                        show(membership.thread(id))
                    }
                },
                modifier = Modifier.padding(space.s3),
                label = stringResource(R.string.inbox_post), sendLabel = stringResource(R.string.inbox_send), enabled = !writing.busy,
            )
        }
    }
    if (menu) MbBottomSheet(onDismiss = { menu = false }, title = stringResource(R.string.nav_more)) {
        MbRowMenu(MbDataRow(id = "", title = "", menu = more)) { menu = false }
    }
    if (assigning) AssignSheet(membership, id, thread?.assignee, onDismiss = { assigning = false }, onAssigned = back)
}

/** [entries] come newest first and read oldest first. What happened to the thread is a small line between the messages. */
@Composable
private fun ThreadEntries(entries: List<ThreadEntry>, timezone: String) {
    // The opening shares its moment with the first message.
    entries.reversed().sortedWith(compareBy({ it.at }, { it.kind != ThreadEntry.Kind.OPENED })).forEachIndexed { index, entry ->
        val kind = when (entry.kind) {
            ThreadEntry.Kind.MESSAGE -> null
            ThreadEntry.Kind.REVIEWED -> R.string.inbox_thread_reviewed
            ThreadEntry.Kind.ASSIGNED -> R.string.inbox_thread_assigned
            ThreadEntry.Kind.RESOLVED -> R.string.inbox_thread_resolved
            ThreadEntry.Kind.OPENED -> R.string.inbox_thread_opened
        }
        val at = inboxDate(entry.at, timezone)
        if (kind == null) MbThread(listOf(MbThreadMessage("$index", entry.actor, "", at, entry.text.orEmpty(), isMine = entry.mine == true)))
        else InboxCaption(listOf(stringResource(kind), entry.actor, at, entry.text.orEmpty()).filter { it.isNotBlank() }.joinToString(" · "))
    }
}

/** FR-015: who is in charge now, then the staff. Nobody is chosen before the person chooses. */
@Composable
private fun AssignSheet(membership: InboxApi.Membership, id: String, current: ThreadAssignee?, onDismiss: () -> Unit, onAssigned: () -> Unit) {
    val actions = rememberInboxActions()
    val inviter = LocalInviter.current
    val resources = LocalContext.current.resources
    var assignee by remember { mutableStateOf<Pair<String, String>?>(null) }
    val space = LocalMbSpacing.current
    MbBottomSheet(
        onDismiss = onDismiss,
        title = stringResource(R.string.inbox_assignee),
        footer = {
            MbButtonRow { button ->
                MbButton(stringResource(R.string.action_cancel), onDismiss, button, MbButtonVariant.Secondary)
                MbButton(
                    stringResource(R.string.inbox_assign),
                    {
                        val (person, name) = requireNotNull(assignee)
                        actions.write { key ->
                            membership.assign(id, Assignment(person), key)
                            inviter?.say(resources.getString(R.string.inbox_thread_reassigned, name))
                            onAssigned()
                        }
                    },
                    button, enabled = assignee != null && !actions.busy,
                )
            }
        },
    ) {
        Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            current?.let { InboxText(stringResource(R.string.inbox_current_assignee, it.name)) }
            InboxFeedback(actions)
            InboxOptions(membership, "staff") { options ->
                options.staff.filter { it.membershipId != current?.membershipId }.forEach { option ->
                    InboxChoice(option.label, assignee?.first == option.membershipId) {
                        if (!actions.busy) assignee = option.membershipId to option.label
                    }
                }
            }
        }
    }
}
