package com.manbitna.app.behaviour

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourCompose
import com.manbitna.app.api.BehaviourFamilyCopy
import com.manbitna.app.api.BehaviourNewNotes
import com.manbitna.app.api.BehaviourNoteTarget
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.api.isRetryable
import com.manbitna.app.ui.LocalMbDigits
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbButtonVariant
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbOption
import com.manbitna.app.ui.components.MbRadioGroup
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.components.mbCard
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import java.util.UUID
import java.util.WeakHashMap

/** A pupil the note is about. */
data class ComposePupil(val id: String, val name: String)

/** Limit of the note's text after trimming (FR-008). */
internal const val BEHAVIOUR_TEXT_MAX = 280

/**
 * Each pupil's worded kinds and motives, kept for this app run per client (one membership and session).
 * The register fills it when it opens online, so the sheet still opens offline (FR-003).
 */
// shortcut: memory only, so a register first opened offline after a restart cannot write notes; upgrade to Room if teachers hit it.
internal object BehaviourComposeCache {
    private val byApi = WeakHashMap<BehaviourNotesApi, MutableMap<String, BehaviourCompose>>()

    @Synchronized fun get(api: BehaviourNotesApi, studentId: String): BehaviourCompose? = byApi[api]?.get(studentId)

    @Synchronized fun put(api: BehaviourNotesApi, studentId: String, compose: BehaviourCompose) {
        byApi.getOrPut(api) { mutableMapOf() }[studentId] = compose
    }

    /** The cached copy, else the school's; throws the school's problem when neither is there. */
    suspend fun load(api: BehaviourNotesApi, studentId: String): BehaviourCompose =
        get(api, studentId) ?: api.compose(studentId).also { put(api, studentId, it) }

    /** Fetches the pupils not cached yet, one by one; stops at the first failure (offline, refused). */
    suspend fun prefetch(api: BehaviourNotesApi, studentIds: List<String>) {
        for (id in studentIds) {
            if (get(api, id) != null) continue
            try {
                put(api, id, api.compose(id))
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                return
            }
        }
    }
}

/** The compose sheet's state (FR-005 to FR-011): no kind, no motive and no audience are chosen in advance. */
class BehaviourComposeState(
    val pupils: List<ComposePupil>,
    val groupId: String? = null,
    val sessionRef: String? = null,
) {
    var composes by mutableStateOf<Map<String, BehaviourCompose>>(emptyMap())
    var loadProblem by mutableStateOf<ApiProblem?>(null)
    var step by mutableIntStateOf(1)
    var kind by mutableStateOf<String?>(null)
        private set
    var motives by mutableStateOf<Set<String>>(emptySet())
        private set
    var text by mutableStateOf("")
    var audience by mutableStateOf<String?>(null)
    var previews by mutableStateOf<List<BehaviourFamilyCopy>?>(null)
    var previewIndex by mutableIntStateOf(0)
    var problem by mutableStateOf<ApiProblem?>(null)
    var showErrors by mutableStateOf(false)
    var sending by mutableStateOf(false)

    /** One id per pupil, made once: a retried send is the same note (FR-003, idempotent). */
    val clientNoteIds: Map<String, String> = pupils.associate { it.id to UUID.randomUUID().toString() }

    /** The words of the first pupil drive the chips; each family's preview uses its own child's words. */
    val words: BehaviourCompose? get() = pupils.firstOrNull()?.let { composes[it.id] }
    val loaded: Boolean get() = pupils.all { it.id in composes }
    val choice get() = words?.kinds?.firstOrNull { it.kind == kind }
    val otherTicked: Boolean get() = choice?.motives?.any { it.other && it.key in motives } == true
    val includesGuardians: Boolean get() = audience == "guardians" || audience == "both"

    fun pickKind(next: String) {
        if (next == kind) return
        kind = next
        motives = emptySet()
    }

    fun toggle(key: String) {
        motives = if (key in motives) motives - key else motives + key
    }

    /** The first step's error, if any: the kind, a motive, and the text «أخرى» needs, within 280 characters. */
    val stepOneError: Int?
        get() = when {
            kind == null -> R.string.behaviour_error_kind
            motives.isEmpty() -> R.string.behaviour_error_motives
            otherTicked && text.isBlank() || text.trim().length > BEHAVIOUR_TEXT_MAX -> R.string.behaviour_error_body
            else -> null
        }

    fun notes(): BehaviourNewNotes = BehaviourNewNotes(
        notes = pupils.map { BehaviourNoteTarget(clientNoteIds.getValue(it.id), it.id) },
        kind = requireNotNull(kind),
        motives = motives.toList(),
        text = text.trim().ifEmpty { null },
        audience = requireNotNull(audience),
        groupId = groupId,
        sessionRef = sessionRef,
    )

    /** What a family reads when the school's preview cannot be had (offline): the same worded labels, no author. */
    fun localPreview(index: Int): BehaviourFamilyCopy? {
        val pupil = pupils.getOrNull(index) ?: return null
        val compose = composes[pupil.id] ?: return null
        val choice = compose.kinds.firstOrNull { it.kind == kind } ?: return null
        return BehaviourFamilyCopy(
            studentName = compose.studentName.ifBlank { pupil.name },
            kind = choice.kind,
            kindLabel = choice.label,
            // «أخرى» itself is never shown to the family (FR-011).
            motiveLabels = choice.motives.filter { it.key in motives && !it.other }.map { it.label },
            text = text.trim().ifEmpty { null },
            authorName = "",
            directionWord = null,
            sentAt = "",
            corrected = false,
            versions = emptyList(),
            withdrawnReason = null,
        )
    }
}

