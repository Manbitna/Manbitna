package com.manbitna.app.inbox

import com.manbitna.app.home.rememberKept
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.MembershipContext
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.FamilyOption
import com.manbitna.api.inbox.generated.models.PersonOption
import com.manbitna.api.inbox.generated.models.ThreadInput
import com.manbitna.api.inbox.generated.models.ThreadSummary
import com.manbitna.app.R
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import java.util.UUID

internal enum class ThreadView(val query: String, val label: Int) {
    Mine("mine", R.string.inbox_threads),
    Office("office", R.string.inbox_office_queue),
    Handover("handover", R.string.inbox_handover),
}

@Composable
internal fun OfficeThreadsScreen(
    membership: InboxApi.Membership,
    context: MembershipContext,
    view: ThreadView,
    onView: (ThreadView) -> Unit,
    modifier: Modifier,
    back: () -> Unit,
    open: (String, Boolean, Boolean) -> Unit,
) {
    val office = context.role == "director" || context.role == "administrator"
    InboxPage(R.string.inbox_threads, modifier, back) {
        if (office) {
            for (choice in ThreadView.entries) {
                InboxChoice(stringResource(choice.label), view == choice) { onView(choice) }
            }
            ReviewByReference { open(it, true, false) }
        }
        key(view) {
            ThreadList(membership, context, view, open)
        }
    }
}

@Composable
private fun ReviewByReference(onSelected: (String) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    var reference by remember { mutableStateOf("") }
    InboxButton(R.string.inbox_review_reference) { expanded = !expanded }
    if (!expanded) return
    MbTextField(reference, { reference = it }, stringResource(R.string.inbox_thread_reference), kind = MbFieldKind.Ltr)
    val id = runCatching { UUID.fromString(reference.trim()).toString() }.getOrNull()
        ?.takeIf { it.equals(reference.trim(), ignoreCase = true) }
    InboxButton(R.string.action_continue, id != null) { onSelected(requireNotNull(id)) }
}

@Composable
private fun ThreadList(
    membership: InboxApi.Membership,
    context: MembershipContext,
    view: ThreadView,
    open: (String, Boolean, Boolean) -> Unit,
) {
    val actions = rememberInboxActions()
    var next by rememberKept("threads-next/${view.query}") { mutableStateOf<String?>(null) }
    var extra by rememberKept("threads-extra/${view.query}") { mutableStateOf<List<ThreadSummary>>(emptyList()) }
    InboxLoad("threads/${view.query}", actions, { membership.threads(view.query).also { next = it.nextCursor } }) { first, _ ->
        val threads = (first.items + extra).distinctBy { it.id }
        if (threads.isEmpty()) InboxText(stringResource(R.string.inbox_no_threads))
        threads.forEach { thread ->
            val summary = listOf(threadState(thread.state), inboxDate(thread.updatedAt, context.settings.timezone))
            MbListRow(thread.label, secondary = summary.joinToString(" · "), onClick = {
                open(thread.id, view == ThreadView.Handover, thread.canAssign)
            })
        }
        next?.let { cursor ->
            InboxButton(R.string.inbox_more, !actions.busy) {
                actions.run {
                    val page = membership.threads(view.query, cursor)
                    extra = extra + page.items
                    next = page.nextCursor
                }
            }
        }
        if (view == ThreadView.Mine) {
            val children = first.questionChildren.orEmpty()
            if (children.isNotEmpty() || context.role == "teacher") {
                NewThreadForm(membership, children, context.role == "teacher") { open(it, false, false) }
            }
        }
    }
}

@Composable
private fun NewThreadForm(
    membership: InboxApi.Membership,
    children: List<PersonOption>,
    teacher: Boolean,
    onSent: (String) -> Unit,
) {
    val title = if (teacher) R.string.inbox_contact_guardian else R.string.inbox_office_enquiry
    var composing by remember { mutableStateOf(false) }
    InboxButton(title) { composing = !composing }
    if (!composing) return
    val actions = rememberInboxActions()
    var child by remember(children) { mutableStateOf(children.singleOrNull()?.id) }
    var family by remember { mutableStateOf<FamilyOption?>(null) }
    var body by remember { mutableStateOf("") }
    InboxHeading(title)
    InboxFeedback(actions)
    if (teacher) {
        InboxOptions(membership, "families") { options ->
            options.families.forEach { choice ->
                InboxChoice("${choice.child.label} · ${choice.guardian.label}", family == choice) { family = choice }
            }
        }
    } else {
        children.forEach { choice ->
            InboxChoice(choice.label, child == choice.id) { child = choice.id }
        }
    }
    MbTextArea(body, { body = it }, stringResource(R.string.inbox_post), maxChars = 4000, enabled = !actions.busy)
    val selected = if (teacher) family?.child?.id else child
    InboxButton(R.string.inbox_send, !actions.busy && body.isNotBlank() && selected != null) {
        val kind = if (teacher) ThreadInput.Kind.TEACHER_CONTACT else ThreadInput.Kind.OFFICE_ENQUIRY
        val input = ThreadInput(kind, body, childId = selected, guardianId = family?.guardian?.id)
        actions.write { key -> onSent(membership.startThread(input, key).id) }
    }
}

@Composable
internal fun threadState(state: ThreadSummary.State): String = stringResource(when (state) {
    ThreadSummary.State.OPEN -> R.string.inbox_thread_active
    ThreadSummary.State.RESOLVED -> R.string.inbox_thread_resolved
    ThreadSummary.State.UNASSIGNED -> R.string.inbox_thread_unassigned
})
