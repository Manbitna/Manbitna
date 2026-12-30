package com.manbitna.app.behaviour

import com.manbitna.app.home.LoadEffect
import com.manbitna.app.home.rememberKept
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.manbitna.api.students.GuardianLinkView
import com.manbitna.api.students.StudentDetail
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourEvent
import com.manbitna.app.api.BehaviourNoteDetail
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.BehaviourStaffMessage
import com.manbitna.app.api.ProblemException
import com.manbitna.app.students.CallSheet
import com.manbitna.app.students.StudentLabels
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonRow
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbComposer
import com.manbitna.app.ui.components.MbDataAction
import com.manbitna.app.ui.components.MbDatePicker
import com.manbitna.app.ui.components.MbDialog
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbListCard
import com.manbitna.app.ui.components.MbListRow
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import androidx.compose.ui.unit.dp
import com.manbitna.app.ui.components.MbSectionHeader
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.MbThread
import com.manbitna.app.ui.components.MbThreadMessage
import com.manbitna.app.ui.components.MbTopBar
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.schoolDates
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.time.LocalDate
import java.util.UUID

/** The pupil's record with its guardians and numbers, for the 002 call sheet; null when it cannot be read. */
class CallGuardians(val load: suspend (studentId: String) -> StudentDetail?)

private enum class DetailSheet { Forward, FollowUp, ClearFollowUp, Correct, Withdraw, Call }

/**
 * One note for its author or the direction (FR-019 to FR-023, FR-027, FR-029): the current version, its
 * history and events, the staff thread, and the actions the reader may take. Opening it records a staff read.
 */
