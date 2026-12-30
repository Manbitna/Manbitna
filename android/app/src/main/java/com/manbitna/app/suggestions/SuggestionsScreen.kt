package com.manbitna.app.suggestions

import com.manbitna.app.inbox.InboxTitleField
import com.manbitna.app.home.LoadEffect
import com.manbitna.app.ui.components.MbBottomSheet
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.Row
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextDirection
import com.manbitna.app.R
import com.manbitna.app.api.parseSuggestion
import com.manbitna.app.followup.QueueScreen
import com.manbitna.app.followup.QueueSource
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDataChip
import com.manbitna.app.ui.components.MbDataRow
import org.json.JSONObject
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.Suggestion
import com.manbitna.app.api.SuggestionAccess
import com.manbitna.app.api.SuggestionsApi
import com.manbitna.app.context.roleLabel
import com.manbitna.app.home.Loaded
import com.manbitna.app.home.rememberScreenDraft
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbEmptyState
import com.manbitna.app.ui.components.MbOption
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSegmented
import com.manbitna.app.ui.components.MbStatusChip
import com.manbitna.app.ui.components.MbStatusKind
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbTextField
import com.manbitna.app.ui.failureText
import com.manbitna.app.ui.formatMoment
import com.manbitna.app.ui.isolate
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import com.manbitna.app.ui.uiLanguage
import com.manbitna.app.ui.components.MbTopBar
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** What the box shows about its school and the person sending. */
internal data class SuggestionIdentity(
    val schoolName: String,
    val role: String,
    val personName: String,
    val formOfAddress: String?,
    val timezone: String,
    val monthNames: String?,
)

/**
 * The suggestion box (030 FR-001 to FR-008): the author's field and own entries, or the director's queue and
 * participation switches, and one suggestion at a time. Back closes the open suggestion first.
 */
@Composable
internal fun SuggestionsScreen(
    api: SuggestionsApi,
    /** The data view calls of the list (046). */
    queue: QueueSource,
    identity: SuggestionIdentity,
    modifier: Modifier = Modifier,
) {
    var openId by rememberSaveable { mutableStateOf<String?>(null) }
    // Keeps the list's view and search while one suggestion is open.
    val box = rememberSaveableStateHolder()
    var settings by rememberSaveable { mutableStateOf(false) }
    BackHandler(openId != null) { openId = null }
    BackHandler(settings && openId == null) { settings = false }
    val draft = rememberScreenDraft("suggestion") { SuggestionDraft(api) }
    // Above the list, so opening an entry does not abandon a send in flight.
    val sending = rememberCoroutineScope()
    Column(modifier.fillMaxSize()) {
        // Access is read again on every visit: an assignment or a school switch may have changed (FR-007).
        val id = openId
        Loaded(id ?: "box", { api.access() }) { access, _ ->
            // A closed box reveals nothing, and is not a load failure (FR-005).
            if (!access.visible) {
                MbEmptyState(stringResource(R.string.problem_forbidden))
            } else if (id == null && settings && access.canReview) {
                // 028 FR-033: who may send is a settings page of its own, reached from the row's settings button.
                MbTopBar(title = stringResource(R.string.suggestions_who), onBack = { settings = false })
                Column(Modifier.verticalScroll(rememberScrollState()).padding(LocalMbSpacing.current.s4)) { Participation(api, access) }
            } else if (id == null) {
                box.SaveableStateProvider("box") {
                    SuggestionBox(
                        queue, identity, access, draft, { sending.launch { draft.send() } },
                        onSettings = { settings = true },
                    ) { openId = it }
                }
            } else {
                val detail = rememberScreenDraft("suggestion-$id") { SuggestionDetail(api, id) }
                SuggestionDetailView(detail, identity, access.canReview)
            }
        }
    }
}

@Composable
private fun textStyle(): TextStyle =
    LocalMbType.current.body.copy(color = LocalMbColors.current.fg, textDirection = TextDirection.Content)

@Composable
private fun noteStyle(): TextStyle = LocalMbType.current.small.copy(color = LocalMbColors.current.fg2)

@Composable
private fun stateLabel(state: String): String = stringResource(
    when (state) {
        "review" -> R.string.suggestions_state_review
        "adopted" -> R.string.suggestions_state_adopted
        "deferred" -> R.string.suggestions_state_deferred
        else -> R.string.suggestions_state_received
    },
)

@Composable
private fun dateOf(timestamp: String, identity: SuggestionIdentity): String =
    formatMoment(timestamp, identity.timezone, uiLanguage(), identity.monthNames, LocalMbDigits.current)

/** Director only: "name · role · date"; an author sees the date. */
@Composable
private fun metaOf(item: Suggestion, identity: SuggestionIdentity): String = listOfNotNull(
    item.authorName?.let(::isolate),
    item.authorRole?.let { roleLabel(it) },
    dateOf(item.sentAt, identity),
).joinToString(" · ")