/**
 * The compose sheet over the register, the student page or the group page. [send] stores or sends the note;
 * [onDone] closes the sheet with what happened (the caller shows the toast and returns to the same row).
 */
@Composable
fun BehaviourComposeSheet(
    api: BehaviourNotesApi,
    pupils: List<ComposePupil>,
    onDismiss: () -> Unit,
    send: suspend (BehaviourNewNotes) -> NoteDelivery,
    onDone: (NoteDelivery) -> Unit,
    groupId: String? = null,
    sessionRef: String? = null,
    timezone: String? = null,
) {
    val state = remember(pupils) { BehaviourComposeState(pupils, groupId, sessionRef) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(state) {
        for (pupil in pupils) {
            try {
                state.composes = state.composes + (pupil.id to BehaviourComposeCache.load(api, pupil.id))
            } catch (e: CancellationException) {
                throw e
            } catch (e: ProblemException) {
                state.loadProblem = e.problem
                return@LaunchedEffect
            }
        }
    }
    LaunchedEffect(state.step, state.audience, state.loaded) {
        state.previews = null
        if (state.step != 2 || !state.includesGuardians || !state.loaded) return@LaunchedEffect
        state.previews = try {
            api.preview(state.notes())
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null // offline: the sheet shows the same words without the school's author line
        }
    }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_compose_title)) {
        ComposeSheetContent(
            state = state,
            timezone = timezone,
            onSend = {
                state.sending = true
                state.problem = null
                scope.launch {
                    val result = try {
                        send(state.notes())
                    } finally {
                        state.sending = false
                    }
                    if (result is NoteDelivery.Refused) state.problem = result.problem else onDone(result)
                }
            },
        )
    }
}

