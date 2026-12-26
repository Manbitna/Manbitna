package com.manbitna.app.inbox

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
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
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.followup.RowsScreen
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.theme.LocalMbSpacing
import java.util.UUID

/** «أحتاج تسليمها»: threads whose holder left; the server names nobody in it until it is claimed or reviewed. */
internal const val HANDOVER = "handover"

/** The private threads as the one data view (046); the office's views come with the answer. */
@Composable
internal fun OfficeThreadsScreen(
    membership: InboxApi.Membership,
    context: MembershipContext,
    source: QueueSource,
    view: String?,
    onView: (String?) -> Unit,
    modifier: Modifier,
    back: () -> Unit,
    open: (id: String, review: Boolean, canAssign: Boolean) -> Unit,
) {
    val title = stringResource(R.string.inbox_threads)
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxSize()) {
        MbTopBar(title = title, onBack = back)
        RowsScreen(
            source, "threads", "/inbox/threads/print", title, stringResource(R.string.inbox_no_threads), Modifier.weight(1f),
            initialView = view,
            onState = { onView(it.view) },
            header = {
                Column(Modifier.padding(vertical = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                    if (context.role == "director" || context.role == "administrator") ReviewByReference { open(it, true, false) }
                    if (view == null) NewThread(membership, context) { open(it, false, false) }
                }
            },
            onOpen = { open(it, view == HANDOVER, view == HANDOVER) },
        )
    }
}

/** The enquiry form, for those the server lets start one. */
@Composable
private fun NewThread(membership: InboxApi.Membership, context: MembershipContext, open: (String) -> Unit) {
    val teacher = context.role == "teacher"
    if (teacher) return NewThreadForm(membership, emptyList(), true, open)
    InboxLoad("thread-children", rememberInboxActions(), { membership.threads("mine").questionChildren.orEmpty() }) { children, _ ->
        if (children.isNotEmpty()) NewThreadForm(membership, children, false, open)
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
    var subject by remember { mutableStateOf("") }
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
    InboxTitleField(subject, !actions.busy) { subject = it }
    MbTextArea(body, { body = it }, stringResource(R.string.inbox_post), maxChars = 4000, enabled = !actions.busy)
    val selected = if (teacher) family?.child?.id else child
    InboxButton(R.string.inbox_send, !actions.busy && body.isNotBlank() && selected != null) {
        val kind = if (teacher) ThreadInput.Kind.TEACHER_CONTACT else ThreadInput.Kind.OFFICE_ENQUIRY
        val input = ThreadInput(kind, body, childId = selected, guardianId = family?.guardian?.id, title = subject.ifBlank { null })
        actions.write { key -> onSent(membership.startThread(input, key).id) }
    }
}

@Composable
internal fun threadState(state: ThreadSummary.State): String = stringResource(when (state) {
    ThreadSummary.State.OPEN -> R.string.inbox_thread_active
    ThreadSummary.State.RESOLVED -> R.string.inbox_thread_resolved
    ThreadSummary.State.UNASSIGNED -> R.string.inbox_thread_unassigned
})
