package com.manbitna.app.inbox

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.activity.compose.BackHandler
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.ProblemException
import com.manbitna.api.inbox.InboxApi
import com.manbitna.api.inbox.generated.models.*
import com.manbitna.app.R
import com.manbitna.app.auth.normaliseDigits
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldKind
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import java.time.LocalDate
import kotlinx.coroutines.delay

@Composable
internal fun DraftsScreen(
    membership: InboxApi.Membership,
    onOpen: (String?) -> Unit,
    modifier: Modifier,
    back: () -> Unit,
) {
    val actions = rememberInboxActions()
    var nextCursor by remember { mutableStateOf<String?>(null) }
    var additional by remember { mutableStateOf<List<Draft>>(emptyList()) }
    InboxPage(R.string.inbox_drafts, modifier, back) {
        InboxButton(R.string.inbox_new_draft) { onOpen(null) }
        InboxLoad(actions, { membership.drafts().also { nextCursor = it.nextCursor } }) { firstPage, _ ->
            val drafts = (firstPage.items + additional).distinctBy { it.id }
            if (drafts.isEmpty()) InboxText(stringResource(R.string.inbox_no_drafts))
            drafts.forEach { draft ->
                val label = draft.content.body.ifBlank { stringResource(R.string.inbox_empty_draft) }
                MbListRow(label, onClick = { onOpen(draft.id) })
            }
            nextCursor?.let { cursor ->
                InboxButton(R.string.inbox_more, !actions.busy) {
                    actions.run {
                        val page = membership.drafts(cursor)
                        additional = additional + page.items
                        nextCursor = page.nextCursor
                    }
                }
            }
        }
    }
}