@Composable
internal fun NoteDetailScreen(
    api: BehaviourNotesApi,
    noteId: String,
    director: Boolean,
    timezone: String?,
    onBack: () -> Unit,
    modifier: Modifier = Modifier,
    callGuardians: CallGuardians? = null,
) {
    val scope = rememberCoroutineScope()
    var detail by rememberKept("note", noteId) { mutableStateOf<BehaviourNoteDetail?>(null) }
    var loadProblem by rememberKept("note-problem", noteId) { mutableStateOf<ApiProblem?>(null) }
    var actionProblem by remember(noteId) { mutableStateOf<ApiProblem?>(null) }
    // What the last action did, in its own words (FR-047).
    var notice by remember(noteId) { mutableStateOf<Int?>(null) }
    var messages by rememberKept("note-messages", noteId) { mutableStateOf<List<BehaviourStaffMessage>>(emptyList()) }
    var draft by rememberSaveable(noteId) { mutableStateOf("") }
    var sheet by remember { mutableStateOf<DetailSheet?>(null) }
    var attempt by rememberKept("note-attempt", noteId) { mutableIntStateOf(0) }
    LoadEffect("note", noteId, attempt) {
        loadProblem = null
        try {
            detail = api.detail(noteId)
            messages = api.staffMessages(noteId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            markFailed()
            if (detail == null) loadProblem = e.problem
        }
    }
    fun act(done: Int, block: suspend () -> BehaviourNoteDetail) {
        actionProblem = null
        notice = null
        scope.launch {
            try {
                detail = block()
                sheet = null
                notice = done
            } catch (e: CancellationException) {
                throw e
            } catch (e: ProblemException) {
                actionProblem = e.problem
                // A stale action shows the newer state (spec edge case: two directors at once).
                if (e.problem.status == 409) runCatching { detail = api.detail(noteId) }
            }
        }
    }
    Column(modifier.fillMaxSize().background(LocalMbColors.current.bg)) {
        val current = detail
        MbTopBar(
            title = current?.let { stringResource(R.string.behaviour_detail_title, it.note.studentName) } ?: stringResource(R.string.behaviour_note_action),
            onBack = onBack,
        )
        when {
            current != null -> NoteDetailContent(
                detail = current,
                messages = messages,
                director = director,
                timezone = timezone,
                problem = actionProblem,
                notice = notice,
                canCall = callGuardians != null,
                draft = draft,
                onDraft = { draft = it },
                onSendMessage = {
                    val text = draft.trim()
                    if (text.isNotEmpty()) scope.launch {
                        actionProblem = null
                        notice = null
                        try {
                            messages = messages + api.sendStaffMessage(noteId, UUID.randomUUID().toString(), text)
                            draft = ""
                            notice = R.string.behaviour_notice_message_sent
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: ProblemException) {
                            actionProblem = e.problem
                        }
                    }
                },
                onAcknowledge = { act(R.string.behaviour_event_direction_acknowledged) { api.acknowledge(noteId) } },
                onForward = { sheet = DetailSheet.Forward },
                onCall = { sheet = DetailSheet.Call },
                onFollowUp = { sheet = DetailSheet.FollowUp },
                onFollowUpDone = { act(R.string.behaviour_event_follow_up_done) { api.setFollowUp(noteId, null, done = true) } },
                onClearFollowUp = { sheet = DetailSheet.ClearFollowUp },
                onCorrect = { sheet = DetailSheet.Correct },
                onWithdraw = { sheet = DetailSheet.Withdraw },
                modifier = Modifier.weight(1f),
            )
            loadProblem != null -> com.manbitna.app.ui.components.MbEmptyState(
                text = behaviourProblemText(loadProblem!!),
                actionLabel = stringResource(R.string.sync_retry),
                onAction = { attempt++ },
                modifier = Modifier.padding(LocalMbSpacing.current.s4),
            )
            else -> MbSkeleton(rows = 4, modifier = Modifier.padding(LocalMbSpacing.current.s4))
        }
    }
    val current = detail ?: return
    when (sheet) {
        DetailSheet.Forward -> ForwardSheet(api, noteId, timezone, onDismiss = { sheet = null }, onForwarded = { detail = it; sheet = null; notice = R.string.behaviour_event_forwarded })
        DetailSheet.FollowUp -> FollowUpSheet(current.note.followUpOn, onDismiss = { sheet = null }) { day ->
            act(R.string.behaviour_notice_follow_up_set) { api.setFollowUp(noteId, day.toString()) }
        }
        DetailSheet.ClearFollowUp -> MbDialog(
            title = stringResource(R.string.behaviour_action_follow_up_clear),
            body = stringResource(R.string.behaviour_follow_up_clear_warning),
            confirmLabel = stringResource(R.string.behaviour_action_follow_up_clear),
            cancelLabel = stringResource(R.string.action_back),
            onConfirm = { act(R.string.behaviour_event_follow_up_cleared) { api.setFollowUp(noteId, null) } },
            onDismiss = { sheet = null },
        )
        DetailSheet.Correct -> CorrectSheet(api, current, timezone, onDismiss = { sheet = null }, onCorrected = { detail = it; sheet = null; notice = R.string.behaviour_state_corrected })
        DetailSheet.Withdraw -> WithdrawDialog(onDismiss = { sheet = null }) { reason -> act(R.string.behaviour_state_withdrawn) { api.withdraw(noteId, reason) } }
        DetailSheet.Call -> callGuardians?.let { CallFlow(api, noteId, current.note.studentId, it, onDismiss = { sheet = null }, onRecorded = { d -> detail = d; sheet = null; notice = R.string.behaviour_notice_call_saved }) }
        null -> Unit
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun NoteDetailContent(
    detail: BehaviourNoteDetail,
    messages: List<BehaviourStaffMessage>,
    director: Boolean,
    timezone: String?,
    problem: ApiProblem?,
    canCall: Boolean,
    draft: String,
    onDraft: (String) -> Unit,
    onSendMessage: () -> Unit,
    onAcknowledge: () -> Unit,
    onForward: () -> Unit,
    onCall: () -> Unit,
    onFollowUp: () -> Unit,
    onClearFollowUp: () -> Unit,
    onCorrect: () -> Unit,
    onWithdraw: () -> Unit,
    modifier: Modifier = Modifier,
    onFollowUpDone: () -> Unit = {},
    notice: Int? = null,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val note = detail.note
    val withdrawn = note.status == "withdrawn"
    val version = detail.current
    Column(modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(vertical = space.s3), verticalArrangement = Arrangement.spacedBy(space.s3)) {
        Column(
            Modifier.padding(horizontal = space.s4).fillMaxWidth().mbCard().padding(space.s4),
            verticalArrangement = Arrangement.spacedBy(space.s2),
        ) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                KindChip(version?.kind ?: note.kind, stringResource(kindWord(version?.kind ?: note.kind)))
                val director = detail.events.lastOrNull { it.kind == "direction_acknowledged" }?.actorGender
                MotiveTag(stringResource(statusWord(note.status, director)))
                MotiveTag(stringResource(audienceWord(note.audience)))
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                (version?.motiveLabels ?: note.motiveLabels).forEach { MotiveTag(it) }
            }
            version?.text?.let { BasicText(it, style = type.body.copy(color = colors.fg)) }
            BasicText(
                listOfNotNull(note.authorName, behaviourDate(note.sentAt, timezone)).joinToString(" · "),
                style = type.caption.copy(color = colors.fg2),
            )
            note.followUpOn.takeUnless { director && !withdrawn }?.let { BasicText(stringResource(R.string.behaviour_state_follow_up, schoolDates().day(it)), style = type.small.copy(color = colors.mainText)) }
        }
        problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it), modifier = Modifier.padding(horizontal = space.s4)) }
        notice?.let { MbBanner(kind = MbBannerKind.Success, text = stringResource(it), modifier = Modifier.padding(horizontal = space.s4)) }
        if (!withdrawn) {
            val forward = MbDataAction(stringResource(R.string.behaviour_action_forward), R.drawable.ic_send, onClick = onForward)
            val followUp = MbDataAction(stringResource(R.string.behaviour_action_follow_up), R.drawable.ic_calendar, onClick = onFollowUp)
            val correct = MbDataAction(stringResource(R.string.behaviour_action_correct), R.drawable.ic_pencil, onClick = onCorrect)
            val withdraw = MbDataAction(stringResource(R.string.behaviour_action_withdraw), R.drawable.ic_x, danger = true, onClick = onWithdraw)
            val acknowledged = detail.events.any { it.kind == "direction_acknowledged" }
            // Only a direction-only note can be forwarded; one already with the family has its item (FR-021).
            val mayForward = director && note.audience == "direction" && detail.events.none { it.kind == "forwarded" }
            // FR-047: two buttons whose places never change; the rest behind «⋮», withdraw last.
            if (director) {
                MbButtonRow(
                    Modifier.padding(horizontal = space.s4),
                    more = listOfNotNull(
                        forward.takeIf { mayForward && !acknowledged },
                        followUp.takeIf { note.followUpOn == null },
                        correct.takeIf { detail.canCorrect },
                        withdraw.takeIf { detail.canWithdraw },
                    ),
                ) { button ->
                    if (canCall) MbButton(stringResource(R.string.presence_app_call), onCall, button, variant = MbButtonVariant.Secondary, icon = R.drawable.ic_phone)
                    if (acknowledged && mayForward) MbButton(forward.label, onForward, button, icon = forward.icon)
                    else MbButton(stringResource(R.string.behaviour_action_acknowledge), onAcknowledge, button, icon = R.drawable.ic_check, enabled = !acknowledged)
                }
                note.followUpOn?.let { on ->
                    Column(
                        Modifier.padding(horizontal = space.s4).fillMaxWidth().mbCard().padding(space.s4),
                        verticalArrangement = Arrangement.spacedBy(space.s2),
                    ) {
                        BasicText(stringResource(R.string.behaviour_state_follow_up, schoolDates().day(on)), style = type.bodyStrong.copy(color = colors.fg))
                        BasicText(stringResource(R.string.behaviour_follow_up_hint), style = type.small.copy(color = colors.fg2))
                        MbButtonRow(more = listOf(MbDataAction(stringResource(R.string.behaviour_action_follow_up_clear), R.drawable.ic_x, onClick = onClearFollowUp))) { button ->
                            MbButton(stringResource(R.string.behaviour_action_follow_up_change), onFollowUp, button, variant = MbButtonVariant.Secondary)
                            MbButton(stringResource(R.string.behaviour_action_follow_up_done), onFollowUpDone, button)
                        }
                    }
                }
            } else if (detail.canCorrect) {
                MbButtonRow(Modifier.padding(horizontal = space.s4), more = listOfNotNull(withdraw.takeIf { detail.canWithdraw })) { button ->
                    MbButton(correct.label, onCorrect, button, variant = MbButtonVariant.Secondary, icon = correct.icon)
                }
            } else if (detail.canWithdraw) {
                MbButton(withdraw.label, onWithdraw, Modifier.padding(horizontal = space.s4).fillMaxWidth(), variant = MbButtonVariant.Danger)
            }
        }
        MbSectionHeader(stringResource(R.string.behaviour_detail_history))
        MbListCard(Modifier.padding(horizontal = space.s4)) {
            val first = detail.versions.minByOrNull { it.version }
            if (detail.versions.size > 1 && first != null) {
                MbListRow(
                    primary = stringResource(R.string.behaviour_family_history),
                    secondary = (first.motiveLabels + listOfNotNull(first.text)).joinToString(" · "),
                    showDivider = true,
                )
            }
            detail.events.forEachIndexed { i, e ->
                MbListRow(
                    primary = eventWord(e),
                    secondary = listOf(e.actorName, behaviourDate(e.at, timezone)).filter { it.isNotBlank() }.joinToString(" · "),
                    showDivider = i < detail.events.lastIndex,
                )
            }
        }
        MbSectionHeader(stringResource(R.string.behaviour_detail_staff_thread))
        if (messages.isNotEmpty()) {
            MbThread(
                messages.map { MbThreadMessage(it.id, it.senderName, "", behaviourDate(it.at, timezone), it.text) },
                Modifier.padding(horizontal = space.s4),
            )
        }
        if (!withdrawn) {
            MbComposer(
                value = draft,
                onValueChange = { if (it.length <= 1000) onDraft(it) },
                onSend = onSendMessage,
                modifier = Modifier.padding(horizontal = space.s4),
                label = stringResource(R.string.behaviour_detail_staff_placeholder),
                sendLabel = stringResource(R.string.behaviour_detail_send),
            )
        }
    }
}

