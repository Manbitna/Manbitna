package com.manbitna.app.inbox

import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbType
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.text.BasicText
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbSearchField
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.foldedContains
import com.manbitna.app.ui.LocalMbDigits
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Arrangement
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
internal fun ComposeNoticeScreen(
    membership: InboxApi.Membership,
    recovery: DraftRecovery,
    routeId: String?,
    office: Boolean,
    back: () -> Unit,
    /** 044: a new composer's audience from Spotlight; it starts clean, so closing it untouched creates no draft (FR-017). */
    initialSelection: Selection? = null,
    initialDiscussion: Boolean = false,
    onPublished: (String) -> Unit,
) {
    val actions = rememberInboxActions()
    var edit by remember {
        // Work never sent to the school is recovered first; one already saved as a draft stays in Drafts.
        val recovered = recovery.load(routeId)?.takeUnless { initialSelection != null && it.id != null }
        mutableStateOf(recovered ?: if (routeId == null) DraftEdit(
            DraftContent("", initialSelection ?: Selection(Selection.Mode.GROUPS), Flags(false, false, null, discussionEnabled = initialDiscussion)),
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
                    if (hasNewEdits) value.content else draft.content.copy(title = value.content.title), draft.id, draft.revision,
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
    var picking by rememberSaveable { mutableStateOf(false) }
    // A pupils audience shows its pupils' names, which only the preview carries (the same call for the teacher and the office).
    val pupilsDraftId = current?.takeIf { it.content.selection.mode == Selection.Mode.PUPILS }?.id
    var pupilNames by remember(pupilsDraftId) { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(pupilsDraftId) {
        pupilNames = pupilsDraftId?.let { id -> runCatching { membership.preview(id).pupils.orEmpty().map { it.label } }.getOrNull() }.orEmpty()
    }
    val groups = rememberOptionList(membership, "groups") { o -> o.groups.map { it.id to it.label } }
    val staff = rememberOptionList(membership, "staff") { o -> o.staff.map { it.membershipId to it.label } }
    MbBottomSheet(onDismiss = close, title = stringResource(if (picking) R.string.inbox_audience else R.string.inbox_new_notice)) {
        Column(Modifier.padding(LocalMbSpacing.current.s4), verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
            InboxFeedback(actions, if (edit == null) loadExisting else null)
            val value = edit ?: return@Column
            val input = value.content
            val canEdit = !actions.busy && value.publishKey == null
            val onEdit: (DraftContent) -> Unit = {
                saved = false
                update(value.copy(content = it, dirty = true, preview = null))
            }
            val preview = value.preview
            when {
                picking -> RecipientPicker(
                    initial = input.selection, office = office, groups = groups, staff = staff,
                    onConfirm = { picking = false; onEdit(input.copy(selection = it)) },
                    onCancel = { picking = false },
                )
                preview != null -> NoticeReview(
                    preview, input.body, input.selection, !actions.busy && !actions.canRetry,
                    onEdit = { update(value.copy(preview = null)) },
                    onPublish = {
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
                    },
                )
                else -> NoticeForm(
                    input, canEdit, invalidPin, saved, value.dirty,
                    onChange = onEdit, onPick = { picking = true },
                    onSave = { persist(false) }, onReview = { persist(true) },
                    pupilNames = pupilNames,
                )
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
}

/** Every page of one options list as (id, label), loaded once. */
@Composable
private fun rememberOptionList(
    membership: InboxApi.Membership,
    kind: String,
    pick: (Options) -> List<Pair<String, String>>,
): List<Pair<String, String>> {
    var items by remember(kind) { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    LaunchedEffect(kind) {
        var cursor: String? = null
        val all = mutableListOf<Pair<String, String>>()
        do {
            val page = runCatching { membership.options(kind, cursor) }.getOrNull() ?: break
            all += pick(page)
            cursor = page.nextCursor
        } while (cursor != null)
        items = all.distinctBy { it.first }
    }
    return items
}

private fun modeLabel(mode: Selection.Mode): Int = when (mode) {
    Selection.Mode.GROUPS -> R.string.inbox_groups
    Selection.Mode.ALL_STAFF -> R.string.inbox_all_staff
    Selection.Mode.TEACHERS_ONLY -> R.string.inbox_teachers_only
    Selection.Mode.SELECTED_STAFF -> R.string.inbox_selected_staff
    Selection.Mode.ALL_GUARDIANS -> R.string.inbox_all_guardians
    // The phones only show a pupils audience (005 FR-029, T075); the label with its count is [audienceLabel].
    Selection.Mode.PUPILS -> R.string.inbox_audience
}

/** The audience in words: a pupils audience says how many pupils («تلاميذ محدّدون (n)»), every other mode its name. */
@Composable
internal fun audienceLabel(selection: Selection): String =
    if (selection.mode == Selection.Mode.PUPILS) {
        stringResource(R.string.inbox_audience_pupils_readonly, selection.studentIds?.size ?: 0).let { LocalMbDigits.current.format(it) }
    } else stringResource(modeLabel(selection.mode))

/** A changed category starts empty: ticks never carry over to another category. */
internal fun Selection.withMode(next: Selection.Mode): Selection = if (next == mode) this else Selection(next)

/** Nothing counts as chosen until a group or person is ticked: there is no default audience. */
internal fun Selection.isChosen(): Boolean = when (mode) {
    Selection.Mode.GROUPS -> !groupIds.isNullOrEmpty() && groupRecipients != null
    Selection.Mode.SELECTED_STAFF -> !staffMembershipIds.isNullOrEmpty()
    Selection.Mode.PUPILS -> !studentIds.isNullOrEmpty()
    else -> true
}

/** M07: recipients row, text, options, then review or save. */
@Composable
internal fun NoticeForm(
    input: DraftContent,
    canEdit: Boolean,
    invalidPin: Boolean,
    saved: Boolean,
    dirty: Boolean,
    onChange: (DraftContent) -> Unit,
    onPick: () -> Unit,
    onSave: () -> Unit,
    onReview: () -> Unit,
    /** The names of a pupils audience, from the draft's preview (005 FR-030); empty until they are read. */
    pupilNames: List<String> = emptyList(),
) {
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
        val space = LocalMbSpacing.current
        val selection = input.selection
        val pupils = selection.mode == Selection.Mode.PUPILS
        val summary = if (!selection.isChosen()) stringResource(R.string.inbox_choose_recipients) else buildString {
            append(audienceLabel(selection))
            val n = when (selection.mode) {
                Selection.Mode.GROUPS -> selection.groupIds?.size
                Selection.Mode.SELECTED_STAFF -> selection.staffMembershipIds?.size
                else -> null
            }
            if (n != null) append(" · ").append(LocalMbDigits.current.format(n.toString()))
        }
        MbListCard {
            // A pupils audience is read-only on the phones: no picker, and it is saved back exactly as it came (T075).
            MbListRow(
                stringResource(R.string.inbox_audience), secondary = summary, chevron = !pupils, showDivider = false,
                enabled = canEdit || pupils, onClick = onPick.takeUnless { pupils },
            )
        }
        if (pupils) {
            if (pupilNames.isNotEmpty()) InboxText(pupilNames.joinToString("، "))
            InboxText(stringResource(R.string.inbox_audience_pupils_web_hint))
        }
        // 054 FR-025: announcement or official discussion; the server refuses a discussion the school has off.
        MbSegmented(
            listOf(MbOption("notice", stringResource(R.string.conversations_new_notice)), MbOption("discussion", stringResource(R.string.conversations_kind_discussion))),
            selectedId = if (input.flags.discussionEnabled == true) "discussion" else "notice",
            onSelect = { onChange(input.copy(flags = input.flags.copy(discussionEnabled = it == "discussion"))) },
            enabled = canEdit && !pupils,
        )
        InboxTitleField(input.title.orEmpty(), canEdit) { onChange(input.copy(title = it.ifBlank { null })) }
        MbTextArea(input.body, { onChange(input.copy(body = it)) }, stringResource(R.string.inbox_body), maxChars = 4000, enabled = canEdit)
        val flags = input.flags
        MbCheckbox(flags.important, { onChange(input.copy(flags = flags.copy(important = it))) }, stringResource(R.string.inbox_important), enabled = canEdit)
        MbCheckbox(flags.requestAcknowledgement, { onChange(input.copy(flags = flags.copy(requestAcknowledgement = it))) },
            stringResource(R.string.inbox_request_ack), enabled = canEdit)
        MbTextField(
            flags.pinUntil.orEmpty(), { onChange(input.copy(flags = flags.copy(pinUntil = normaliseDigits(it).ifBlank { null }))) },
            stringResource(R.string.inbox_pin_until), kind = MbFieldKind.Ltr, help = stringResource(R.string.inbox_pin_format),
            error = if (invalidPin) stringResource(R.string.problem_validation_failed) else null, enabled = canEdit,
        )
        if (saved) InboxText(stringResource(R.string.inbox_saved)) else if (dirty) InboxText(stringResource(R.string.inbox_pending))
        Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(stringResource(R.string.inbox_review_action), onReview, Modifier.fillMaxWidth(),
                enabled = canEdit && !invalidPin && input.body.isNotBlank() && selection.isChosen())
            MbButton(stringResource(R.string.inbox_save), onSave, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary,
                enabled = canEdit && !invalidPin)
        }
    }
}

/** M07 picker: five choices, group recipient types, a search that keeps what is ticked, then confirm or cancel. */
@Composable
internal fun RecipientPicker(
    initial: Selection,
    office: Boolean,
    groups: List<Pair<String, String>>,
    staff: List<Pair<String, String>>,
    onConfirm: (Selection) -> Unit,
    onCancel: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
        val space = LocalMbSpacing.current
        var pending by remember { mutableStateOf(initial) }
        var query by remember { mutableStateOf("") }
        if (office) {
            MbListCard {
                val modes = Selection.Mode.entries.filter { it != Selection.Mode.PUPILS }
                modes.forEachIndexed { i, mode ->
                    MbListRow(
                        stringResource(modeLabel(mode)), selected = pending.mode == mode, showDivider = i < modes.lastIndex,
                        // A changed category starts empty: ticks never carry over to another category.
                        onClick = { pending = pending.withMode(mode); query = "" },
                    )
                }
            }
        }
        if (pending.mode == Selection.Mode.GROUPS) {
            MbSegmented(
                options = listOf(
                    MbOption("guardians", stringResource(R.string.inbox_guardians)),
                    MbOption("students", stringResource(R.string.inbox_students)),
                    MbOption("both", stringResource(R.string.inbox_both)),
                ),
                selectedId = pending.groupRecipients?.value.orEmpty(),
                onSelect = { id -> pending = pending.copy(groupRecipients = Selection.GroupRecipients.entries.first { it.value == id }) },
            )
        }
        val listed = when (pending.mode) {
            Selection.Mode.GROUPS -> groups
            Selection.Mode.SELECTED_STAFF -> staff
            else -> null
        }
        if (listed != null) {
            if (pending.mode == Selection.Mode.GROUPS) {
                // Who receives it and which groups are two separate choices: a rule and a heading keep them apart.
                Box(Modifier.fillMaxWidth().padding(vertical = space.s2).height(space.hair).background(LocalMbColors.current.line))
                BasicText(
                    stringResource(R.string.inbox_groups),
                    style = LocalMbType.current.caption.copy(color = LocalMbColors.current.fg),
                    modifier = Modifier.semantics { heading() },
                )
            }
            MbSearchField(query, { query = it }, stringResource(R.string.inbox_search_recipients), showsLabel = false)
            val ticked = if (pending.mode == Selection.Mode.GROUPS) pending.groupIds.orEmpty() else pending.staffMembershipIds.orEmpty()
            // Rows keep their own air: a 48 dp target each, with a gap between them.
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                listed.filter { foldedContains(it.second, query) }.forEach { (id, label) ->
                    MbCheckbox(id in ticked, { on ->
                        val ids = if (on) ticked + id else ticked - id
                        pending = if (pending.mode == Selection.Mode.GROUPS) pending.copy(groupIds = ids) else pending.copy(staffMembershipIds = ids)
                    }, label, Modifier.padding(vertical = space.s1))
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(stringResource(R.string.inbox_confirm_selection), { onConfirm(pending) }, Modifier.fillMaxWidth(), enabled = pending.isChosen())
            MbButton(stringResource(R.string.action_cancel), onCancel, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
        }
    }
}

/** M07 review: school, labels, unique recipient count, text; confirm sends with the audience digest. */
@Composable
internal fun NoticeReview(
    preview: Preview,
    body: String,
    audience: Selection,
    canPublish: Boolean,
    onEdit: () -> Unit,
    onPublish: () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(LocalMbSpacing.current.s3)) {
        val space = LocalMbSpacing.current
        MbListCard {
            MbListRow(preview.schoolName, secondary = listOf(audienceLabel(audience)).plus(preview.classLabels).joinToString(" · "), showDivider = true)
            MbListRow(
                stringResource(R.string.inbox_preview_count, preview.recipientCount).let { LocalMbDigits.current.format(it) },
                showDivider = false,
            )
        }
        InboxText(body)
        Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            MbButton(stringResource(R.string.inbox_publish), onPublish, Modifier.fillMaxWidth(), enabled = canPublish)
            MbButton(stringResource(R.string.inbox_edit_notice), onEdit, Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary)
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
        InboxLoad("options/$kind", actions, { membership.options(kind).also { nextCursor = it.nextCursor } }) { first, _ ->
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