@Composable
private fun Remaining(text: String) {
    val left = MAX_SUGGESTION_CHARS - lengthOf(text)
    BasicText(
        stringResource(R.string.register_remaining, isolate(LocalMbDigits.current.format(left.toString()))),
        style = noteStyle().copy(color = if (left < 0) LocalMbColors.current.absent else LocalMbColors.current.fg2),
    )
}

/** The entries as the one data view (046 T020), under the send form and the director's "who may send". */
@Composable
internal fun SuggestionBox(
    queue: QueueSource,
    identity: SuggestionIdentity,
    access: SuggestionAccess,
    draft: SuggestionDraft,
    onSend: () -> Unit,
    onSettings: () -> Unit,
    preview: JSONObject? = null,
    onOpen: (String) -> Unit,
) {
    val space = LocalMbSpacing.current
    val language = uiLanguage()
    val digits = LocalMbDigits.current
    val states = listOf("received", "review", "adopted", "deferred").associateWith { stateLabel(it) }
    val unseen = stringResource(R.string.suggestions_unseen)
    val open = stringResource(R.string.suggestions_open_one)
    val views = listOf(
        "open" to stringResource(R.string.suggestions_open),
        "answered" to stringResource(R.string.suggestions_answered),
        "all" to stringResource(R.string.behaviour_filter_all),
    )
    QueueScreen(
        source = queue,
        path = "/suggestions",
        // The director opens on what waits for a decision; a sender on all their own.
        views = if (access.canReview) views else views.takeLast(1) + views.dropLast(1),
        filters = emptyList(),
        searchLabel = stringResource(R.string.suggestions_search),
        emptyText = stringResource(R.string.suggestions_empty),
        printName = stringResource(R.string.suggestions_title),
        modifier = Modifier.fillMaxSize(),
        onOpen = { onOpen(it.getString("id")) },
        preview = preview,
        // The send id changes exactly when a suggestion was delivered.
        refreshKey = draft.id,
        header = {
            Column(Modifier.fillMaxWidth().padding(vertical = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                if (access.canSend) SuggestionComposer(identity, draft, onSend)
                if (access.canReview) {
                    MbButton(stringResource(R.string.suggestions_who), onSettings, variant = MbButtonVariant.Secondary)
                }
            }
        },
        row = { json, _, _ ->
            val item = parseSuggestion(json)
            val date = formatMoment(item.sentAt, identity.timezone, language, identity.monthNames, digits)
            MbDataRow(
                id = item.id,
                title = isolate(item.title ?: item.text),
                second = listOfNotNull(date, item.authorName?.takeIf { access.canReview }?.let(::isolate)).joinToString(" · "),
                chip = if (item.unseen) MbDataChip(MbStatusKind.Late, unseen)
                else MbDataChip(MbStatusKind.Neutral, states[item.state] ?: item.state),
                menu = listOf(MbDataAction(open, R.drawable.ic_mail) { onOpen(item.id) }),
            )
        },
    )
}

@Composable
private fun SuggestionComposer(identity: SuggestionIdentity, draft: SuggestionDraft, onSend: () -> Unit) {
    val space = LocalMbSpacing.current
    val error = draft.failure as? ProblemException
    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
        BasicText(
            stringResource(
                if (identity.formOfAddress == "f") R.string.suggestions_prompt_female else R.string.suggestions_prompt_male,
            ),
            Modifier.semantics { heading() },
            style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg),
        )
        BasicText(stringResource(R.string.suggestions_privacy), style = noteStyle())
        BasicText(stringResource(R.string.suggestions_warning), style = noteStyle())
        InboxTitleField(draft.title, !draft.sending) { draft.title = it }
        MbTextArea(
            draft.text, { draft.text = it }, stringResource(R.string.suggestions_field),
            enabled = !draft.sending,
            error = error?.problem?.errors?.get("text")
                ?: stringResource(R.string.suggestions_error_text).takeIf { lengthOf(draft.text) > MAX_SUGGESTION_CHARS },
        )
        Remaining(draft.text)
        draft.failure?.takeIf { error?.problem?.errors.isNullOrEmpty() }?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
        if (draft.sent) MbBanner(MbBannerKind.Success, stringResource(R.string.suggestions_sent), onClose = { draft.sent = false })
        MbButton(
            stringResource(R.string.suggestions_send), onSend, Modifier.fillMaxWidth(),
            enabled = sendable(draft.text) && !draft.sending, loading = draft.sending,
        )
    }
}