/** An event in words (FR-020): the school's detail (reason, outcome, date) where it sends one. */
@Composable
private fun eventWord(e: BehaviourEvent): String {
    val digits = LocalMbDigits.current
    val detail = e.detail.orEmpty()
    return digits.format(
        when (e.kind) {
            "sent" -> stringResource(R.string.behaviour_event_written)
            "direction_read" -> stringResource(R.string.behaviour_state_read_direction)
            "direction_acknowledged" -> stringResource(statusWord("acknowledged_by_direction", e.actorGender))
            "forwarded" -> stringResource(R.string.behaviour_event_forwarded)
            "opened" -> stringResource(R.string.behaviour_state_opened)
            "acknowledged" -> stringResource(R.string.behaviour_state_acknowledged)
            "replied" -> stringResource(R.string.behaviour_state_replied)
            "corrected" -> stringResource(R.string.behaviour_event_corrected, detail)
            "called" -> stringResource(R.string.behaviour_event_called, detail)
            "follow_up_set" -> stringResource(R.string.behaviour_event_follow_up_set, schoolDates().day(detail))
            "follow_up_cleared" -> stringResource(if (e.followUpDone) R.string.behaviour_event_follow_up_done else R.string.behaviour_event_follow_up_cleared)
            "withdrawn" -> stringResource(R.string.behaviour_event_withdrawn, detail)
            else -> stringResource(R.string.behaviour_state_sent)
        }.trimEnd(':', ' '),
    )
}