/** The sheet's two steps, drawn from [state] only (Paparazzi renders it as is). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ComposeSheetContent(state: BehaviourComposeState, onSend: () -> Unit, modifier: Modifier = Modifier, timezone: String? = null) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    Column(
        // The sheet (MbBottomSheetSurface) scrolls; a second vertical scroll inside it crashes the measure.
        modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s4),
    ) {
        BasicText(
            if (state.pupils.size == 1) stringResource(R.string.behaviour_compose_about, state.pupils.single().name)
            else digits.format(stringResource(R.string.behaviour_compose_about_many, state.pupils.size)),
            style = type.bodyStrong.copy(color = colors.fg),
        )
        val words = state.words
        if (words == null) {
            // Offline and never loaded for this pupil: the presets are the school's words, so nothing can be chosen.
            state.loadProblem?.let { MbBanner(kind = MbBannerKind.Warning, text = behaviourProblemText(it)) }
                ?: MbSkeleton(rows = 3)
            return@Column
        }
        if (state.step == 1) StepOne(state, words) else StepTwo(state, timezone)
        state.problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) }
        if (state.step == 1) {
            MbButton(
                text = stringResource(R.string.behaviour_compose_next),
                onClick = { if (state.stepOneError == null) state.step = 2 else state.showErrors = true },
                size = MbButtonSize.Wide,
            )
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                MbButton(
                    text = stringResource(R.string.behaviour_compose_back),
                    onClick = { state.step = 1 },
                    variant = MbButtonVariant.Secondary,
                    modifier = Modifier.weight(1f),
                )
                MbButton(
                    text = stringResource(R.string.behaviour_compose_send),
                    onClick = { if (state.audience != null && state.loaded) onSend() else state.showErrors = true },
                    icon = R.drawable.ic_send,
                    loading = state.sending,
                    modifier = Modifier.weight(1f),
                )
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun StepOne(state: BehaviourComposeState, words: BehaviourCompose) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    val focus = remember { FocusRequester() }
    val error = state.stepOneError?.takeIf { state.showErrors }
    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
        BasicText(stringResource(R.string.behaviour_compose_kind), Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
        FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
            // Praise first (FR-005): the school sends the kinds in that order.
            words.kinds.forEach { k ->
                SelectChip(
                    label = k.label,
                    selected = state.kind == k.kind,
                    onClick = { state.pickKind(k.kind) },
                    icon = kindIcon(k.kind),
                    danger = k.kind == "incident",
                    role = Role.RadioButton,
                )
            }
        }
        if (error == R.string.behaviour_error_kind) MbFieldMessage(text = stringResource(error), isError = true)
    }
    state.choice?.let { choice ->
        Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
            BasicText(
                if (state.motives.isEmpty()) stringResource(R.string.behaviour_compose_motives)
                else digits.format(stringResource(R.string.behaviour_compose_motives_count, state.motives.size)),
                Modifier.semantics { heading() },
                style = type.heading.copy(color = colors.fg),
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s2)) {
                choice.motives.forEach { m ->
                    SelectChip(m.label, m.key in state.motives, onClick = {
                        state.toggle(m.key)
                        // Ticking «أخرى» makes the text required and moves the focus there (FR-006).
                        if (m.other && m.key in state.motives) runCatching { focus.requestFocus() }
                    })
                }
            }
            if (error == R.string.behaviour_error_motives) MbFieldMessage(text = stringResource(error), isError = true)
        }
    }
    MbTextArea(
        value = state.text,
        onValueChange = { if (it.length <= BEHAVIOUR_TEXT_MAX) state.text = it },
        label = stringResource(if (state.otherTicked) R.string.behaviour_compose_text_required else R.string.behaviour_compose_text),
        modifier = Modifier.focusRequester(focus),
        required = state.otherTicked,
        error = error?.takeIf { it == R.string.behaviour_error_body }?.let { stringResource(it) },
    )
    Column(verticalArrangement = Arrangement.spacedBy(space.s1)) {
        BasicText(
            "\u2066" + digits.format(stringResource(R.string.behaviour_compose_counter, state.text.trim().length)) + "\u2069",
            style = type.caption.copy(color = colors.fg2, fontFeatureSettings = "tnum"),
        )
        MbFieldMessage(text = stringResource(R.string.behaviour_compose_hint_health), isError = false)
        if (state.pupils.size > 1) MbFieldMessage(text = stringResource(R.string.behaviour_compose_hint_others), isError = false)
        MbFieldMessage(text = stringResource(R.string.behaviour_compose_hint_wording), isError = false)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StepTwo(state: BehaviourComposeState, timezone: String?) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    val digits = LocalMbDigits.current
    MbRadioGroup(
        options = listOf(
            MbOption("direction", stringResource(R.string.behaviour_audience_direction)),
            MbOption("guardians", stringResource(R.string.behaviour_audience_guardians)),
            MbOption("both", stringResource(R.string.behaviour_audience_both)),
        ),
        selectedId = state.audience,
        onSelect = { state.audience = it },
        legend = stringResource(R.string.behaviour_compose_audience),
    )
    if (state.audience == null && state.showErrors) {
        MbFieldMessage(text = stringResource(R.string.behaviour_compose_audience_required), isError = true)
    }
    if (!state.includesGuardians) return
    Column(verticalArrangement = Arrangement.spacedBy(space.s2)) {
        BasicText(stringResource(R.string.behaviour_compose_preview), Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
        if (state.pupils.size > 1) {
            // The preview switches child by child; each family reads only its own child (FR-009).
            FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2)) {
                state.pupils.forEachIndexed { i, p ->
                    SelectChip(p.name, state.previewIndex == i, { state.previewIndex = i }, role = Role.Tab)
                }
            }
        }
        val index = state.previewIndex.coerceIn(0, state.pupils.lastIndex)
        val copy = state.previews?.getOrNull(index) ?: state.localPreview(index)
        copy?.let { FamilyCopyCard(it, timezone) }
        val recipients = state.composes[state.pupils[index].id]?.guardianRecipients ?: 0
        if (recipients == 0) {
            MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.behaviour_compose_no_recipient))
        } else {
            BasicText(
                digits.format(pluralStringResource(R.plurals.behaviour_compose_recipients, recipients, recipients)),
                style = type.small.copy(color = colors.fg2),
            )
        }
        MbFieldMessage(text = stringResource(R.string.behaviour_compose_push_line, LocalSchoolName.current), isError = false)
    }
}

/**
 * What a family reads (FR-011, FR-016): the kind with its icon and word, the motives worded for the child,
 * the text, the direction's signed word, and the author and date when known.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FamilyCopyCard(copy: BehaviourFamilyCopy, timezone: String?, modifier: Modifier = Modifier) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(modifier.fillMaxWidth().mbCard().padding(space.s4), verticalArrangement = Arrangement.spacedBy(space.s2)) {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s2), verticalArrangement = Arrangement.spacedBy(space.s1)) {
            KindChip(copy.kind, copy.kindLabel)
            if (copy.corrected) MotiveTag(stringResource(R.string.behaviour_family_corrected))
        }
        if (copy.motiveLabels.isNotEmpty()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(space.s1), verticalArrangement = Arrangement.spacedBy(space.s1)) {
                copy.motiveLabels.forEach { MotiveTag(it) }
            }
        }
        copy.text?.let { BasicText(it, style = type.body.copy(color = colors.fg)) }
        copy.directionWord?.let {
            BasicText(stringResource(R.string.behaviour_family_direction_word), style = type.small.copy(color = colors.fg2))
            BasicText(it, style = type.body.copy(color = colors.fg))
        }
        val byline = listOfNotNull(
            copy.authorName.ifBlank { null }?.let { signedBy(copy.authorRole, copy.authorGender, it) },
            copy.sentAt.ifBlank { null }?.let { behaviourDate(it, timezone) },
        ).joinToString(" · ")
        if (byline.isNotEmpty()) BasicText(byline, style = type.caption.copy(color = colors.fg2))
    }
}