@Composable
private fun Participation(api: SuggestionsApi, access: SuggestionAccess) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var staff by rememberSaveable { mutableStateOf(access.staffEnabled) }
    var guardians by rememberSaveable { mutableStateOf(access.guardiansEnabled) }
    var reason by remember { mutableStateOf("") }
    var saving by remember { mutableStateOf(false) }
    var saved by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    val error = (failure as? ProblemException)?.problem?.errors?.get("reason")
    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
        BasicText(stringResource(R.string.suggestions_who_teachers), style = noteStyle())
        MbCheckbox(staff, { staff = it }, stringResource(R.string.suggestions_who_staff))
        MbCheckbox(guardians, { guardians = it }, stringResource(R.string.suggestions_who_guardians))
        MbTextField(reason, { reason = it.take(MAX_SUGGESTION_CHARS) }, stringResource(R.string.suggestions_reason), error = error)
        failure?.takeIf { error == null }?.let { MbBanner(MbBannerKind.Error, failureText(it)) }
        if (saved) MbBanner(MbBannerKind.Success, stringResource(R.string.suggestions_who_saved), onClose = { saved = false })
        MbButton(
            stringResource(R.string.suggestions_who_save),
            onClick = {
                saving = true; saved = false; failure = null
                scope.launch {
                    try {
                        api.participation(staff, guardians, reason.trim())
                        reason = ""
                        saved = true
                    } catch (c: CancellationException) {
                        throw c
                    } catch (e: Exception) {
                        failure = e
                    }
                    saving = false
                }
            },
            Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary,
            enabled = reason.isNotBlank() && !saving, loading = saving,
        )
    }
}

@Composable
private fun SuggestionDetailView(state: SuggestionDetail, identity: SuggestionIdentity, canReview: Boolean) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    LoadEffect("suggestion", state, failed = { state.failure != null }) { state.load() }
    val item = state.item
    LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(space.s4), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        if (state.stale) item(key = "stale") { MbBanner(MbBannerKind.Warning, stringResource(R.string.suggestions_stale)) }
        state.failure?.let { error ->
            item(key = "failure") {
                MbBanner(
                    MbBannerKind.Error, failureText(error),
                    actionLabel = stringResource(R.string.sync_retry),
                    onAction = { scope.launch { state.load() } },
                )
            }
        }
        if (item == null) return@LazyColumn
        item(key = "item") {
            Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                BasicText(metaOf(item, identity), style = noteStyle())
                MbStatusChip(MbStatusKind.Neutral, stateLabel(item.state))
                item.title?.let { BasicText(it, Modifier.fillMaxWidth(), style = LocalMbType.current.heading.copy(color = LocalMbColors.current.fg)) }
                BasicText(item.text, Modifier.fillMaxWidth(), style = textStyle())
            }
        }
        if (item.events.isNotEmpty()) item(key = "replies") { MbSectionHeader(stringResource(R.string.suggestions_reply), horizontalPadding = 0.dp) }
        items(item.events.size, key = { "event-$it" }) { index ->
            val event = item.events[index]
            Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
                BasicText("${stateLabel(event.state)} · ${dateOf(event.at, identity)}", style = noteStyle())
                event.explanation?.let { BasicText(it, Modifier.fillMaxWidth(), style = textStyle()) }
                event.correctionReason?.let {
                    BasicText(
                        "${stringResource(R.string.suggestions_correction_reason)}: ${isolate(it)}",
                        Modifier.fillMaxWidth(), style = textStyle(),
                    )
                }
            }
        }
        if (!canReview) return@LazyColumn
        if (item.state == "received") item(key = "review") {
            MbButton(
                stringResource(R.string.suggestions_start_review), { scope.launch { state.startReview() } },
                Modifier.fillMaxWidth(), variant = MbButtonVariant.Secondary, enabled = !state.busy,
            )
        }
        item(key = "decide") {
            var sheet by rememberSaveable { mutableStateOf(false) }
            Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
                MbSectionHeader(stringResource(if (item.decided) R.string.suggestions_correct else R.string.suggestions_decide), horizontalPadding = 0.dp)
                MbButtonRow { button ->
                    MbButton(stateLabel("adopted"), { state.choice = "adopted"; sheet = true }, button, enabled = !state.busy)
                    MbButton(stateLabel("deferred"), { state.choice = "deferred"; sheet = true }, button,
                        variant = MbButtonVariant.Secondary, enabled = !state.busy)
                }
                if (state.saved) MbBanner(MbBannerKind.Success, stringResource(R.string.suggestions_decision_saved))
            }
            // The decision sheet (028 FR-030): the private explanation, and the reason when correcting.
            if (sheet) MbBottomSheet(onDismiss = { sheet = false }, title = stateLabel(state.choice)) {
                Column(Modifier.padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                    MbTextArea(
                        state.explanation, { state.explanation = it }, stringResource(R.string.suggestions_explanation),
                        enabled = !state.busy, error = state.errors["explanation"],
                    )
                    Remaining(state.explanation)
                    if (item.decided) {
                        MbTextField(
                            state.reason, { state.reason = it.take(MAX_SUGGESTION_CHARS) },
                            stringResource(R.string.suggestions_correction_reason),
                            enabled = !state.busy, error = state.errors["correctionReason"],
                        )
                    }
                    com.manbitna.app.ui.components.MbSheetButtons(
                        confirm = stringResource(R.string.suggestions_save),
                        enabled = state.choice.isNotEmpty() && state.explanation.isNotBlank() && !state.busy &&
                            (!item.decided || state.reason.isNotBlank()) && lengthOf(state.explanation) <= MAX_SUGGESTION_CHARS,
                        loading = state.busy,
                        onCancel = { sheet = false },
                        onConfirm = { scope.launch { state.decide(); if (state.saved) sheet = false } },
                    )
                }
            }
        }
    }
}
