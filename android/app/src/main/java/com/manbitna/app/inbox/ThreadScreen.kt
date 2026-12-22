package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.Assignment
import com.manbitna.api.inbox.generated.models.Message
import com.manbitna.api.inbox.generated.models.Review
import com.manbitna.api.inbox.generated.models.ThreadDetail
import com.manbitna.api.inbox.generated.models.ThreadEntry
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbTextArea

@Composable
internal fun ThreadScreen(
    membership: InboxApi.Membership,
    id: String,
    review: Boolean,
    initialCanAssign: Boolean,
    office: Boolean,
    timezone: String,
    modifier: Modifier,
    back: () -> Unit,
) {
    InboxPage(R.string.inbox_thread, modifier, back) {
        if (review) {
            ThreadReview(membership, id, timezone)
            if (initialCanAssign) {
                val actions = rememberInboxActions()
                InboxFeedback(actions)
                AssignmentForm(membership, id, actions, back)
            }
        } else {
            ThreadConversation(membership, id, office, timezone, back)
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

@Composable
private fun ThreadConversation(
    membership: InboxApi.Membership,
    id: String,
    office: Boolean,
    timezone: String,
    back: () -> Unit,
) {
    val actions = rememberInboxActions()
    var cursor by rememberKept("thread-cursor/$id") { mutableStateOf<String?>(null) }
    var extras by rememberKept("thread-extras/$id") { mutableStateOf<List<ThreadEntry>>(emptyList()) }
    var body by remember { mutableStateOf("") }
    var updatedPage by rememberKept("thread-updated/$id") { mutableStateOf<ThreadDetail?>(null) }
    InboxLoad("thread/$id", actions, {
        membership.thread(id).also { cursor = it.nextCursor; extras = emptyList() }
    }) { first, _ ->
        val detail = updatedPage ?: first
        val thread = detail.thread
        InboxText(threadState(thread.state))
        ThreadEntries(detail.items + extras, timezone)
        cursor?.let { next ->
            InboxButton(R.string.inbox_more, !actions.busy) {
                actions.run {
                    val page = membership.thread(id, next)
                    extras = extras + page.items
                    cursor = page.nextCursor
                }
            }
        }
        if (thread.canReply) {
            MbTextArea(body, { body = it }, stringResource(R.string.inbox_post), maxChars = 4000, enabled = !actions.busy)
            InboxButton(R.string.inbox_send, body.isNotBlank() && !actions.busy) {
                val input = Message(body)
                actions.write { key ->
                    membership.message(id, input, key)
                    body = ""
                    val updated = membership.thread(id)
                    extras = emptyList()
                    cursor = updated.nextCursor
                    updatedPage = updated
                }
            }
        }
        if (thread.canAssign && office) AssignmentForm(membership, id, actions, back)
        if (thread.canResolve) {
            InboxButton(R.string.inbox_resolve, !actions.busy) {
                actions.write { key ->
                    membership.resolve(id, key)
                    val updated = membership.thread(id)
                    extras = emptyList()
                    cursor = updated.nextCursor
                    updatedPage = updated
                }
            }
        }
    }
}

@Composable
private fun ThreadEntries(entries: List<ThreadEntry>, timezone: String) {
    entries.forEach { entry ->
        val kind = when (entry.kind) {
            ThreadEntry.Kind.MESSAGE -> null
            ThreadEntry.Kind.REVIEWED -> R.string.inbox_thread_reviewed
            ThreadEntry.Kind.ASSIGNED -> R.string.inbox_thread_assigned
            ThreadEntry.Kind.RESOLVED -> R.string.inbox_thread_resolved
            ThreadEntry.Kind.OPENED -> R.string.inbox_thread_opened
        }
        kind?.let { InboxHeading(it) }
        InboxText(listOf(entry.actor, inboxDate(entry.at, timezone)).filter { it.isNotBlank() }.joinToString(" · "))
        entry.text?.let { InboxText(it) }
    }
}

@Composable
private fun AssignmentForm(membership: InboxApi.Membership, id: String, actions: InboxActions, onAssigned: () -> Unit) {
    var selecting by remember { mutableStateOf(false) }
    var assignee by remember { mutableStateOf<String?>(null) }
    if (!selecting) {
        InboxButton(R.string.inbox_assign, !actions.busy) { selecting = true }
        return
    }
    InboxHeading(R.string.inbox_assignee)
    InboxOptions(membership, "staff") { options ->
        options.staff.forEach { option ->
            InboxChoice(option.label, assignee == option.membershipId) {
                if (!actions.busy) assignee = option.membershipId
            }
        }
    }
    InboxButton(R.string.inbox_assign, assignee != null && !actions.busy) {
        val input = Assignment(requireNotNull(assignee))
        actions.write { key -> membership.assign(id, input, key); onAssigned() }
    }
}