/** «متابعة»: a date for the direction only; nobody is told (FR-023). */
@Composable
private fun FollowUpSheet(current: String?, onDismiss: () -> Unit, onSave: (LocalDate) -> Unit) {
    val space = LocalMbSpacing.current
    val saved = remember(current) { current?.let { runCatching { LocalDate.parse(it) }.getOrNull() } }
    var day by remember { mutableStateOf(saved) }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_follow_up_title)) {
        Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
            MbDatePicker(label = stringResource(R.string.behaviour_follow_up_title), value = day, onChange = { day = it }, expandedInitially = true)
            MbFieldMessage(text = stringResource(R.string.behaviour_follow_up_hint), isError = false)
            MbButton(stringResource(R.string.action_save), { day?.let(onSave) }, size = MbButtonSize.Wide, enabled = day != null && day != saved)
        }
    }
}

/** «سحب»: a required reason, no push; an opened note keeps one line for the family (FR-029). */
@Composable
private fun WithdrawDialog(onDismiss: () -> Unit, onWithdraw: (String) -> Unit) {
    var reason by rememberSaveable { mutableStateOf("") }
    MbDialog(
        title = stringResource(R.string.behaviour_withdraw_title),
        body = stringResource(R.string.behaviour_withdraw_warning),
        confirmLabel = stringResource(R.string.behaviour_action_withdraw),
        onConfirm = { reason.trim().takeIf { it.isNotEmpty() && it.length <= BEHAVIOUR_TEXT_MAX }?.let(onWithdraw) },
        onDismiss = onDismiss,
        destructive = true,
        reasonRequired = true,
        reason = reason,
        onReasonChange = { if (it.length <= BEHAVIOUR_TEXT_MAX) reason = it },
        reasonLabel = stringResource(R.string.behaviour_withdraw_reason),
    )
}

