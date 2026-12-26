package com.manbitna.app.inbox

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.KtorManbitnaApi
import com.manbitna.api.MembershipContext
import com.manbitna.api.inbox.generated.models.PersonOption
import com.manbitna.api.inbox.generated.models.ThreadInput
import com.manbitna.app.R
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.components.MbTextArea

/**
 * The child an enquiry is about: the one the person came from when the server still lets them
 * ask about that child, else the only child they may ask about, else nobody yet (015 FR-040).
 */
internal fun enquiryChild(requested: String?, options: List<PersonOption>): String? =
    options.firstOrNull { it.id == requested }?.id ?: options.singleOrNull()?.id

/**
 * "Message the school" (015 FR-040): a private enquiry for the selected child, opened directly,
 * not the inbox list. The child comes from the server's own list of children a guardian (or the
 * student) may ask about, so a stale selection cannot reach another family. Writing is retry-safe:
 * a lost response resends with the same command key. After sending, [onOpenThread] shows the thread.
 */
@Composable
fun EnquiryScreen(
    api: KtorManbitnaApi,
    context: MembershipContext,
    token: String,
    childId: String?,
    onBack: () -> Unit,
    onOpenThread: (threadId: String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val membership = remember(api, context.membershipId, token) {
        api.inbox.withSession(token).forMembership(context.membershipId)
    }
    val actions = rememberInboxActions()
    var chosen by rememberSaveable(childId) { mutableStateOf<String?>(null) }
    var body by rememberScreenDraft("enquiry-body") { mutableStateOf("") }
    var subject by rememberSaveable { mutableStateOf("") }
    BackHandler(onBack = onBack)

    InboxPage(R.string.inbox_office_enquiry, modifier, onBack) {
        InboxLoad("threads/mine", actions, { membership.threads("mine") }) { first, _ ->
            val options = first.questionChildren.orEmpty()
            if (options.isEmpty()) {
                InboxText(stringResource(R.string.android_enquiry_unavailable))
                return@InboxLoad
            }
            val selected = chosen?.takeIf { id -> options.any { it.id == id } } ?: enquiryChild(childId, options)
            if (options.size > 1) {
                InboxHeading(R.string.android_enquiry_about)
                options.forEach { option ->
                    InboxChoice(option.label, selected == option.id) { chosen = option.id }
                }
            } else {
                InboxText(stringResource(R.string.android_enquiry_about_one, options.first().label))
            }
            InboxTitleField(subject, !actions.busy) { subject = it }
            MbTextArea(
                value = body,
                onValueChange = { body = it },
                label = stringResource(R.string.inbox_post),
                maxChars = 4000,
                enabled = !actions.busy,
            )
            InboxButton(R.string.inbox_send, !actions.busy && body.isNotBlank() && selected != null) {
                val input = ThreadInput(ThreadInput.Kind.OFFICE_ENQUIRY, body, childId = selected, title = subject.ifBlank { null })
                actions.write { key ->
                    val thread = membership.startThread(input, key)
                    body = ""
                    subject = ""
                    onOpenThread(thread.id)
                }
            }
        }
    }
}