@Composable
internal fun ComposeNoticeScreen(
    membership: InboxApi.Membership,
    recovery: DraftRecovery,
    routeId: String?,
    office: Boolean,
    modifier: Modifier,
    back: () -> Unit,
    onPublished: (String) -> Unit,
) {
    val actions = rememberInboxActions()
    var edit by remember {
        mutableStateOf(recovery.load(routeId) ?: if (routeId == null) DraftEdit(
            DraftContent("", Selection(Selection.Mode.GROUPS), Flags(false, false, null)),
        ) else null)
    }
    var saved by remember { mutableStateOf(false) }
    val update: (DraftEdit) -> Unit = {
        val pending = it.dirty || it.pendingSave != null || it.publishKey != null
        val ids = setOf(routeId, it.id).filter { id -> id != null || routeId == null }
        ids.forEach { id ->
            if (pending) recovery.save(id, it) else recovery.clear(id)
        }
        edit = it
    }
    val close: () -> Unit = {
        if (routeId == null && edit?.id != null) recovery.clear(null)
        back()
    }
    val loadExisting: () -> Unit = {
        if (routeId != null) actions.run {
            val draft = membership.draft(routeId)
            update(DraftEdit(draft.content, draft.id, draft.revision))
        }
    }
    LaunchedEffect(Unit) { if (edit == null) loadExisting() }

    val persist: (Boolean) -> Unit = { preview ->
        actions.run {
            var value = requireNotNull(edit)
            while (value.id == null || value.dirty || value.pendingSave != null) {
                val pending = value.pendingSave ?: PendingDraftSave(value.content, inboxCommandKey())
                update(value.copy(pendingSave = pending))
                val id = value.id
                val revision = value.revision
                val draft = try {
                    if (id == null || revision == null) membership.createDraft(pending.content, pending.command)
                    else membership.saveDraft(id, DraftUpdate(revision, pending.content), pending.command)
                } catch (failure: ProblemException) {
                    if (failure.problem.status in 400..499) update(value.copy(pendingSave = null))
                    throw failure
                }
                val hasNewEdits = value.content != pending.content
                value = DraftEdit(
                    if (hasNewEdits) value.content else draft.content, draft.id, draft.revision,
                    dirty = hasNewEdits,
                )
                update(value)
            }
            saved = true
            if (preview) update(value.copy(preview = membership.preview(requireNotNull(value.id))))
        }
    }

    val current = edit
    val pin = current?.content?.flags?.pinUntil
    val invalidPin = pin != null && runCatching { LocalDate.parse(pin) }.isFailure
    LaunchedEffect(current?.content, current?.dirty) {
        if (current?.dirty == true && !invalidPin && current.pendingSave == null && !actions.busy) {
            delay(850)
            persist(false)
        }
    }
    BackHandler(onBack = close)
    InboxPage(R.string.inbox_compose, modifier, close) {
        InboxFeedback(actions, if (edit == null) loadExisting else null)
        val value = edit ?: return@InboxPage
        val input = value.content
        val onEdit: (DraftContent) -> Unit = {
            saved = false
            update(value.copy(content = it, dirty = true, preview = null))
        }
        val canEdit = !actions.busy && value.publishKey == null
        MbTextArea(input.body, { onEdit(input.copy(body = it)) }, stringResource(R.string.inbox_body),
            maxChars = 4000, enabled = canEdit)
        InboxHeading(R.string.inbox_audience)
        if (office) {
            for (mode in Selection.Mode.entries) {
                val label = when (mode) {
                    Selection.Mode.GROUPS -> R.string.inbox_groups
                    Selection.Mode.ALL_STAFF -> R.string.inbox_all_staff
                    Selection.Mode.TEACHERS_ONLY -> R.string.inbox_teachers_only
                    Selection.Mode.SELECTED_STAFF -> R.string.inbox_selected_staff
                    Selection.Mode.ALL_GUARDIANS -> R.string.inbox_all_guardians
                }
                MbListRow(stringResource(label), selected = mode == input.selection.mode, enabled = canEdit,
                    onClick = { onEdit(input.copy(selection = Selection(mode))) })
            }
        }
        if (input.selection.mode == Selection.Mode.GROUPS) {
            InboxHeading(R.string.inbox_group_recipients)
            val choices = mapOf(
                Selection.GroupRecipients.GUARDIANS to R.string.inbox_guardians,
                Selection.GroupRecipients.STUDENTS to R.string.inbox_students,
                Selection.GroupRecipients.BOTH to R.string.inbox_both,
            )
            for ((type, label) in choices) {
                MbListRow(stringResource(label), selected = input.selection.groupRecipients == type,
                    enabled = canEdit, onClick = { onEdit(input.copy(selection = input.selection.copy(groupRecipients = type))) })
            }
            InboxOptions(membership, "groups") { options ->
                options.groups.forEach { group ->
                    val selected = input.selection.groupIds.orEmpty()
                    MbCheckbox(group.id in selected, { checked ->
                        val ids = if (checked) selected + group.id else selected - group.id
                        onEdit(input.copy(selection = input.selection.copy(groupIds = ids)))
                    }, group.label, enabled = canEdit)
                }
            }
        }
        if (input.selection.mode == Selection.Mode.SELECTED_STAFF) {
            InboxOptions(membership, "staff") { options ->
                options.staff.forEach { staff ->
                    val selected = input.selection.staffMembershipIds.orEmpty()
                    MbCheckbox(staff.membershipId in selected, { checked ->
                        val ids = if (checked) selected + staff.membershipId else selected - staff.membershipId
                        onEdit(input.copy(selection = input.selection.copy(staffMembershipIds = ids)))
                    }, staff.label, enabled = canEdit)
                }
            }
        }
        InboxHeading(R.string.inbox_display_options)
        MbCheckbox(input.flags.important, { onEdit(input.copy(flags = input.flags.copy(important = it))) },
            stringResource(R.string.inbox_important), enabled = canEdit)
        MbCheckbox(input.flags.requestAcknowledgement, {
            onEdit(input.copy(flags = input.flags.copy(requestAcknowledgement = it)))
        }, stringResource(R.string.inbox_request_ack), enabled = canEdit)
        MbTextField(
            pin.orEmpty(), { onEdit(input.copy(flags = input.flags.copy(pinUntil = normaliseDigits(it).ifBlank { null }))) },
            stringResource(R.string.inbox_pin_until), kind = MbFieldKind.Ltr,
            help = stringResource(R.string.inbox_pin_format),
            error = if (invalidPin) stringResource(R.string.problem_validation_failed) else null,
            enabled = canEdit,
        )
        if (saved) InboxText(stringResource(R.string.inbox_saved))
        else if (value.dirty) InboxText(stringResource(R.string.inbox_pending))
        InboxButton(R.string.inbox_save, canEdit && !invalidPin) { persist(false) }
        InboxButton(R.string.inbox_preview, canEdit && !invalidPin && input.body.isNotBlank()) { persist(true) }
        value.preview?.let { preview ->
            InboxHeading(R.string.inbox_preview)
            InboxText(preview.schoolName)
            preview.classLabels.forEach { InboxText(it) }
            InboxText(stringResource(R.string.inbox_preview_count, preview.recipientCount))
            InboxButton(R.string.inbox_publish, !actions.busy && !actions.canRetry) {
                val pending = value.copy(publishKey = value.publishKey ?: inboxCommandKey())
                actions.run {
                    update(pending)
                    try {
                        val published = membership.publish(
                            requireNotNull(pending.id), Publish(preview.draftRevision, preview.audienceDigest),
                            requireNotNull(pending.publishKey),
                        )
                        recovery.clear(routeId)
                        recovery.clear(pending.id)
                        if (recovery.load(null)?.id == pending.id) recovery.clear(null)
                        onPublished(published.id)
                    } catch (failure: ProblemException) {
                        if (failure.problem.status in 400..499) update(pending.copy(preview = null, publishKey = null))
                        throw failure
                    }
                }
            }
        }
        if ((actions.error as? ProblemException)?.problem?.status == 409 && value.id != null) {
            InboxButton(R.string.inbox_reload_draft, !actions.busy) {
                actions.run {
                    val current = membership.draft(value.id)
                    update(DraftEdit(value.content, current.id, current.revision, dirty = true))
                }
            }
        }
    }
}

@Composable
internal fun InboxOptions(
    membership: InboxApi.Membership,
    kind: String,
    content: @Composable (Options) -> Unit,
) {
    key(kind) {
        val actions = rememberInboxActions()
        var more by remember { mutableStateOf<List<Options>>(emptyList()) }
        var nextCursor by remember { mutableStateOf<String?>(null) }
        InboxLoad(actions, { membership.options(kind).also { nextCursor = it.nextCursor } }) { first, _ ->
            (listOf(first) + more).forEach { content(it) }
            nextCursor?.let { cursor ->
                InboxButton(R.string.inbox_more, !actions.busy) {
                    actions.run {
                        val page = membership.options(kind, cursor)
                        more = more + page
                        nextCursor = page.nextCursor
                    }
                }
            }
        }
    }
}