/**
 * «تصحيح» (FR-027, FR-028): the current version stays visible; the new one needs a reason; the family will
 * see «تصحيح مهم» and acknowledge again. Kinds and motives are the school's words for this pupil.
 */
@Composable
private fun CorrectSheet(
    api: BehaviourNotesApi,
    detail: BehaviourNoteDetail,
    timezone: String?,
    onDismiss: () -> Unit,
    onCorrected: (BehaviourNoteDetail) -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    val note = detail.note
    val state = remember(note.id) { BehaviourComposeState(listOf(ComposePupil(note.studentId, note.studentName))) }
    var reason by rememberSaveable(note.id) { mutableStateOf("") }
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(note.id) {
        try {
            val words = BehaviourComposeCache.load(api, note.studentId)
            state.composes = mapOf(note.studentId to words)
            // Start from the current version: its labels are this pupil's words for the same keys.
            detail.current?.let { v ->
                state.pickKind(v.kind)
                words.kinds.firstOrNull { it.kind == v.kind }?.motives
                    ?.filter { it.label in v.motiveLabels }?.forEach { state.toggle(it.key) }
                state.text = v.text.orEmpty()
            }
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            problem = e.problem
        }
    }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_correct_title)) {
        // The sheet (MbBottomSheetSurface) scrolls; a second vertical scroll inside it crashes the measure.
        Column(
            Modifier.padding(horizontal = space.s4, vertical = space.s2),
            verticalArrangement = Arrangement.spacedBy(space.s3),
        ) {
            detail.current?.let { v ->
                MbSectionHeader(stringResource(R.string.behaviour_correct_original), horizontalPadding = 0.dp)
                FamilyCopyCard(
                    com.manbitna.app.api.BehaviourFamilyCopy(
                        note.studentName, v.kind, stringResource(kindWord(v.kind)), v.motiveLabels, v.text,
                        note.authorName.orEmpty(), null, v.at, false, emptyList(), null, note.authorGender, note.authorRole,
                    ),
                    timezone,
                )
            }
            state.words?.let { StepOne(state, it) }
            MbTextArea(
                value = reason,
                onValueChange = { if (it.length <= BEHAVIOUR_TEXT_MAX) reason = it },
                label = stringResource(R.string.behaviour_correct_reason),
                required = true,
                error = if (state.showErrors && reason.isBlank()) stringResource(R.string.behaviour_error_reason) else null,
            )
            MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.behaviour_correct_warning))
            problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) }
            MbButton(
                stringResource(R.string.behaviour_action_correct),
                onClick = {
                    state.showErrors = true
                    if (state.stepOneError != null || reason.isBlank() || state.kind == null) return@MbButton
                    busy = true
                    problem = null
                    scope.launch {
                        try {
                            onCorrected(
                                api.correct(note.id, state.kind!!, state.motives.toList(), state.text, reason.trim(), detail.currentVersion),
                            )
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: ProblemException) {
                            problem = e.problem
                        } finally {
                            busy = false
                        }
                    }
                },
                size = MbButtonSize.Wide,
                loading = busy,
            )
        }
    }
}

