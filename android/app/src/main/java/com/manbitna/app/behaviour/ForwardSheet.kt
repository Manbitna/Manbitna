package com.manbitna.app.behaviour

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.manbitna.app.R
import com.manbitna.app.api.ApiProblem
import com.manbitna.app.api.BehaviourForwardPreview
import com.manbitna.app.api.BehaviourNoteDetail
import com.manbitna.app.api.BehaviourNotesApi
import com.manbitna.app.api.ProblemException
import com.manbitna.app.ui.components.MbBanner
import com.manbitna.app.ui.components.MbBannerKind
import com.manbitna.app.ui.components.MbBottomSheet
import com.manbitna.app.ui.components.MbButton
import com.manbitna.app.ui.components.MbButtonSize
import com.manbitna.app.ui.components.MbCheckbox
import com.manbitna.app.ui.components.MbFieldMessage
import com.manbitna.app.ui.components.MbSkeleton
import com.manbitna.app.ui.components.MbTextArea
import com.manbitna.app.ui.theme.LocalMbColors
import com.manbitna.app.ui.theme.LocalMbSpacing
import com.manbitna.app.ui.theme.LocalMbType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** What the director chooses when forwarding (FR-021). */
class ForwardChoice(preview: BehaviourForwardPreview) {
    var ticked by mutableStateOf(preview.recipients.filter { it.ticked }.mapTo(mutableSetOf()) { it.guardianId }.toSet())
    var word by mutableStateOf("")
    var ackRequested by mutableStateOf(true)
}

/**
 * «إحالة إلى الأسرة» (FR-021): the recipients per 005 FR-030 (name and relationship, no contact details) to
 * untick, an optional signed word, whether to ask for acknowledgement, and the family's copy: the author's
 * words unchanged.
 */
@Composable
internal fun ForwardSheet(
    api: BehaviourNotesApi,
    noteId: String,
    timezone: String?,
    onDismiss: () -> Unit,
    onForwarded: (BehaviourNoteDetail) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var preview by remember(noteId) { mutableStateOf<BehaviourForwardPreview?>(null) }
    var problem by remember { mutableStateOf<ApiProblem?>(null) }
    var busy by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(noteId) {
        try {
            preview = api.forwardPreview(noteId)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ProblemException) {
            problem = e.problem
        }
    }
    val choice = preview?.let { remember(it) { ForwardChoice(it) } }
    MbBottomSheet(onDismiss = onDismiss, title = stringResource(R.string.behaviour_forward_title)) {
        ForwardSheetContent(preview, choice, problem, busy, timezone) {
            val c = choice ?: return@ForwardSheetContent
            busy = true
            problem = null
            scope.launch {
                try {
                    onForwarded(api.forward(noteId, c.ticked.toList(), c.word, c.ackRequested))
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ProblemException) {
                    problem = e.problem
                } finally {
                    busy = false
                }
            }
        }
    }
}

@Composable
internal fun ForwardSheetContent(
    preview: BehaviourForwardPreview?,
    choice: ForwardChoice?,
    problem: ApiProblem?,
    busy: Boolean,
    timezone: String?,
    modifier: Modifier = Modifier,
    onForward: () -> Unit,
) {
    val colors = LocalMbColors.current
    val type = LocalMbType.current
    val space = LocalMbSpacing.current
    Column(
        // The sheet (MbBottomSheetSurface) scrolls; a second vertical scroll inside it crashes the measure.
        modifier.fillMaxWidth().padding(horizontal = space.s4, vertical = space.s2),
        verticalArrangement = Arrangement.spacedBy(space.s3),
    ) {
        if (preview == null || choice == null) {
            problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) } ?: MbSkeleton(rows = 3)
            return@Column
        }
        BasicText(stringResource(R.string.behaviour_forward_recipients), Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
        if (preview.recipients.isEmpty()) {
            MbBanner(kind = MbBannerKind.Warning, text = stringResource(R.string.behaviour_compose_no_recipient))
        }
        preview.recipients.forEach { r ->
            MbCheckbox(
                checked = r.guardianId in choice.ticked,
                onCheckedChange = { on -> choice.ticked = if (on) choice.ticked + r.guardianId else choice.ticked - r.guardianId },
                label = "${r.name} · ${r.relationship}",
            )
        }
        MbTextArea(
            value = choice.word,
            onValueChange = { if (it.length <= BEHAVIOUR_TEXT_MAX) choice.word = it },
            label = stringResource(R.string.behaviour_forward_word),
        )
        MbCheckbox(checked = choice.ackRequested, onCheckedChange = { choice.ackRequested = it }, label = stringResource(R.string.behaviour_forward_ack))
        BasicText(stringResource(R.string.behaviour_compose_preview), Modifier.semantics { heading() }, style = type.heading.copy(color = colors.fg))
        FamilyCopyCard(preview.copy.copy(directionWord = choice.word.trim().ifEmpty { null }), timezone)
        MbFieldMessage(text = stringResource(R.string.behaviour_forward_unchanged), isError = false)
        MbFieldMessage(text = stringResource(R.string.behaviour_compose_push_line, LocalSchoolName.current), isError = false)
        problem?.let { MbBanner(kind = MbBannerKind.Error, text = behaviourProblemText(it)) }
        MbButton(
            stringResource(R.string.behaviour_forward_send),
            onForward,
            size = MbButtonSize.Wide,
            loading = busy,
            enabled = choice.ticked.isNotEmpty(),
        )
    }
}