/**
 * «اتصال بوليّ الأمر» (FR-022): the pupil's guardian, the 002 call sheet before dialling, then the 004
 * outcome linked to the note. Shown only with the contact permission; the school checks it again.
 */
@Composable
private fun CallFlow(
    api: BehaviourNotesApi,
    noteId: String,
    studentId: String,
    guardians: CallGuardians,
    onDismiss: () -> Unit,
    onRecorded: (BehaviourNoteDetail) -> Unit,
) {
    val space = LocalMbSpacing.current
    val scope = rememberCoroutineScope()
    var student by remember { mutableStateOf<StudentDetail?>(null) }
    var calling by remember { mutableStateOf<GuardianLinkView?>(null) }
    var dialled by remember { mutableStateOf<GuardianLinkView?>(null) }
    var outcome by remember { mutableStateOf<String?>(null) }
    var attemptId by remember { mutableStateOf<String?>(null) } // one id per dialled call: a retried save records it once
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    LaunchedEffect(studentId) { student = runCatching { guardians.load(studentId) }.getOrNull() }
    val target = calling
    val reached = dialled
    when {
        target != null -> CallSheet(
            guardian = target,
            studentSex = student?.sex,
            onDismiss = { calling = null },
            onBeforeDial = { dialled = target; attemptId = UUID.randomUUID().toString(); calling = null },
        )
        reached != null -> MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.contact_outcome_label)) {
            Column(Modifier.padding(horizontal = space.s4, vertical = space.s2), verticalArrangement = Arrangement.spacedBy(space.s3)) {
                MbRadioGroup(
                    options = listOf(
                        MbOption("reached", stringResource(R.string.contact_outcome_reached)),
                        MbOption("no_answer", stringResource(R.string.contact_outcome_no_answer)),
                        MbOption("wrong_number", stringResource(R.string.contact_outcome_wrong_number)),
                        MbOption("left_message", stringResource(R.string.contact_outcome_left_message)),
                    ),
                    selectedId = outcome,
                    onSelect = { outcome = it },
                    legend = stringResource(R.string.contact_outcome_choose),
                )
                problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) }
                MbButton(stringResource(R.string.contact_outcome_save), {
                    val chosen = outcome ?: return@MbButton
                    scope.launch {
                        try {
                            onRecorded(api.recordContactOutcome(noteId, reached.guardianId, chosen, null, attemptId))
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: ProblemException) {
                            problem = e.problem
                        }
                    }
                }, size = MbButtonSize.Wide, enabled = outcome != null)
            }
        }
        else -> MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_action_call)) {
            val callable = student?.guardians.orEmpty().filter { it.contact?.phoneE164 != null }
            Column(Modifier.padding(horizontal = space.s4, vertical = space.s2)) {
                if (student == null) MbSkeleton(rows = 2)
                MbListCard {
                    callable.forEachIndexed { i, g ->
                        MbListRow(
                            primary = g.displayName,
                            secondary = stringResource(StudentLabels.relationship(g.relationship, student?.sex)),
                            icon = R.drawable.ic_phone,
                            showDivider = i < callable.lastIndex,
                            onClick = { calling = g },
                        )
                    }
                }
            }
        }
    }
}
